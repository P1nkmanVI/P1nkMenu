// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

#![allow(dead_code)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

pub static KEY_FP: AtomicU16 = AtomicU16::new(0x74);
pub static PAD_FP: AtomicU32 = AtomicU32::new(0);
pub static PAD_ACT: AtomicU32 = AtomicU32::new(PAD_RB | PAD_DPAD_UP);
pub static PAD_OPEN: AtomicU32 = AtomicU32::new(PAD_RB | PAD_DPAD_LEFT);

fn pad_used(_: u32) -> bool {
    false
}

pub const OPEN_CHOICES: [(u32, &str, &str); 5] = [
    (PAD_RB | PAD_DPAD_LEFT, "RB", "D-pad left"),
    (PAD_LB | PAD_DPAD_LEFT, "LB", "D-pad left"),
    (PAD_LB | PAD_RB, "LB", "RB"),
    (PAD_L3 | PAD_R3, "L3", "R3"),
    (PAD_BACK | PAD_START, "Back", "Start"),
];

pub fn open_choice() -> usize {
    OPEN_CHOICES.iter().position(|c| c.0 == PAD_OPEN.load(Ordering::Relaxed)).unwrap_or(0)
}

pub fn open_label(k: usize) -> String {
    let (_, a, b) = OPEN_CHOICES[k];
    combo(a, b)
}

pub fn open_free(mask: u32) -> bool {
    mask != PAD_FP.load(Ordering::Relaxed) && mask != PAD_ACT.load(Ordering::Relaxed) && !pad_used(mask)
}

pub fn step_open(fwd: bool) -> String {
    let n = OPEN_CHOICES.len();
    let mut k = open_choice();
    for _ in 0..n {
        k = (k + if fwd { 1 } else { n - 1 }) % n;
        if open_free(OPEN_CHOICES[k].0) {
            break;
        }
    }
    PAD_OPEN.store(OPEN_CHOICES[k].0, Ordering::Relaxed);
    open_label(k)
}

pub const PAD_CHOICES: [(u32, &str, &str); 7] = [
    (0, "Off", ""),
    (PAD_RB | PAD_DPAD_UP, "RB", "D-pad up"),
    (PAD_LB | PAD_DPAD_DOWN, "LB", "D-pad down"),
    (PAD_RB | PAD_DPAD_DOWN, "RB", "D-pad down"),
    (PAD_L3 | PAD_DPAD_DOWN, "L3", "D-pad down"),
    (PAD_R3 | PAD_DPAD_DOWN, "R3", "D-pad down"),
    (PAD_LB | PAD_RB, "LB", "RB"),
];

fn choice(m: &AtomicU32) -> usize {
    let m = m.load(Ordering::Relaxed);
    PAD_CHOICES.iter().position(|c| c.0 == m).unwrap_or(0)
}

pub fn pad_choice() -> usize {
    choice(&PAD_FP)
}

fn step(m: &AtomicU32, other: &AtomicU32, fwd: bool) -> String {
    let n = PAD_CHOICES.len();
    let mut k = choice(m);
    loop {
        k = (k + if fwd { 1 } else { n - 1 }) % n;
        if k == 0 || PAD_CHOICES[k].0 != other.load(Ordering::Relaxed) && PAD_CHOICES[k].0 != PAD_OPEN.load(Ordering::Relaxed) && !pad_used(PAD_CHOICES[k].0) {
            break;
        }
    }
    m.store(PAD_CHOICES[k].0, Ordering::Relaxed);
    pad_label(k)
}

pub fn step_pad(fwd: bool) -> String {
    step(&PAD_FP, &PAD_ACT, fwd)
}

pub fn pad_label(k: usize) -> String {
    let (_, a, b) = PAD_CHOICES[k];
    if b.is_empty() { crate::lang::tr(a).to_string() } else { combo(a, b) }
}

