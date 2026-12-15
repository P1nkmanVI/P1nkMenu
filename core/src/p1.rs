// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//! P1nkMenu: the features added on top of worldsmith. Character attributes and training levels, pocket
//! consumables, and movement extras (super jump, directional impulse, infinite breath, drunk, movement rate).
//!
//! Sources, credited in NOTICE.md:
//! - consumable items, their limits and Lucia's / Jason's slots, attribute and level stats: Save Garage by NotHGM
//!   (https://github.com/NotHGM/save-garage, GPL-3.0);
//! - the attribute and training writes, checked in game there: Chiev VI by Lechefdev (GPL-3.0);
//! - native ids: the public native database (CC BY 4.0).
//!
//! Everything here that the game has not been seen to accept is marked experimental in the menu, and every
//! row that writes what the game keeps in the save says so.

use crate::garage::joaat;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn tr(s: &'static str) -> &'static str {
    crate::lang::tr(s)
}

const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = 0xACCB_24C8_CE25_8313;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const SET_PED_IS_DRUNK: u64 = 0xA4FB_052C_BF93_30AA;
const GET_PED_IS_DRUNK: u64 = 0x10E7_74DD_AF0E_DB19;
const GET_PED_DRUNK_LEVEL: u64 = 0xB965_4297_9048_9BBD;
const SET_PED_MAX_TIME_UNDERWATER: u64 = 0xD726_1ADD_945B_D73A;
const SET_PED_MAX_TIME_IN_WATER: u64 = 0xF99D_EEC2_BC37_AE96;
const SET_PED_MOVE_RATE_OVERRIDE: u64 = 0x5AF5_C62E_F7A4_07F0;
const GET_ATTRIBUTE_RANK: u64 = 0xD6FB_F21F_5B37_1DC1;
const SET_ATTRIBUTE_RANK: u64 = 0xC944_1974_E6FA_0BD7;
const STAT_ID_GET_INT: u64 = 0x37FD_10C1_8980_43D5;
const STAT_ID_SET_INT: u64 = 0x6A19_A111_5B22_0A20;
const STAT_ID_GET_BOOL: u64 = 0x518C_0B70_EE4A_192D;
const STAT_ID_SET_BOOL: u64 = 0xCD98_285E_C4AE_F8CA;

fn yes(r: Option<[u64; 4]>) -> bool {
    r.is_some_and(|r| r[0] & 0xff != 0)
}

/// On the script thread: the ped you play, if any.
fn me() -> Option<[u64; 2]> {
    native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]).filter(|p| p[0] != 0)
}

/// On the script thread: you play an animal now (the movement extras stay off then).
fn animal_now(p: [u64; 2]) -> bool {
    !yes(native(crate::gd::IS_PED_HUMAN, &p))
}

fn on_off(on: bool) -> &'static str {
    if on { tr("on") } else { tr("off") }
}

fn cycle(which: &AtomicUsize, n: usize, fwd: bool) -> usize {
    let k = which.load(Ordering::Relaxed) % n;
    let next = if fwd { (k + 1) % n } else { (k + n - 1) % n };
    which.store(next, Ordering::Relaxed);
    next
}

// ---------------------------------------------------------------- movement extras

pub(crate) static SUPER_JUMP: AtomicBool = AtomicBool::new(false);
static WAS_JUMPING: AtomicBool = AtomicBool::new(false);
pub static DIRECTIONAL: AtomicUsize = AtomicUsize::new(0);
/// English keys of the directional impulse modes (the menu translates them).
pub const DIRECTIONAL_MODES: [&str; 3] = ["Off", "Side jump", "Jump dash"];

pub fn jump_label() -> String {
    format!("{}: {}", tr("Super jump"), on_off(SUPER_JUMP.load(Ordering::Relaxed)))
}

pub fn jump_toggle() -> String {
    let on = !SUPER_JUMP.fetch_xor(true, Ordering::Relaxed);
    if !on {
        WAS_JUMPING.store(false, Ordering::Relaxed);
    }
    log!("p1: super jump {on}");
    jump_label()
}

// P1nkMenu: a super jump lands with a blast at your feet (bigger from higher up; from 8 m a ring around it). You are
// invincible from the take-off until a second after the landing; what is around you is not.
pub static EXPLOSIVE_LANDING: AtomicBool = AtomicBool::new(false);
static AIR: Mutex<Option<Air>> = Mutex::new(None);
const IS_PED_FALLING: u64 = crate::gd::IS_PED_FALLING;

