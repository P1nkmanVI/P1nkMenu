// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// P1nkMenu: walk on water. On foot over water, nine invisible 5 x 5 m level-design blocks lie in a 3 x 3 grid around
// you at the calm water level. Only blocks you are not standing on are moved (moving the one underfoot throws you
// forward), and if you sink through you are put back on the surface. Switched off, the blocks wait 50 m under you.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::scriptthread::{PLAYER_PED_ID, handle_of, native, v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub static ON: AtomicBool = AtomicBool::new(false);
const CELL: f32 = 4.5;
const TOP: f32 = 0.5;
const ABOVE_FEET: f32 = 1.0;
const PARK: f32 = 50.0;
const BLOCKS: usize = 9;

#[derive(Clone, Copy)]
struct Block {
    obj: u64,
    cx: i32,
    cy: i32,
    placed: bool,
}

static GRID: Mutex<Vec<Block>> = Mutex::new(Vec::new());
static RETRY_AT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn yes(r: Option<[u64; 4]>) -> bool {
    r.is_some_and(|r| r[0] & 0xff != 0)
}

fn cell(c: f32) -> i32 {
    (c / CELL + 0.5).floor() as i32
}

pub fn label() -> String {
    format!("{}: {}", tr("Walk on water"), if ON.load(Ordering::Relaxed) { tr("on") } else { tr("off") })
}

pub fn toggle(g: &Game) -> String {
    let on = !ON.fetch_xor(true, Ordering::Relaxed);
    if !on {
        park(g);
    }
    log!("water: walk on water {on}");
    label()
}

fn move_to(base: u64, obj: u64, at: [f32; 3]) {
    let h = handle_of(base, obj);
    let v = v3(at);
    native(crate::gd::SET_ENTITY_COORDS_NO_OFFSET, &[h[0], h[1], v[0], v[1], 0, 0, 0, f(0.0)]);
}

/// Every block out of the way, 50 m under you.
fn park(g: &Game) {
    let mut grid = GRID.lock().unwrap();
    let Some(p) = crate::game::player_ped(g).ok().and_then(crate::game::world_position) else { return };
    let objs: Vec<u64> = grid.iter_mut().filter(|b| b.placed).map(|b| {
        b.placed = false;
        b.obj
    }).collect();
    drop(grid);
    if objs.is_empty() {
        return;
    }
    let base = g.base;
    crate::scriptthread::call(move || {
        for o in objs {
            move_to(base, o, [p[0], p[1], p[2] - PARK]);
        }
    });
}

/// One missing block per tick (each spawn waits for the game); after a refusal, again in 30 s.
fn spawn_missing(g: &Game, p: [f32; 3]) {
    if GRID.lock().unwrap().len() >= BLOCKS || now_ms() < RETRY_AT.load(Ordering::Relaxed) {
        return;
    }
    let Some(model) = crate::spawn::model_by_hash(g, crate::gd::CODE_BLOCK_5X5) else {
        log!("water: the block model is not known; trying again in 30 s");
        RETRY_AT.store(now_ms() + 30_000, Ordering::Relaxed);
        return;
    };
    let Some(obj) = crate::spawn::spawn_model(g, model, [p[0], p[1], p[2] - PARK], [1.0, 0.0]) else {
        log!("water: the game refused a block; trying again in 30 s");
        RETRY_AT.store(now_ms() + 30_000, Ordering::Relaxed);
        return;
    };
    let base = g.base;
    crate::scriptthread::call(move || {
        let h = handle_of(base, obj);
        native(crate::gd::FREEZE_ENTITY_POSITION, &[h[0], h[1], 1]);
        native(crate::gd::SET_ENTITY_VISIBLE, &[h[0], h[1], 0]);
    });
    GRID.lock().unwrap().push(Block { obj, cx: 0, cy: 0, placed: false });
}

/// Worker tick (every 50 ms).
pub fn tick(g: &Game) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(p) = crate::game::player_ped(g).ok().and_then(crate::game::world_position) else { return };
    let probe = crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])?;
        if yes(native(crate::gd::IS_PED_IN_ANY_VEHICLE, &[me[0], me[1], 0])) {
            return Some(None);
        }
        let mut out = [0u64; 2];
        let v = v3(p);
        let found = yes(native(crate::gd::GET_WATER_HEIGHT_NO_WAVES, &[v[0], v[1], out.as_mut_ptr() as u64]));
        let h = f32::from_bits(out[0] as u32);
        Some((found && h.is_finite()).then_some(h))
    })
    .flatten();
    let Some(level) = probe.flatten().filter(|&h| p[2] > h - 2.0 && p[2] < h + 3.0 + ABOVE_FEET) else {
        park(g);
        return;
    };
    spawn_missing(g, p);
    let (px, py) = (cell(p[0]), cell(p[1]));
    let mut grid = GRID.lock().unwrap();
    let mut moves: Vec<(u64, [f32; 3])> = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (px + dx, py + dy);
            if grid.iter().any(|b| b.placed && b.cx == cx && b.cy == cy) {
                continue;
            }
            if let Some(b) = grid.iter_mut().find(|b| !(b.placed && (b.cx - px).abs() <= 1 && (b.cy - py).abs() <= 1)) {
                *b = Block { obj: b.obj, cx, cy, placed: true };
                moves.push((b.obj, [cx as f32 * CELL, cy as f32 * CELL, level - TOP]));
            }
        }
    }
    drop(grid);
    let base = g.base;
    crate::scriptthread::call(move || {
        for (o, at) in moves {
            move_to(base, o, at);
        }
        let me = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])?;
        let sunk = yes(native(crate::gd::IS_ENTITY_IN_WATER, &me)) && p[2] - ABOVE_FEET < level - 0.8;
        if sunk || yes(native(crate::gd::IS_PED_SWIMMING, &me)) {
            let v = v3([p[0], p[1], level + ABOVE_FEET + 0.05]);
            native(crate::gd::SET_ENTITY_COORDS_NO_OFFSET, &[me[0], me[1], v[0], v[1], 0, 0, 0, f(0.0)]);
        }
        Some(())
    });
}

pub fn remove() {
    ON.store(false, Ordering::Relaxed);
}

#[cfg(test)]
pub fn english() -> Vec<&'static str> {
    vec!["Walk on water", "Explosive landing"]
}
