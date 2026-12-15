// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: loadouts, and weapons given with a suppressor and the largest magazine.
//
// * Loadouts (loadouts.tsv beside the menu, up to 8 lines: a name, then weapon hashes): what you carry of each kind
//   the loadout fills (long guns, handguns, melee) is taken off your body with the game's own remove-by-carry-class
//   command (_REMOVE_PED_WEAPONS_OF_TYPE). It
//   only touches weapons on the body: the trunk is left alone. Then each weapon is given, built as below.
// * Built weapons: a weapon is given with one of the game's own presets of it (the standard one first). Just for
//   that give, the preset's list of parts is swapped for a copy where the muzzle holds a suppressor and the magazine
//   slot the largest magazine (weapon-parts.tsv beside the menu: each gun's parts, slot and kind, from Save Garage's
//   item catalogue, NotHGM, GPL-3.0). The game's own list is put back right after the give. If the list is not where
//   it is looked for, the weapon comes with the preset's own parts and the log says what was found.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::{ptr_ok, read};
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub const COUNT: usize = 8;
/// The weapon picker's "suppressor + largest magazine" row: this in place of a preset.
pub const BEST: u32 = 0xFFFF_FFFF;

const REMOVE_OF_CLASS: u64 = crate::gd::_REMOVE_PED_WEAPONS_OF_TYPE;
const HAS_PED_GOT_WEAPON: u64 = crate::gd::HAS_PED_GOT_WEAPON;
const CLASS_LONG: u64 = 3;
const CLASS_HAND: u64 = 2;
const CLASS_MELEE: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Other,
    Suppressor,
    Magazine,
    Sight,
    Paint,
    Plating,
    Gold,
    GoldSource,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    item: u32,
    slot: u32,
    role: Role,
    rank: i32,
}

fn parse_parts(text: &str) -> HashMap<u32, Vec<Part>> {
    let mut map: HashMap<u32, Vec<Part>> = HashMap::new();
    for l in text.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 5 {
            continue;
        }
        let hex = |s: &str| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok();
        let (Some(gun), Some(item), Some(slot)) = (hex(c[0]), hex(c[1]), hex(c[2])) else { continue };
        let name = c.get(5).copied().unwrap_or_default();
        let sight_rank = if name.contains("_sniper_") { 0 } else if name.ends_with("_sight_holo_01") { 30 } else if name.ends_with("_sight_dot_01") { 20 } else if name.ends_with("_sight_improved_01") { 10 } else { 0 };
        let role = match c[3] {
            "sup" => Role::Suppressor,
            "mag" => Role::Magazine,
            "camo" | "finish" => Role::Paint,
            "plating" => Role::Plating,
            "gold" => Role::Gold,
            "goldsrc" => Role::GoldSource,
            _ if sight_rank > 0 => Role::Sight,
            _ => Role::Other,
        };
        map.entry(gun).or_default().push(Part { item, slot, role, rank: if role == Role::Sight { sight_rank } else { c[4].trim().parse().unwrap_or(0) } });
    }
    map
}

fn parse_loadouts(text: &str) -> Vec<(String, Vec<u32>)> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let (name, list) = l.split_once('\t')?;
            let weapons: Vec<u32> = list.split([',', '\t', ' ']).filter_map(|h| u32::from_str_radix(h.trim().trim_start_matches("0x"), 16).ok()).collect();
            (!name.trim().is_empty() && !weapons.is_empty()).then(|| (name.trim().to_string(), weapons))
        })
        .take(COUNT)
        .collect()
}

fn parts() -> &'static HashMap<u32, Vec<Part>> {
    static MAP: std::sync::OnceLock<HashMap<u32, Vec<Part>>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let m = parse_parts(&crate::props::data_text("weapon-parts.tsv").unwrap_or_default());
        log!("loadout: parts of {} guns known (weapon-parts.tsv)", m.len());
        m
    })
}

fn loadouts() -> Vec<(String, Vec<u32>)> {
    parse_loadouts(&crate::props::data_text("loadouts.tsv").unwrap_or_default())
}

/// The suppressor and the largest magazine this gun takes, best first.
fn wanted(gun: u32) -> Vec<Part> {
    let Some(all) = parts().get(&gun) else { return Vec::new() };
    [Role::Suppressor, Role::Magazine, Role::Sight].into_iter().filter_map(|r| all.iter().filter(|p| p.role == r).max_by_key(|p| p.rank).copied()).collect()
}