#[derive(Clone, Copy)]
struct Air {
    top: f32,
    frames: u32,
    landed: u32,
}

pub fn landing_label() -> String {
    format!("{}: {}", tr("Explosive landing"), on_off(EXPLOSIVE_LANDING.load(Ordering::Relaxed)))
}

pub fn landing_toggle() -> String {
    let on = !EXPLOSIVE_LANDING.fetch_xor(true, Ordering::Relaxed);
    log!("p1: explosive landing {on}");
    landing_label()
}

fn z_of(ped: [u64; 2]) -> Option<[f32; 3]> {
    native(crate::gd::GET_ENTITY_COORDS, &[ped[0], ped[1], 0]).map(|r| crate::scriptthread::to_v3(&r)).filter(|v| v[2].is_finite())
}

fn protect(ped: [u64; 2], on: bool) {
    if on || !crate::player::GOD.load(Ordering::Relaxed) {
        native(crate::gd::SET_ENTITY_INVINCIBLE, &[ped[0], ped[1], u64::from(on)]);
    }
}

fn blast(at: [f32; 3], height: f32) {
    let h = height.clamp(2.0, 50.0);
    let (scale, shake) = (0.5 + h / 10.0, (0.5 + h / 20.0).min(3.0));
    let boom = |x: f32, y: f32, z: f32, s: f32, k: f32| {
        let v = crate::scriptthread::v3([x, y, z]);
        native(crate::gd::ADD_EXPLOSION, &[v[0], v[1], 0, u64::from(s.to_bits()), 1, 0, u64::from(k.to_bits())]);
    };
    let feet = at[2] - 1.0;
    boom(at[0], at[1], feet, scale, shake);
    let ring = if h >= 8.0 { (3 + (h / 10.0) as usize).min(8) } else { 0 };
    let r = 1.5 + h * 0.12;
    for i in 0..ring {
        let a = std::f32::consts::TAU * i as f32 / ring as f32;
        boom(at[0] + r * a.cos(), at[1] + r * a.sin(), feet, scale * 0.6, 0.0);
    }
    log!("p1: explosive landing from {height:.1} m, {} blast(s)", 1 + ring);
}

/// On the script thread, every frame: watches a super jump until its landing.
fn landing_tick() {
    let Some(mut a) = *AIR.lock().unwrap() else { return };
    let Some(ped) = me() else {
        *AIR.lock().unwrap() = None;
        return;
    };
    let Some(at) = z_of(ped) else { return };
    a.frames += 1;
    a.top = a.top.max(at[2]);
    if a.landed > 0 {
        a.landed += 1;
        if a.landed > 60 {
            protect(ped, false);
            *AIR.lock().unwrap() = None;
            return;
        }
    } else if a.frames > 12 && !yes(native(IS_PED_JUMPING, &ped)) && !yes(native(IS_PED_FALLING, &ped)) {
        a.landed = 1;
        if a.top - at[2] >= 1.0 {
            blast(at, a.top - at[2]);
        }
    } else if a.frames > 900 {
        protect(ped, false);
        *AIR.lock().unwrap() = None;
        return;
    }
    *AIR.lock().unwrap() = Some(a);
}

pub fn directional_label() -> String {
    let k = DIRECTIONAL.load(Ordering::Relaxed) % DIRECTIONAL_MODES.len();
    format!("{}: {}", tr("Directional impulse"), crate::lang::tr(DIRECTIONAL_MODES[k]))
}

pub fn directional_step(fwd: bool) -> String {
    let k = cycle(&DIRECTIONAL, DIRECTIONAL_MODES.len(), fwd);
    log!("p1: directional impulse mode {k}");
    directional_label()
}

