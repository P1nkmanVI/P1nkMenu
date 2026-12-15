// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//! P1nkMenu look (15/12/2026): one opaque column of 424 × 562 at 1080p, a header with the P1 mark, the page's picture
//! and a counter, rounded rows, a hint box and a footer that draws the buttons of the last device used. This module
//! has no game or navigation state: menu.rs fills a [`Page`] and this draws it.

use super::{Tail, wide};
use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;

/// Rows of a list page.
pub(super) const ROWS: usize = 12;
/// Results of a search typed on the keyboard.
pub(super) const SEARCH_ROWS: usize = 10;
/// Results under the on-screen keyboard.
pub(super) const KEYBOARD_ROWS: usize = 2;

const WIDTH: f32 = 424.0;
const HEIGHT: f32 = 562.0;
const RADIUS: f32 = 18.0;

const PANEL: u32 = 0x1B1B1E;
const DEEP: u32 = 0x111113;
const ROW: u32 = 0x242427;
const KEY: u32 = 0x29292D;
const SELECT: u32 = 0xFF147E;
const ON_SELECT: u32 = 0x100810;
const WHITE: u32 = 0xFFFFFF;
const SECOND: u32 = 0xBCBCC4;
const PINK: u32 = 0xFF107E;
const ACCENT: u32 = 0xFF559F;
const OFF: u32 = 0x606068;
const LINE: u32 = 0x414147;

const ART: &[u8] = include_bytes!("p1nk_art.bin");

/// A button or key of the footer, drawn from the art.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Key {
    /// A controller button: "Xbox/A", "PlayStation/Cruz"...
    Pad(String),
    /// Two controller images in one place (the D-pad's up and down).
    Both(String, String),
    /// A keyboard arrow: "Seta-Cima"...
    Arrow(&'static str),
    /// A keyboard key with its name written in the key.
    Cap(String),
    Plus,
    Slash,
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub keys: Vec<Key>,
    pub word: String,
}

pub(super) enum Layout {
    List,
    /// A search: the field on top, then the on-screen keyboard (controller) and the results.
    Search { keyboard: bool },
    /// A typed value or name: the field on top, then the on-screen keyboard or the OK / Cancel rows.
    Entry { keyboard: bool },
}

/// The on-screen keyboard: four rows of ten keys and the Space / Delete / OK row; `at` is the key in focus.
pub(super) struct Keyboard {
    pub keys: Vec<Vec<String>>,
    pub commands: [String; 3],
    pub at: (usize, usize),
}

pub(super) struct Row {
    pub label: String,
    pub tail: Tail,
    pub selected: bool,
    pub alert: bool,
    pub marks: String,
    /// Upstream car marks: 1 bodies, 2 designed looks, 4 own body, 8 unique parts.
    pub dots: u8,
    /// The section icon of a main menu row.
    pub icon: Option<&'static str>,
    /// Something inside this section is on.
    pub lit: bool,
}

impl Row {
    pub(super) fn new(label: String, tail: Tail, selected: bool) -> Self {
        Row { label, tail, selected, alert: false, marks: String::new(), dots: 0, icon: None, lit: false }
    }
}

pub(super) struct Sidebar {
    pub tabs: Vec<(String, &'static str, bool)>,
    pub selected: usize,
    pub focus: bool,
    pub above: String,
    pub ps: bool,
}

pub(super) struct Page {
    pub sidebar: Option<Sidebar>,
    pub title: String,
    /// The level above, written in capitals over the title.
    pub category: String,
    /// The picture on the right of the header (a name of the art).
    pub art: &'static str,
    pub rows: Vec<Row>,
    pub counter: Option<(usize, usize)>,
    pub total: usize,
    pub first: usize,
    pub visible: usize,
    pub hint: String,
    pub toast: Option<String>,
    pub footer: Vec<Vec<Item>>,
    pub layout: Layout,
    /// The typed text of a search or an entry.
    pub field: String,
    pub keyboard: Option<Keyboard>,
    /// "Results", over the results under the on-screen keyboard.
    pub results: String,
}

// ---------------------------------------------------------------- the art

struct Picture {
    color: bool,
    w: usize,
    h: usize,
    px: &'static [u8],
}

fn pictures() -> &'static HashMap<&'static str, Picture> {
    static ALL: OnceLock<HashMap<&'static str, Picture>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut map = HashMap::new();
        if ART.len() < 10 || &ART[..8] != b"P1NKART1" {
            return map;
        }
        let count = u16::from_le_bytes([ART[8], ART[9]]) as usize;
        let mut at = 10;
        for _ in 0..count {
            let Some(&n) = ART.get(at) else { break };
            let n = n as usize;
            let Ok(name) = std::str::from_utf8(&ART[at + 1..at + 1 + n]) else { break };
            at += 1 + n;
            let color = ART[at] == 0;
            let w = u16::from_le_bytes([ART[at + 1], ART[at + 2]]) as usize;
            let h = u16::from_le_bytes([ART[at + 3], ART[at + 4]]) as usize;
            at += 5;
            let size = w * h * if color { 4 } else { 1 };
            let Some(px) = ART.get(at..at + size) else { break };
            at += size;
            map.insert(name, Picture { color, w, h, px });
        }
        map
    })
}

