// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: the police heat (the red stars under the minimap and the profile icons) after the wanted stars are gone.
// No script command ends it on this build; it lives in police records in the game's heap. A record holds a heat tier
// (one of the six criminal-status tiers) followed by a tag; setting the tier to 0 ends the heat at once ("Heat cleared").
// The records have no fixed address, so private writable memory below 8 GB is searched for the tier + tag pair, each
// candidate checked as a whole record, and every write is a compare-and-swap of the value just read, so memory the
// game has reused is never written. Records found are kept for the next clear.

use crate::log;
use crate::mem::read_bytes;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

const TIERS: [u32; 6] = [0xDCE6_E966, 0xB846_A9F9, 0x7989_9614, 0x622E_EB4E, 0x5D81_EFFB, 0x9326_A70C];
const TAG: u32 = crate::gd::HEAT_TIER_TAG as u32;
const PAIR: usize = crate::gd::HEAT_RECORD_PAIR as usize;
const TIER: usize = crate::gd::HEAT_RECORD_TIER as usize;
const SIZE: usize = crate::gd::HEAT_RECORD_SIZE as usize;
const FROM: u64 = 0x1_0000;
const TO: u64 = 0x2_0000_0000;
const CHUNK: usize = 1 << 20;

static KNOWN: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn tier_of(v: u32) -> usize {
    TIERS.iter().position(|&t| t == v).map_or(0, |i| i + 1)
}

fn u32_at(b: &[u8], k: usize) -> u32 {
    u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]])
}

/// The record's heat tier (1..6) if `b` (SIZE bytes) is a police record.
fn record(b: &[u8]) -> Option<usize> {
    if b.len() < SIZE || TAG == 0 {
        return None;
    }
    let (h0, h1, p0, p1) = (u32_at(b, 0), u32_at(b, 4), u32_at(b, PAIR), u32_at(b, PAIR + 4));
    let ok = h1 == 1 && (1..=255).contains(&h0) && p1 != 0 && p1 <= p0 && p0 <= 255 && u32_at(b, TIER + 4) == TAG;
    let t = tier_of(u32_at(b, TIER));
    (ok && t > 0).then_some(t)
}

fn find() -> Vec<u64> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS, PAGE_READWRITE, VirtualQuery};
    let t = std::time::Instant::now();
    let (mut out, mut at, mut seen) = (Vec::new(), FROM, 0u64);
    while at < TO && out.len() < 32 {
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let (base, size) = (m.BaseAddress as u64, m.RegionSize as u64);
        let rw = m.Protect & (PAGE_READWRITE | PAGE_EXECUTE_READWRITE) != 0 && m.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0;
        if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE && rw {
            let mut p = base;
            while p < base + size && p < TO {
                let len = (base + size - p).min(CHUNK as u64) as usize;
                if let Some(b) = read_bytes(p, len) {
                    seen += len as u64;
                    for k in (0..len.saturating_sub(8)).step_by(8) {
                        if u32_at(&b, k + 4) == TAG && tier_of(u32_at(&b, k)) > 0 && p + k as u64 >= FROM + TIER as u64 {
                            let r = p + k as u64 - TIER as u64;
                            if !out.contains(&r) && read_bytes(r, SIZE).as_deref().and_then(record).is_some() {
                                out.push(r);
                            }
                        }
                    }
                }
                p += len as u64;
            }
        }
        at = base + size.max(0x1000);
    }
    log!("heat: searched {} MB in {} ms: {} police record(s)", seen >> 20, t.elapsed().as_millis(), out.len());
    out
}

/// Sets the tier of the record at `r` to 0 if it still is a record with that tier.
fn clear_one(r: u64) -> Option<usize> {
    let b = read_bytes(r, SIZE)?;
    let t = record(&b)?;
    let want = u32_at(&b, TIER);
    let cell = unsafe { AtomicU32::from_ptr((r + TIER as u64) as *mut u32) };
    cell.compare_exchange(want, 0, Ordering::SeqCst, Ordering::SeqCst).ok().map(|_| t)
}

/// Ends the heat: known records first, then any the search finds. (records cleared, highest heat level among them).
pub fn clear() -> (usize, usize) {
    if TAG == 0 || TIER == 0 {
        return (0, 0);
    }
    let mut known = KNOWN.lock().unwrap();
    let mut list: Vec<u64> = known.clone();
    for r in find() {
        if !list.contains(&r) {
            list.push(r);
        }
    }
    let (mut n, mut top) = (0, 0);
    for &r in &list {
        if let Some(t) = clear_one(r) {
            n += 1;
            top = top.max(t);
        }
    }
    list.retain(|&r| read_bytes(r, SIZE).is_some());
    *known = list;
    log!("heat: {n} record(s) cleared (highest heat level {top})");
    (n, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(tier: u32) -> Vec<u8> {
        let mut b = vec![0u8; SIZE];
        b[0..4].copy_from_slice(&1u32.to_le_bytes());
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[PAIR..PAIR + 4].copy_from_slice(&6u32.to_le_bytes());
        b[PAIR + 4..PAIR + 8].copy_from_slice(&6u32.to_le_bytes());
        b[TIER..TIER + 4].copy_from_slice(&tier.to_le_bytes());
        b[TIER + 4..TIER + 8].copy_from_slice(&TAG.to_le_bytes());
        b
    }

    #[test]
    fn record_check() {
        if TAG == 0 {
            return;
        }
        assert_eq!(record(&rec(TIERS[2])), Some(3));
        assert_eq!(record(&rec(0x1234_5678)), None);
        let mut b = rec(TIERS[0]);
        b[4] = 2;
        assert_eq!(record(&b), None);
    }
}
