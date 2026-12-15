// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//! P1nkMenu: the quick menu. Up to ten menu rows the player picks (Q on the keyboard, Square / X on the
//! controller), opened straight from the game with one key or a controller combo. The rows are the menu's own
//! item ids (an action, a section or a value), so a quick row does exactly what the full menu row does.

use crate::hotkey::{PAD_DPAD_RIGHT, PAD_L3, PAD_LB, PAD_R3, PAD_RB};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

pub const MAX: usize = 10;
static ITEMS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// The key that opens the quick menu from the game (0: none). F6 by default, as the official build.
pub static KEY: AtomicU16 = AtomicU16::new(0x75);
/// Buttons held together that open it (0: none). R1 + D-pad right by default.
pub static PAD: AtomicU32 = AtomicU32::new(PAD_RB | PAD_DPAD_RIGHT);

/// F-keys Left / Right steps through (0 is Off). Taken keys are skipped by the menu.
pub const KEYS: [u16; 8] = [0, 0x74, 0x75, 0x76, 0x78, 0x79, 0x7a, 0x7b];
pub const PADS: [(u32, &str, &str); 5] = [
    (0, "Off", ""),
    (PAD_RB | PAD_DPAD_RIGHT, "RB", "D-pad right"),
    (PAD_LB | PAD_DPAD_RIGHT, "LB", "D-pad right"),
    (PAD_L3 | PAD_DPAD_RIGHT, "L3", "D-pad right"),
    (PAD_R3 | PAD_DPAD_RIGHT, "R3", "D-pad right"),
];

pub fn items() -> Vec<usize> {
    ITEMS.lock().unwrap().clone()
}

pub fn has(id: usize) -> bool {
    ITEMS.lock().unwrap().contains(&id)
}

/// Adds the row or takes it off: Some(true) added, Some(false) taken off, None when the list is full.
pub fn toggle(id: usize) -> Option<bool> {
    let mut l = ITEMS.lock().unwrap();
    if let Some(k) = l.iter().position(|&i| i == id) {
        l.remove(k);
        return Some(false);
    }
    if l.len() >= MAX {
        return None;
    }
    l.push(id);
    Some(true)
}

pub fn clear() {
    ITEMS.lock().unwrap().clear();
}

pub fn count() -> usize {
    ITEMS.lock().unwrap().len()
}

pub fn pad_choice() -> usize {
    PADS.iter().position(|p| p.0 == PAD.load(Ordering::Relaxed)).unwrap_or(0)
}

pub fn pad_label() -> String {
    let (_, a, b) = PADS[pad_choice()];
    if b.is_empty() { crate::lang::tr(a).into() } else { crate::hotkey::combo(a, b) }
}

/// Next or previous combo, skipping the ones the menu's open combo already uses.
pub fn step_pad(fwd: bool) -> String {
    let n = PADS.len();
    let mut k = pad_choice();
    for _ in 0..n {
        k = (k + if fwd { 1 } else { n - 1 }) % n;
        if PADS[k].0 == 0 || PADS[k].0 != crate::hotkey::PAD_OPEN.load(Ordering::Relaxed) {
            break;
        }
    }
    PAD.store(PADS[k].0, Ordering::Relaxed);
    pad_label()
}

pub fn to_settings() -> String {
    let l: Vec<String> = items().iter().map(usize::to_string).collect();
    format!("quick_menu={}\nquick_key={:x}\nquick_pad={:x}\n", l.join(","), KEY.load(Ordering::Relaxed), PAD.load(Ordering::Relaxed))
}

pub fn parse_items(v: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for i in v.split(',').filter_map(|s| s.trim().parse::<usize>().ok()) {
        if !out.contains(&i) && out.len() < MAX {
            out.push(i);
        }
    }
    out
}

pub fn from_settings(list: Option<&str>, key: Option<&str>, pad: Option<&str>) {
    if let Some(v) = list {
        *ITEMS.lock().unwrap() = parse_items(v);
    }
    if let Some(k) = key.and_then(|v| u16::from_str_radix(v, 16).ok()).filter(|&k| k == 0 || crate::menu::bindable(k)) {
        KEY.store(k, Ordering::Relaxed);
    }
    if let Some(p) = pad.and_then(|v| u32::from_str_radix(v, 16).ok()).filter(|p| PADS.iter().any(|c| c.0 == *p)) {
        PAD.store(p, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_unique_and_capped() {
        assert_eq!(parse_items("29, 51,29,x,23"), vec![29, 51, 23]);
        assert_eq!(parse_items(&(0..20).map(|i| i.to_string()).collect::<Vec<_>>().join(",")).len(), MAX);
    }

    #[test]
    fn combos_never_hold_the_open_combo_by_default() {
        assert_ne!(PADS[1].0, crate::hotkey::OPEN_CHOICES[0].0);
        assert_eq!(PADS[1].0, 0x208);
    }
}