/// A picture resampled to `w` × `h`: straight colour and alpha per pixel (alpha in the top byte). Kept for reuse.
fn scaled(name: &str, w: i32, h: i32) -> Option<Arc<Vec<u32>>> {
    static CACHE: Mutex<Option<HashMap<(String, i32, i32), Arc<Vec<u32>>>>> = Mutex::new(None);
    if w <= 0 || h <= 0 {
        return None;
    }
    let key = (name.to_string(), w, h);
    if let Some(p) = CACHE.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
        return Some(p.clone());
    }
    let p = pictures().get(name)?;
    let read = |x: usize, y: usize| -> [f32; 4] {
        if p.color {
            let i = (y * p.w + x) * 4;
            let a = f32::from(p.px[i + 3]) / 255.0;
            [f32::from(p.px[i]) * a, f32::from(p.px[i + 1]) * a, f32::from(p.px[i + 2]) * a, a]
        } else {
            let a = f32::from(p.px[y * p.w + x]) / 255.0;
            [255.0 * a, 255.0 * a, 255.0 * a, a]
        }
    };
    let (sx, sy) = (p.w as f32 / w as f32, p.h as f32 / h as f32);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            if sx >= 1.0 && sy >= 1.0 {
                // Smaller: the average of the source pixels the target pixel covers.
                let (x0, x1) = (x as f32 * sx, (x + 1) as f32 * sx);
                let (y0, y1) = (y as f32 * sy, (y + 1) as f32 * sy);
                let mut total = 0.0;
                let mut yy = y0.floor() as usize;
                while (yy as f32) < y1 && yy < p.h {
                    let wy = (y1.min(yy as f32 + 1.0) - y0.max(yy as f32)).max(0.0);
                    let mut xx = x0.floor() as usize;
                    while (xx as f32) < x1 && xx < p.w {
                        let wx = (x1.min(xx as f32 + 1.0) - x0.max(xx as f32)).max(0.0);
                        let c = read(xx, yy);
                        for k in 0..4 {
                            acc[k] += c[k] * wx * wy;
                        }
                        total += wx * wy;
                        xx += 1;
                    }
                    yy += 1;
                }
                if total > 0.0 {
                    acc = acc.map(|v| v / total);
                }
            } else {
                // Larger: bilinear.
                let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (p.w - 1) as f32);
                let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (p.h - 1) as f32);
                let (ix, iy) = (fx as usize, fy as usize);
                let (tx, ty) = (fx - ix as f32, fy - iy as f32);
                let (jx, jy) = ((ix + 1).min(p.w - 1), (iy + 1).min(p.h - 1));
                for (px, py, wgt) in [(ix, iy, (1.0 - tx) * (1.0 - ty)), (jx, iy, tx * (1.0 - ty)), (ix, jy, (1.0 - tx) * ty), (jx, jy, tx * ty)] {
                    let c = read(px, py);
                    for k in 0..4 {
                        acc[k] += c[k] * wgt;
                    }
                }
            }
            let a = acc[3].clamp(0.0, 1.0);
            let un = |c: f32| if a > 0.0 { (c / a).round().clamp(0.0, 255.0) as u32 } else { 0 };
            out.push(((a * 255.0).round() as u32) << 24 | un(acc[0]) << 16 | un(acc[1]) << 8 | un(acc[2]));
        }
    }
    let out = Arc::new(out);
    let mut cache = CACHE.lock().unwrap();
    let cache = cache.get_or_insert_with(HashMap::new);
    if cache.len() > 400 {
        cache.clear();
    }
    cache.insert(key, out.clone());
    Some(out)
}

// ---------------------------------------------------------------- the canvas

struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
    /// What may be painted: the rounded panel.
    clip: RECT,
}

impl Canvas {
    fn over(&mut self, x: i32, y: i32, color: u32, alpha: u8) {
        if alpha == 0 || x < self.clip.left || x >= self.clip.right || y < self.clip.top || y >= self.clip.bottom || x < 0 || x >= self.width || y < 0 || y >= self.height {
            return;
        }
        let p = &mut self.pixels[(y * self.width + x) as usize];
        if alpha == 255 {
            *p = 0xFF000000 | color;
            return;
        }
        let a = u32::from(alpha);
        let inverse = 255 - a;
        let channel = |shift: u32| ((((color >> shift) & 255) * a + ((*p >> shift) & 255) * inverse + 127) / 255) << shift;
        *p = ((a + ((*p >> 24) * inverse + 127) / 255) << 24) | channel(16) | channel(8) | channel(0);
    }

    /// A filled rectangle with round corners (a disc or a capsule when the radius is half the side), smooth edges.
    fn rounded(&mut self, r: RECT, radius: f32, color: u32, alpha: u8) {
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let radius = radius.min(w.min(h) / 2.0).max(0.0);
        for y in r.top.max(0)..r.bottom.min(self.height) {
            for x in r.left.max(0)..r.right.min(self.width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let dx = (r.left as f32 + radius - px).max(px - (r.right as f32 - radius)).max(0.0);
                let dy = (r.top as f32 + radius - py).max(py - (r.bottom as f32 - radius)).max(0.0);
                let a = if dx > 0.0 && dy > 0.0 { (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) } else { 1.0 };
                self.over(x, y, color, (f32::from(alpha) * a) as u8);
            }
        }
    }

    /// An outline of `width` inside the rectangle, over what is there.
    fn outline(&mut self, r: RECT, radius: f32, width: f32, color: u32) {
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let radius = radius.min(w.min(h) / 2.0).max(0.0);
        let inner = (radius - width).max(0.0);
        for y in r.top.max(0)..r.bottom.min(self.height) {
            for x in r.left.max(0)..r.right.min(self.width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let outside = |rad: f32, inset: f32| {
                    let (l, t, rr, b) = (r.left as f32 + inset, r.top as f32 + inset, r.right as f32 - inset, r.bottom as f32 - inset);
                    let dx = (l + rad - px).max(px - (rr - rad)).max(0.0);
                    let dy = (t + rad - py).max(py - (b - rad)).max(0.0);
                    let d = if dx > 0.0 && dy > 0.0 { (dx * dx + dy * dy).sqrt() - rad } else { (l - px).max(px - rr).max(t - py).max(py - b) };
                    (d + 0.5).clamp(0.0, 1.0)
                };
                let cover = (1.0 - outside(radius, 0.0)) * outside(inner, width);
                self.over(x, y, color, (cover * 255.0) as u8);
            }
        }
    }

