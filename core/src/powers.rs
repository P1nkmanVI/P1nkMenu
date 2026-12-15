// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: powers and trolling.
// - Hulk mode: you become Kyle's monster body; punches launch, a punch in the air slams down, aim + punch claps, aim +
//   the enter button lifts any car or person over your head and a punch throws it.
// - The modified gun: one revolver whose shots do the effect picked in the menu (only that weapon, so no other gun or
//   bullet setting is touched).
// - Bomb people: locals run after you holding a frag grenade and blow up in their own hands, again and again.
// - Alien invasion: green sky and lightning, waves of the UFO men against you, laser strikes around you.
// Nothing here writes to the save.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::sandbox::Push;
use crate::scriptthread::{PLAYER_PED_ID, native, to_v3, v3};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const KYLE_MONSTER: &str = "cs_kyle_monster";
/// The grey alien (the first of the UFO people; the other two are people in costume).
const ALIENS: [&str; 1] = ["css_ufoara_m_00"];
/// The handguns the modified gun can be, in order: the first one the game gives is it.
const MODGUNS: [u32; 3] = [crate::gd::WEAPON_HEAVY_REVOLVER as u32, crate::gd::WEAPON_DUKE_1922 as u32, crate::gd::WEAPON_KALINGA_50 as u32];
static MODGUN: AtomicU32 = AtomicU32::new(crate::gd::WEAPON_HEAVY_REVOLVER as u32);
/// The flying saucer over the invasion.
const SHIP: &str = "le_b_prop_am_light_ufo_01a";
const GRENADE: u32 = crate::gd::WEAPON_FRAG_GRENADE as u32;
const MAX_FX: usize = 32;
const BOMBERS: usize = 4;
/// Aliens on foot at once.
const ALIENS_AT_ONCE: usize = 10;
/// Aliens riding a scooter at once, and the scooter they ride (a name in vehicles.txt).
const RIDERS_AT_ONCE: usize = 4;
const RIDE: &str = "mobilityscooter";
/// What the riders shoot with, in order: the first one the game gives (one-handed, fired in bursts).
const RIDER_GUNS: [u32; 5] = [crate::gd::WEAPON_ADB_PD90 as u32, crate::gd::WEAPON_MICRO_SMG as u32, crate::gd::WEAPON_MACHINE_PISTOL as u32, crate::gd::WEAPON_SMG as u32, crate::gd::WEAPON_COMBAT_SMG as u32];

static GAME: Mutex<Option<Game>> = Mutex::new(None);

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn yes(r: Option<[u64; 4]>) -> bool {
    r.is_some_and(|r| r[0] & 0xff != 0)
}

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// 0 up to (not including) 1.
fn rnd() -> f32 {
    (crate::spawn::random() & 0xffff) as f32 / 65536.0
}

fn on_off(on: bool) -> &'static str {
    if on { tr("on") } else { tr("off") }
}

// ---------------------------------------------------------------- script thread helpers

fn me() -> Option<[u64; 2]> {
    native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]).filter(|p| p[1] != 0)
}

fn coords(e: [u64; 2]) -> Option<[f32; 3]> {
    native(crate::gd::GET_ENTITY_COORDS, &[e[0], e[1], 0]).map(|r| to_v3(&r)).filter(|p| p.iter().all(|v| v.is_finite()))
}

fn exists(e: [u64; 2]) -> bool {
    e[1] != 0 && yes(native(crate::gd::DOES_ENTITY_EXIST, &e))
}

fn is_ped(e: [u64; 2]) -> bool {
    yes(native(crate::gd::IS_ENTITY_A_PED, &e))
}

fn is_vehicle(e: [u64; 2]) -> bool {
    yes(native(crate::gd::IS_ENTITY_A_VEHICLE, &e))
}

fn health(e: [u64; 2]) -> i32 {
    native(crate::gd::GET_ENTITY_HEALTH, &e).map_or(0, |r| r[0] as u32 as i32)
}

fn boom(at: [f32; 3], kind: u64, scale: f32, shake: f32) {
    let v = v3(at);
    native(crate::gd::ADD_EXPLOSION, &[v[0], v[1], kind, f(scale), 1, 0, f(shake)]);
}

/// An explosion you hear and feel but do not see (the slam).
fn thump(at: [f32; 3], shake: f32) {
    let v = v3(at);
    native(crate::gd::ADD_EXPLOSION, &[v[0], v[1], 0, f(0.1), 1, 1, f(shake)]);
}

fn velocity(e: [u64; 2], v: [f32; 3]) {
    let s = v3(v);
    if is_ped(e) {
        native(crate::gd::SET_PED_CAN_RAGDOLL, &[e[0], e[1], 1]);
    }
    native(crate::gd::SET_ENTITY_VELOCITY, &[e[0], e[1], s[0], s[1]]);
    native(crate::gd::APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[e[0], e[1], 1, s[0], s[1], 0, 0, 1, 0]);
}

fn place(e: [u64; 2], at: [f32; 3]) {
    let v = v3(at);
    native(crate::gd::SET_ENTITY_COORDS_NO_OFFSET, &[e[0], e[1], v[0], v[1], 0, 1, 1, f(-1.0)]);
}

fn freeze(e: [u64; 2], on: bool) {
    native(crate::gd::FREEZE_ENTITY_POSITION, &[e[0], e[1], u64::from(on)]);
}

fn collision(e: [u64; 2], on: bool) {
    native(crate::gd::SET_ENTITY_COLLISION, &[e[0], e[1], u64::from(on), 0, 0]);
}

fn alpha(e: [u64; 2], a: Option<u8>) {
    match a {
        Some(a) => native(crate::gd::SET_ENTITY_ALPHA, &[e[0], e[1], u64::from(a), 0]),
        None => native(crate::gd::RESET_ENTITY_ALPHA, &e),
    };
}

fn flash() {
    native(crate::gd::FORCE_LIGHTNING_FLASH, &[]);
}

/// A lightning bolt of the game striking the ground at a point (script thread).
fn bolt(at: [f32; 3]) {
    let v = v3(at);
    native(crate::gd::_FORCE_LIGHTNING_STRIKE_AT_COORDS, &[v[0], v[1]]);
}

/// Removes a vehicle by its handle (people go through people::delete, off the script thread).
fn delete_vehicle(e: [u64; 2]) {
    native(crate::gd::SET_ENTITY_AS_MISSION_ENTITY, &[e[0], e[1], 0, 1]);
    let mut cell = e;
    native(crate::gd::DELETE_VEHICLE, &[cell.as_mut_ptr() as u64]);
}

/// Something a power may act on: a person or a vehicle, not you, not your own body while you play someone else, no
/// story character, no bodyguard of yours.
fn fair(e: [u64; 2], guards: &[[u64; 2]]) -> bool {
    let Some(p) = me() else { return false };
    let mine = native(crate::gd::GET_VEHICLE_PED_IS_USING, &[p[0], p[1]]).is_some_and(|r| r[1] != 0 && [r[0], r[1]] == e);
    e[1] != 0 && e != p && !mine && exists(e) && (is_ped(e) || is_vehicle(e)) && !crate::swap::protected(e) && !guards.iter().any(|g| g[1] == e[1])
}

fn is_object(e: [u64; 2]) -> bool {
    yes(native(crate::gd::IS_ENTITY_AN_OBJECT, &e))
}

/// What the modified gun works on: people, animals, vehicles and objects (not you, your car or your guards).
fn fair_any(e: [u64; 2], guards: &[[u64; 2]]) -> bool {
    let Some(p) = me() else { return false };
    let mine = native(crate::gd::GET_VEHICLE_PED_IS_USING, &[p[0], p[1]]).is_some_and(|r| r[1] != 0 && [r[0], r[1]] == e);
    e[1] != 0 && e != p && !mine && exists(e) && (is_ped(e) || is_vehicle(e) || is_object(e)) && !crate::swap::protected(e) && !guards.iter().any(|g| g[1] == e[1])
}

/// Removes a person or a vehicle; an object is made to vanish (unseen, nothing to touch). Off the script thread.
fn remove_entity(e: [u64; 2]) {
    let ped = crate::scriptthread::call(move || exists(e).then(|| is_ped(e))).flatten();
    match ped {
        Some(true) => {
            crate::people::delete(e);
        }
        Some(false) => {
            crate::scriptthread::call(move || {
                if is_vehicle(e) {
                    delete_vehicle(e);
                } else {
                    freeze(e, true);
                    collision(e, false);
                    alpha(e, Some(0));
                }
            });
        }
        None => {}
    }
}

// ---------------------------------------------------------------- green sky (abduction, invasion)

static SKY_UNTIL: AtomicU64 = AtomicU64::new(0);
static SKY_INDEX: AtomicU64 = AtomicU64::new(u64::MAX);