pub const PAD_DPAD_UP: u32 = 0x0001;
pub const PAD_DPAD_DOWN: u32 = 0x0002;
pub const PAD_DPAD_LEFT: u32 = 0x0004;
pub const PAD_DPAD_RIGHT: u32 = 0x0008;
pub const PAD_START: u32 = 0x0010;
pub const PAD_BACK: u32 = 0x0020;
pub const PAD_L3: u32 = 0x0040;
pub const PAD_R3: u32 = 0x0080;
pub const PAD_LB: u32 = 0x0100;
pub const PAD_RB: u32 = 0x0200;
pub const PAD_A: u32 = 0x1000;
pub const PAD_B: u32 = 0x2000;
pub const PAD_X: u32 = 0x4000;
pub const PAD_Y: u32 = 0x8000;
pub const PAD_LT: u32 = 0x1_0000;
pub const PAD_RT: u32 = 0x2_0000;

pub const TRIGGER_ON: u8 = 60;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Gamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    gamepad: Gamepad,
}

type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;

fn xinput() -> Option<GetState> {
    static FOUND: OnceLock<Option<GetState>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            let name: Vec<u16> = dll.encode_utf16().chain(std::iter::once(0)).collect();
            let lib = unsafe { LoadLibraryW(name.as_ptr()) };
            if lib.is_null() {
                continue;
            }
            let proc = unsafe { GetProcAddress(lib, c"XInputGetState".as_ptr() as *const u8) };
            if let Some(p) = proc {
                return Some(unsafe { std::mem::transmute::<_, GetState>(p) });
            }
        }
        None
    })
}

pub(crate) fn pad_held(mask: u32) -> bool {
    mask != 0 && pad_buttons() & mask == mask
}

pub fn pad_buttons() -> u32 {
    let mut all = crate::dualsense::buttons_held();
    let ps = all;
    let Some(get) = xinput() else {
        if ps != 0 {
            note_input(INPUT_PS);
        }
        return all;
    };
    for slot in 0..4 {
        let mut st = State::default();
        if unsafe { get(slot, &mut st) } != 0 {
            continue;
        }
        let mut down = u32::from(st.gamepad.buttons);
        if st.gamepad.left_trigger > TRIGGER_ON {
            down |= PAD_LT;
        }
        if st.gamepad.right_trigger > TRIGGER_ON {
            down |= PAD_RT;
        }
        all |= down;
    }
    // P1nkMenu: the controller read straight (PlayStation) wins over XInput, which Steam may feed from the same controller.
    if ps != 0 {
        note_input(INPUT_PS);
    } else if all != 0 {
        note_input(INPUT_XBOX);
    }
    all
}

static STICK: AtomicU32 = AtomicU32::new(0);

pub fn pad_stick() -> u32 {
    let Some(get) = xinput() else { return 0 };
    let before = STICK.load(Ordering::Relaxed);
    let (on, off) = (16_384, 10_922);
    let mut all = 0;
    for slot in 0..4 {
        let mut st = State::default();
        if unsafe { get(slot, &mut st) } != 0 {
            continue;
        }
        let side = |v: i32, plus: u32, minus: u32| {
            if v > on || before & plus != 0 && v > off {
                plus
            } else if v < -on || before & minus != 0 && v < -off {
                minus
            } else {
                0
            }
        };
        all |= side(i32::from(st.gamepad.thumb_lx), PAD_DPAD_RIGHT, PAD_DPAD_LEFT) | side(i32::from(st.gamepad.thumb_ly), PAD_DPAD_UP, PAD_DPAD_DOWN);
    }
    STICK.store(all, Ordering::Relaxed);
    all
}