    /// A picture of the art at (x, y), `w` × `h`; a mask (icon, button) takes `tint`.
    fn picture(&mut self, name: &str, r: RECT, tint: Option<u32>) {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let Some(px) = scaled(name, w, h) else { return };
        for y in 0..h {
            for x in 0..w {
                let p = px[(y * w + x) as usize];
                let a = (p >> 24) as u8;
                if a != 0 {
                    self.over(r.left + x, r.top + y, tint.unwrap_or(p & 0xFF_FFFF), a);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- text

struct Text {
    dc: HDC,
    dib: HBITMAP,
    old_dib: HGDIOBJ,
    old_font: HGDIOBJ,
    fonts: HashMap<(i32, i32), HFONT>,
    mask: *mut u32,
    width: i32,
    height: i32,
    factor: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
    Right,
}

impl Text {
    fn new(width: i32, height: i32, factor: f32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() },
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let dib = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.is_null() || bits.is_null() {
                if !dib.is_null() {
                    DeleteObject(dib);
                }
                DeleteDC(dc);
                return None;
            }
            let mask = bits.cast::<u32>();
            mask.write_bytes(0, (width * height) as usize);
            let old_dib = SelectObject(dc, dib);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0xFFFFFF);
            let old_font = GetCurrentObject(dc, OBJ_FONT as u32);
            Some(Self { dc, dib, old_dib, old_font, fonts: HashMap::new(), mask, width, height, factor })
        }
    }

    /// Selects Segoe UI at `size` px (at 1080p) and `weight`; a language with its own font (Chinese) uses that one.
    fn font(&mut self, size: f32, weight: i32) {
        let px = (size * self.factor).round() as i32;
        let f = *self.fonts.entry((px, weight)).or_insert_with(|| {
            let own = crate::lang::font("Segoe UI");
            let (face, w) = if own != "Segoe UI" {
                (own, if weight >= 600 { 700 } else { 400 })
            } else {
                match weight {
                    900 => ("Segoe UI Black", 900),
                    600 => ("Segoe UI Semibold", 600),
                    w => ("Segoe UI", w),
                }
            };
            unsafe { CreateFontW(-px, 0, 0, 0, w, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, wide(face).as_ptr()) }
        });
        unsafe {
            SelectObject(self.dc, f);
        }
    }

    /// Width in 1080p pixels.
    fn measure(&mut self, s: &str, size: f32, weight: i32) -> f32 {
        self.font(size, weight);
        let w = wide(s);
        let mut sz = SIZE { cx: 0, cy: 0 };
        unsafe {
            GetTextExtentPoint32W(self.dc, w.as_ptr(), w.len().saturating_sub(1) as i32, &mut sz);
        }
        sz.cx as f32 / self.factor
    }

    /// Draws `s` in `r` (screen pixels) with DrawText `flags`, then paints it on the canvas in `color`.
    fn paint(&mut self, canvas: &mut Canvas, s: &str, r: RECT, size: f32, weight: i32, color: u32, flags: u32) {
        if s.is_empty() || r.right <= r.left || r.bottom <= r.top {
            return;
        }
        self.font(size, weight);
        let (l, t, rr, b) = (r.left.max(0), r.top.max(0), r.right.min(self.width), r.bottom.min(self.height));
        for y in t..b {
            for x in l..rr {
                unsafe {
                    *self.mask.add((y * self.width + x) as usize) = 0;
                }
            }
        }
        let text = wide(s);
        let mut bounds = r;
        unsafe {
            DrawTextW(self.dc, text.as_ptr(), text.len().saturating_sub(1) as i32, &mut bounds, flags | DT_NOPREFIX);
            GdiFlush();
        }
        let (cw, ch) = ((rr - l).max(0) as usize, (b - t).max(0) as usize);
        let mut cover = vec![0u8; cw * ch];
        for y in t..b {
            for x in l..rr {
                let c = unsafe { *self.mask.add((y * self.width + x) as usize) };
                cover[(y - t) as usize * cw + (x - l) as usize] = (((c & 255) + (c >> 8 & 255) + (c >> 16 & 255)) / 3) as u8;
            }
        }
        for y in t..b {
            for x in l..rr {
                canvas.over(x, y, color, cover[(y - t) as usize * cw + (x - l) as usize]);
            }
        }
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old_font);
            for f in self.fonts.values() {
                DeleteObject(*f);
            }
            SelectObject(self.dc, self.old_dib);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}

/// Capitals as the menu's language writes them (Turkish dotted i).
fn capitals(s: &str) -> String {
    if crate::lang::code().starts_with("tr") {
        s.chars().map(|c| if c == 'i' { "İ".to_string() } else { c.to_uppercase().collect() }).collect()
    } else {
        s.to_uppercase()
    }
}

// ---------------------------------------------------------------- the page

struct Draw<'a> {
    canvas: Canvas,
    text: Text,
    f: f32,
    _p: std::marker::PhantomData<&'a ()>,
}

impl Draw<'_> {
    fn s(&self, v: f32) -> i32 {
        (v * self.f).round() as i32
    }
    /// A rectangle from 1080p x, y, width and height: both edges rounded, so pieces meet without gaps.
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> RECT {
        RECT { left: self.s(x), top: self.s(y), right: self.s(x + w), bottom: self.s(y + h) }
    }
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32) {
        let r = self.r(x, y, w, h);
        self.canvas.rounded(r, radius * self.f, color, 255);
    }
    fn ring(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, width: f32, color: u32) {
        let r = self.r(x, y, w, h);
        self.canvas.outline(r, radius * self.f, (width * self.f).max(1.0), color);
    }
    fn disc(&mut self, cx: f32, cy: f32, radius: f32, color: u32) {
        self.fill(cx - radius, cy - radius, radius * 2.0, radius * 2.0, radius, color);
    }
    fn picture(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, tint: Option<u32>) {
        let r = self.r(x, y, w, h);
        self.canvas.picture(name, r, tint);
    }
    /// An icon of `side` centred on (cx, cy).
    fn icon(&mut self, name: &str, cx: f32, cy: f32, side: f32, tint: u32) {
        self.picture(&format!("icon/{name}"), cx - side / 2.0, cy - side / 2.0, side, side, Some(tint));
    }
    /// One line of text: `x` and `width` in 1080p pixels, centred on `cy`; cut with … when it does not fit.
    fn line(&mut self, s: &str, x: f32, cy: f32, width: f32, size: f32, weight: i32, color: u32, align: Align) {
        let r = self.r(x, cy - size, width, size * 2.0);
        let a = match align {
            Align::Left => DT_LEFT,
            Align::Center => DT_CENTER,
            Align::Right => DT_RIGHT,
        };
        self.text.paint(&mut self.canvas, s, r, size, weight, color, a | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    fn measure(&mut self, s: &str, size: f32, weight: i32) -> f32 {
        self.text.measure(s, size, weight)
    }
}

pub(super) fn render(client_h: i32, page: Page) -> Option<(i32, i32, Vec<u32>)> {
    let f = (client_h as f32 / 1080.0).clamp(0.7, 2.75);
    let (w, h) = ((WIDTH * f).round() as i32, (HEIGHT * f).round() as i32);
    let mut d = Draw {
        canvas: Canvas { width: w, height: h, pixels: vec![0; (w * h) as usize], clip: RECT { left: 0, top: 0, right: w, bottom: h } },
        text: Text::new(w, h, f)?,
        f,
        _p: std::marker::PhantomData,
    };
    d.fill(0.0, 0.0, WIDTH, HEIGHT, RADIUS, PANEL);
    if let Some(side) = &page.sidebar {
        sidebar(&mut d, &page, side);
    } else {
        header(&mut d, &page);
    }
    match page.layout {
        Layout::List => list(&mut d, &page, 104.0, page.rows.len().min(ROWS)),
        Layout::Search { keyboard } | Layout::Entry { keyboard } => {
            let searching = matches!(page.layout, Layout::Search { .. });
            field(&mut d, &page.field, if searching { "busca" } else { "texto" });
            if keyboard && let Some(k) = &page.keyboard {
                keys(&mut d, k);
                if searching {
                    let results = page.results.clone();
                    d.line(&results, 16.0, 370.0, 390.0, 13.0, 600, SECOND, Align::Left);
                    list(&mut d, &page, 381.0, KEYBOARD_ROWS);
                }
            } else {
                list(&mut d, &page, 149.0, SEARCH_ROWS);
            }
        }
    }
    hint(&mut d, &page);
    footer(&mut d, &page.footer);
    Some((w, h, d.canvas.pixels))
}

fn sidebar(d: &mut Draw, page: &Page, side: &Sidebar) {
    d.fill(0.0, 0.0, 124.0, 524.0, RADIUS, DEEP);
    d.fill(24.0, 0.0, 100.0, 506.0, 0.0, DEEP);
    d.picture("logo", 7.0, 4.0, 34.0, 34.0, None);
    let first = d.measure("P1nk", 15.0, 900);
    d.line("P1nk", 42.0, 22.0, first + 1.0, 15.0, 900, WHITE, Align::Left);
    d.line("Menu", 42.0 + first, 22.0, 81.0 - first, 15.0, 900, PINK, Align::Left);
    d.picture("art/jacare", 8.0, 40.0, 108.0, 26.0, None);
    d.picture(&format!("dueto-h/{}", page.art), 312.0, 11.0, 104.0, 47.0, None);
    d.line(&capitals(&page.category), 136.0, 21.0, 174.0, 12.0, 700, ACCENT, Align::Left);
    let mut size = 21.0;
    while size > 14.0 && d.measure(&page.title, size, 700) > 174.0 { size -= 1.0; }
    d.line(&page.title, 136.0, 47.0, 174.0, size, 700, WHITE, Align::Left);
    d.fill(134.0, 75.0, 280.0, 1.0, 0.0, LINE);
    d.line(&side.above, 136.0, 89.0, 196.0, 12.0, 600, SECOND, Align::Left);
    if let Some((at, total)) = page.counter {
        d.line(&format!("{at} / {total}"), 332.0, 89.0, 78.0, 12.0, 700, WHITE, Align::Right);
    }
    for (x, name) in [(6.0,"LB"), (91.0,"RB")] {
        if let Key::Pad(file) = pad(name, side.ps) {
            d.picture(&format!("key/{file}"), x, 75.0, 27.0, 27.0, Some(WHITE));
        }
    }
    d.line(crate::lang::tr("Sections"), 34.0, 89.0, 56.0, 12.0, 600, SECOND, Align::Center);
    let step = (401.0 / side.tabs.len() as f32).min(27.0);
    for (i, (text, name, lit)) in side.tabs.iter().enumerate() {
        let y = 103.0 + i as f32 * step;
        let cy = y + (step - 1.0) * 0.5;
        let active = i == side.selected;
        if active {
            d.fill(5.0, y, 114.0, step - 1.0, 12.0, if side.focus { 0xA30049 } else { 0x591730 });
            d.ring(5.0, y, 114.0, step - 1.0, 12.0, 1.0, if side.focus { WHITE } else { SELECT });
        }
        d.picture(&format!("dueto/{name}"), 10.0, cy - 8.0, 16.0, 16.0, None);
        d.line(text, 31.0, cy, if *lit { 79.0 } else { 85.0 }, 12.0, if active { 700 } else { 600 }, if active { WHITE } else { SECOND }, Align::Left);
        if *lit { d.disc(113.0, cy, 2.0, ACCENT); }
    }
}

fn header(d: &mut Draw, page: &Page) {
    d.picture("logo", 13.0, 0.0, 40.0, 40.0, None);
    let first = d.measure("P1nk", 19.0, 900);
    d.line("P1nk", 57.0, 20.0, first + 2.0, 19.0, 900, WHITE, Align::Left);
    d.line("Menu", 57.0 + first, 20.0, 205.0 - first, 19.0, 900, PINK, Align::Left);
    d.picture("art/jacare", 16.0, 34.0, 120.0, 29.0, None);
    let prefix = if pictures().contains_key(format!("dueto-h/{}", page.art).as_str()) { "dueto-h" } else { "art" };
    d.picture(&format!("{prefix}/{}", page.art), 275.0, 3.0, 132.0, 60.0, None);
    let category = capitals(&page.category);
    d.line(&category, 16.0, 68.0, 390.0, 12.0, 700, ACCENT, Align::Left);
    let room = if page.counter.is_some() { 312.0 } else { 390.0 };
    // The title shrinks a pixel at a time down to 14 before it is cut.
    let mut size = 20.0;
    while size > 14.0 && d.measure(&page.title, size, 700) > room {
        size -= 1.0;
    }
    d.line(&page.title, 16.0, 88.0, room, size, 700, WHITE, Align::Left);
    if let Some((at, total)) = page.counter {
        d.fill(338.0, 75.0, 72.0, 24.0, 12.0, DEEP);
        d.line(&format!("{at} / {total}"), 338.0, 87.0, 72.0, 13.0, 700, WHITE, Align::Center);
    }
}

/// The typed text of a search or an entry, with its cursor.
fn field(d: &mut Draw, text: &str, icon: &str) {
    d.fill(12.0, 104.0, 400.0, 36.0, 10.0, DEEP);
    d.ring(12.0, 104.0, 400.0, 36.0, 10.0, 1.0, PINK);
    d.icon(icon, 31.0, 122.0, 16.0, SECOND);
    // The end of a long text stays in view.
    let mut shown: Vec<char> = text.chars().collect();
    while !shown.is_empty() && d.measure(&shown.iter().collect::<String>(), 15.0, 600) > 350.0 {
        shown.remove(0);
    }
    let shown: String = shown.into_iter().collect();
    let width = d.measure(&shown, 15.0, 600);
    d.line(&shown, 48.0, 122.0, 356.0, 15.0, 600, WHITE, Align::Left);
    d.fill(48.0 + width.ceil() + 2.0, 113.0, 1.0, 18.0, 0.0, ACCENT);
}

fn keys(d: &mut Draw, k: &Keyboard) {
    for (r, row) in k.keys.iter().enumerate() {
        for (c, key) in row.iter().enumerate() {
            let (x, y) = (14.0 + 40.0 * c as f32, 150.0 + 40.0 * r as f32);
            let focus = k.at == (r, c);
            d.fill(x, y, 36.0, 36.0, 9.0, if focus { SELECT } else { KEY });
            d.line(key, x, y + 18.0, 36.0, 15.0, 700, if focus { WHITE } else { WHITE }, Align::Center);
        }
    }
    let row = k.keys.len();
    for (c, (x, w)) in [(14.0, 196.0), (214.0, 116.0), (334.0, 76.0)].into_iter().enumerate() {
        let focus = k.at == (row, c);
        d.fill(x, 310.0, w, 36.0, 9.0, if focus { SELECT } else { KEY });
        let word = k.commands[c].clone();
        d.line(&word, x, 328.0, w, 14.0, 600, if focus { WHITE } else { WHITE }, Align::Center);
    }
}

/// The rows from `top`, at most `room` of them, with the scroll bar when the list is longer.
fn list(d: &mut Draw, page: &Page, top: f32, room: usize) {
    let shown = page.rows.len().min(room);
    let step = 29.0;
    let height = step * room as f32 - 2.0;
    if page.total > room && shown > 0 {
        let pos = page.first + page.rows.iter().take(shown).position(|r| r.selected).unwrap_or(0);
        let thumb = (height * room as f32 / page.total as f32).round().max(10.0);
        let y = top + ((height - thumb) * pos as f32 / (page.total - 1).max(1) as f32).round();
        d.fill(408.0, top, 3.0, height, 1.5, LINE);
        d.fill(408.0, y, 3.0, thumb, 1.5, PINK);
    }
    for (i, row) in page.rows.iter().take(shown).enumerate() {
        draw_row(d, row, top + step * i as f32, page.sidebar.is_some());
    }
}

fn draw_row(d: &mut Draw, row: &Row, y: f32, narrow: bool) {
    let dx = if narrow { 122.0 } else { 0.0 };
    let m = y + 13.5;
    let sel = row.selected;
    d.fill(12.0 + dx, y, 392.0 - dx, 27.0, 13.5, if sel { 0xC40059 } else { ROW });
    if sel { d.ring(12.0 + dx, y, 392.0 - dx, 27.0, 13.5, 1.0, 0xFF388E); }
    let ink = WHITE;
    let soft = if sel { WHITE } else { SECOND };
    // Where the label starts.
    let left = if let Some(icon) = row.icon {
        d.icon(icon, 30.0, m, 16.0, if sel { WHITE } else { ACCENT });
        47.0
    } else if sel {
        d.icon("foco", 26.0 + dx, m, 14.0, WHITE);
        40.0 + dx
    } else {
        26.0 + dx
    };
    // The right side; `end` is where the label must stop.
    let mut end = match &row.tail {
        Tail::Toggle(on) => {
            d.fill(356.0, m - 9.0, 34.0, 18.0, 9.0, if sel { ON_SELECT } else if *on { PINK } else { OFF });
            let knob = if *on { 381.0 } else { 365.0 };
            d.disc(knob, m, 6.5, WHITE);
            if sel && *on {
                d.disc(knob, m, 3.0, PINK);
            }
            346.0
        }
        Tail::More(n) => {
            d.icon("submenu", 382.0, m, 16.0, soft);
            match n {
                Some(n) => {
                    let t = n.to_string();
                    let w = d.measure(&t, 13.0, 600).ceil();
                    d.line(&t, 370.0 - w, m, w + 1.0, 13.0, 600, soft, Align::Right);
                    360.0 - w
                }
                None => 364.0,
            }
        }
        Tail::None => {
            d.icon("acao", 382.0, m, 16.0, soft);
            364.0
        }
        Tail::Slider(value, ..) => {
            let t = format!("\u{2039} {value} \u{203a}");
            let w = d.measure(&t, 14.0, 600).ceil().min(if narrow { 104.0 } else { 130.0 });
            d.line(&t, 390.0 - w, m, w, 14.0, 600, ink, Align::Right);
            380.0 - w
        }
        Tail::Value(t) | Tail::Detail(t) => {
            let w = d.measure(t, 14.0, 600).ceil().min(if narrow { 104.0 } else { 130.0 });
            let color = if matches!(row.tail, Tail::Value(_)) { ink } else { soft };
            d.line(t, 390.0 - w, m, w, 14.0, 600, color, Align::Right);
            380.0 - w
        }
        Tail::Field(_) => {
            d.icon("acao", 382.0, m, 16.0, soft);
            364.0
        }
    };
    if row.lit {
        end -= 10.0;
        d.disc(end + 4.0, m, 3.5, if sel { WHITE } else { PINK });
        end -= 4.0;
    }
    for (mark, color) in [('\u{2605}', ACCENT), ('\u{2691}', SECOND)] {
        if row.marks.contains(mark) {
            end -= 16.0;
            d.line(&mark.to_string(), end, m, 16.0, 13.0, 600, if sel { WHITE } else { color }, Align::Center);
        }
    }
    if row.dots != 0 {
        for (bit, color) in [(8, 0xC77DFF), (4, 0xFFC94A), (2, 0x3DDC84), (1, 0x4AA3FF)] {
            if row.dots & bit != 0 {
                end -= 9.0;
                d.disc(end + 3.0, m, 3.0, color);
            }
        }
        end -= 4.0;
    }
    let label = if row.alert && !sel { ACCENT } else { ink };
    d.line(&row.label, left, m, (end - 10.0 - left).max(0.0), 14.0, if sel { 700 } else { 600 }, label, Align::Left);
}

fn hint(d: &mut Draw, page: &Page) {
    if page.sidebar.is_some() {
        let toast = page.toast.is_some();
        let s = page.toast.as_ref().unwrap_or(&page.hint);
        // Room above the box: below the last row a short list leaves free.
        let free = match page.layout {
            Layout::List => 104.0 + 29.0 * page.rows.len().min(ROWS) as f32 + 6.0,
            _ => 454.0,
        };
        // The box cannot grow (the list ends right above it): a long hint gets a smaller size and a fourth line
        // rather than being cut.
        let wrap = |d: &mut Draw, size: f32, most: usize| {
            let mut rest = s.trim();
            let mut lines = Vec::new();
            while !rest.is_empty() {
                if d.measure(rest, size, 400) <= 244.0 {
                    lines.push(rest);
                    rest = "";
                    break;
                }
                if lines.len() + 1 == most { break }
                let mut last = 0;
                let mut space = 0;
                for (i, ch) in rest.char_indices() {
                    if d.measure(&rest[..i + ch.len_utf8()], size, 400) > 243.0 { break }
                    last = i + ch.len_utf8();
                    if ch.is_whitespace() { space = last; }
                }
                if last == 0 { break }
                let cut = if space > 0 { space } else { last };
                lines.push(rest[..cut].trim_end());
                rest = rest[cut..].trim_start();
            }
            (lines, rest.is_empty())
        };
        let mut pick = None;
        for (size, gap) in [(12.0, 14.0), (11.0, 11.5), (10.0, 11.0)] {
            let most = (((502.0 - free.min(454.0) - 8.0) / gap) as usize).clamp(3, 8);
            let (lines, whole) = wrap(d, size, most);
            if whole || size == 10.0 {
                pick = Some((lines, size, gap, whole));
                break;
            }
        }
        let Some((mut lines, size, gap, whole)) = (if s.is_empty() { Some((Vec::new(), 12.0, 14.0, true)) } else { pick }) else { return };
        let h = (lines.len() as f32 * gap + 12.0).max(48.0);
        let (top, mid) = (502.0 - h, 502.0 - h / 2.0);
        d.fill(134.0, top, 280.0, h, 12.0, ROW);
        if toast { d.ring(134.0, top, 280.0, h, 12.0, 1.0, PINK); }
        if s.is_empty() { return }
        d.icon(if toast { "ok" } else { "info" }, 149.0, mid, 16.0, ACCENT);
        if !whole && let Some(l) = lines.pop() {
            // Still too long at the smallest size: the last line takes the rest and is cut with an ellipsis.
            let start = l.as_ptr() as usize - s.as_ptr() as usize;
            lines.push(&s[start..]);
        }
        for (i, text) in lines.iter().enumerate() {
            let y = mid + (2.0*i as f32 + 1.0 - lines.len() as f32)*gap/2.0;
            d.line(text, 164.0, y, 244.0, size, 400, WHITE, Align::Left);
        }
        return;
    }
    if let Some(t) = &page.toast {
        d.fill(12.0, 456.0, 400.0, 44.0, 12.0, DEEP);
        d.ring(12.0, 456.0, 400.0, 44.0, 12.0, 1.0, PINK);
        d.disc(34.0, 478.0, 12.0, PINK);
        d.icon("ok", 34.0, 478.0, 16.0, ON_SELECT);
        d.line(t, 54.0, 478.0, 344.0, 15.0, 700, WHITE, Align::Left);
        return;
    }
    d.fill(12.0, 456.0, 400.0, 44.0, 12.0, ROW);
    if page.hint.is_empty() {
        return;
    }
    d.icon("info", 30.0, 478.0, 16.0, ACCENT);
    if d.measure(&page.hint, 13.0, 400) <= 352.0 {
        d.line(&page.hint, 46.0, 478.0, 352.0, 13.0, 400, WHITE, Align::Left);
    } else {
        // Two lines, broken between words; the end of the second is cut with ….
        let words: Vec<&str> = page.hint.split(' ').collect();
        let mut cut = 1;
        while cut < words.len() && d.measure(&words[..cut + 1].join(" "), 13.0, 400) <= 352.0 {
            cut += 1;
        }
        let (first, rest) = (words[..cut].join(" "), words[cut..].join(" "));
        d.line(&first, 46.0, 470.0, 352.0, 13.0, 400, WHITE, Align::Left);
        d.line(&rest, 46.0, 486.0, 352.0, 13.0, 400, WHITE, Align::Left);
    }
}

/// How wide a button is drawn (1080p pixels), as the footer lays it out.
fn advance(d: &mut Draw, k: &Key) -> f32 {
    match k {
        Key::Pad(p) if ["LB", "RB", "L1", "R1"].iter().any(|s| p.ends_with(&format!("/{s}"))) => 30.0,
        Key::Pad(_) => 24.0,
        Key::Both(..) => 26.0,
        Key::Arrow(_) => 22.0,
        Key::Cap(name) => (d.measure(name, 12.0, 600).ceil() + 12.0).max(30.0),
        Key::Plus | Key::Slash => 11.0,
    }
}

fn footer(d: &mut Draw, rows: &[Vec<Item>]) {
    // The footer is the panel's bottom: its lower corners follow the panel's.
    let top = d.s(506.0);
    let saved = d.canvas.clip;
    d.canvas.clip.top = top;
    d.fill(0.0, 470.0, WIDTH, HEIGHT - 470.0, RADIUS, DEEP);
    d.canvas.clip = saved;
    d.fill(12.0, 506.0, 400.0, 1.0, 0.0, LINE);
    // A row too wide for the panel is split after its second item.
    let mut lines: Vec<Vec<Item>> = Vec::new();
    for row in rows {
        let total: f32 = row.iter().map(|i| item_width(d, i)).sum();
        if row.len() == 4 && total + 6.0 * 3.0 > 408.0 {
            lines.push(row[..2].to_vec());
            lines.push(row[2..].to_vec());
        } else {
            lines.push(row.clone());
        }
    }
    let centres: &[f32] = if lines.len() > 1 { &[521.0, 547.0] } else { &[534.0] };
    for (line, &cy) in lines.iter().zip(centres) {
        let widths: Vec<f32> = line.iter().map(|i| item_width(d, i)).collect();
        let sum: f32 = widths.iter().sum();
        let n = line.len().max(1) as f32;
        let gap = if line.len() > 1 { ((408.0 - sum) / (n - 1.0)).floor().min(24.0) } else { 0.0 };
        let mut x = ((WIDTH - sum - gap * (n - 1.0)) / 2.0).floor();
        for (item, w) in line.iter().zip(widths) {
            let mut at = x;
            for k in &item.keys {
                let a = advance(d, k);
                draw_key(d, k, at, cy, a);
                at += a;
            }
            if !item.keys.is_empty() {
                at += 3.0;
            }
            let word = item.word.clone();
            d.line(&word, at, cy, (x + w - at + 2.0).max(0.0), 12.0, 600, WHITE, Align::Left);
            x += w + gap;
        }
    }
}

fn item_width(d: &mut Draw, item: &Item) -> f32 {
    let keys: f32 = item.keys.iter().map(|k| advance(d, k)).sum();
    let word = d.measure(&item.word, 12.0, 600).ceil();
    keys + if item.keys.is_empty() { 0.0 } else { 3.0 } + word
}

fn draw_key(d: &mut Draw, k: &Key, x: f32, cy: f32, a: f32) {
    match k {
        Key::Pad(p) => d.picture(&format!("key/{p}"), x, cy - a / 2.0, a, a, Some(WHITE)),
        Key::Both(p, q) => {
            d.picture(&format!("key/{p}"), x, cy - 13.0, 26.0, 26.0, Some(WHITE));
            d.picture(&format!("key/{q}"), x, cy - 13.0, 26.0, 26.0, Some(WHITE));
        }
        Key::Arrow(name) => d.picture(&format!("key/Teclado/{name}"), x - 5.0, cy - 16.0, 32.0, 32.0, Some(WHITE)),
        Key::Cap(name) => {
            // The "long key" mould at a height of 32: a box of 18 with a 1.75 line, the key's name inside.
            d.fill(x, cy - 9.0, a, 18.0, 3.0, WHITE);
            d.fill(x + 1.75, cy - 7.25, a - 3.5, 14.5, 1.5, DEEP);
            d.line(name, x, cy, a, 12.0, 600, WHITE, Align::Center);
        }
        Key::Plus => d.line("+", x, cy, a, 13.0, 700, WHITE, Align::Center),
        Key::Slash => d.line("/", x, cy, a, 13.0, 700, WHITE, Align::Center),
    }
}

/// The file name of a controller button: `name` as the code names it (the Xbox name: "A", "RB", "D-pad left",
/// "Back"...), for a PlayStation or an Xbox controller.
pub(super) fn pad(name: &str, ps: bool) -> Key {
    let file = match (name, ps) {
        ("D-pad up", _) => "Direcional-Cima",
        ("D-pad down", _) => "Direcional-Baixo",
        ("D-pad left", _) => "Direcional-Esquerda",
        ("D-pad right", _) => "Direcional-Direita",
        ("D-pad", _) => "Direcional",
        ("A", true) => "Cruz",
        ("B", true) => "Circulo",
        ("X", true) => "Quadrado",
        ("Y", true) => "Triangulo",
        ("LB", true) => "L1",
        ("RB", true) => "R1",
        ("LT", true) => "L2",
        ("RT", true) => "R2",
        ("L3", true) => "L3",
        ("R3", true) => "R3",
        ("Back", true) => "Create",
        ("Start", true) => "Options",
        ("L3", false) => "LS",
        ("R3", false) => "RS",
        ("Back", false) => "View",
        ("Start", false) => "Menu",
        (n, _) => n,
    };
    Key::Pad(format!("{}/{file}", if ps { "PlayStation" } else { "Xbox" }))
}

/// The D-pad's up and down together.
pub(super) fn vertical(ps: bool) -> Key {
    let p = if ps { "PlayStation" } else { "Xbox" };
    Key::Both(format!("{p}/Direcional-Cima"), format!("{p}/Direcional-Baixo"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Page {
        let row = |label: &str, tail: Tail, selected: bool| Row::new(label.into(), tail, selected);
        Page {
            sidebar: None,
            title: "Player".into(),
            category: "Home".into(),
            art: "jogador",
            rows: vec![
                row("Invincible", Tail::Toggle(true), true),
                row("Damage proofs", Tail::More(Some(5)), false),
                row("Fast run", Tail::Toggle(false), false),
                row("Run speed", Tail::Slider("x1.5".into(), Some(2), 5), false),
                row("Fly speed", Tail::Value("2.00".into()), false),
                Row { dots: 3, ..row("Sports car", Tail::None, false) },
            ],
            counter: Some((1, 6)),
            total: 6,
            first: 0,
            visible: ROWS,
            hint: "Nothing hurts you.".into(),
            toast: None,
            footer: vec![vec![
                Item { keys: vec![Key::Arrow("Seta-Cima"), Key::Arrow("Seta-Baixo")], word: "Move".into() },
                Item { keys: vec![Key::Arrow("Seta-Direita")], word: "Select".into() },
                Item { keys: vec![Key::Arrow("Seta-Esquerda")], word: "Back".into() },
                Item { keys: vec![Key::Cap("F8".into())], word: "Close".into() },
            ]],
            layout: Layout::List,
            field: String::new(),
            keyboard: None,
            results: String::new(),
        }
    }

    #[test]
    fn the_art_is_all_there() {
        let p = pictures();
        for id in super::super::SECTION_ART.into_iter().chain(["busca"]) {
            for prefix in ["dueto", "dueto-h"] { assert!(p.contains_key(format!("{prefix}/{id}").as_str()), "{prefix}/{id}"); }
        }
        assert!(p.len() >= 88, "{}", p.len());
        for name in ["logo", "art/jacare", "art/inicio", "icon/foco", "icon/info", "icon/ok", "key/Xbox/A", "key/PlayStation/Cruz", "key/Teclado/Seta-Cima"] {
            assert!(p.contains_key(name), "{name}");
        }
        for n in ["jogador", "armas", "veiculos", "corpo", "pessoas", "mundo", "policia", "teleporte", "dinheiro", "historia", "camera", "menu", "busca", "rapidas"] {
            assert!(p.contains_key(format!("art/{n}").as_str()) && p.contains_key(format!("icon/{n}").as_str()) || n == "rapidas", "{n}");
        }
        for name in ["A", "B", "X", "Y", "LB", "RB", "D-pad left", "Back", "Start", "L3", "R3"] {
            for ps in [false, true] {
                let Key::Pad(f) = pad(name, ps) else { panic!() };
                assert!(p.contains_key(format!("key/{f}").as_str()), "{f}");
            }
        }
    }

    #[test]
    fn draws_a_page_at_the_panel_size() {
        let (w, h, px) = render(1080, sample()).expect("a frame");
        assert_eq!((w, h), (424, 562));
        assert_eq!(px.len(), (w * h) as usize);
        // Rounded corners stay clear, the panel itself is opaque.
        assert_eq!(px[0] >> 24, 0);
        assert_eq!(px[(h / 2 * w + w / 2) as usize] >> 24, 255);
        let (w2, h2, _) = render(2160, sample()).expect("a frame");
        assert_eq!((w2, h2), (848, 1124));
    }
}
