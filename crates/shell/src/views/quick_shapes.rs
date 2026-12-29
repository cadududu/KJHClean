//! Quick settings in big shapes with few words: solid tiles, columns that fill up and round buttons.
use super::bar::volume_glyph;
use super::quick::{brightness, end, links, tools, Link};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const GAP: f32 = 8.0;
const WIDE: f32 = 88.0;
const FLAT: f32 = 52.0;
/// A round button, and with it the grid.
const DOT: f32 = 76.0;
const ROUND: f32 = 24.0;
/// Down to the programs in the background.
pub const HEIGHT: f32 = WIDE + FLAT + 3.0 * DOT + 4.0 * GAP;

/// What can be read on `on`.
fn ink(on: Color) -> Color {
    let dark = rgb(0x101014);
    if on.contrast(dark) >= on.contrast(Color::WHITE) {
        dark
    } else {
        Color::WHITE
    }
}

/// A connection in a colour of its own. The tile switches it, the arrow leads further.
fn wide(ui: &mut Ui, r: Rect, l: Link, col: Color) {
    let c = ui.c;
    let (back, text, dim) = if l.on { (col, ink(col), ink(col).alpha(0.8)) } else { (c.card, c.text, c.dim) };
    ui.p.fill(r, ROUND, back);
    let label = format!("{}: {}", l.title, l.sub);
    let more = rect(r.right() - 42.0, r.y + 4.0, 38.0, 38.0);
    match l.flip {
        Some(act) => {
            ui.spot(r, &label, ROUND, act).role = Role::Toggle(l.on);
            ui.p.icon(g::RIGHT, more, 11.0, dim);
            ui.spot(more, &format!("{}: {}", l.title, tr("more")), 19.0, l.open);
        }
        None => {
            ui.spot(r, &label, ROUND, l.open);
        }
    }
    ui.p.icon(l.glyph, rect(r.x + 14.0, r.y + 13.0, 20.0, 20.0), 18.0, text);
    let t = rect(r.x + 15.0, r.bottom() - 43.0, r.w - 28.0, 18.0);
    ui.text(l.title, t, 13.5, 600, text);
    ui.text(l.sub, rect(t.x, t.y + 18.0, t.w, 16.0), 11.5, 400, dim);
}

fn flat(ui: &mut Ui, r: Rect, l: Link) {
    let c = ui.c;
    ui.p.fill(r, ROUND, c.card);
    ui.spot(r, &format!("{}: {}", l.title, l.sub), ROUND, l.open);
    ui.p.icon(l.glyph, rect(r.x + 14.0, r.y, 20.0, r.h), 17.0, if l.on { c.accent } else { c.text });
    let t = rect(r.x + 44.0, r.cy() - 17.0, r.w - 56.0, 17.0);
    ui.text(l.title, t, 12.5, 600, c.text);
    ui.text(l.sub, rect(t.x, t.y + 17.0, t.w, 16.0), 11.0, 400, c.dim);
}

/// A column that fills from below, with its number at the top.
fn column(ui: &mut Ui, r: Rect, value: f32, label: &str, slide: Slide, glyph: char, mute: Option<bool>) {
    let c = ui.c;
    let v = value.clamp(0.0, 1.0);
    let number = format!("{:.0}", v * 100.0);
    let pic = rect(r.x, r.bottom() - 48.0, r.w, 40.0);
    let high = r.h * v;
    let full = rect(r.x, r.bottom() - high, r.w, high);
    let empty = rect(r.x, r.y, r.w, r.h - high);
    let on = if c.dark { Color::WHITE } else { c.text };
    for (part, back, text) in [(empty, c.card, c.text), (full, on, ink(on))] {
        if part.h <= 0.0 {
            continue;
        }
        ui.p.clip(part);
        ui.p.fill(r, ROUND, back);
        ui.center(&number, rect(r.x, r.y + 12.0, r.w, 20.0), 14.0, 600, text);
        ui.p.icon(glyph, pic, 18.0, text);
        ui.p.unclip();
    }
    let s = ui.spot(r, label, ROUND, Act::Slide(slide));
    (s.role, s.glow, s.value, s.way) = (Role::Slider, None, v, Some(Way::Up));
    if let Some(m) = mute {
        ui.spot(pic.center(40.0, 40.0), if m { tr("Unmute") } else { tr("Mute") }, 20.0, Act::Mute).role = Role::Toggle(m);
    }
}

/// Only an icon; its name comes with the pointer.
fn dot(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let q = r.center(DOT, DOT);
    let lit = on == Some(true);
    ui.p.circle(q.cx(), q.cy(), DOT / 2.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, q, 20.0, if lit { c.on_accent } else { c.text });
    let s = ui.spot(q, label, DOT / 2.0, act);
    s.tip = Some(label.into());
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let [net, blue, sound, power] = links(st);
    let two = a.cut_top(WIDE).columns(2, GAP);
    // The second one takes a colour not far from the first.
    let (h, s, l) = c.accent.hsl();
    wide(ui, two[0], net, c.accent);
    wide(ui, two[1], blue, Color::from_hsl(h + 42.0, s, l));
    a.cut_top(GAP);
    let two = a.cut_top(FLAT).columns(2, GAP);
    flat(ui, two[0], sound);
    flat(ui, two[1], power);
    a.cut_top(GAP);

    let mut block = a.cut_top(2.0 * DOT + GAP);
    let half = (block.w - GAP) / 2.0;
    let left = block.cut_left(half);
    block.cut_left(GAP);
    let muted = st.sound.muted;
    let light = brightness(st, ui.ctx);
    // Without a screen that can be dimmed the volume has the place for itself.
    let cols = left.columns(1 + light.is_some() as usize, GAP);
    column(ui, cols[0], if muted { 0.0 } else { st.sound.volume }, tr("Volume"), Slide::Volume, volume_glyph(st), Some(muted));
    if let Some(s) = light {
        column(ui, cols[1], s.level, tr("Brightness"), Slide::Brightness(s.monitor), g::SUN, None);
    }
    let mut places: Vec<Rect> = vec![];
    for _ in 0..2 {
        places.extend(block.cut_top(DOT).columns(2, GAP));
        block.cut_top(GAP);
    }
    a.cut_top(GAP);
    places.extend(a.cut_top(DOT).columns(4, GAP));
    for (r, (glyph, label, on, act)) in places.into_iter().zip(tools(st, c.dark)) {
        dot(ui, r, glyph, label, on, act);
    }
    end(ui, a);
}
