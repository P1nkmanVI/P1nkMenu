// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: the save guard. A story save made while you play someone else (a person or an animal) has no lead in it,
// and loads as the other lead. The game's only free-roam autosave goes through one script command; while you are in
// another body it is answered "done" and remembered, and made once you are back to yourself. If the game itself puts
// you back (a mission start, a load), the held autosave is dropped, as the game saves again on its own.

use crate::log;
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

const AUTOSAVE: u64 = crate::gd::_AUTOSAVE_FREE_ROAM;
const EXPECT: u64 = u64::from_le_bytes(crate::gd::AUTOSAVE_HANDLER_CODE);
/// The handler's first instructions (push rsi; push rdi; sub rsp, 0x28), moved to the stub.
const STOLEN: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28];

static AT: AtomicU64 = AtomicU64::new(0);
static HOLD: AtomicBool = AtomicBool::new(false);
static PENDING: AtomicBool = AtomicBool::new(false);
static HELD: AtomicU32 = AtomicU32::new(0);
static SAID: AtomicBool = AtomicBool::new(false);

/// Called by the game's script thread at the start of the autosave command: 1 holds it.
extern "system" fn on_autosave(_ctx: u64) -> u64 {
    if HOLD.load(Ordering::SeqCst) {
        PENDING.store(true, Ordering::SeqCst);
        HELD.fetch_add(1, Ordering::SeqCst);
        1
    } else {
        0
    }
}

fn stub(back: u64) -> Vec<u8> {
    let mut c = vec![0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53];
    c.extend([0x48, 0x83, 0xec, 0x28]);
    c.extend([0x48, 0xb8]);
    c.extend((on_autosave as extern "system" fn(u64) -> u64 as usize as u64).to_le_bytes());
    c.extend([0xff, 0xd0]);
    c.extend([0x48, 0x83, 0xc4, 0x28]);
    c.extend([0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59]);
    c.extend([0x84, 0xc0]);
    // jz to the game's own path, past the held path (4 + 7 + 1 bytes)
    c.extend([0x74, 12]);
    // held: *ctx.ret = 1 ("done"); return
    c.extend([0x48, 0x8b, 0x41, 0x08]);
    c.extend([0x48, 0xc7, 0x00, 0x01, 0x00, 0x00, 0x00]);
    c.push(0xc3);
    c.extend(STOLEN);
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(back.to_le_bytes());
    c
}

pub fn install() {
    let Some(site) = crate::scriptthread::handler(AUTOSAVE) else { return log!("saveguard: the autosave command is not bound; off") };
    if crate::vmhook::patch(site, EXPECT, stub, 1) {
        AT.store(site, Ordering::SeqCst);
        log!("saveguard: on (the free-roam autosave waits while you are in another body)");
    } else {
        log!("saveguard: could not hook the autosave; off");
    }
}

pub fn remove() {
    HOLD.store(false, Ordering::SeqCst);
    let site = AT.swap(0, Ordering::SeqCst);
    if site != 0 {
        unsafe { crate::vmhook::store_code(site, EXPECT) };
    }
}

pub fn active() -> bool {
    AT.load(Ordering::SeqCst) != 0
}

/// Each frame on the script thread: hold while you are in a body that is not your own; make or drop a held autosave.
pub fn frame() {
    if !active() {
        return;
    }
    let own = crate::swap::original();
    let me = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]);
    let hold = own.is_some_and(|o| me.is_some_and(|m| m != o));
    HOLD.store(hold, Ordering::SeqCst);
    if hold {
        if PENDING.load(Ordering::SeqCst) && !SAID.swap(true, Ordering::SeqCst) {
            log!("saveguard: the game wanted to autosave while you are someone else; it waits until you are back");
        }
        return;
    }
    SAID.store(false, Ordering::SeqCst);
    if PENDING.swap(false, Ordering::SeqCst) {
        if own.is_none() {
            native(AUTOSAVE, &[]);
            log!("saveguard: back to yourself; the held autosave made now ({} held)", HELD.swap(0, Ordering::SeqCst));
        } else {
            HELD.store(0, Ordering::SeqCst);
            log!("saveguard: the game put you back itself; the held autosave dropped (the game saves again on its own)");
        }
    }
}

/// For the menu: true while an autosave waits.
pub fn waiting() -> bool {
    PENDING.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    #[test]
    fn stub_jumps_past_the_held_path() {
        let c = super::stub(0x1122_3344_5566_7788);
        let jz = c.windows(2).position(|w| w == [0x74, 12]).unwrap();
        assert_eq!(&c[jz + 2 + 12..jz + 2 + 12 + 6], &super::STOLEN);
        assert_eq!(c[jz + 2 + 11], 0xc3);
        assert_eq!(&c[c.len() - 8..], &0x1122_3344_5566_7788u64.to_le_bytes());
    }
}
