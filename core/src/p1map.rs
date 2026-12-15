// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: the map. The fog reveal is ported from Chiev VI (Lechefdev, GPL-3.0), src/games/gta6/vi_map_fog.h:
// byte writes to the fog manager's data only (no code is patched), made only when four code signatures of this
// build match, and put back as they were. The minimap reveal and the "Region visited" stats are added here.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::{ptr_ok, read, read_bytes};
use crate::scriptthread::native;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const MANAGER_GLOBAL: u64 = 0x07BC_7EA8;
const TABLE: u64 = 0x120;
const COUNT: u64 = 0x128;
const LAYER_ENABLED: u64 = 0xD8;
const LAYER_REVEALED_ALL: u64 = 0xDD;
const GATE_A: u64 = 0xF1;
const GATE_B: u64 = 0x110;
const MAX_LAYERS: usize = 32;

const SIGNATURES: [(u64, &[u8]); 4] = [
    // the manager accessor: mov rax, [rip + ...] (= MANAGER_GLOBAL); ret
    (0x0171_33C0, &[0x48, 0x8B, 0x05, 0xE1, 0x4A, 0x4B, 0x06, 0xC3]),
    // the layer "enabled" write at +0xD8
    (0x01B1_5305, &[0x4D, 0x8B, 0x58, 0x08, 0x45, 0x88, 0x8B, 0xD8, 0x00, 0x00, 0x00]),
    // the reset that clears +0xDB / +0xDD
    (0x02A7_7375, &[0x66, 0xC7, 0x83, 0xDB, 0x00, 0x00, 0x00, 0x00, 0x01, 0xC6, 0x83, 0xDD, 0x00, 0x00, 0x00, 0x00]),
    // the "revealed all" read of the story fog layer (key 0x36548962)
    (
        0x02A6_1840,
        &[
            0xC5, 0xF8, 0x57, 0xC0, 0x85, 0xD2, 0x74, 0x2F, 0x41, 0x89, 0xD0, 0xB8, 0x62, 0x89, 0x54, 0x36, 0x31, 0xD2, 0x41, 0xF7, 0xF0, 0x48, 0x8B, 0x04,
            0xD1, 0x48, 0x85, 0xC0, 0x74, 0x19, 0x81, 0x38, 0x62, 0x89, 0x54, 0x36, 0x75, 0x1B, 0x48, 0x8B, 0x40, 0x08, 0x80, 0xB8, 0xDD, 0x00, 0x00, 0x00, 0x00,
        ],
    ),
];

const STORY_FOG: u32 = 0x3654_8962;
const SET_MINIMAP_FOW_REVEAL_COORDINATE: u64 = crate::gd::SET_MINIMAP_FOW_REVEAL_COORDINATE;

pub static ON: AtomicBool = AtomicBool::new(false);

struct Saved {
    manager: u64,
    gates: [u8; 2],
    layers: Vec<(u64, u8, u8)>,
}
static SAVED: Mutex<Option<Saved>> = Mutex::new(None);

fn signatures_match(base: u64) -> bool {
    SIGNATURES.iter().all(|(rva, bytes)| read_bytes(base + rva, bytes.len()).is_some_and(|b| b == *bytes))
}

fn manager(base: u64) -> Option<u64> {
    read::<u64>(base + MANAGER_GLOBAL).filter(|&m| ptr_ok(m))
}

fn layers(m: u64) -> Option<Vec<u64>> {
    let table = read::<u64>(m + TABLE).filter(|&t| ptr_ok(t))?;
    let count = read::<u32>(m + COUNT)?;
    if count == 0 || count > 4096 {
        return None;
    }
    let mut out = Vec::new();
    for b in 0..u64::from(count) {
        let mut node = read::<u64>(table + b * 8).unwrap_or(0);
        let mut hops = 0;
        while node != 0 && ptr_ok(node) && hops < 64 && out.len() < MAX_LAYERS {
            if let Some(layer) = read::<u64>(node + 0x08).filter(|&l| ptr_ok(l)) {
                if !out.contains(&layer) {
                    out.push(layer);
                }
            }
            node = read::<u64>(node + 0x10).unwrap_or(0);
            hops += 1;
        }
    }
    Some(out)
}

fn put(at: u64, v: u8) {
    if ptr_ok(at) {
        unsafe { (at as *mut u8).write_volatile(v) };
    }
}

