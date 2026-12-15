// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

static PATH: OnceLock<PathBuf> = OnceLock::new();
static DEV: OnceLock<bool> = OnceLock::new();

const RELEASE_CAP: u64 = 1 << 20;

pub fn dev() -> bool {
    *DEV.get().unwrap_or(&false)
}

pub fn init(dir: PathBuf) {
    let _ = DEV.set(dir.join("worldsmith.dev").exists());
    let path = dir.join("worldsmith.log");
    if !dev() && std::fs::metadata(&path).is_ok_and(|m| m.len() > RELEASE_CAP) {
        let _ = std::fs::remove_file(&path);
    }
    let _ = PATH.set(path);
}

fn worth_keeping(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    // P1nkMenu: controller and input lines are few (one per menu open or input change) and say what the controller did.
    if t.starts_with("pad:") || t.starts_with("input:") || t.starts_with("loadout:") || t.starts_with("saveguard:") || t.starts_with("owned:") || t.starts_with("sandbox:") || t.starts_with("heat:") || t.starts_with("wanted:") || t.starts_with("speed:") || t.starts_with("water:") || t.starts_with("p1: explosive") || ["osk:", "hulk:", "modgun:", "bombers:", "invasion:", "powers:", "menu:", "spawn:"].iter().any(|p| t.starts_with(p)) {
        return true;
    }
    ["error", "fail", "could not", "cannot", "refused", "panic", "timeout", "not found", "unsupported", "unknown build", "game build"].iter().any(|w| t.contains(w))
}

pub fn beside(name: &str) -> Option<PathBuf> {
    Some(PATH.get()?.with_file_name(name))
}

pub fn line(text: &str) {
    let Some(path) = PATH.get() else { return };
    if !dev() && (!worth_keeping(text) || std::fs::metadata(path).is_ok_and(|m| m.len() > RELEASE_CAP)) {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let _ = writeln!(f, "[{secs:.3}] {text}");
    }
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(&format!($($t)*)) };
}