pub fn has_best(gun: u32) -> bool {
    wanted(gun).iter().any(|p| p.role == Role::Suppressor)
}

/// P1nkMenu: Golden weapons. On, every gun the menu gives comes with the gold paint in its paint slot.
pub static GOLD: AtomicBool = AtomicBool::new(false);

fn is_gun(gun: u32) -> bool {
    parts().get(&gun).is_some_and(|p| p.iter().any(|x| matches!(x.role, Role::Other | Role::Suppressor | Role::Magazine | Role::Plating)))
}

/// The paint and finish items (any gun), as weapon-parts.tsv lists them under gun 0.
fn paints() -> Vec<Part> {
    parts().get(&0).map_or_else(Vec::new, |p| p.iter().filter(|x| x.role == Role::Paint || x.role == Role::Gold).copied().collect())
}

pub fn gold_label() -> String {
    format!("{}: {}", tr("Golden weapons"), if GOLD.load(Ordering::Relaxed) { tr("on") } else { tr("off") })
}

pub fn toggle_gold() -> String {
    GOLD.fetch_xor(true, Ordering::Relaxed);
    crate::settings::save();
    gold_label()
}

/// Whether a give from the weapon picker goes through give_built (Golden weapons on and a gun).
pub fn dress(gun: u32) -> bool {
    GOLD.load(Ordering::Relaxed) && is_gun(gun)
}

/// A give from the weapon picker with Golden weapons on: the preset picked, plus the gold paint.
pub fn give_dressed(g: &Game, gun: u32, preset: u32) -> bool {
    let (given, built) = give_built(g, gun, preset, false);
    log!("loadout: {gun:08x} preset {preset:08x} gold: given {given}, built {built}");
    given
}

pub fn label(k: usize) -> String {
    loadouts().get(k).map_or_else(|| tr("Empty: add a line to loadouts.tsv").to_string(), |l| l.0.clone())
}