fn sky_hold(ms: u64) {
    SKY_UNTIL.fetch_max(now_ms() + ms, Ordering::Relaxed);
}

/// Sets or clears the green sky (script thread); only clears it while the filter is still ours.
fn sky(want: bool) {
    let index = || native(crate::gd::GET_TIMECYCLE_MODIFIER_INDEX, &[]).map_or(-1, |r| r[0] as u32 as i32);
    let ours = SKY_INDEX.load(Ordering::Relaxed);
    if want {
        if ours == u64::MAX || index() < 0 {
            // The invasion takes the drug-trip look (strong and green): the UFO filter alone barely shows by day.
            let trip = u64::from(crate::toggles::LOOKS[7].1);
            let (first, other) = if INVASION.load(Ordering::Relaxed) { (trip, crate::gd::TIMECYCLE_UFO) } else { (crate::gd::TIMECYCLE_UFO, trip) };
            native(crate::gd::SET_TIMECYCLE_MODIFIER, &[first]);
            if index() < 0 {
                native(crate::gd::SET_TIMECYCLE_MODIFIER, &[other]);
            }
            let i = index();
            SKY_INDEX.store(if i < 0 { u64::MAX - 1 } else { u64::from(i as u32) }, Ordering::Relaxed);
            if ours == u64::MAX {
                log!("powers: green sky on (filter index {i})");
            }
        }
    } else if ours != u64::MAX {
        if index() >= 0 && u64::from(index() as u32) == ours {
            native(crate::gd::CLEAR_TIMECYCLE_MODIFIER, &[]);
        }
        SKY_INDEX.store(u64::MAX, Ordering::Relaxed);
        log!("powers: green sky off");
    }
}

// ---------------------------------------------------------------- Hulk mode

pub static HULK: AtomicBool = AtomicBool::new(false);
static SUPER_WAS: AtomicBool = AtomicBool::new(false);
const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;

/// Laser hits: the game's own green light glows on each point until a time (drawn every frame).
static BEAMS: Mutex<Vec<([f32; 3], u64)>> = Mutex::new(Vec::new());

fn beam(at: [f32; 3], ms: u64) {
    let mut b = BEAMS.lock().unwrap();
    if b.len() < 64 {
        b.push((at, now_ms() + ms));
    }
}

/// Every script frame: the green glow of the laser hits still burning (a light of the game, no drawing).
fn glow() {
    let now = now_ms();
    let list: Vec<([f32; 3], u64)> = {
        let mut b = BEAMS.lock().unwrap();
        b.retain(|x| x.1 > now);
        b.clone()
    };
    for (q, until) in list {
        let left = (until.saturating_sub(now) as f32 / 900.0).clamp(0.0, 1.0);
        for (dz, range, power) in [(0.6, 7.0, 14.0), (3.0, 5.0, 8.0)] {
            let v = v3([q[0], q[1], q[2] + dz]);
            native(crate::gd::DRAW_LIGHT_WITH_RANGE, &[v[0], v[1], 40, 255, 90, f(range), f(power * left)]);
        }
    }
}

/// What the overlay draws in Hulk mode: the thing you would lift (centre, size) and where a throw lands.
#[derive(Clone, Copy, Default)]
pub struct Marks {
    pub target: Option<([f32; 3], f32)>,
    pub land: Option<[f32; 3]>,
}

static MARKS: Mutex<Marks> = Mutex::new(Marks { target: None, land: None });

pub fn marks() -> Marks {
    if HULK.load(Ordering::Relaxed) { *MARKS.lock().unwrap() } else { Marks::default() }
}

fn set_marks(m: Marks) {
    *MARKS.lock().unwrap() = m;
}

/// The model's box (low and high corners, relative to the entity).
fn size(e: [u64; 2]) -> Option<([f32; 3], [f32; 3])> {
    let m = native(crate::gd::GET_ENTITY_MODEL, &e)?[0];
    let (mut lo, mut hi) = ([0u64; 2], [0u64; 2]);
    native(crate::gd::GET_MODEL_DIMENSIONS, &[m, lo.as_mut_ptr() as u64, hi.as_mut_ptr() as u64])?;
    Some((to_v3(&lo), to_v3(&hi)))
}

/// Arms up over your head (standing still), or back to normal.
fn hands_up(p: [u64; 2], on: bool) {
    if on {
        native(crate::gd::TASK_HANDS_UP, &[p[0], p[1], 0xffff_ffff, 0, 0, 0xffff_ffff, 0]);
    } else {
        native(crate::gd::CLEAR_PED_TASKS, &[p[0], p[1], 1, 0]);
    }
}

/// The start speed that lands a throw from `from` on `to` (gravity only).
fn toss(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let t = (d[0].hypot(d[1]) / 34.0).clamp(0.35, 2.2);
    [d[0] / t, d[1] / t, d[2] / t + 4.9 * t]
}

fn stick(name: &str) -> f32 {
    native(GET_CONTROL_NORMAL, &[0, u64::from(crate::garage::joaat(name))]).map(|r| f32::from_bits(r[0] as u32)).filter(|f| f.is_finite()).unwrap_or(0.0)
}

#[derive(Default)]
struct HulkState {
    frame: u32,
    prev_punch: bool,
    prev_lift: bool,
    air_frames: u32,
    top_z: f32,
    slam: bool,
    punch: Option<(u64, Vec<([u64; 2], i32)>)>,
    car_hit: Option<(u64, [u64; 2])>,
    carried: Option<[u64; 2]>,
    pick: Option<[u64; 2]>,
    up: f32,
    hands: bool,
    still_since: u64,
}

static HS: Mutex<Option<HulkState>> = Mutex::new(None);

pub fn hulk_label() -> String {
    format!("{}: {}", tr("Hulk mode"), on_off(HULK.load(Ordering::Relaxed)))
}

pub fn hulk_toggle(g: &Game) -> String {
    if HULK.load(Ordering::Relaxed) {
        return hulk_off();
    }
    let Some(key) = crate::people::model_named(KYLE_MONSTER) else {
        log!("hulk: {KYLE_MONSTER} is not in the people list");
        return tr("Kyle's monster body is not in your people list").into();
    };
    let r = crate::swap::become_model(g, key, 0, "Kyle");
    if !crate::swap::is_borrowed() {
        log!("hulk: no body change: {r}");
        return r;
    }
    *GAME.lock().unwrap() = Some(*g);
    *HS.lock().unwrap() = Some(HulkState { top_z: f32::MIN, ..Default::default() });
    SUPER_WAS.store(crate::p1::SUPER_JUMP.swap(true, Ordering::Relaxed), Ordering::Relaxed);
    HULK.store(true, Ordering::Relaxed);
    let unarmed = u64::from(crate::garage::joaat("weapon_unarmed"));
    crate::scriptthread::call(move || {
        let p = me()?;
        native(crate::gd::SET_ENTITY_INVINCIBLE, &[p[0], p[1], 1]);
        native(crate::gd::SET_PED_CAN_RAGDOLL, &[p[0], p[1], 0]);
        native(crate::gd::SET_CURRENT_PED_WEAPON, &[p[0], p[1], unarmed, 1, 0, 0, 0, 4]);
        Some(())
    });
    log!("hulk: on ({r})");
    format!("{}: {} \u{00b7} {}", tr("Hulk mode"), tr("on"), crate::hotkey::ps_text(tr("Punch launches; punch in the air slams; aim + punch claps; aim + enter lifts, punch throws")))
}

/// Puts a carried thing back to normal (script thread).
fn release(e: [u64; 2]) {
    if exists(e) {
        freeze(e, false);
        collision(e, true);
    }
}

/// Off the script thread.
fn drop_carried(s: &mut HulkState) {
    if let Some(e) = s.carried.take() {
        crate::scriptthread::call(move || release(e));
    }
}

fn hulk_off() -> String {
    HULK.store(false, Ordering::Relaxed);
    // Taken first: the lock must not be held while the script thread (which takes it every frame) is waited for.
    let state = HS.lock().unwrap().take();
    set_marks(Marks::default());
    if let Some(mut s) = state {
        drop_carried(&mut s);
        if s.hands {
            crate::scriptthread::call(|| me().map(|p| hands_up(p, false)));
        }
    }
    crate::p1::SUPER_JUMP.store(SUPER_WAS.load(Ordering::Relaxed), Ordering::Relaxed);
    let r = if crate::swap::is_borrowed() { crate::swap::back_to_me() } else { tr("you are yourself").into() };
    log!("hulk: off ({r})");
    format!("{}: {} \u{00b7} {r}", tr("Hulk mode"), tr("off"))
}

fn control(name: &str) -> bool {
    yes(native(crate::gd::IS_CONTROL_PRESSED, &[0, u64::from(crate::garage::joaat(name))]))
}