pub fn pad_axes() -> (f32, f32, f32, f32) {
    let none = || crate::dualsense::axes().unwrap_or((0.0, 0.0, 0.0, 0.0));
    let Some(get) = xinput() else { return none() };
    let mut st = State::default();
    if (0..4).all(|slot| unsafe { get(slot, &mut st) } != 0) {
        return none();
    }
    let axis = |v: i16| if v.unsigned_abs() < 7849 { 0.0 } else { f32::from(v) / 32767.0 };
    let g = &st.gamepad;
    (axis(g.thumb_lx), axis(g.thumb_ly), f32::from(g.left_trigger) / 255.0, f32::from(g.right_trigger) / 255.0)
}

pub fn down() -> Option<&'static str> {
    let key = KEY_FP.load(Ordering::Relaxed);
    if key != 0 && !crate::menu::is_open() && crate::pressed(key) {
        return Some("key");
    }
    (!crate::padmenu::active() && pad_held(PAD_FP.load(Ordering::Relaxed))).then_some("controller")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_combo_cycles_and_skips_first_person() {
        PAD_OPEN.store(PAD_RB | PAD_DPAD_LEFT, Ordering::Relaxed);
        PAD_FP.store(PAD_LB | PAD_RB, Ordering::Relaxed);
        assert_eq!(open_choice(), 0);
        step_open(true);
        assert_eq!(PAD_OPEN.load(Ordering::Relaxed), PAD_LB | PAD_DPAD_LEFT);
        step_open(true);
        assert_eq!(PAD_OPEN.load(Ordering::Relaxed), PAD_L3 | PAD_R3, "LB + RB is first person's");
        assert_eq!(step_open(true), "Back + Start");
        step_open(true);
        assert_eq!(open_choice(), 0, "wraps to RB + D-pad left");
        PAD_OPEN.store(PAD_LB | PAD_RB, Ordering::Relaxed);
        PAD_FP.store(PAD_R3 | PAD_DPAD_DOWN, Ordering::Relaxed);
        step_pad(true);
        assert_eq!(PAD_FP.load(Ordering::Relaxed), 0);
        PAD_OPEN.store(PAD_RB | PAD_DPAD_LEFT, Ordering::Relaxed);
        PAD_FP.store(0, Ordering::Relaxed);
    }
}

// P1nkMenu: the controller combo that does what a prompt offers (act on a prompt), as the official build has it.
pub fn act_down() -> bool {
    !crate::padmenu::active() && pad_held(PAD_ACT.load(Ordering::Relaxed))
}

pub fn act_choice() -> usize {
    choice(&PAD_ACT)
}

pub fn step_act(fwd: bool) -> String {
    step(&PAD_ACT, &PAD_FP, fwd)
}

// P1nkMenu: which input the player uses, so the menu names its shortcuts the way that input does.
pub const INPUT_PC: u8 = 0;
pub const INPUT_PS: u8 = 1;
pub const INPUT_XBOX: u8 = 2;
static INPUT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(INPUT_PC);
static PAD_KIND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The input used last: keyboard (PC), a PlayStation controller or an Xbox controller.
pub fn input() -> u8 {
    INPUT.load(Ordering::Relaxed)
}

pub(crate) fn note_input(k: u8) {
    if k != INPUT_PC {
        PAD_KIND.store(k, Ordering::Relaxed);
    }
    let old = INPUT.swap(k, Ordering::Relaxed);
    if old != k {
        crate::log!("input: now {}", ["keyboard", "PlayStation controller", "Xbox controller"][usize::from(k.min(2))]);
    }
}

/// The controller the shortcuts are named for: the one used last, else a PlayStation one when it is connected.
pub fn pad_kind() -> u8 {
    match PAD_KIND.load(Ordering::Relaxed) {
        0 if crate::dualsense::connected() => INPUT_PS,
        0 => INPUT_XBOX,
        k => k,
    }
}

/// A button by its Xbox name ("RB", "A", "Back"...), named as the controller in use names it.
pub fn button(name: &str) -> String {
    if pad_kind() != INPUT_PS {
        return match name {
            n => n,
        }
        .into();
    }
    match name {
        "RB" => "R1",
        "LB" => "L1",
        "RT" => "R2",
        "LT" => "L2",
        "A" => "\u{2715}",
        "B" => "\u{25cb}",
        "X" => "\u{25a1}",
        "Y" => "\u{25b3}",
        "Back" => "Create",
        "Start" => "Options",
        n => n,
    }
    .into()
}