/// Prefer a normal or shop preset which already contains the requested magazine. A preset
/// that starts with the right part gives the game a native configuration to work from.
fn base_preset(g: &Game, gun: u32, best: bool) -> u32 {
    let names = crate::weapons::preset_names();
    let variants = crate::weapons::variants(g);
    let mine: Vec<Part> = parts().get(&gun).map_or_else(Vec::new, |p| p.iter().filter(|x| x.role != Role::GoldSource).copied().collect());
    let preferred_mag = if best { wanted(gun).into_iter().find(|p| p.role == Role::Magazine).map(|p| p.item) } else { None };
    let mut choices: Vec<(u32, u32, String)> = Vec::new();
    for v in variants.into_iter().filter(|v| v.weapon == gun && !v.special) {
        let name = names.get(&v.preset).cloned().unwrap_or_default();
        if !name.contains("_standard") && !name.contains("_shop_") { continue; }
        let has_mag = preferred_mag.is_some_and(|mag| {
            let objects = crate::weapons::preset_def(g, v.preset).map_or_else(Vec::new, |(def, data)| vec![data, def]);
            find_list(g, &objects, &mine).is_some_and(|(_, _, items)| items.contains(&mag))
        });
        let rank = u32::from(has_mag) * 4 + u32::from(name.ends_with("_standard")) * 2 + u32::from(name.contains("_shop_"));
        choices.push((rank, v.preset, name));
    }
    choices.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    if let Some((rank, preset, name)) = choices.first() {
        log!("loadout: {gun:08x} base {preset:08x} {name}, requested magazine already present {}", rank >= &4);
        *preset
    } else {
        crate::weapons::variants(g).into_iter().find(|v| v.weapon == gun && !v.special).map_or(0, |v| v.preset)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    count_at: u64,
    ptr_at: u64,
    stride: u64,
    capacity_at: u64,
}

/// Validate against known weapon parts, independent of the general item registry.
fn matches_parts(items: &[u32], mine: &[Part]) -> bool {
    let known = items.iter().filter(|i| mine.iter().any(|m| m.item == **i)).count();
    known >= 2 && known * 2 >= items.len() && items.iter().all(|&i| i != 0)
}

/// Find a packed hash list with matching count and capacity, validated against this weapon.
fn find_list(_g: &Game, objects: &[u64], mine: &[Part]) -> Option<(u64, Layout, Vec<u32>)> {
    for &o in objects {
        for ptr_at in (0x10..0xA0u64).step_by(8) {
            let Some(p) = read::<u64>(o + ptr_at).filter(|&p| ptr_ok(p)) else { continue };
            if p == read::<u64>(o).unwrap_or(0) { break; }
            let (count_at, capacity_at) = (ptr_at - 8, ptr_at - 4);
            let Some(n) = read::<u32>(o + count_at).filter(|n| (2..=64).contains(n)) else { continue };
            if read::<u32>(o + capacity_at) != Some(n) { continue; }
            let items: Vec<u32> = (0..u64::from(n)).filter_map(|k| read::<u32>(p + 4 * k)).collect();
            if items.len() == n as usize && matches_parts(&items, mine) {
                return Some((o, Layout { count_at, capacity_at, ptr_at, stride: 4 }, items));
            }
        }
    }
    None
}

/// Find the common list layout in a populated preset before using it on an empty preset.
fn populated_layout(g: &Game) -> Option<Layout> {
    static LAYOUT: std::sync::OnceLock<Option<Layout>> = std::sync::OnceLock::new();
    *LAYOUT.get_or_init(|| {
        for variant in crate::weapons::variants(g) {
            let Some(mine) = parts().get(&variant.weapon) else { continue };
            let Some((_, data)) = crate::weapons::preset_def(g, variant.preset) else { continue };
            if let Some((_, layout, _)) = find_list(g, &[data], mine) {
                return Some(layout);
            }
        }
        None
    })
}

/// Verify the preset identity and every field before installing an empty list.
fn empty_data_matches(data: u64, at: Layout, gun: u32, preset: u32) -> bool {
    read::<u32>(data + crate::gd::PRESET_DATA_PRESET) == Some(preset)
        && read::<u32>(data + crate::gd::PRESET_DATA_WEAPON) == Some(gun)
        && read::<u32>(data + at.count_at) == Some(0)
        && read::<u32>(data + at.capacity_at) == Some(0)
        && read::<u64>(data + at.ptr_at) == Some(0)
}

/// An empty list is usable only with a layout validated against a different, populated preset.
fn find_empty_list(g: &Game, objects: &[u64], gun: u32, preset: u32) -> Option<(u64, Layout, Vec<u32>)> {
    let &data = objects.first()?;
    let at = populated_layout(g)?;
    empty_data_matches(data, at, gun, preset).then(|| (data, at, Vec::new()))
}

/// The preset's parts with the suppressor and the largest magazine in their slots (added when the slot is missing).
fn rebuild(items: &[u32], all: &[Part], want: &[Part], can_add: bool) -> Vec<u32> {
    let slot_of = |i: u32| all.iter().find(|p| p.item == i).map(|p| p.slot);
    let mut out = items.to_vec();
    for w in want {
        match out.iter().position(|&i| slot_of(i) == Some(w.slot)) {
            Some(k) => out[k] = w.item,
            None if can_add => out.push(w.item),
            None => {}
        }
    }
    out
}

static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn first_time(preset: u32) -> bool {
    let mut s = SEEN.lock().unwrap();
    !s.contains(&preset) && {
        s.push(preset);
        true
    }
}

fn give(g: &Game, w: u32, preset: u32) -> bool {
    crate::people::give_one(g, w, preset, 0).is_some_and(|r| r != 0) || crate::people::give_one(g, w, preset, 2 << 32).is_some_and(|r| r != 0)
}

/// Gives one weapon from a preset (0: its standard one), built when it can be: with the suppressor and the largest
/// magazine when `best`, and gold when Golden weapons is on. (given, built)
fn give_built(g: &Game, gun: u32, preset: u32, best: bool) -> (bool, bool) {
    let mut want = if best { wanted(gun) } else { Vec::new() };
    if is_gun(gun) && GOLD.load(Ordering::Relaxed) {
        let mut plating: Vec<Part> = parts().get(&gun).into_iter().flatten().filter(|p| p.role == Role::Plating).copied().collect();
        plating.sort_by_key(|p| (p.slot, std::cmp::Reverse(p.rank), p.item));
        plating.dedup_by_key(|p| p.slot);
        log!("loadout: {gun:08x} gold plating requested in {} slots", plating.len());
        want.extend(plating);
    }
    let preset = if preset == 0 || preset == BEST { base_preset(g, gun, best) } else { preset };
    if want.is_empty() || preset == 0 {
        return (give(g, gun, preset), false);
    }
    let mine: Vec<Part> = parts().get(&gun).map_or_else(Vec::new, |p| p.iter().filter(|x| x.role != Role::GoldSource).copied().collect());
    let all: Vec<Part> = mine.iter().copied().chain(paints()).collect();
    let objects: Vec<u64> = crate::weapons::preset_def(g, preset).map_or_else(Vec::new, |(def, data)| vec![data, def]);
    let Some((o, at, items)) = find_list(g, &objects, &mine).or_else(|| find_empty_list(g, &objects, gun, preset)) else {
        if first_time(preset) {
            let dump = objects.first().and_then(|&d| crate::mem::read_bytes(d, 0xA0)).map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()).unwrap_or_default();
            log!("loadout: preset {preset:08x} of {gun:08x}: no parts list found (data {dump}); factory parts");
            // Diagnose candidate arrays without changing game memory until their contents are understood.
            let defs = crate::spawn::item_defs(g);
            for (object_index, &o) in objects.iter().enumerate() {
                for ptr_at in (0x10..0xA0u64).step_by(8) {
                    let Some(p) = read::<u64>(o + ptr_at).filter(|&p| ptr_ok(p)) else { continue };
                    for count_at in [ptr_at.wrapping_sub(4), ptr_at.wrapping_sub(8), ptr_at + 8, ptr_at + 0xC] {
                        if count_at < 8 || count_at >= 0xA8 { continue; }
                        let Some(n) = read::<u32>(o + count_at).filter(|n| (1..=32).contains(n)) else { continue };
                        let Some(bytes) = crate::mem::read_bytes(p, n as usize * 4) else { continue };
                        let values: Vec<u32> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
                        let registered = values.iter().filter(|v| defs.contains_key(v)).count();
                        let known = values.iter().filter(|v| mine.iter().any(|m| m.item == **v)).count();
                        log!("loadout: candidate object {object_index} ptr +{ptr_at:#x} count +{count_at:#x}: {n} words, {registered} registered, {known} known: {values:08x?}");
                    }
                }
            }
        }
        return (give(g, gun, preset), false);
    };
    let new = rebuild(&items, &all, &want, at.stride == 4);
    if first_time(preset) {
        log!("loadout: preset {preset:08x} of {gun:08x}: parts at +{:#x} (count +{:#x}, stride {}): {:08x?} -> {:08x?}", at.ptr_at, at.count_at, at.stride, items, new);
    }
    if new == items {
        return (give(g, gun, preset), true);
    }
    let old_ptr = read::<u64>(o + at.ptr_at).unwrap_or(0);
    let old_count = read::<u32>(o + at.count_at).unwrap_or(0);
    let old_capacity = read::<u32>(o + at.capacity_at).unwrap_or(0);
    let mut bytes: Vec<u8> = Vec::with_capacity(new.len() * at.stride as usize);
    for (k, &i) in new.iter().enumerate() {
        bytes.extend(i.to_le_bytes());
        if at.stride == 8 {
            let rest = read::<u32>(old_ptr + 8 * k as u64 + 4).unwrap_or(0);
            bytes.extend(rest.to_le_bytes());
        }
    }
    let ours: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    let (ptr, n) = (ours.as_ptr() as u64, new.len() as u32);
    let swapped = crate::gamethread::call(move || unsafe {
        if read::<u64>(o + at.ptr_at) != Some(old_ptr) || read::<u32>(o + at.count_at) != Some(old_count) || read::<u32>(o + at.capacity_at) != Some(old_capacity) {
            return false;
        }
        ((o + at.ptr_at) as *mut u64).write_volatile(ptr);
        ((o + at.capacity_at) as *mut u32).write_volatile(n);
        ((o + at.count_at) as *mut u32).write_volatile(n);
        true
    }) == Some(true);
    let given = give(g, gun, preset);
    if swapped {
        crate::gamethread::call(move || unsafe {
            ((o + at.count_at) as *mut u32).write_volatile(old_count);
            ((o + at.capacity_at) as *mut u32).write_volatile(old_capacity);
            ((o + at.ptr_at) as *mut u64).write_volatile(old_ptr);
        });
    }
    log!("loadout: {gun:08x} given {given}, built {swapped}");
    (given, swapped)
}