/// Every script frame while Hulk mode is on.
fn hulk_frame() {
    if !HULK.load(Ordering::Relaxed) {
        return;
    }
    let Some(g) = *GAME.lock().unwrap() else { return };
    let Some(p) = me() else { return };
    let mut guard = HS.lock().unwrap();
    let Some(s) = guard.as_mut() else { return };
    s.frame += 1;
    if s.frame % 60 == 1 && !crate::swap::is_borrowed() {
        {
            // You went back to yourself another way (Back to yourself, death): the mode ends.
            drop(guard);
            HULK.store(false, Ordering::Relaxed);
            HS.lock().unwrap().take();
            set_marks(Marks::default());
            crate::p1::SUPER_JUMP.store(SUPER_WAS.load(Ordering::Relaxed), Ordering::Relaxed);
            log!("hulk: the monster body is gone; mode off");
            return;
        }
    }
    if s.frame % 10 == 1 {
        // Other features (the explosive landing) may take invincibility back: it is held here.
        native(crate::gd::SET_ENTITY_INVINCIBLE, &[p[0], p[1], 1]);
        native(crate::gd::SET_PED_CAN_RAGDOLL, &[p[0], p[1], 0]);
    }
    if yes(native(crate::gd::IS_PED_IN_ANY_VEHICLE, &[p[0], p[1], 0])) {
        set_marks(Marks::default());
        return;
    }
    let Some(pos) = coords(p) else { return };
    let now = now_ms();
    let menu = crate::menu::is_open();
    let pad = crate::hotkey::pad_buttons();
    let punch = !menu && (["INPUT_MELEE_ATTACK_LIGHT", "INPUT_MELEE_ATTACK_HEAVY", "INPUT_MELEE_ATTACK_ALTERNATE", "INPUT_ATTACK"].iter().any(|n| control(n)) || pad & (crate::hotkey::PAD_RT | crate::hotkey::PAD_B) != 0 || crate::pressed(0x01));
    let aim = !menu && (control("INPUT_AIM") || pad & crate::hotkey::PAD_LT != 0 || crate::pressed(0x02));
    let lift = !menu && (control("INPUT_ENTER") || pad & crate::hotkey::PAD_Y != 0 || crate::pressed(0x46));
    let (punch_edge, lift_edge) = (punch && !s.prev_punch, lift && !s.prev_lift);
    (s.prev_punch, s.prev_lift) = (punch, lift);
    let air = yes(native(crate::gd::IS_PED_JUMPING, &p)) || yes(native(crate::gd::IS_PED_FALLING, &p));
    let heading = native(crate::gd::GET_ENTITY_HEADING, &p).map_or(0.0, |r| f32::from_bits(r[0] as u32)).to_radians();
    let ahead = [-heading.sin(), heading.cos()];

    let view = crate::esp::view(&g);
    let arms_down = |s: &mut HulkState| {
        if s.hands {
            hands_up(p, false);
            s.hands = false;
        }
    };

    // Carrying: resting on your head, arms up while you stand; the pink ring shows where a punch throws it (the
    // camera's aim), the enter button without aiming sets it down.
    if let Some(e) = s.carried {
        if !exists(e) {
            s.carried = None;
            set_marks(Marks::default());
            arms_down(s);
        } else {
            let land = view.map(|(from, dir)| {
                let to = [from[0] + dir[0] * 90.0, from[1] + dir[1] * 90.0, from[2] + dir[2] * 90.0];
                crate::weapons::probe_hit(from, to).map_or([from[0] + dir[0] * 60.0, from[1] + dir[1] * 60.0, from[2] + dir[2] * 60.0], |h| h.0)
            });
            if punch_edge {
                s.carried = None;
                set_marks(Marks::default());
                arms_down(s);
                freeze(e, false);
                collision(e, true);
                let from = coords(e).unwrap_or(pos);
                let v = land.map_or([ahead[0] * 38.0, ahead[1] * 38.0, 8.0], |to| toss(from, to));
                velocity(e, v);
                log!("hulk: thrown {e:x?} at {land:?}, {:.0} m/s", (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
                return;
            }
            if lift_edge && !aim {
                s.carried = None;
                set_marks(Marks::default());
                arms_down(s);
                release(e);
                log!("hulk: set down {e:x?}");
                return;
            }
            let deg = heading.to_degrees();
            place(e, [pos[0] + ahead[0] * 0.1, pos[1] + ahead[1] * 0.1, pos[2] + s.up]);
            native(crate::gd::SET_ENTITY_HEADING, &[e[0], e[1], f(if is_vehicle(e) { deg + 90.0 } else { deg })]);
            // The hands-up pose holds you in place: it is only on while you stand still.
            let moving = air || stick("INPUT_MOVE_LR").abs() > 0.2 || stick("INPUT_MOVE_UD").abs() > 0.2;
            if moving {
                s.still_since = now;
                arms_down(s);
            } else if !s.hands && now.saturating_sub(s.still_since) > 250 {
                hands_up(p, true);
                s.hands = true;
            }
            set_marks(Marks { target: None, land });
            return;
        }
    }

    // Aiming on the ground: the car or person within 12 m you would lift is framed in pink; the enter button lifts it.
    if aim && !air {
        if s.frame % 3 == 0 || lift_edge {
            s.pick = view.and_then(|(from, dir)| {
                let to = [from[0] + dir[0] * 16.0, from[1] + dir[1] * 16.0, from[2] + dir[2] * 16.0];
                let (at, e) = crate::weapons::probe_hit(from, to)?;
                let near = ((at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2)).sqrt() < 12.0;
                (near && (is_vehicle(e) || is_ped(e)) && fair(e, &crate::people::guards())).then_some(e)
            });
        }
        let pick = s.pick.filter(|&e| exists(e));
        set_marks(Marks { target: pick.and_then(|e| coords(e).map(|c| (c, if is_vehicle(e) { 2.4 } else { 1.0 }))), land: None });
        if lift_edge && let Some(e) = pick {
            // Its underside just over your head.
            let up = size(p).zip(size(e)).map_or(if is_vehicle(e) { 2.6 } else { 2.0 }, |(mine, its)| mine.1[2] - its.0[2] + 0.1);
            s.up = up.clamp(1.4, 4.0);
            freeze(e, true);
            collision(e, false);
            s.carried = Some(e);
            s.still_since = now;
            set_marks(Marks::default());
            log!("hulk: lifted {e:x?} (vehicle {}), {:.2} m over you", is_vehicle(e), s.up);
            return;
        }
    } else {
        s.pick = None;
        set_marks(Marks::default());
    }

    // In the air: a punch slams you down; any landing from a jump of yours shakes the ground.
    if air {
        if s.air_frames == 0 {
            s.top_z = pos[2];
        }
        s.air_frames += 1;
        s.top_z = s.top_z.max(pos[2]);
        if punch_edge && s.air_frames > 5 && !s.slam {
            s.slam = true;
            velocity(p, [0.0, 0.0, -30.0]);
            log!("hulk: slam");
        }
        return;
    }
    if s.air_frames > 0 {
        let fell = s.top_z - pos[2];
        if s.slam || s.air_frames > 30 || fell > 3.0 {
            let list = crate::sandbox::targets_at(&g, pos, 15.0);
            let n = crate::sandbox::shove(&list, pos, 15.0, 26.0, Push::Away);
            // Deep under the ground: the shake without the blast that knocked you over.
            thump([pos[0], pos[1], pos[2] - 12.0], 2.0);
            log!("hulk: stomp after {:.1} m, {n} pushed", fell.max(0.0));
        }
        (s.air_frames, s.slam, s.top_z) = (0, false, f32::MIN);
    }

    // Clap: aim + punch pushes everything in a cone in front of you.
    if aim && punch_edge {
        let list = crate::sandbox::targets_at(&g, pos, 14.0);
        let n = crate::sandbox::shove(&list, pos, 14.0, 28.0, Push::Cone(ahead));
        thump([pos[0] + ahead[0] * 6.0, pos[1] + ahead[1] * 6.0, pos[2] - 8.0], 1.0);
        log!("hulk: clap, {n} pushed");
        return;
    }

    // Super punch: what your punch hurts in the next 0.8 s flies; a car close in front flies with the punch.
    if punch_edge {
        let mut list: Vec<([u64; 2], i32)> = Vec::new();
        if let Some(t) = native(crate::gd::GET_MELEE_TARGET_FOR_PED, &p).map(|r| [r[0], r[1]]).filter(|t| t[1] != 0) {
            list.push((t, health(t)));
        }
        let guards = crate::people::guards();
        let near = crate::sandbox::targets_at(&g, pos, 4.5);
        for &e in &near {
            if !list.iter().any(|x| x.0 == e) && fair(e, &guards) {
                list.push((e, health(e)));
            }
        }
        s.car_hit = near.iter().copied().filter(|&e| is_vehicle(e) && fair(e, &guards)).find(|&e| {
            coords(e).is_some_and(|q| {
                let (dx, dy) = (q[0] - pos[0], q[1] - pos[1]);
                let d = dx.hypot(dy);
                d < 3.5 && (dx * ahead[0] + dy * ahead[1]) / d.max(0.01) > 0.5
            })
        }).map(|e| (now + 250, e));
        s.punch = Some((now + 800, list));
    }
    if let Some((at, e)) = s.car_hit
        && now >= at
    {
        s.car_hit = None;
        launch(e, pos, 26.0, 9.0);
        if let Some((_, list)) = s.punch.as_mut() {
            list.retain(|x| x.0 != e);
        }
        log!("hulk: car punched {e:x?}");
    }
    if let Some((until, list)) = s.punch.as_mut() {
        list.retain(|&(e, before)| {
            if exists(e) && health(e) < before {
                launch(e, pos, if is_vehicle(e) { 26.0 } else { 32.0 }, 10.0);
                log!("hulk: punched {e:x?}");
                return false;
            }
            true
        });
        if now >= *until || list.is_empty() {
            s.punch = None;
        }
    }
}

fn launch(e: [u64; 2], from: [f32; 3], speed: f32, up: f32) {
    let Some(q) = coords(e) else { return };
    let (dx, dy) = (q[0] - from[0], q[1] - from[1]);
    let d = dx.hypot(dy).max(0.01);
    velocity(e, [dx / d * speed, dy / d * speed, up]);
}

// ---------------------------------------------------------------- the modified gun

pub const EFFECTS: [&str; 11] = ["Off", "Freeze", "Melt", "Black hole", "Discord", "Surrender", "Car rain", "Ejector", "Thor", "Laser", "Abduction"];
pub static EFFECT: AtomicUsize = AtomicUsize::new(0);
static HOLDING: AtomicBool = AtomicBool::new(false);
static NEXT_SHOT: AtomicU64 = AtomicU64::new(0);
static SHOTS: Mutex<Vec<([f32; 3], [f32; 3], [u64; 2])>> = Mutex::new(Vec::new());

enum Fx {
    Freeze { e: [u64; 2], until: u64 },
    Melt { e: [u64; 2], start: u64 },
    Levitate { e: [u64; 2], until: u64, top: f32 },
    Hole { at: [f32; 3], until: u64 },
    Eject { e: [u64; 2], at: u64 },
    Abduct { e: [u64; 2], start: u64, lights: Vec<u64> },
    Strike { points: Vec<[f32; 3]>, next: usize },
}

static FX: Mutex<Vec<Fx>> = Mutex::new(Vec::new());
static SURRENDERED: Mutex<Vec<[u64; 2]>> = Mutex::new(Vec::new());

pub fn gun_label() -> String {
    format!("{}: {}", tr("Modified gun"), tr(EFFECTS[EFFECT.load(Ordering::Relaxed) % EFFECTS.len()]))
}

pub fn gun_step(up: bool) -> String {
    let n = EFFECTS.len();
    let k = (EFFECT.load(Ordering::Relaxed) + if up { 1 } else { n - 1 }) % n;
    EFFECT.store(k, Ordering::Relaxed);
    log!("modgun: effect {}", EFFECTS[k]);
    gun_label()
}

/// Gives you the modified gun and puts it in your hand.
pub fn gun_give(g: &Game) -> String {
    // Not every build has every handgun: the next one is tried when the game does not give one.
    let mut r = String::new();
    for w in MODGUNS {
        let (ok, msg) = crate::weapons::pick_checked(g, w);
        r = msg;
        if ok {
            MODGUN.store(w, Ordering::Relaxed);
            break;
        }
    }
    if EFFECT.load(Ordering::Relaxed) == 0 {
        EFFECT.store(1, Ordering::Relaxed);
    }
    log!("modgun: given ({r})");
    format!("{r} \u{00b7} {}", gun_label())
}

/// True while the modified gun is in your hand with an effect picked: the other bullet settings stay out of its way.
pub fn holding_modgun() -> bool {
    HOLDING.load(Ordering::Relaxed) && EFFECT.load(Ordering::Relaxed) != 0
}

/// A shot of yours (the shot event): with the modified gun in hand, the hit goes in the queue the tick works through.
pub fn on_shot(g: &Game) {
    let effect = EFFECT.load(Ordering::Relaxed) % EFFECTS.len();
    if effect == 0 {
        return;
    }
    let now = now_ms();
    if now < NEXT_SHOT.load(Ordering::Relaxed) {
        return;
    }
    let Some((from, dir)) = crate::esp::view(g) else { return };
    let hit = crate::scriptthread::call(move || {
        if crate::weapons::in_hand()? != MODGUN.load(Ordering::Relaxed) {
            return None;
        }
        let to = [from[0] + dir[0] * 300.0, from[1] + dir[1] * 300.0, from[2] + dir[2] * 300.0];
        crate::weapons::probe_hit(from, to)
    })
    .flatten();
    let Some((at, e)) = hit else { return };
    NEXT_SHOT.store(now + 350, Ordering::Relaxed);
    let mut q = SHOTS.lock().unwrap();
    if q.len() < 8 {
        q.push((from, at, e));
    }
}

fn add(fx: Fx) {
    let mut list = FX.lock().unwrap();
    if list.len() < MAX_FX {
        list.push(fx);
    }
}

/// The nearest person or vehicle within `r` m of a point (for shots that land beside one).
/// The person or car the shot passed closest to (within 2.5 m of its line, near where it ended), when it hit none.
fn along_shot(g: &Game, from: [f32; 3], at: [f32; 3]) -> Option<[u64; 2]> {
    let list = crate::sandbox::targets_at(g, at, 12.0);
    crate::scriptthread::call(move || {
        list.into_iter()
            .filter_map(|e| coords(e).map(|q| (off_line(from, at, q), e)))
            .filter(|x| x.0 < 2.5)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    })
    .flatten()
}

/// How far `q` is from the segment `a`-`b`.
fn off_line(a: [f32; 3], b: [f32; 3], q: [f32; 3]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-6);
    let t = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1] + (q[2] - a[2]) * d[2]) / len2).clamp(0.0, 1.0);
    let p = [a[0] + d[0] * t - q[0], a[1] + d[1] * t - q[1], a[2] + d[2] * t - q[2]];
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}