/// On the script thread, every frame: a push the moment you leave the ground.
pub fn jump_tick() {
    landing_tick();
    let high = SUPER_JUMP.load(Ordering::Relaxed);
    let mode = DIRECTIONAL.load(Ordering::Relaxed) % DIRECTIONAL_MODES.len();
    if !high && mode == 0 {
        WAS_JUMPING.store(false, Ordering::Relaxed);
        return;
    }
    let Some(ped) = me() else { return };
    if animal_now(ped) {
        WAS_JUMPING.store(false, Ordering::Relaxed);
        return;
    }
    let jumping = yes(native(IS_PED_ON_FOOT, &ped)) && yes(native(IS_PED_JUMPING, &ped));
    if !jumping {
        WAS_JUMPING.store(false, Ordering::Relaxed);
        return;
    }
    if WAS_JUMPING.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut impulse = [0.0, 0.0, if high { 10.0 } else { 0.0 }];
    if mode != 0 {
        let normal = |name: &str| {
            native(GET_CONTROL_NORMAL, &[0, u64::from(joaat(name))]).map(|r| f32::from_bits(r[0] as u32)).filter(|f| f.is_finite()).unwrap_or(0.0).clamp(-1.0, 1.0)
        };
        let lr = normal("INPUT_MOVE_LR");
        let ud = if mode == 2 { -normal("INPUT_MOVE_UD") } else { 0.0 };
        if let Some(cam) = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| crate::scriptthread::to_v3(&r)).filter(|r| r[2].is_finite()) {
            let yaw = cam[2].to_radians();
            impulse[0] = (yaw.cos() * lr + yaw.sin() * ud) * 9.0;
            impulse[1] = (-yaw.sin() * lr + yaw.cos() * ud) * 9.0;
        }
    }
    if impulse.iter().any(|v| v.abs() > 0.1) {
        let v = crate::scriptthread::v3(impulse);
        let ok = native(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[ped[0], ped[1], 1, v[0], v[1], 0, 0, 1, 0]).is_some();
        log!("p1: jump impulse {impulse:?}, native available {ok}");
        if high && EXPLOSIVE_LANDING.load(Ordering::Relaxed) && let Some(at) = z_of(ped) {
            protect(ped, true);
            *AIR.lock().unwrap() = Some(Air { top: at[2], frames: 0, landed: 0 });
        }
    }
}

static BREATH_ON: AtomicBool = AtomicBool::new(false);
static BREATH_TARGET: Mutex<Option<[u64; 2]>> = Mutex::new(None);
/// Chiev VI (GPL-3.0) uses 100000 seconds and puts back an assumed 30: the game's own value is unknown.
const BREATH_LONG: f32 = 100_000.0;
const BREATH_DEFAULT: f32 = 30.0;

pub fn breath_label() -> String {
    format!("{}: {}", tr("Infinite breath"), on_off(BREATH_ON.load(Ordering::Relaxed)))
}

pub fn breath_toggle() -> String {
    let on = !BREATH_ON.fetch_xor(true, Ordering::Relaxed);
    log!("p1: infinite breath {on}");
    breath_label()
}

fn breath_set(p: [u64; 2], seconds: f32) -> bool {
    let f = u64::from(seconds.to_bits());
    let a = native(SET_PED_MAX_TIME_UNDERWATER, &[p[0], p[1], f]).is_some();
    let b = native(SET_PED_MAX_TIME_IN_WATER, &[p[0], p[1], f]).is_some();
    a && b
}

fn every_second(last: &Mutex<Option<std::time::Instant>>) -> bool {
    let mut last = last.lock().unwrap();
    if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
        return false;
    }
    *last = Some(std::time::Instant::now());
    true
}

/// On the script thread.
pub fn breath_tick() {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !every_second(&LAST) {
        return;
    }
    let on = BREATH_ON.load(Ordering::Relaxed);
    let mut target = BREATH_TARGET.lock().unwrap();
    if !on && target.is_none() {
        return;
    }
    let Some(ped) = me() else { return };
    if let Some(old) = *target
        && old != ped
    {
        if yes(native(DOES_ENTITY_EXIST, &old)) {
            breath_set(old, BREATH_DEFAULT);
        }
        *target = None;
    }
    if on {
        let first = target.is_none();
        let ok = breath_set(ped, BREATH_LONG);
        if first {
            log!("p1: breath held for {ped:?}; natives available {ok}");
        }
        if ok {
            *target = Some(ped);
        }
    } else if target.take().is_some() {
        breath_set(ped, BREATH_DEFAULT);
        log!("p1: breath back to an assumed {BREATH_DEFAULT} s");
    }
}

static DRUNK_ON: AtomicBool = AtomicBool::new(false);
static DRUNK_OLD: Mutex<Option<([u64; 2], bool, f32)>> = Mutex::new(None);

pub fn drunk_label() -> String {
    format!("{}: {}", tr("Drunk effect"), on_off(DRUNK_ON.load(Ordering::Relaxed)))
}