fn me() -> Option<[u64; 2]> {
    native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])
}

fn has(w: u32) -> bool {
    crate::scriptthread::call(move || me().and_then(|p| native(HAS_PED_GOT_WEAPON, &[p[0], p[1], u64::from(w), 0xffff_ffff, 0])).is_some_and(|r| r[0] & 0xff != 0)).unwrap_or(false)
}

/// Full ammo for one weapon (the game's maximum for it), checked: when the game reports none after that, a
/// fallback count is set. Returns what the game reports in the end.
fn fill(w: u32) -> u32 {
    crate::scriptthread::call(move || {
        let p = me()?;
        crate::weapons::set_rounds(p, w, None);
        let ty = crate::weapons::ammo_type(p, w);
        let now = |ty: u64| native(crate::weapons::GET_PED_AMMO_BY_TYPE, &[p[0], p[1], ty]).map_or(0, |r| r[0] as u32);
        if ty != 0 && now(ty) == 0 {
            crate::weapons::set_rounds(p, w, Some(FALLBACK_ROUNDS));
        }
        Some(if ty == 0 { 0 } else { now(ty) })
    })
    .flatten()
    .unwrap_or(0)
}

const FALLBACK_ROUNDS: u32 = 250;

/// The game-reported capacity, not the amount of spare ammunition.
fn clip_capacity(w: u32) -> Option<u32> {
    crate::scriptthread::call(move || me().and_then(|p| native(crate::gd::GET_MAX_AMMO_IN_CLIP, &[p[0], p[1], u64::from(w)]).map(|r| r[0] as u32))).flatten()
}
/// The weapon picker's "Suppressor + largest magazine".
pub fn best(g: &Game, gun: u32) -> (bool, bool) {
    let r = give_built(g, gun, 0, true);
    fill(gun);
    crate::people::equip(gun);
    r
}

