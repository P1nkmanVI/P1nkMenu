// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: a small sandbox:
// * Shockwave: one push away from you, now, for the people and vehicles within 15 m;
// * Force field: the same push, a few times a second, for what comes within 6 m;
// * Meteor shower: explosions at random spots 20 to 60 m around you, never closer.
// People you are playing as, your own body while you are someone else, and story characters are never pushed.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, native};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const SET_ENTITY_VELOCITY: u64 = crate::gd::SET_ENTITY_VELOCITY;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = crate::gd::APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS;
const SET_PED_CAN_RAGDOLL: u64 = crate::gd::SET_PED_CAN_RAGDOLL;
const ADD_EXPLOSION: u64 = crate::gd::ADD_EXPLOSION;

const WAVE_RADIUS: f32 = 15.0;
const WAVE_PUSH: f32 = 22.0;
const FIELD_RADIUS: f32 = 6.0;
const FIELD_PUSH: f32 = 12.0;
const FIELD_GAP_MS: u64 = 300;
const METEOR_GAP_MS: u64 = 700;
const METEOR_NEAR: f32 = 20.0;
const METEOR_FAR: f32 = 60.0;

pub static FIELD: AtomicBool = AtomicBool::new(false);
pub static METEORS: AtomicBool = AtomicBool::new(false);
static NEXT_FIELD: AtomicU64 = AtomicU64::new(0);
static NEXT_METEOR: AtomicU64 = AtomicU64::new(0);

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn vehicles_near(g: &Game, p: [f32; 3], r: f32) -> Vec<u64> {
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (
        ptr(pool),
        u64::from(read::<u32>(pool + crate::gd::POOL_ELEM_SIZE).unwrap_or(0)),
        read::<u32>(pool + crate::gd::POOL_CAPACITY).unwrap_or(0),
        ptr(pool + crate::gd::POOL_FLAGS),
        read::<u32>(pool + crate::gd::POOL_OCC_MASK).unwrap_or(0),
    );
    if storage == 0 || flags == 0 || elem == 0 {
        return Vec::new();
    }
    (0..u64::from(n.min(4096)))
        .filter(|&i| read::<u32>(flags + i * crate::gd::POOL_FLAG_SIZE).unwrap_or(0) & occ == occ)
        .map(|i| storage + i * elem)
        .filter(|&v| crate::game::world_position(v).is_some_and(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < r))
        .collect()
}

/// What a push may move: people and vehicles near you, as script handles, minus you, your own body, story characters
/// and the vehicle you are in.
fn targets(g: &Game, r: f32) -> Vec<[u64; 2]> {
    let Ok(me) = crate::game::player_ped(g) else { return Vec::new() };
    let Some(p) = crate::game::world_position(me) else { return Vec::new() };
    targets_at(g, p, r)
}

/// P1nkMenu: the same, around any point.
pub(crate) fn targets_at(g: &Game, p: [f32; 3], r: f32) -> Vec<[u64; 2]> {
    let Ok(me) = crate::game::player_ped(g) else { return Vec::new() };
    let mut out: Vec<[u64; 2]> = crate::people::peds_near(g, me, p, r).into_iter().map(|e| crate::scriptthread::handle_of(g.base, e)).collect();
    out.extend(vehicles_near(g, p, r).into_iter().map(|e| crate::scriptthread::handle_of(g.base, e)));
    out.retain(|h| h[1] != 0 && !crate::swap::protected(*h));
    out
}

fn coords(h: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[h[0], h[1], 0]).map(|r| [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)])
}

/// Pushes each target away from you; nearer ones harder. Runs on the script thread.
fn push_away(list: Vec<[u64; 2]>, radius: f32, strength: f32) -> usize {
    crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])?;
        let c = coords(me)?;
        Some(shove(&list, c, radius, strength, Push::Away))
    })
    .flatten()
    .unwrap_or(0)
}

/// P1nkMenu: how a shove moves what it reaches.
#[derive(Clone, Copy)]
pub(crate) enum Push {
    /// Away from the centre, up a little.
    Away,
    /// Towards the centre.
    Pull,
    /// Away, only what lies within 45 degrees of this direction (x, y).
    Cone([f32; 2]),
}