/// On the script thread. true when every layer and both gates read revealed.
fn revealed(m: u64) -> bool {
    layers(m).is_some_and(|ls| {
        !ls.is_empty() && ls.iter().all(|&l| read::<u8>(l + LAYER_REVEALED_ALL).is_some_and(|v| v != 0) && read::<u8>(l + LAYER_ENABLED) == Some(0))
    }) && read::<u8>(m + GATE_A) == Some(1)
        && read::<u8>(m + GATE_B) == Some(1)
}

/// On the script thread: the fog bytes on (reveal) or back as they were.
fn apply(base: u64, on: bool) -> Result<usize, &'static str> {
    if !signatures_match(base) {
        return Err("map: this game build is not the one the fog reveal knows");
    }
    let m = manager(base).ok_or("map: the map is not loaded yet")?;
    let mut saved = SAVED.lock().unwrap();
    if !on {
        let Some(s) = saved.take() else { return Ok(0) };
        if s.manager != m {
            return Ok(0);
        }
        for &(l, enabled, all) in &s.layers {
            put(l + LAYER_ENABLED, enabled);
            put(l + LAYER_REVEALED_ALL, all);
        }
        put(m + GATE_A, s.gates[0]);
        put(m + GATE_B, s.gates[1]);
        return Ok(s.layers.len());
    }
    let ls = layers(m).filter(|l| !l.is_empty()).ok_or("map: no fog layers found")?;
    if saved.as_ref().is_none_or(|s| s.manager != m) {
        *saved = Some(Saved {
            manager: m,
            gates: [read::<u8>(m + GATE_A).unwrap_or(0), read::<u8>(m + GATE_B).unwrap_or(0)],
            layers: ls.iter().map(|&l| (l, read::<u8>(l + LAYER_ENABLED).unwrap_or(1), read::<u8>(l + LAYER_REVEALED_ALL).unwrap_or(0))).collect(),
        });
    }
    for &l in &ls {
        put(l + LAYER_REVEALED_ALL, 1);
        put(l + LAYER_ENABLED, 0);
    }
    put(m + GATE_A, 1);
    put(m + GATE_B, 1);
    Ok(ls.len())
}

/// The minimap's own reveal, point by point over the whole map (Chiev VI's second path: a 200 m grid).
fn minimap_reveal() -> usize {
    let mut n = 0;
    let mut x = -10_000.0f32;
    while x <= 10_000.0 {
        let mut y = -16_000.0f32;
        while y <= 10_000.0 {
            let v = crate::scriptthread::v3([x, y, 0.0]);
            if native(SET_MINIMAP_FOW_REVEAL_COORDINATE, &[v[0], v[1], u64::from(STORY_FOG)]).is_some() {
                n += 1;
            }
            y += 200.0;
        }
        x += 200.0;
    }
    n
}

pub fn label() -> String {
    format!("{}: {}", tr("Reveal the whole map"), if ON.load(Ordering::Relaxed) { tr("on") } else { tr("off") })
}

pub fn toggle(g: &Game) -> String {
    let on = !ON.load(Ordering::Relaxed);
    let base = g.base;
    BASE.store(base, Ordering::Relaxed);
    let r = crate::scriptthread::call(move || {
        let t = std::time::Instant::now();
        let fog = apply(base, on);
        let points = if on { minimap_reveal() } else { 0 };
        let now = manager(base).is_some_and(revealed);
        (fog, points, now, t.elapsed().as_millis())
    });
    let Some((fog, points, now, ms)) = r else { return tr("Action unavailable").into() };
    log!("world: map fog {} -> {fog:?}; minimap points {points}; reads revealed {now}; {ms} ms", if on { "reveal" } else { "put back" });
    match fog {
        Ok(n) => {
            ON.store(on, Ordering::Relaxed);
            log!("world: {n} fog layers");
            if on { tr("Map revealed: open the pause map").into() } else { tr("Map fog put back").into() }
        }
        Err(e) if on && points > 0 => {
            log!("world: {e}; the minimap reveal ran ({points} points)");
            ON.store(true, Ordering::Relaxed);
            tr("Map revealed: open the pause map").into()
        }
        Err(e) => {
            log!("world: {e}");
            tr("The fog reveal does not know this game version").into()
        }
    }
}

/// Keeps the reveal while it is on: the game puts the fog back on some events (Chiev VI does the same).
pub fn tick(g: &Game) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let mut last = LAST.lock().unwrap();
    if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
        return;
    }
    *last = Some(std::time::Instant::now());
    drop(last);
    let base = g.base;
    crate::scriptthread::call(move || {
        if manager(base).is_some_and(|m| !revealed(m)) {
            let r = apply(base, true);
            log!("world: map fog came back; reveal again -> {r:?}");
        }
    });
}

static BASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// On unload the fog goes back as it was, like every other toggle.
pub fn shutdown() {
    let base = BASE.load(Ordering::Relaxed);
    if ON.swap(false, Ordering::Relaxed) && base != 0 {
        crate::scriptthread::call(move || apply(base, false));
    }
}

const REGION_VISITED: u32 = 0x0F4A_0603;

/// Marks every named region (dados\regions.txt) visited: the "Region visited" stat the game sets when you
/// first go into a region. This one changes the save when the game saves.
pub fn visit_all_regions() -> String {
    let names: Vec<String> = crate::props::data_text("regions.txt")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("region_"))
        .map(String::from)
        .collect();
    if names.is_empty() {
        return tr("regions.txt is missing from the data folder").into();
    }
    let owner = crate::garage::joaat("story000");
    let total = names.len();
    let r = crate::scriptthread::call(move || {
        let (mut already, mut now, mut refused) = (0, 0, Vec::new());
        for n in &names {
            match crate::p1::stat_set_bool(REGION_VISITED, crate::garage::joaat(n), owner, true) {
                (Some(true), _, _) => already += 1,
                (_, _, Some(true)) => now += 1,
                (b, w, a) => refused.push(format!("{n} {b:?}/{w}/{a:?}")),
            }
        }
        (already, now, refused)
    });
    let Some((already, now, refused)) = r else { return tr("Action unavailable").into() };
    log!("world: regions visited: {already} already, {now} now, refused {}: {}", refused.len(), refused.join(", "));
    if now + already == 0 {
        return tr("The game refused the regions (see log)").into();
    }
    tr("Regions visited: {n} of {total}").replacen("{n}", &(already + now).to_string(), 1).replacen("{total}", &total.to_string(), 1)
}

// Scenarios: the names in dados\scenarios.tsv (hash, tab, name), played where you stand.
const TASK_START_SCENARIO_IN_PLACE_HASH: u64 = crate::gd::TASK_START_SCENARIO_IN_PLACE_HASH;
pub const SCENARIOS: usize = 4;

fn parse_scenario(line: &str) -> Option<(u32, String)> {
    let (hash, name) = line.split_once('\t')?;
    let name = name.trim();
    if name.is_empty() || name.len() > 120 || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return None;
    }
    let hash = u32::from_str_radix(hash.trim().trim_start_matches("0x"), 16).ok()?;
    (hash != 0).then(|| (hash, name.to_owned()))
}

fn scenarios() -> &'static [(u32, String)] {
    static LIST: std::sync::OnceLock<Vec<(u32, String)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| crate::props::data_text("scenarios.tsv").unwrap_or_default().lines().filter_map(parse_scenario).take(SCENARIOS).collect())
}

pub fn scenario_count() -> usize {
    scenarios().len()
}

pub fn scenario_label(i: usize) -> String {
    scenarios().get(i).map_or_else(|| tr("Action unavailable").into(), |(_, name)| format!("{}: {name}", tr("Scenario")))
}

pub fn scenario_start(i: usize) -> String {
    let Some((hash, name)) = scenarios().get(i).cloned() else { return tr("Action unavailable").into() };
    let ok = crate::scriptthread::call(move || {
        let p = native(crate::scriptthread::PLAYER_PED_ID, &[])?;
        native(TASK_START_SCENARIO_IN_PLACE_HASH, &[p[0], p[1], u64::from(hash), 0, 1, 0, u64::from(1.0f32.to_bits()), 0])
    })
    .flatten()
    .is_some();
    log!("world: scenario {name} ({hash:08x}) requested: {ok}");
    if ok { tr("Scenario started: again from the menu, or Stop the scenario").into() } else { tr("Action unavailable").into() }
}

pub fn scenario_stop() -> String {
    let ok = crate::scriptthread::call(|| {
        let p = native(crate::scriptthread::PLAYER_PED_ID, &[])?;
        native(crate::gd::CLEAR_PED_TASKS, &[p[0], p[1], 1, 0])
    })
    .flatten()
    .is_some();
    if ok { tr("Scenario stopped").into() } else { tr("Action unavailable").into() }
}

pub fn english() -> Vec<&'static str> {
    vec!["Reveal the whole map", "Scenario"]
}

#[cfg(test)]
mod tests {
    #[test]
    fn scenario_lines() {
        assert_eq!(super::parse_scenario("0CD5A298\tdps_stand"), Some((0x0CD5_A298, "dps_stand".into())));
        assert!(super::parse_scenario("0\tx").is_none());
        assert!(super::parse_scenario("1234\tbad name").is_none());
    }
}