static BUSY: AtomicBool = AtomicBool::new(false);

pub fn apply(g: &Game, k: usize) -> String {
    let Some((name, list)) = loadouts().get(k).cloned() else { return tr("Empty: add a line to loadouts.tsv").into() };
    if BUSY.swap(true, Ordering::Relaxed) {
        return tr("Still working on the last loadout").into();
    }
    let kinds: HashMap<u32, &str> = crate::weapons::list(g).into_iter().map(|w| (w.hash, crate::weapons::KINDS[w.kind].1)).collect();
    let kind = |w: &u32| kinds.get(w).copied().unwrap_or("Other");
    let mut classes = Vec::new();
    if list.iter().any(|w| !matches!(kind(w), "Pistols" | "Revolvers" | "Melee" | "Thrown" | "Balls and toys" | "Tools" | "Other")) {
        classes.push(CLASS_LONG);
    }
    if list.iter().any(|w| matches!(kind(w), "Pistols" | "Revolvers")) {
        classes.push(CLASS_HAND);
    }
    if list.iter().any(|w| kind(w) == "Melee") {
        classes.push(CLASS_MELEE);
    }
    for &c in &classes {
        for _ in 0..3 {
            crate::scriptthread::call(move || me().map(|p| native(REMOVE_OF_CLASS, &[p[0], p[1], c, 0])));
            crate::nap(std::time::Duration::from_millis(500));
        }
    }
    let (mut given, mut built) = (0, 0);
    let mut missing = Vec::new();
    for &w in &list {
        let (mut ok, mut b) = give_built(g, w, 0, true);
        if !ok && !has(w) {
            crate::nap(std::time::Duration::from_millis(500));
            (ok, b) = give_built(g, w, 0, true);
            log!("loadout: {w:08x} given again: {ok}");
        }
        let ok = ok || has(w);
        given += usize::from(ok);
        built += usize::from(ok && b && !wanted(w).is_empty());
        if !ok {
            missing.push(w);
        }
    }
    // Full ammo for every weapon of the set, once all are in (a later give can share an ammo type).
    let ammo: Vec<String> = list.iter().filter(|&&w| has(w)).map(|&w| format!("{w:08x}={} (clip {:?})", fill(w), clip_capacity(w))).collect();
    if let Some(&first) = list.first() {
        crate::people::equip(first);
    }
    let armour = crate::character::armour(g);
    let mut places: Vec<(&str, usize, usize)> = Vec::new();
    for (label, cap) in [("long", 2), ("hand", 2), ("melee", 1), ("thrown", 1), ("other", 0)] {
        let of_kind = |w: &u32| match kind(w) {
            "Pistols" | "Revolvers" => "hand",
            "Melee" => "melee",
            "Thrown" => "thrown",
            "Balls and toys" | "Tools" | "Other" => "other",
            _ => "long",
        } == label;
        let want = list.iter().filter(|w| of_kind(w)).count();
        if want > 0 || cap > 0 {
            places.push((label, list.iter().filter(|w| of_kind(w) && !missing.contains(w)).count(), want.max(cap)));
        }
    }
    BUSY.store(false, Ordering::Relaxed);
    let places_log: Vec<String> = places.iter().map(|(l, n, m)| format!("{l} {n}/{m}")).collect();
    log!("loadout: {name}: {given} of {} given, {built} built, {} (removed carry classes {classes:?}; missing {missing:08x?}); ammo {}; {armour}", list.len(), places_log.join(", "), ammo.join(" "));
    let msg = tr("{name}: {n} of {m} weapons, {k} with a suppressor and the largest magazine").replacen("{name}", &name, 1).replacen("{n}", &given.to_string(), 1).replacen("{m}", &list.len().to_string(), 1).replacen("{k}", &built.to_string(), 1);
    format!("{msg}; {armour}")
}