fn nearest_at(g: &Game, at: [f32; 3], r: f32) -> Option<[u64; 2]> {
    let list = crate::sandbox::targets_at(g, at, r);
    crate::scriptthread::call(move || {
        list.into_iter()
            .filter_map(|e| coords(e).map(|q| ((q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2) + (q[2] - at[2]).powi(2), e)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    })
    .flatten()
}

/// A line of fire and small blasts from `a` to `b`, a point every 2.5 m.
fn line(a: [f32; 3], b: [f32; 3], skip: f32) -> Vec<[f32; 3]> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let n = ((len - skip) / 2.5).clamp(1.0, 60.0) as usize;
    (0..=n)
        .map(|i| {
            let t = ((skip + i as f32 * 2.5) / len.max(0.01)).min(1.0);
            [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t]
        })
        .collect()
}

fn shoot(g: &Game, from: [f32; 3], at: [f32; 3], hit: [u64; 2]) {
    let effect = EFFECT.load(Ordering::Relaxed) % EFFECTS.len();
    let target = {
        let direct = crate::scriptthread::call(move || fair_any(hit, &crate::people::guards())).unwrap_or(false);
        if direct { Some(hit) } else { along_shot(g, from, at).filter(|&e| crate::scriptthread::call(move || fair_any(e, &crate::people::guards())).unwrap_or(false)) }
    };
    let now = now_ms();
    log!("modgun: {} at {at:?}, target {target:x?}", EFFECTS[effect]);
    match (EFFECTS[effect], target) {
        ("Freeze", Some(e)) => {
            let mut fx = FX.lock().unwrap();
            if let Some(k) = fx.iter().position(|x| matches!(x, Fx::Freeze { e: f, .. } if *f == e)) {
                fx.remove(k);
                drop(fx);
                crate::scriptthread::call(move || {
                    freeze(e, false);
                    alpha(e, None);
                    if let Some(q) = coords(e) {
                        boom(q, 0, 0.5, 0.3);
                    }
                });
                log!("modgun: statue shattered");
            } else {
                drop(fx);
                crate::scriptthread::call(move || {
                    if is_ped(e) {
                        native(crate::gd::CLEAR_PED_TASKS, &[e[0], e[1], 1, 0]);
                        native(crate::gd::TASK_STAND_STILL, &[e[0], e[1], 10_000]);
                    }
                    freeze(e, true);
                    alpha(e, Some(150));
                });
                add(Fx::Freeze { e, until: now + 10_000 });
            }
        }
        ("Melt", Some(e)) => {
            crate::scriptthread::call(move || {
                if let Some(q) = coords(e) {
                    boom(q, 2, 0.6, 0.0);
                }
            });
            add(Fx::Melt { e, start: now });
        }
        ("Levitate", Some(e)) => {
            let top = crate::scriptthread::call(move || {
                if is_ped(e) {
                    native(crate::gd::SET_PED_GRAVITY, &[e[0], e[1], 0]);
                }
                coords(e).map(|q| q[2] + 4.0)
            })
            .flatten();
            if let Some(top) = top {
                add(Fx::Levitate { e, until: now + 10_000, top });
            }
        }
        ("Black hole", _) => add(Fx::Hole { at, until: now + 5_000 }),
        ("Discord", Some(e)) => {
            let other = crate::sandbox::targets_at(g, at, 30.0);
            let other = crate::scriptthread::call(move || {
                other.into_iter().filter(|&o| o != e && is_ped(o) && fair(o, &crate::people::guards()) && !yes(native(crate::gd::IS_PED_DEAD_OR_DYING, &[o[0], o[1], 1]))).min_by(|a, b| {
                    let d = |x: [u64; 2]| coords(x).map_or(f32::MAX, |q| (q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2));
                    d(*a).total_cmp(&d(*b))
                })
            })
            .flatten();
            if let Some(o) = other {
                if crate::scriptthread::call(move || is_ped(e)).unwrap_or(false) {
                    crate::people::fight(vec![e], Some(o));
                    crate::people::fight(vec![o], Some(e));
                    log!("modgun: discord {e:x?} vs {o:x?}");
                }
            }
        }
        ("Surrender", Some(e)) => {
            let cower = SURRENDERED.lock().unwrap().contains(&e);
            if crate::scriptthread::call(move || is_ped(e)).unwrap_or(false) {
                crate::people::surrender(e, cower);
                let mut s = SURRENDERED.lock().unwrap();
                if !cower {
                    s.push(e);
                    if s.len() > 32 {
                        s.remove(0);
                    }
                }
            }
        }
        ("Car rain", _) => {
            if let Some(g) = *GAME.lock().unwrap() {
                std::thread::spawn(move || car_rain(&g, at));
            }
        }
        ("Ejector", Some(e)) => {
            let car = crate::scriptthread::call(move || {
                if !is_vehicle(e) {
                    return false;
                }
                let n = native(crate::gd::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS, &e).map_or(0, |r| (r[0] as u32 as i32).clamp(0, 16) as u64);
                for s in std::iter::once(u64::from(u32::MAX)).chain(0..n) {
                    if let Some(o) = native(crate::gd::VEHICLE_SEAT_OCCUPANT, &[e[0], e[1], s]).filter(|r| r[0] != 0) {
                        native(crate::gd::TASK_LEAVE_ANY_VEHICLE, &[o[0], o[1], 0, 0]);
                    }
                }
                true
            })
            .unwrap_or(false);
            if car {
                add(Fx::Eject { e, at: now + 1_300 });
            }
        }
        ("Thor", _) => {
            let list = crate::sandbox::targets_at(g, at, 8.0);
            crate::scriptthread::call(move || {
                flash();
                bolt(at);
                boom(at, 0, 1.5, 1.0);
                crate::sandbox::shove(&list, at, 8.0, 18.0, Push::Away);
            });
        }
        ("Laser", _) => {
            crate::scriptthread::call(flash);
            add(Fx::Strike { points: line(from, at, 4.0), next: 0 });
        }
        ("Abduction", Some(e)) => {
            sky_hold(4_000);
            crate::scriptthread::call(move || {
                flash();
                if is_ped(e) {
                    native(crate::gd::CLEAR_PED_TASKS, &[e[0], e[1], 1, 0]);
                    native(crate::gd::SET_PED_GRAVITY, &[e[0], e[1], 0]);
                }
                collision(e, false);
            });
            // The game's own abduction light (the UFO mission's glow), over the one going up.
            let over = crate::scriptthread::call(move || coords(e)).flatten().map(|q| [q[0], q[1], q[2] + 9.0]);
            let lights: Vec<u64> = over.map_or_else(Vec::new, |o| ABDUCT_LIGHTS.iter().filter_map(|n| put_object(g, n, o)).collect());
            log!("modgun: abduction lights {lights:x?}");
            add(Fx::Abduct { e, start: now, lights });
        }
        (_, None) => log!("modgun: nobody there for {}", EFFECTS[effect]),
        _ => {}
    }
}

fn car_rain(g: &Game, at: [f32; 3]) {
    let Some(model) = crate::spawn::model_by_hash(g, crate::weapons::CANNON_CAR) else { return };
    let top = [at[0], at[1], at[2] + 22.0];
    let Some(v) = crate::spawn::spawn_vehicle_real(g, model, top, [1.0, 0.0]) else {
        log!("modgun: car rain: no car");
        return;
    };
    crate::nap(Duration::from_millis(1200));
    crate::spawn::vehicle_to_world(g, v, top, [1.0, 0.0]);
    let base = g.base;
    crate::scriptthread::call(move || {
        let h = crate::scriptthread::handle_of(base, v);
        velocity(h, [0.0, 0.0, -25.0]);
    });
    let old: Vec<u64> = {
        let mut kept = RAIN.lock().unwrap();
        kept.push(v);
        let n = kept.len().saturating_sub(6);
        kept.drain(..n).collect()
    };
    for o in old {
        if crate::spawn::is_live_vehicle(g, o) && !crate::scriptthread::call(move || crate::world::occupied(base, o)).unwrap_or(true) {
            crate::spawn::delete_one(g, o);
        }
    }
}

static RAIN: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// One step of each running effect. Returns false when it is over.
fn step(g: &Game, fx: &mut Fx, now: u64) -> bool {
    match fx {
        Fx::Freeze { e, until } => {
            let e = *e;
            if now < *until && crate::scriptthread::call(move || exists(e)).unwrap_or(false) {
                return true;
            }
            crate::scriptthread::call(move || {
                if exists(e) {
                    freeze(e, false);
                    alpha(e, None);
                }
            });
            false
        }
        Fx::Melt { e, start } => {
            let e = *e;
            let t = now.saturating_sub(*start);
            if t >= 3_000 {
                remove_entity(e);
                return false;
            }
            let a = (255.0 * (1.0 - t as f32 / 3_000.0)) as u8;
            crate::scriptthread::call(move || {
                if exists(e) {
                    alpha(e, Some(a));
                    if t % 1_000 < 60
                        && let Some(q) = coords(e)
                    {
                        boom(q, 2, 0.3, 0.0);
                    }
                }
            });
            true
        }
        Fx::Levitate { e, until, top } => {
            let (e, top, end) = (*e, *top, now >= *until);
            crate::scriptthread::call(move || {
                if !exists(e) {
                    return false;
                }
                if end {
                    if is_ped(e) {
                        native(crate::gd::SET_PED_GRAVITY, &[e[0], e[1], 1]);
                    }
                    return false;
                }
                let z = coords(e).map_or(top, |q| q[2]);
                velocity(e, [0.0, 0.0, ((top - z) * 1.5).clamp(-2.0, 4.0) + 0.3]);
                true
            })
            .unwrap_or(false)
        }
        Fx::Hole { at, until } => {
            let at = *at;
            if now >= *until {
                crate::scriptthread::call(move || boom(at, 0, 1.6, 0.8));
                return false;
            }
            let list = crate::sandbox::targets_at(g, at, 18.0);
            crate::scriptthread::call(move || crate::sandbox::shove(&list, at, 18.0, 14.0, Push::Pull));
            true
        }
        Fx::Eject { e, at } => {
            if now < *at {
                return true;
            }
            let e = *e;
            crate::scriptthread::call(move || {
                if exists(e) {
                    velocity(e, [0.0, 0.0, 28.0]);
                }
            });
            false
        }
        Fx::Abduct { e, start, lights } => {
            let (e, t) = (*e, now.saturating_sub(*start));
            sky_hold(2_500);
            if t >= 7_000 {
                remove_entity(e);
                for &o in lights.iter() {
                    crate::spawn::release(o);
                }
                log!("modgun: abducted {e:x?}");
                return false;
            }
            let (base, lit) = (g.base, lights.clone());
            crate::scriptthread::call(move || {
                if !exists(e) {
                    return false;
                }
                if let Some(q) = coords(e) {
                    for o in &lit {
                        hold_object(base, *o, [q[0], q[1], q[2] + 9.0]);
                    }
                    beam([q[0], q[1], q[2] - 0.8], 200);
                }
                velocity(e, [0.0, 0.0, 3.0 + t as f32 / 1_500.0]);
                if t % 900 < 60 {
                    flash();
                }
                true
            })
            .unwrap_or(false)
        }
        Fx::Strike { points, next } => {
            let from = *next;
            let to = (from + 3).min(points.len());
            let part: Vec<[f32; 3]> = points[from..to].to_vec();
            let last = to == points.len();
            for q in &part {
                beam(*q, 900);
            }
            crate::scriptthread::call(move || {
                // Small blasts only: the other kind set the ground on fire.
                for (i, q) in part.iter().enumerate() {
                    if (from + i) % 2 == 1 {
                        boom(*q, 0, 0.25, 0.1);
                    }
                }
                if last && let Some(q) = part.last() {
                    bolt(*q);
                    boom(*q, 0, 0.8, 0.4);
                }
            });
            *next = to;
            !last
        }
    }
}

// ---------------------------------------------------------------- bomb people

pub static BOMBS: AtomicBool = AtomicBool::new(false);

pub fn bombs_label() -> String {
    format!("{}: {}", tr("Bomb people"), on_off(BOMBS.load(Ordering::Relaxed)))
}

pub fn bombs_toggle(g: &Game) -> String {
    let on = !BOMBS.fetch_xor(true, Ordering::Relaxed);
    log!("bombers: {on}");
    if on {
        let g = *g;
        std::thread::spawn(move || bombers(&g));
    }
    bombs_label()
}

struct Bomber {
    ped: [u64; 2],
    blow: u64,
    close: Option<u64>,
}

fn bombers(g: &Game) {
    let mut list: Vec<Bomber> = Vec::new();
    let mut next = 0u64;
    while BOMBS.load(Ordering::Relaxed) && crate::nap(Duration::from_millis(150)) {
        let now = now_ms();
        let Some(pos) = crate::game::player_ped(g).ok().and_then(crate::game::world_position) else { continue };
        let check: Vec<[u64; 2]> = list.iter().map(|b| b.ped).collect();
        let states = crate::scriptthread::call(move || {
            check.into_iter().map(|e| (exists(e) && !yes(native(crate::gd::IS_PED_DEAD_OR_DYING, &[e[0], e[1], 1])), coords(e))).collect::<Vec<_>>()
        })
        .unwrap_or_default();
        if states.len() == list.len() {
            let mut keep = Vec::new();
            for (mut b, (alive, at)) in list.into_iter().zip(states) {
                if !alive {
                    crate::people::let_go_all(&[b.ped]);
                    next = next.max(now + 3_000);
                    continue;
                }
                if let Some(q) = at
                    && b.close.is_none()
                    && (q[0] - pos[0]).hypot(q[1] - pos[1]) < 3.0
                {
                    b.close = Some(now + 1_500);
                }
                if now >= b.blow || b.close.is_some_and(|c| now >= c) {
                    let ped = b.ped;
                    crate::scriptthread::call(move || {
                        if let Some(q) = coords(ped) {
                            native(crate::gd::REMOVE_PED_FROM_GROUP, &ped);
                            boom(q, 0, 1.0, 0.6);
                        }
                    });
                    log!("bombers: {ped:x?} blew up");
                    crate::people::let_go_all(&[ped]);
                    next = next.max(now + 3_000);
                    continue;
                }
                keep.push(b);
            }
            list = keep;
        }
        if list.len() < BOMBERS && now >= next {
            next = now + 1_500;
            if let Some(ped) = spawn_bomber(g, pos) {
                list.push(Bomber { ped, blow: now + 9_000 + (rnd() * 4_000.0) as u64, close: None });
            }
        }
    }
    let rest: Vec<[u64; 2]> = list.iter().map(|b| b.ped).collect();
    crate::scriptthread::call({
        let rest = rest.clone();
        move || rest.iter().for_each(|p| {
            native(crate::gd::REMOVE_PED_FROM_GROUP, &p[..]);
        })
    });
    for p in rest {
        crate::people::delete(p);
    }
    log!("bombers: stopped");
}

fn spawn_bomber(g: &Game, pos: [f32; 3]) -> Option<[u64; 2]> {
    let model = crate::people::local_adult(g)?;
    let (a, r) = (rnd() * std::f32::consts::TAU, 25.0 + rnd() * 15.0);
    let (x, y) = (pos[0] + r * a.cos(), pos[1] + r * a.sin());
    let z = crate::spawn::ground_z(g, x, y, pos[2] + 10.0).map_or(pos[2], |z| z + 1.0);
    let heading = (pos[1] - y).atan2(pos[0] - x) - std::f32::consts::FRAC_PI_2;
    let (ped, thread) = crate::people::spawn_at(g, model, [x, y, z], heading, false)?;
    let (_, held) = crate::people::give_ped(g, ped, GRENADE, 0, true);
    crate::people::on_owner(thread, move || {
        let Some(p) = me() else { return };
        let group = native(crate::gd::GET_PED_GROUP_INDEX, &p).map_or([0, 0], |r| [r[0], r[1]]);
        native(crate::gd::SET_PED_FLEE_ATTRIBUTES, &[ped[0], ped[1], 0, 0]);
        native(crate::gd::SET_PED_AS_GROUP_MEMBER, &[ped[0], ped[1], group[0], group[1]]);
        native(crate::gd::SET_PED_CAN_TELEPORT_TO_GROUP_LEADER, &[ped[0], ped[1], group[0], group[1], 0]);
        native(crate::gd::SET_CURRENT_PED_WEAPON, &[ped[0], ped[1], u64::from(GRENADE), 1, 0, 0, 0, 4]);
        native(crate::gd::SET_PED_KEEP_TASK, &[ped[0], ped[1], 1]);
    });
    log!("bombers: {ped:x?} ({model:016x}) {r:.0} m away, grenade in hand {held}");
    Some(ped)
}

// ---------------------------------------------------------------- alien invasion

pub static INVASION: AtomicBool = AtomicBool::new(false);

pub fn invasion_label() -> String {
    format!("{}: {}", tr("Alien invasion"), on_off(INVASION.load(Ordering::Relaxed)))
}

pub fn invasion_toggle(g: &Game) -> String {
    let on = !INVASION.fetch_xor(true, Ordering::Relaxed);
    log!("invasion: {on}");
    if on {
        let g = *g;
        std::thread::spawn(move || invasion(&g));
    }
    invasion_label()
}

fn alien_model(g: &Game) -> Option<(u64, bool)> {
    let k = (crate::spawn::random() % ALIENS.len() as u64) as usize;
    let alien = (0..ALIENS.len()).filter_map(|i| crate::people::model_named(ALIENS[(k + i) % ALIENS.len()])).next();
    match alien {
        Some(m) => Some((m, true)),
        None => crate::people::local_adult(g).map(|m| (m, false)),
    }
}

/// The way the camera looks, as an angle on the map (east = 0).
fn facing(g: &Game) -> f32 {
    crate::esp::view(g).map_or(rnd() * std::f32::consts::TAU, |(_, d)| d[1].atan2(d[0]))
}

/// The objects that make the UFO abduction glow (the mission's light and its light entity).
const ABDUCT_LIGHTS: [&str; 2] = ["prop_am_ld_mission_ufo_abduction_sun_01a", "le_b_ufo_abduction_sun_01"];

/// An object of the game by its name (the prop catalogue, then the name lists): its hash.
fn object_hash(name: &str) -> Option<u64> {
    for file in ["prop-catalogue.tsv", "names.txt", "names2.txt"] {
        let found = crate::props::data_text(file).and_then(|t| {
            t.lines().find_map(|l| {
                let mut w = l.split(['\t', ' ']);
                let h = w.next()?;
                (w.next()? == name).then(|| u64::from_str_radix(h, 16).ok()).flatten()
            })
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Puts an object of the game at `at`; its pointer.
fn put_object(g: &Game, name: &str, at: [f32; 3]) -> Option<u64> {
    let hash = object_hash(name);
    let model = hash.and_then(|h| crate::spawn::model_by_hash(g, h));
    let o = model.and_then(|m| crate::spawn::spawn_model(g, m, at, [0.0, 1.0]));
    log!("powers: object {name}: hash {hash:x?}, model {model:?}, object {o:x?}");
    o
}

/// Holds an object of ours in the air at `at`, passing through everything (script thread).
fn hold_object(base: u64, o: u64, at: [f32; 3]) {
    let h = crate::scriptthread::handle_of(base, o);
    if exists(h) {
        freeze(h, true);
        collision(h, false);
        place(h, at);
    }
}

/// Puts the saucer up (an object of the game), high over `at`; its pointer.
fn ship_up(g: &Game, at: [f32; 3]) -> Option<u64> {
    put_object(g, SHIP, [at[0], at[1], at[2] + 40.0])
}

/// Keeps the saucer circling high over `at` (script thread).
fn ship_follow(g: &Game, o: u64, at: [f32; 3], now: u64) {
    let base = g.base;
    let a = (now % 20_000) as f32 / 20_000.0 * std::f32::consts::TAU;
    let q = [at[0] + a.cos() * 18.0, at[1] + a.sin() * 18.0, at[2] + 40.0];
    crate::scriptthread::call(move || {
        let h = crate::scriptthread::handle_of(base, o);
        if exists(h) {
            freeze(h, true);
            collision(h, false);
            place(h, q);
        }
    });
}

/// Sends each alien after someone near it: people and police, now and then you (on their owner threads).
fn alien_targets(g: &Game, aliens: &[([u64; 2], u64)], pos: [f32; 3]) {
    let around: Vec<[u64; 2]> = crate::sandbox::targets_at(g, pos, 60.0);
    let mine: Vec<[u64; 2]> = aliens.iter().map(|a| a.0).collect();
    let guards = crate::people::guards();
    let people: Vec<[u64; 2]> = crate::scriptthread::call(move || {
        around.into_iter().filter(|&e| is_ped(e) && !mine.contains(&e) && fair(e, &guards) && !yes(native(crate::gd::IS_PED_DEAD_OR_DYING, &[e[0], e[1], 1]))).collect()
    })
    .unwrap_or_default();
    let mut n = 0;
    for &(a, thread) in aliens {
        let pick = (crate::spawn::random() % 3 != 0 && !people.is_empty()).then(|| people[(crate::spawn::random() % people.len() as u64) as usize]);
        match pick {
            Some(t) => crate::people::on_owner(thread, move || crate::people::attack_ped(a, t)),
            None => crate::people::on_owner(thread, move || crate::people::attack_player(a)),
        };
        n += usize::from(pick.is_some());
    }
    log!("invasion: {} aliens, {n} after people around ({} in reach)", aliens.len(), people.len());
}

/// An armed alien on a scooter, out in front of you; it rides after people and shoots from the seat.
fn rider(g: &Game, pos: [f32; 3]) -> Option<(u64, [u64; 2], u64)> {
    let model = crate::garage::model_hash64(RIDE).and_then(|h| crate::spawn::model_by_hash(g, h));
    let Some(model) = model else {
        log!("invasion: no {RIDE} in this build");
        return None;
    };
    let (alien, _) = alien_model(g)?;
    let (a, r) = (facing(g) + (rnd() - 0.5) * 2.0, 28.0 + rnd() * 12.0);
    let (x, y) = (pos[0] + r * a.cos(), pos[1] + r * a.sin());
    let z = crate::spawn::ground_z(g, x, y, pos[2] + 10.0).map_or(pos[2], |z| z + 0.5);
    let dir = [(pos[0] - x) / r, (pos[1] - y) / r];
    let v = crate::spawn::spawn_vehicle_real(g, model, [x, y, z], dir)?;
    crate::nap(Duration::from_millis(1200));
    crate::spawn::vehicle_to_world(g, v, [x, y, z], dir);
    let Some((ped, thread)) = crate::people::spawn_at(g, alien, [x, y, z + 1.0], 0.0, true) else {
        crate::spawn::delete_one(g, v);
        return None;
    };
    // A submachine gun, fired in bursts from the seat (the ones on foot keep the rifle).
    let held = RIDER_GUNS.iter().copied().find(|&w| crate::people::give_ped(g, ped, w, 0, true).1);
    if held.is_none() {
        crate::people::arm(g, ped);
    }
    let base = g.base;
    let seated = crate::people::on_owner(thread, move || {
        let h = crate::scriptthread::handle_of(base, v);
        native(crate::gd::SET_PED_INTO_VEHICLE, &[ped[0], ped[1], h[0], h[1], u64::from(u32::MAX)]);
        native(crate::gd::SET_VEHICLE_ENGINE_ON, &[h[0], h[1], 1, 1, 0]);
        crate::people::in_vehicle(ped, h)
    });
    log!("invasion: rider {ped:x?} on {RIDE} {v:#x}, {r:.0} m away, seated {seated:?}, gun {held:08x?}");
    Some((v, ped, thread))
}

/// Every few seconds: each rider goes after the person nearest to it on its scooter and, once close, shoots
/// (back on the scooter when it can).
fn ride_tick(g: &Game, riders: &[(u64, [u64; 2], u64)], skip: Vec<[u64; 2]>, pos: [f32; 3]) {
    let around: Vec<[u64; 2]> = crate::sandbox::targets_at(g, pos, 90.0);
    let guards = crate::people::guards();
    let people: Vec<([u64; 2], [f32; 3])> = crate::scriptthread::call(move || {
        around
            .into_iter()
            .filter(|&e| is_ped(e) && !skip.contains(&e) && fair(e, &guards) && !yes(native(crate::gd::IS_PED_DEAD_OR_DYING, &[e[0], e[1], 1])))
            .filter_map(|e| coords(e).map(|q| (e, q)))
            .collect()
    })
    .unwrap_or_default();
    let base = g.base;
    let mut seen = Vec::new();
    for &(v, ped, thread) in riders {
        let list = people.clone();
        let r = crate::people::on_owner(thread, move || {
            let h = crate::scriptthread::handle_of(base, v);
            let me = coords(ped)?;
            let mut seated = crate::people::in_vehicle(ped, h);
            if !seated && exists(h) && coords(h).is_some_and(|q| (q[0] - me[0]).hypot(q[1] - me[1]) < 4.0) {
                native(crate::gd::SET_PED_INTO_VEHICLE, &[ped[0], ped[1], h[0], h[1], u64::from(u32::MAX)]);
                seated = crate::people::in_vehicle(ped, h);
            }
            let (t, d) = list.iter().map(|&(e, q)| (e, (q[0] - me[0]).hypot(q[1] - me[1]))).min_by(|a, b| a.1.total_cmp(&b.1))?;
            // The ride keeps some 15 m behind: from 25 m in, it shoots.
            if seated && d > 25.0 {
                Some((seated, d, if crate::people::ride_after(ped, h, t) { "rides after" } else { "riding" }))
            } else {
                crate::people::attack_ped(ped, t);
                Some((seated, d, "shoots"))
            }
        })
        .flatten();
        seen.push(r.map_or("-".to_string(), |(s, d, what)| format!("{what} {d:.0} m{}", if s { "" } else { " (on foot)" })));
    }
    static LAST: AtomicU64 = AtomicU64::new(0);
    if now_ms() >= LAST.load(Ordering::Relaxed) {
        LAST.store(now_ms() + 10_000, Ordering::Relaxed);
        log!("invasion: riders {seen:?} ({} people in reach)", people.len());
    }
}

fn invasion(g: &Game) {
    let mut aliens: Vec<[u64; 2]> = Vec::new();
    let mut threads: Vec<([u64; 2], u64)> = Vec::new();
    let mut next_target = now_ms() + 4_000;
    let mut rides: Vec<(u64, [u64; 2])> = Vec::new();
    let mut next_ride = now_ms() + 3_000;
    let mut next_drive = now_ms() + 5_000;
    let mut ship: Option<u64> = None;
    let mut ship_tried = false;
    let (mut next_alien, mut next_strike, mut next_flash) = (0u64, now_ms() + 2_000, 0u64);
    let (mut next_storm, mut next_report) = (0u64, now_ms() + 15_000);
    let (mut fallback_noted, mut storm_logged) = (false, false);
    while INVASION.load(Ordering::Relaxed) && crate::nap(Duration::from_millis(200)) {
        let now = now_ms();
        let Some(pos) = crate::game::player_ped(g).ok().and_then(crate::game::world_position) else { continue };
        if !ship_tried {
            ship_tried = true;
            ship = ship_up(g, pos);
        }
        if let Some(o) = ship {
            ship_follow(g, o, pos, now);
        }
        if now >= next_storm {
            // A thunderstorm, held: the lightning only shows in storm weather.
            next_storm = now + 15_000;
            let w = crate::scriptthread::call(|| crate::toggles::force_weather("am_thunder"));
            if !storm_logged {
                storm_logged = true;
                log!("invasion: storm weather {w:x?}");
            }
        }
        if now >= next_flash {
            next_flash = now + 7_000 + (rnd() * 6_000.0) as u64;
            crate::scriptthread::call(flash);
        }
        if now >= next_report {
            next_report = now + 15_000;
            let list = aliens.clone();
            let far: Vec<i32> = crate::scriptthread::call(move || list.iter().filter_map(|&a| coords(a)).map(|q| (q[0] - pos[0]).hypot(q[1] - pos[1]) as i32).collect()).unwrap_or_default();
            log!("invasion: {} aliens, distances {far:?} m", aliens.len());
        }
        let check = aliens.clone();
        let alive = crate::scriptthread::call(move || check.into_iter().map(|e| exists(e) && !yes(native(crate::gd::IS_PED_DEAD_OR_DYING, &[e[0], e[1], 1]))).collect::<Vec<_>>()).unwrap_or_default();
        if alive.len() == aliens.len() {
            let gone: Vec<[u64; 2]> = aliens.iter().zip(&alive).filter(|x| !*x.1).map(|x| *x.0).collect();
            if !gone.is_empty() {
                crate::people::let_go_all(&gone);
                aliens.retain(|a| !gone.contains(a));
                threads.retain(|a| !gone.contains(&a.0));
            }
        }
        rides.retain(|&(v, crew)| crate::spawn::is_live_vehicle(g, v) && aliens.contains(&crew));
        if rides.len() < RIDERS_AT_ONCE && now >= next_ride {
            next_ride = now + 7_000;
            if let Some((v, ped, thread)) = rider(g, pos) {
                aliens.push(ped);
                threads.push((ped, thread));
                rides.push((v, ped));
            }
        }
        if aliens.len() - rides.len() < ALIENS_AT_ONCE && now >= next_alien {
            next_alien = now + 1_500;
            if let Some((model, real)) = alien_model(g) {
                if !real && !fallback_noted {
                    fallback_noted = true;
                    log!("invasion: the UFO men are not in the people list; locals come instead");
                }
                // In front of the camera and close, so you see them come.
                let (a, r) = (facing(g) + (rnd() - 0.5) * 2.4, 14.0 + rnd() * 12.0);
                let (x, y) = (pos[0] + r * a.cos(), pos[1] + r * a.sin());
                let z = crate::spawn::ground_z(g, x, y, pos[2] + 10.0).map_or(pos[2], |z| z + 1.0);
                let heading = (pos[1] - y).atan2(pos[0] - x) - std::f32::consts::FRAC_PI_2;
                if let Some((ped, thread)) = crate::people::spawn_at(g, model, [x, y, z], heading, true) {
                    crate::people::arm(g, ped);
                    crate::people::on_owner(thread, move || crate::people::attack_player(ped));
                    aliens.push(ped);
                    threads.push((ped, thread));
                    log!("invasion: alien {ped:x?} ({model:016x}) {r:.0} m away");
                }
            }
        }
        if now >= next_target && !threads.is_empty() {
            next_target = now + 6_000;
            let walkers: Vec<([u64; 2], u64)> = threads.iter().copied().filter(|t| !rides.iter().any(|r| r.1 == t.0)).collect();
            alien_targets(g, &walkers, pos);
        }
        if now >= next_drive && !rides.is_empty() {
            next_drive = now + 2_500;
            let riders: Vec<(u64, [u64; 2], u64)> = rides.iter().filter_map(|&(v, p)| threads.iter().find(|t| t.0 == p).map(|t| (v, p, t.1))).collect();
            ride_tick(g, &riders, aliens.clone(), pos);
        }
        if now >= next_strike {
            next_strike = now + 11_000 + (rnd() * 7_000.0) as u64;
            let (a, r) = (facing(g) + (rnd() - 0.5) * 2.0, 12.0 + rnd() * 20.0);
            let c = [pos[0] + r * a.cos(), pos[1] + r * a.sin()];
            let b = rnd() * std::f32::consts::TAU;
            let (dx, dy) = (b.cos() * 10.0, b.sin() * 10.0);
            let za = crate::spawn::ground_z(g, c[0] - dx, c[1] - dy, pos[2] + 30.0).unwrap_or(pos[2]);
            let zb = crate::spawn::ground_z(g, c[0] + dx, c[1] + dy, pos[2] + 30.0).unwrap_or(pos[2]);
            crate::scriptthread::call(flash);
            add(Fx::Strike { points: line([c[0] - dx, c[1] - dy, za + 0.3], [c[0] + dx, c[1] + dy, zb + 0.3], 0.0), next: 0 });
        }
    }
    let n = aliens.len();
    for a in aliens {
        crate::people::delete(a);
    }
    if let Some(o) = ship {
        crate::spawn::release(o);
    }
    for (v, _) in rides {
        if crate::spawn::is_live_vehicle(g, v) {
            crate::spawn::delete_one(g, v);
        }
    }
    // The weather the menu had picked (or the game's own) comes back.
    crate::toggles::set_weather(crate::toggles::WEATHER.load(Ordering::Relaxed) as usize);
    log!("invasion: stopped, {n} aliens removed");
}

// ---------------------------------------------------------------- ticks and cleanup

/// Every script frame.
pub fn frame() {
    hulk_frame();
    glow();
}

/// The worker tick (every 50 ms): shots of the modified gun, running effects, the sky.
pub fn tick(g: &Game) {
    *GAME.lock().unwrap() = Some(*g);
    let now = now_ms();
    if now % 250 < 50 {
        let hand = crate::scriptthread::call(crate::weapons::in_hand).flatten();
        HOLDING.store(hand == Some(MODGUN.load(Ordering::Relaxed)), Ordering::Relaxed);
    }
    let shots: Vec<_> = std::mem::take(&mut *SHOTS.lock().unwrap());
    for (from, at, e) in shots {
        shoot(g, from, at, e);
    }
    let mut list = std::mem::take(&mut *FX.lock().unwrap());
    list.retain_mut(|fx| step(g, fx, now));
    {
        let mut fx = FX.lock().unwrap();
        list.append(&mut fx);
        *fx = list;
    }
    let want = INVASION.load(Ordering::Relaxed) || now < SKY_UNTIL.load(Ordering::Relaxed);
    if want || SKY_INDEX.load(Ordering::Relaxed) != u64::MAX {
        crate::scriptthread::call(move || sky(want));
    }
}

/// Unload: every power off and put back.
pub fn remove() {
    if HULK.load(Ordering::Relaxed) {
        log!("hulk: unload: {}", hulk_off());
    }
    BOMBS.store(false, Ordering::Relaxed);
    INVASION.store(false, Ordering::Relaxed);
    EFFECT.store(0, Ordering::Relaxed);
    let list = std::mem::take(&mut *FX.lock().unwrap());
    crate::scriptthread::call(move || {
        for fx in list {
            match fx {
                Fx::Freeze { e, .. } if exists(e) => {
                    freeze(e, false);
                    alpha(e, None);
                }
                Fx::Melt { e, .. } if exists(e) => alpha(e, None),
                Fx::Abduct { e, lights, .. } => {
                    for o in lights {
                        crate::spawn::release(o);
                    }
                    if exists(e) {
                        if is_ped(e) {
                            native(crate::gd::SET_PED_GRAVITY, &[e[0], e[1], 1]);
                        }
                        collision(e, true);
                    }
                }
                Fx::Levitate { e, .. } if exists(e) => {
                    if is_ped(e) {
                        native(crate::gd::SET_PED_GRAVITY, &[e[0], e[1], 1]);
                    }
                    collision(e, true);
                }
                _ => {}
            }
        }
        sky(false);
    });
}

#[cfg(test)]
pub fn english() -> Vec<&'static str> {
    let mut v = vec!["Hulk mode", "Modified gun", "Bomb people", "Alien invasion", "Kyle's monster body is not in your people list", "Punch launches; punch in the air slams; aim + punch claps; aim + enter lifts, punch throws"];
    v.extend(EFFECTS);
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_throw_lands_on_the_mark() {
        use super::toss;
        for (from, to) in [([0.0, 0.0, 3.0], [30.0, 10.0, 0.0]), ([5.0, 5.0, 2.0], [5.0, 7.0, 2.0]), ([0.0, 0.0, 0.0], [-80.0, 20.0, 15.0])] {
            let v = toss(from, to);
            let t = (to[0] - from[0]).hypot(to[1] - from[1]) / v[0].hypot(v[1]).max(1e-3);
            let z = from[2] + v[2] * t - 4.9 * t * t;
            assert!((z - to[2]).abs() < 0.05, "{from:?} -> {to:?}: z {z}");
        }
    }

    #[test]
    fn laser_line_is_spaced_and_ends_at_the_hit() {
        let pts = super::line([0.0, 0.0, 0.0], [20.0, 0.0, 0.0], 4.0);
        assert!(pts.len() >= 6 && pts.len() <= 8);
        assert!((pts[0][0] - 4.0).abs() < 0.01);
        assert!((pts.last().unwrap()[0] - 20.0).abs() < 2.6);
        assert!(pts.iter().all(|p| p[0] <= 20.0));
        assert!(super::line([0.0; 3], [1000.0, 0.0, 0.0], 0.0).len() <= 61);
    }

    #[test]
    fn effects_step_round() {
        use std::sync::atomic::Ordering;
        super::EFFECT.store(0, Ordering::Relaxed);
        super::gun_step(false);
        assert_eq!(super::EFFECT.load(Ordering::Relaxed), super::EFFECTS.len() - 1);
        super::gun_step(true);
        assert_eq!(super::EFFECT.load(Ordering::Relaxed), 0);
        assert!(!super::holding_modgun());
    }
}