pub fn drunk_toggle() -> String {
    let on = !DRUNK_ON.fetch_xor(true, Ordering::Relaxed);
    log!("p1: drunk effect {on}");
    drunk_label()
}

fn drunk_restore(old: ([u64; 2], bool, f32)) {
    let (p, was, level) = old;
    if yes(native(DOES_ENTITY_EXIST, &p)) {
        let ok = native(SET_PED_IS_DRUNK, &[p[0], p[1], u64::from(was), u64::from(level.to_bits())]).is_some();
        log!("p1: drunk state back to {was}, {level}: native available {ok}");
    }
}

/// On the script thread.
pub fn drunk_tick() {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !every_second(&LAST) {
        return;
    }
    let mut old = DRUNK_OLD.lock().unwrap();
    let current = if DRUNK_ON.load(Ordering::Relaxed) { me().filter(|&p| !animal_now(p)) } else { None };
    if old.is_some_and(|(p, _, _)| Some(p) != current)
        && let Some(previous) = old.take()
    {
        drunk_restore(previous);
    }
    let Some(p) = current else { return };
    if old.is_none() {
        let Some(was) = native(GET_PED_IS_DRUNK, &p).map(|r| r[0] & 0xff != 0) else { return };
        let Some(level) = native(GET_PED_DRUNK_LEVEL, &p).map(|r| f32::from_bits(r[0] as u32)).filter(|v| v.is_finite() && (0.0..=10.0).contains(v)) else { return };
        *old = Some((p, was, level));
        log!("p1: drunk effect on {p:?} (was {was}, {level})");
    }
    native(SET_PED_IS_DRUNK, &[p[0], p[1], 1, u64::from(1.0f32.to_bits())]);
}

/// Kerosene (MIT) notes that rates above 1.15 are discarded by this build.
pub static MOVE_RATE: AtomicUsize = AtomicUsize::new(0);
pub const MOVE_RATES: [f32; 4] = [1.0, 1.05, 1.10, 1.15];
static MOVE_HELD: AtomicBool = AtomicBool::new(false);

pub fn move_label() -> String {
    format!("{}: {:.2}x", tr("Movement rate"), MOVE_RATES[MOVE_RATE.load(Ordering::Relaxed) % MOVE_RATES.len()])
}

pub fn move_step(fwd: bool) -> String {
    let k = cycle(&MOVE_RATE, MOVE_RATES.len(), fwd);
    log!("p1: movement rate {:.2}", MOVE_RATES[k]);
    move_label()
}

/// On the script thread.
pub fn movement_tick() {
    let k = MOVE_RATE.load(Ordering::Relaxed) % MOVE_RATES.len();
    if k == 0 && !MOVE_HELD.load(Ordering::Relaxed) {
        return;
    }
    let Some(ped) = me() else { return };
    let ok = native(SET_PED_MOVE_RATE_OVERRIDE, &[ped[0], ped[1], u64::from(MOVE_RATES[k].to_bits())]).is_some();
    if k == 0 {
        if ok {
            MOVE_HELD.store(false, Ordering::Relaxed);
        }
    } else if ok && !MOVE_HELD.swap(true, Ordering::Relaxed) {
        log!("p1: movement rate {:.2} held", MOVE_RATES[k]);
    }
}

/// Every movement extra off, the game's own values back (on unload and "turn everything off").
pub fn shutdown() {
    SUPER_JUMP.store(false, Ordering::Relaxed);
    WAS_JUMPING.store(false, Ordering::Relaxed);
    EXPLOSIVE_LANDING.store(false, Ordering::Relaxed);
    if AIR.lock().unwrap().take().is_some() {
        crate::scriptthread::call(|| me().map(|p| protect(p, false)));
    }
    DIRECTIONAL.store(0, Ordering::Relaxed);
    BREATH_ON.store(false, Ordering::Relaxed);
    DRUNK_ON.store(false, Ordering::Relaxed);
    let held = MOVE_HELD.swap(false, Ordering::Relaxed);
    MOVE_RATE.store(0, Ordering::Relaxed);
    crate::scriptthread::call(move || {
        if let Some(old) = DRUNK_OLD.lock().unwrap().take() {
            drunk_restore(old);
        }
        if let Some(p) = BREATH_TARGET.lock().unwrap().take().filter(|p| yes(native(DOES_ENTITY_EXIST, p))) {
            breath_set(p, BREATH_DEFAULT);
        }
        if held && let Some(p) = me() {
            native(SET_PED_MOVE_RATE_OVERRIDE, &[p[0], p[1], u64::from(1.0f32.to_bits())]);
        }
    });
}