/// A combo as "R1 + D-pad left" (PlayStation) or "RB + D-pad left" (Xbox).
pub fn combo(a: &'static str, b: &'static str) -> String {
    let side = |n: &'static str| if n.starts_with("D-pad") { crate::lang::tr(n).to_string() } else { button(n) };
    format!("{} + {}", side(a), side(b))
}

/// A combo short enough for a key badge: "R1+\u{2191}" or "RB+\u{2191}".
pub fn short_combo(a: &str, b: &str) -> String {
    let side = |n: &str| match n {
        "D-pad up" => "\u{2191}".to_string(),
        "D-pad down" => "\u{2193}".to_string(),
        "D-pad left" => "\u{2190}".to_string(),
        "D-pad right" => "\u{2192}".to_string(),
        n => button(n),
    };
    format!("{}+{}", side(a), side(b))
}

/// The open combo and the act combo as badges ("" when the act combo is off).
pub fn badges() -> (String, String) {
    let (_, a, b) = OPEN_CHOICES[open_choice()];
    let open = short_combo(a, b);
    let act = match PAD_CHOICES[act_choice()] {
        (0, ..) => String::new(),
        (_, a, b) => short_combo(a, b),
    };
    (open, act)
}

/// Shortcuts are shown for a controller: one drives the menu or was the last input.
pub fn on_pad() -> bool {
    crate::padmenu::active() || input() != INPUT_PC
}

/// Replaces a whole-word button name ("X", "R1") in a shown text; never inside a longer word.
fn swap_word(s: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(from) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + from.len()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
        out.push_str(&rest[..at]);
        out.push_str(if word(before) || word(after) { from } else { to });
        rest = &rest[at + from.len()..];
    }
    out.push_str(rest);
    out
}

/// The word "Square" in every menu language (the game controller's button), as the translations write it.
const SQUARE_WORDS: [&str; 10] = ["Square", "Quadrado", "Cuadrado", "Carr\u{e9}", "Quadrato", "\u{41a}\u{432}\u{430}\u{434}\u{440}\u{430}\u{442}", "Kare", "\u{65b9}\u{5757}", "\u{65b9}\u{584a}", "\u{25a1}"];

/// A control text written with PlayStation names (X = cross, Square, R1, R2), as the controller in use names them.
pub fn ps_text(s: &str) -> String {
    let ps = pad_kind() == INPUT_PS;
    let mut t = swap_word(s, "X", if ps { "\u{2715}" } else { "A" });
    for w in SQUARE_WORDS {
        t = t.replace(w, if ps { "\u{25a1}" } else { "X" });
    }
    if !ps {
        t = swap_word(&swap_word(&t, "R1", "RB"), "R2", "RT");
    }
    t
}

/// A text written with Xbox names (X is the left face button), as the controller in use names them.
pub fn xbox_text(s: &str) -> String {
    if pad_kind() == INPUT_PS { swap_word(s, "X", "\u{25a1}") } else { s.to_string() }
}

#[cfg(test)]
mod input_tests {
    #[test]
    fn whole_words_only() {
        assert_eq!(super::swap_word("X fast, Xbox, R1 dives", "X", "A"), "A fast, Xbox, R1 dives");
        assert_eq!(super::swap_word("Q (controle: X) em", "X", "\u{25a1}"), "Q (controle: \u{25a1}) em");
        assert_eq!(super::swap_word("R12 R1", "R1", "RB"), "R12 RB");
    }
}

/// Tests: the device the footer draws.
#[cfg(test)]
pub fn test_input(k: u8) {
    INPUT.store(k, Ordering::Relaxed);
}
