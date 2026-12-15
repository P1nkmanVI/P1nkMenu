// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
// Target selection and gravity-gun approach: Menyoo DX12 by joeplenty (MIT), via Chiev VI (GPL-3.0).
use crate::lang::tr;
use crate::scriptthread::{native, to_v3, v3, PLAYER_PED_ID};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
use std::time::{Duration, Instant};

pub(crate) const MODES: [&str; 7] = ["Off", "Delete", "Freeze", "Teleport", "Slingshot", "Gravity", "One shot"];
pub static MODE: AtomicUsize = AtomicUsize::new(0);
static FROZEN: Mutex<Vec<([u64; 2], bool)>> = Mutex::new(Vec::new());
static LAST_MODE: AtomicUsize = AtomicUsize::new(0);
static LAST_SHOT: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_GRAVITY: Mutex<Option<[u64; 2]>> = Mutex::new(None);
static GAME: Mutex<Option<crate::locate::Game>> = Mutex::new(None);
const EXISTS: u64 = 0xD1F0_E988_2BD4_2914;
const FREEZE: u64 = 0x294E_68AB_8261_0485;
const COORDS: u64 = crate::scriptthread::GET_ENTITY_COORDS;

pub fn label() -> String {
    format!("{}: {}", tr("Gravity gun"), tr(MODES[MODE.load(Ordering::Relaxed) % MODES.len()]))
}
pub fn step(forward: bool) -> String {
    let n = MODES.len();
    let next = (MODE.load(Ordering::Relaxed) + if forward { 1 } else { n - 1 }) % n;
    MODE.store(next, Ordering::Relaxed);
    crate::log!("menu: fun gun mode requested {next}");
    label()
}
pub fn count() -> usize { MODES.len() }
pub fn reset() { MODE.store(0, Ordering::Relaxed); }
pub fn set_game(g: crate::locate::Game) { *GAME.lock().unwrap() = Some(g); }

/// A vehicle this menu spawned (handles of the spawn records that are still ours).
fn ours(g: &crate::locate::Game, e: [u64; 2]) -> bool {
    crate::spawn::ours().into_iter().any(|obj| crate::scriptthread::handle_of(g.base, obj) == e)
}
fn flag(id: u64, a: &[u64]) -> Option<bool> { native(id, a).map(|r| r[0] & 0xff != 0) }
fn eligible(exists: Option<bool>, mission: Option<bool>, vehicle: Option<bool>, ours_empty: bool) -> bool {
    exists == Some(true) && mission == Some(false) && (vehicle == Some(false) || vehicle == Some(true) && ours_empty)
}
fn coords(e: [u64; 2]) -> Option<[f32; 3]> {
    let p = to_v3(&native(COORDS, &[e[0], e[1], 0])?);
    p.iter().all(|v| v.is_finite()).then_some(p)
}
fn direction() -> Option<[f32; 3]> {
    let r = to_v3(&native(0xA7D6_A859_FDAD_2D4A, &[2])?);
    if !r.iter().all(|v| v.is_finite()) { return None }
    let (pitch, yaw) = (r[0].to_radians(), r[2].to_radians());
    Some([yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()])
}
fn target(player: u64, me: [u64; 2]) -> Option<([u64; 2], bool)> {
    if flag(0xB41E_3162_6C90_6982, &[player]) != Some(true) { return None }
    #[repr(C, align(16))]
    struct Ref([u64; 2]);
    let mut t = Ref([0; 2]);
    if flag(0xF47C_F152_597E_83EE, &[player, t.0.as_mut_ptr() as u64]) != Some(true) { return None }
    let e = t.0;
    let vehicle = flag(0xA033_13B3_3C26_950B, &e);
    let ours_empty = vehicle == Some(true) && GAME.lock().unwrap().is_some_and(|g| ours(&g, e))
        && native(0x8F49_AC99_44BF_22DD, &[e[0], e[1], u64::from(u32::MAX)]).is_some_and(|r| r[0] == 0)
        && native(0x8832_864D_A60C_0E9A, &e).is_some_and(|r| r[0] == 0);
    if e[0] == 0 || e == me || crate::people::guards().contains(&e)
        || !eligible(flag(EXISTS, &e), flag(0xB24B_442E_EC7E_6F09, &e), vehicle, ours_empty) { return None }
    let ped = flag(0xD225_B15A_307E_896E, &e)?;
    if ped {
        if flag(0x7393_4974_EDAC_B3CB, &e) != Some(false) || crate::swap::protected(e)
            || native(0xC2AF_EF69_CD5E_1C47, &e).is_none_or(|r| r[0] != 0) { return None }
    } else if vehicle != Some(true) && flag(0x5C8A_0210_F5D8_5AB9, &e) != Some(true) { return None }
    Some((e, ped))
}