// ---------------------------------------------------------------- consumables

/// (item, label, the most a character carries). Limits: the highest the game itself wrote (Save Garage notes).
pub const POCKET: [(&str, &str, i64); 8] = [
    ("consumable_pocket_bullshark_001", "Adrenaline", 3),
    ("consumable_pocket_pills_001", "Zombix", 5),
    ("consumable_pocket_cigarettes_001", "Cigarettes", 40),
    ("consumable_pocket_cigars_001", "Macizo", 3),
    ("consumable_pocket_vape_001", "Vape", 2),
    ("consumable_pocket_weed_420", "Joint", 1),
    ("consumable_pocket_manifestick_001", "Manifestick", 5),
    ("consumable_pocket_manifestick_002", "Manifestick Pure", 5),
];
/// Labels that are ordinary words, not the game's own names (those stay as they are).
pub const POCKET_WORDS: [&str; 3] = ["Adrenaline", "Cigarettes", "Joint"];
/// Lucia carries in slotid_character_0, Jason in slotid_character_1 (Save Garage, guns.py).
const WHO: [&str; 2] = ["Lucia", "Jason"];
/// Offset of an item row's count (the wallet reads cash the same way).
const ITEM_COUNT: u64 = crate::gd::ITEM_COUNT;

pub fn pocket_label(k: usize) -> &'static str {
    let l = POCKET[k].1;
    if POCKET_WORDS.contains(&l) { crate::lang::tr(l) } else { l }
}

fn character_rows(all: &[crate::garage::Item]) -> [Option<u64>; 2] {
    let slots = [joaat("slotid_character_0"), joaat("slotid_character_1")];
    [0, 1].map(|k| all.iter().find(|i| i.slot == slots[k]).map(|i| i.ptr))
}

/// (row, quantity) of item `k` in each character's pocket.
fn pocket_rows(all: &[crate::garage::Item], k: usize) -> [Option<(u64, i64)>; 2] {
    let (hash, pocket) = (joaat(POCKET[k].0), joaat("slotid_pocket"));
    let chars = character_rows(all);
    [0, 1].map(|c| {
        let ch = chars[c]?;
        all.iter().find(|i| i.hash == hash && i.slot == pocket && i.parent == ch).map(|i| (i.ptr, read::<i64>(i.ptr + ITEM_COUNT).unwrap_or(0)))
    })
}

static POCKET_SEEN: Mutex<Vec<[i64; 2]>> = Mutex::new(Vec::new());

/// Reads both pockets for the menu rows.
pub fn read_pockets(g: &Game) {
    let Ok(ped) = crate::game::player_ped(g) else { return };
    let all = crate::garage::items(g, ped);
    if all.is_empty() {
        return;
    }
    *POCKET_SEEN.lock().unwrap() = (0..POCKET.len()).map(|k| pocket_rows(&all, k).map(|r| r.map_or(0, |x| x.1))).collect();
}

pub fn pocket_row(k: usize) -> String {
    let most = POCKET[k].2;
    match POCKET_SEEN.lock().unwrap().get(k) {
        Some(q) => format!("{}\t{} {}/{most} \u{00b7} {} {}/{most}", pocket_label(k), WHO[0], q[0], WHO[1], q[1]),
        None => format!("{}\t{}", pocket_label(k), tr("reading...")),
    }
}

pub static POCKET_WHO: AtomicUsize = AtomicUsize::new(0);

pub fn pocket_who() -> [bool; 2] {
    match POCKET_WHO.load(Ordering::Relaxed) % 3 {
        1 => [true, false],
        2 => [false, true],
        _ => [true, true],
    }
}

pub fn pocket_who_label() -> String {
    let who = match POCKET_WHO.load(Ordering::Relaxed) % 3 {
        1 => WHO[0].to_string(),
        2 => WHO[1].to_string(),
        _ => format!("{} + {}", WHO[0], WHO[1]),
    };
    format!("{}: {who}", tr("For"))
}

pub fn pocket_who_step(fwd: bool) -> String {
    cycle(&POCKET_WHO, 3, fwd);
    pocket_who_label()
}