pub fn english() -> Vec<&'static str> {
    vec!["Loadouts", "Suppressor + largest magazine", "Golden weapons"]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_preset_requires_correct_identity_and_empty_fields() {
        let at = Layout { count_at: 16, capacity_at: 20, ptr_at: 24, stride: 4 };
        let mut data = [0u64; 8];
        let p = data.as_mut_ptr() as u64;
        unsafe {
            ((p + crate::gd::PRESET_DATA_PRESET) as *mut u32).write_unaligned(123);
            ((p + crate::gd::PRESET_DATA_WEAPON) as *mut u32).write_unaligned(456);
        }
        assert!(empty_data_matches(p, at, 456, 123));
        assert!(!empty_data_matches(p, at, 457, 123));
        assert!(!empty_data_matches(p, at, 456, 124));
        unsafe { ((p + at.count_at) as *mut u32).write_unaligned(1) };
        assert!(!empty_data_matches(p, at, 456, 123));
        unsafe {
            ((p + at.count_at) as *mut u32).write_unaligned(0);
            ((p + at.ptr_at) as *mut u64).write_unaligned(0x10000);
        }
        assert!(!empty_data_matches(p, at, 456, 123));
    }

    #[test]
    fn parts_and_loadouts_parse() {
        let sights = parse_parts("11111111\t11111111\t00000001\t-\t0\tweaponmod_autorifle_battle_sight_holo_01\n11111111\t22222222\t00000002\t-\t0\tweaponmod_sniper_service_sight_holo_01\n");
        assert_eq!(sights[&0x1111_1111][0].role, Role::Sight);
        assert_eq!(sights[&0x1111_1111][1].role, Role::Other);
        let p = parse_parts("# x\n63701876\t11111111\taaaa0001\tsup\t19\tweaponmod_a\n63701876\t22222222\tbbbb0002\tmag\t61\tweaponmod_b\n63701876\t33333333\tbbbb0002\tmag\t21\tweaponmod_c\n63701876\t44444444\taaaa0001\t-\t0\tweaponmod_d\n");
        let all = &p[&0x6370_1876];
        assert_eq!(all.len(), 4);
        let plate = parse_parts("63701876\t77777777\tcccc0003\tplating\t1\tGold plating\n");
        assert_eq!(plate[&0x6370_1876][0].role, Role::Plating);
        assert!(matches_parts(&[0x1111_1111, 0x2222_2222, 0x9999_9999], all));
        assert!(!matches_parts(&[0x1111_1111, 0x9999_9999], all));
        assert!(!matches_parts(&[0x1111_1111, 0x2222_2222, 0], all));
        let want: Vec<Part> = [Role::Suppressor, Role::Magazine].into_iter().filter_map(|r| all.iter().filter(|x| x.role == r).max_by_key(|x| x.rank).copied()).collect();
        assert_eq!(want.iter().map(|w| w.item).collect::<Vec<_>>(), vec![0x1111_1111, 0x2222_2222]);
        assert_eq!(rebuild(&[0x5555_5555, 0x4444_4444, 0x3333_3333], all, &want, true), vec![0x5555_5555, 0x1111_1111, 0x2222_2222]);
        assert_eq!(rebuild(&[0x5555_5555], all, &want, true), vec![0x5555_5555, 0x1111_1111, 0x2222_2222]);
        assert_eq!(rebuild(&[0x5555_5555], all, &want, false), vec![0x5555_5555]);
        let l = parse_loadouts("# c\nSniper\t2F824957,CF339C0D,63701876\n\nbad line\nMajor\t0xF2FB85F4\n");
        assert_eq!(l, vec![("Sniper".to_string(), vec![0x2F82_4957, 0xCF33_9C0D, 0x6370_1876]), ("Major".to_string(), vec![0xF2FB_85F4])]);
    }
}