#[cfg(test)]
mod tests {
    #[test]
    fn target_filter_fails_closed() {
        assert!(super::eligible(Some(true), Some(false), Some(false), false));
        assert!(super::eligible(Some(true), Some(false), Some(true), true));
        assert!(!super::eligible(Some(true), Some(true), Some(false), false));
        assert!(!super::eligible(Some(true), Some(false), Some(true), false));
        assert!(!super::eligible(Some(true), None, Some(false), false));
        assert!(!super::eligible(None, Some(false), Some(false), false));
        assert!(!super::eligible(Some(true), Some(false), None, true));
    }
}
fn release_frozen() {
    for (e, was) in std::mem::take(&mut *FROZEN.lock().unwrap()) {
        if flag(EXISTS, &e) == Some(true) { native(FREEZE, &[e[0], e[1], u64::from(was)]); }
    }
}
pub fn shutdown() {
    MODE.store(0, Ordering::Relaxed);
    crate::scriptthread::call(release_frozen);
}

pub fn tick() {
    let mode = MODE.load(Ordering::Relaxed) % MODES.len();
    if LAST_MODE.swap(mode, Ordering::Relaxed) != mode {
        release_frozen();
        *LAST_GRAVITY.lock().unwrap() = None;
    }
    if mode == 0 { return }
    let Some(p) = native(PLAYER_PED_ID, &[]) else { return };
    let me = [p[0], p[1]];
    let Some(player) = native(0x26A8_372B_B81C_7A4F, &[]).map(|r| r[0] & 0xffff_ffff) else { return };
    let Some((e, ped)) = target(player, me) else { *LAST_GRAVITY.lock().unwrap() = None; return };
    let shooting = flag(0x32F8_0E5E_CB9E_97D7, &me) == Some(true);
    if mode == 5 && !shooting {
        let (Some(from), Some(at), Some(d)) = (coords(me), coords(e), direction()) else { return };
        let want = [from[0] + d[0] * 8.5, from[1] + d[1] * 8.5, (from[2] + d[2] * 8.5 + 1.0).max(from[2] + 0.5)];
        let delta = [want[0] - at[0], want[1] - at[1], want[2] - at[2]];
        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if len > 100.0 || !len.is_finite() { return }
        let factor = if len > 3.5 { 42.0 / len } else { 12.0 };
        let v = v3([delta[0] * factor, delta[1] * factor, delta[2] * factor]);
        native(0x9169_2E90_E366_4484, &[e[0], e[1], v[0], v[1]]);
        let mut last = LAST_GRAVITY.lock().unwrap();
        if *last != Some(e) { crate::log!("menu: gravity target {e:?}, position {at:?}, requested {want:?}"); *last = Some(e); }
        return;
    }
    if !shooting { return }
    {
        let mut last = LAST_SHOT.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(300)) { return }
        *last = Some(Instant::now());
    }
    let model = native(0x6DEF_2C9A_2589_560C, &e).map(|r| r[0]);
    let before = coords(e);
    let mut available = false;
    match mode {
        1 => {
            #[repr(C, align(16))]
            struct Ref([u64; 2]);
            let mut t = Ref(e);
            let owned = native(0xF7D1_A791_23E6_3D77, &[e[0], e[1], 1, 1]).is_some();
            available = owned && native(0x42E6_5B68_B32C_7387, &[t.0.as_mut_ptr() as u64]).is_some();
        }
        2 => {
            let mut frozen = FROZEN.lock().unwrap();
            if !frozen.iter().any(|(target, _)| *target == e) && frozen.len() < 64
                && let Some(was) = flag(0xA848_BFF0_F7C2_B682, &e)
                && native(FREEZE, &[e[0], e[1], 1]).is_some() { frozen.push((e, was)); available = true; }
        }
        3 => {
            if native(0xE5D1_5782_9F6B_52FE, &[me[0], me[1], 0]).is_none_or(|v| v[0] != 0) { return }
            if let (Some(from), Some(to)) = (coords(me), before) {
                let dist = (to[0] - from[0]).hypot(to[1] - from[1]);
                if dist < 200.0 {
                    let at = v3([to[0], to[1], to[2] + 1.0]);
                    if native(0x9D5F_CC36_F5C8_DF0E, &at).is_some() {
                        available = native(crate::scriptthread::SET_ENTITY_COORDS, &[me[0], me[1], at[0], at[1], 0, 1, 1, 0, u64::from((-1.0f32).to_bits())]).is_some();
                        if available { crate::menu::remember_teleport(from); }
                    }
                }
            }
        }
        4 | 5 => if let Some(d) = direction() {
            let v = v3([d[0] * 30.0, d[1] * 30.0, d[2] * 30.0 + 7.0]);
            available = native(0xACCB_24C8_CE25_8313, &[e[0], e[1], 1, v[0], v[1], 0, 0, 1, 0]).is_some();
            *LAST_GRAVITY.lock().unwrap() = None;
        },
        6 if ped => {
            let hp = native(0x158C_3F08_7DC9_7878, &e).map(|r| r[0]);
            available = native(0x29C0_E72B_968E_A831, &[e[0], e[1], 10_000, 0, me[0], me[1], 1, u64::from(crate::garage::joaat("weapon_unarmed"))]).is_some();
            let after = native(0x158C_3F08_7DC9_7878, &e).map(|r| r[0]);
            crate::log!("menu: fun gun health {hp:?} -> {after:?}");
        }
        _ => {}
    }
    let exists = flag(EXISTS, &e);
    let after = if exists == Some(true) { coords(e) } else { None };
    crate::log!("menu: fun gun mode {mode}, target {e:?}, model {model:?}, before {before:?}, after {after:?}, exists {exists:?}, native available {available}");
}