/// Fills consumable `k` (or all of them) to the most, for Lucia, Jason or both.
/// A row with fewer is replaced by one row holding the most (the game keeps one row per consumable); if the new
/// row does not go in, the old count is put back.
pub fn fill_pocket(g: &Game, which: Option<usize>, who: [bool; 2]) -> String {
    let Ok(ped) = crate::game::player_ped(g) else { return tr("No character is played").into() };
    let all = crate::garage::items(g, ped);
    if all.is_empty() {
        return tr("Nothing found").into();
    }
    let chars = character_rows(&all);
    let (mut filled, mut full, mut failed) = (0, 0, 0);
    let pocket = joaat("slotid_pocket");
    for k in which.map_or(0..POCKET.len(), |k| k..k + 1) {
        let rows = pocket_rows(&all, k);
        let (item, most) = (joaat(POCKET[k].0), POCKET[k].2);
        for c in (0..2).filter(|&c| who[c]) {
            let Some(ch) = chars[c] else {
                failed += 1;
                continue;
            };
            match rows[c] {
                Some((_, q)) if q >= most => full += 1,
                Some((row, q)) => {
                    let ok = crate::garage::remove_item(g, ped, row).is_ok() && crate::garage::create_stack(g, ped, ch, pocket, item, most).is_ok();
                    if ok {
                        filled += 1;
                    } else {
                        let _ = crate::garage::create_stack(g, ped, ch, pocket, item, q);
                        failed += 1;
                    }
                }
                None => match crate::garage::create_stack(g, ped, ch, pocket, item, most) {
                    Ok(()) => filled += 1,
                    Err(e) => {
                        log!("p1: pocket {} for {}: {e}", POCKET[k].0, WHO[c]);
                        failed += 1;
                    }
                },
            }
        }
    }
    crate::nap(std::time::Duration::from_millis(400));
    read_pockets(g);
    log!("p1: pockets filled {filled}, already full {full}, refused {failed}");
    format!("{}: {filled} \u{2191}  {full} \u{2713}  {failed} \u{2717}", tr("Consumables"))
}

// ---------------------------------------------------------------- attributes and training

/// Capacity index and English label: the length of the four bars, as in Save Garage (growth.py): healthmax,
/// staminamax, meleestaminamax and specialabilitymax.
pub const ATTRIBUTES: [(u64, &str); 4] = [(0, "Health"), (1, "Stamina"), (2, "Melee stamina"), (3, "Focus")];
pub const ATTRIBUTE_TARGET: i64 = 100;
const CAPACITY_STATS: [&str; 4] = ["healthmax", "staminamax", "meleestaminamax", "specialabilitymax"];
/// The rank setter keeps two copies per character: slots a and a + 30.
const ATTRIBUTE_PAIR: u64 = 30;

/// Training levels: label, stat qualifier, highest level for Jason and for Lucia. Levels count from 0 (the
/// game's page shows them from 1). The tops are Save Garage's (levels.py): Jason's strength stops at 3,
/// a level past what the game writes left his body stuck.
pub const LEVELS: [(&str, &str, [i32; 2]); 3] = [("Strength", "muscle", [3, 4]), ("Cardio", "cardio", [3, 3]), ("Focus", "focus", [3, 3])];

static ATTR_SEEN: Mutex<[Option<i64>; 4]> = Mutex::new([None; 4]);
static LEVEL_SEEN: Mutex<[Option<i32>; 3]> = Mutex::new([None; 3]);
/// 0 Jason, 1 Lucia, as read with the levels (on the script thread).
static LEAD_SEEN: Mutex<Option<usize>> = Mutex::new(None);

/// A stat is three hashes (name, qualifier, owner) passed by pointer.
#[repr(C, align(16))]
struct StatId {
    name: u32,
    qualifier: u32,
    owner: u32,
    index: i32,
}