/// Moves each target from (or to) the centre; nearer ones harder. Never you or the vehicle you are in. On the script
/// thread. How many it moved.
pub(crate) fn shove(list: &[[u64; 2]], c: [f32; 3], radius: f32, strength: f32, how: Push) -> usize {
    let Some(me) = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]) else { return 0 };
    let mine = native(crate::gd::GET_VEHICLE_PED_IS_USING, &[me[0], me[1]]).map(|r| [r[0], r[1]]).filter(|v| v[1] != 0);
    let mut n = 0;
    for &t in list {
        if Some(t) == mine || t == me {
            continue;
        }
        let Some(q) = coords(t) else { continue };
        let (dx, dy) = (q[0] - c[0], q[1] - c[1]);
        let d = dx.hypot(dy);
        if d > radius {
            continue;
        }
        let (ux, uy) = if d < 0.05 { (0.0, 1.0) } else { (dx / d, dy / d) };
        if let Push::Cone(dir) = how
            && ux * dir[0] + uy * dir[1] < std::f32::consts::FRAC_1_SQRT_2
        {
            continue;
        }
        let k = strength * (1.0 - 0.5 * (d / radius).min(1.0));
        let v = match how {
            Push::Pull => [-ux * k, -uy * k, (c[2] - q[2]).clamp(-1.0, 1.0) * k * 0.3 + 1.0],
            _ => [ux * k, uy * k, k * 0.35],
        };
        let v = crate::scriptthread::v3(v);
        native(SET_PED_CAN_RAGDOLL, &[t[0], t[1], 1]);
        native(SET_ENTITY_VELOCITY, &[t[0], t[1], v[0], v[1]]);
        native(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[t[0], t[1], 1, v[0], v[1], 0, 0, 1, 0]);
        n += 1;
    }
    n
}

pub fn shockwave(g: &Game) -> String {
    let n = push_away(targets(g, WAVE_RADIUS), WAVE_RADIUS, WAVE_PUSH);
    log!("sandbox: shockwave {WAVE_RADIUS} m: {n} pushed");
    tr("Shockwave: {n} pushed").replacen("{n}", &n.to_string(), 1)
}

fn label(name: &'static str, on: bool) -> String {
    format!("{}: {}", tr(name), if on { tr("on") } else { tr("off") })
}

pub fn field_label() -> String {
    label("Force field", FIELD.load(Ordering::Relaxed))
}

pub fn meteor_label() -> String {
    label("Meteor shower", METEORS.load(Ordering::Relaxed))
}

pub fn toggle_field() -> String {
    FIELD.fetch_xor(true, Ordering::Relaxed);
    field_label()
}

pub fn toggle_meteors() -> String {
    METEORS.fetch_xor(true, Ordering::Relaxed);
    meteor_label()
}

fn meteor(g: &Game) {
    let Ok(me) = crate::game::player_ped(g) else { return };
    let Some(p) = crate::game::world_position(me) else { return };
    let r = crate::spawn::random();
    let angle = (r & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
    let dist = METEOR_NEAR + ((r >> 16) & 0xffff) as f32 / 65536.0 * (METEOR_FAR - METEOR_NEAR);
    let x = p[0] + dist * angle.cos();
    let y = p[1] + dist * angle.sin();
    let z = crate::spawn::ground_z(g, x, y, p[2] + 50.0).unwrap_or(p[2]);
    crate::scriptthread::call(move || {
        let v = crate::scriptthread::v3([x, y, z + 0.3]);
        native(ADD_EXPLOSION, &[v[0], v[1], 0, f(1.5), 1, 0, f(0.6)]);
    });
}

/// The worker's tick: the force field and the meteor shower.
pub fn tick(g: &Game) {
    let now = now_ms();
    if FIELD.load(Ordering::Relaxed) && now >= NEXT_FIELD.load(Ordering::Relaxed) {
        NEXT_FIELD.store(now + FIELD_GAP_MS, Ordering::Relaxed);
        push_away(targets(g, FIELD_RADIUS), FIELD_RADIUS, FIELD_PUSH);
    }
    if METEORS.load(Ordering::Relaxed) && now >= NEXT_METEOR.load(Ordering::Relaxed) {
        NEXT_METEOR.store(now + METEOR_GAP_MS, Ordering::Relaxed);
        meteor(g);
    }
}

pub fn remove() {
    FIELD.store(false, Ordering::Relaxed);
    METEORS.store(false, Ordering::Relaxed);
}

#[cfg(test)]
pub fn english() -> Vec<&'static str> {
    vec!["Force field", "Meteor shower"]
}