/// (name, character key, stat owner) of the two leads.
pub fn leads() -> [(&'static str, u32, u32); 2] {
    [("Jason", joaat("jason"), joaat("charjason")), ("Lucia", joaat("lucia"), joaat("charlucia"))]
}

fn stat_id(name: &str, qualifier: &str, owner: u32) -> StatId {
    StatId { name: joaat(name), qualifier: joaat(qualifier), owner, index: -1 }
}

/// On the script thread.
fn stat_get(id: &StatId) -> Option<i32> {
    let mut out = 0i64;
    let ok = native(STAT_ID_GET_INT, &[id as *const StatId as u64, &mut out as *mut i64 as u64])?;
    (ok[0] & 0xff != 0).then_some(out as i32)
}

fn stat_set(id: &StatId, v: i32) -> bool {
    yes(native(STAT_ID_SET_INT, &[id as *const StatId as u64, u64::from(v as u32)]))
}

/// On the script thread: a bool stat; (before, written, after).
pub(crate) fn stat_set_bool(name: u32, qualifier: u32, owner: u32, v: bool) -> (Option<bool>, bool, Option<bool>) {
    let id = StatId { name, qualifier, owner, index: -1 };
    let get = || {
        let mut out = 0i64;
        native(STAT_ID_GET_BOOL, &[&id as *const StatId as u64, &mut out as *mut i64 as u64]).and_then(|r| (r[0] & 0xff != 0).then_some(out & 0xff != 0))
    };
    let before = get();
    let wrote = yes(native(STAT_ID_SET_BOOL, &[&id as *const StatId as u64, u64::from(v)]));
    (before, wrote, get())
}

pub fn read_attributes() {
    let r = crate::scriptthread::call(|| {
        let me = me()?;
        let caps = ATTRIBUTES.map(|(a, _)| native(GET_ATTRIBUTE_RANK, &[me[0], me[1], a]).map(|r| i64::from(r[0] as u32 as i32)));
        let lead = crate::character::lead();
        let owner = lead.map(|w| leads()[w].2);
        let levels = LEVELS.map(|(_, q, _)| owner.and_then(|o| stat_get(&stat_id("currentlevel", q, o))));
        Some((caps, levels, lead))
    })
    .flatten();
    if let Some((caps, levels, lead)) = r {
        *ATTR_SEEN.lock().unwrap() = caps;
        *LEVEL_SEEN.lock().unwrap() = levels;
        *LEAD_SEEN.lock().unwrap() = lead;
    }
}

pub fn attribute_row(k: usize) -> String {
    let label = crate::lang::tr(ATTRIBUTES[k].1);
    match ATTR_SEEN.lock().unwrap()[k] {
        Some(v) => format!("{label}\t{v} \u{2192} {ATTRIBUTE_TARGET}"),
        None => format!("{label}\t{}", tr("reading...")),
    }
}

pub fn level_row(k: usize) -> String {
    let (label, _, top) = LEVELS[k];
    let lead = *LEAD_SEEN.lock().unwrap();
    let top = lead.map_or(top[1], |w| top[w]);
    let label = format!("{}: {}", tr("Training"), crate::lang::tr(label));
    match LEVEL_SEEN.lock().unwrap()[k] {
        Some(v) => format!("{label}\t{} / {}", v + 1, top + 1),
        None => format!("{label}\t{}", tr("reading...")),
    }
}

/// Capacity `k` (or all four) to 100 for Jason and Lucia: the rank in both attribute copies and the two stats
/// beside it. Then reads the bars of the character you play back.
pub fn max_attributes(which: Option<usize>) -> String {
    let keys: Vec<usize> = which.map_or((0..ATTRIBUTES.len()).collect(), |k| vec![k]);
    let r = crate::scriptthread::call(move || {
        let me = me();
        let mut out = Vec::new();
        for k in keys {
            let a = ATTRIBUTES[k].0;
            let rank = |p: [u64; 2]| native(GET_ATTRIBUTE_RANK, &[p[0], p[1], a]).map(|r| r[0] as u32 as i32);
            let before = me.and_then(rank);
            let mut stats = 0;
            for (_, key, owner) in leads() {
                native(SET_ATTRIBUTE_RANK, &[u64::from(key), a, ATTRIBUTE_TARGET as u64]);
                native(SET_ATTRIBUTE_RANK, &[u64::from(key), a + ATTRIBUTE_PAIR, ATTRIBUTE_TARGET as u64]);
                for kind in ["rank", "points"] {
                    stats += usize::from(stat_set(&stat_id(kind, CAPACITY_STATS[k], owner), ATTRIBUTE_TARGET as i32));
                }
            }
            out.push((k, before, me.and_then(rank), stats));
        }
        out
    });
    read_attributes();
    let Some(r) = r else { return tr("the game did not answer").into() };
    log!("p1: capacities (index, bar before, bar after, stats written of 4) {r:?}");
    let text: Vec<String> = r
        .iter()
        .map(|(k, b, a, _)| format!("{} {}\u{2192}{}", crate::lang::tr(ATTRIBUTES[*k].1), b.map_or("?".into(), |v| v.to_string()), a.map_or("?".into(), |v| v.to_string())))
        .collect();
    text.join(", ")
}

/// Training level `k` (or all three) to its top for Jason and Lucia. Only the stats are written: the game also
/// keeps a copy in the story script's save data and may take that one back when a save loads.
pub fn max_levels(which: Option<usize>) -> String {
    let keys: Vec<usize> = which.map_or((0..LEVELS.len()).collect(), |k| vec![k]);
    let r = crate::scriptthread::call(move || {
        let mut out = Vec::new();
        for k in keys {
            let (_, q, top) = LEVELS[k];
            for (w, (who, _, owner)) in leads().into_iter().enumerate() {
                let id = stat_id("currentlevel", q, owner);
                let before = stat_get(&id);
                let wrote = before.is_some_and(|b| b >= top[w]) || stat_set(&id, top[w]);
                out.push((k, w, who, before, wrote, stat_get(&id)));
            }
        }
        out
    });
    read_attributes();
    let Some(r) = r else { return tr("the game did not answer").into() };
    log!("p1: training levels (track, lead, who, before, written, after) {r:?}");
    if !r.iter().any(|x| x.5.is_some_and(|v| v >= LEVELS[x.0].2[x.1])) {
        return tr("the game refused it").into();
    }
    let text: Vec<String> = r
        .iter()
        .map(|(k, _, who, b, _, a)| format!("{who} {} {}\u{2192}{}", crate::lang::tr(LEVELS[*k].0), b.map_or("?".into(), |v| (v + 1).to_string()), a.map_or("?".into(), |v| (v + 1).to_string())))
        .collect();
    text.join(", ")
}

/// Every capacity and every training level of both leads to the top.
pub fn max_everything() -> String {
    let caps = max_attributes(None);
    let levels = max_levels(None);
    format!("{caps}; {levels}")
}

/// The English words of this module's tables (the menu test lists them for the translators).
pub fn english() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = DIRECTIONAL_MODES.to_vec();
    v.extend(POCKET_WORDS);
    v.extend(ATTRIBUTES.map(|a| a.1));
    v.extend(LEVELS.map(|l| l.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_hashes_match_the_checked_ones() {
        // The constants Chiev VI (GPL-3.0) wrote by hand and checked in game.
        assert_eq!(joaat("currentlevel"), 0x29BF_0DEE);
        assert_eq!(["weight", "muscle", "cardio", "focus"].map(joaat), [0x9C0E_774C, 0xBA36_579A, 0x151F_A137, 0xE391_E9E5]);
        assert_eq!([joaat("charlucia"), joaat("charjason")], [0xB363_4B85, 0x2535_0E5C]);
        assert_eq!([joaat("rank"), joaat("points")], [0xE118_B47E, 0x87F4_1B44]);
        assert_eq!(CAPACITY_STATS.map(joaat), [0x9DCA_FF51, 0xBCE5_4899, 0x5370_CE85, 0x3FCF_821A]);
        assert_eq!(leads().map(|l| l.1), [0x257E_5BAC, 0x2FE5_AF54]);
        assert_eq!(std::mem::size_of::<StatId>(), 16);
    }

    #[test]
    fn character_and_pocket_hashes() {
        // Values Save Garage reads in real saves: Lucia is slotid_character_0, Jason _1.
        assert_eq!([joaat("slotid_character_0"), joaat("slotid_character_1")], [0xDEA7_1BFA, 0xD07C_7F8D]);
        assert_eq!(POCKET.iter().map(|p| p.2).collect::<Vec<_>>(), [3, 5, 40, 3, 2, 1, 5, 5]);
    }

    #[test]
    fn steps_wrap() {
        let a = AtomicUsize::new(0);
        cycle(&a, 3, false);
        assert_eq!(a.load(Ordering::Relaxed), 2);
        cycle(&a, 3, true);
        assert_eq!(a.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn jason_strength_stops_a_level_early() {
        assert_eq!(LEVELS[0].2, [3, 4]);
        assert!(LEVELS.iter().all(|l| l.2.iter().all(|&t| (0..=4).contains(&t))));
    }
}
