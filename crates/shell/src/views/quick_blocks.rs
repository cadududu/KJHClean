//! Quick settings in wide blocks: brightness and volume are as big as their numbers and fill up.
use super::bar::volume_glyph;
use super::quick::{brightness, end, links, tools, Link};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const GAP: f32 = 8.0;
const LEVEL: f32 = 74.0;
const ROW: f32 = 46.0;
const TOOL: f32 = 60.0;
const ROUND: f32 = 16.0;

/// Down to the programs in the background.
pub fn height(light: bool) -> f32 {
    (1.0 + light as u8 as f32) * (LEVEL + GAP) + 4.0 * ROW + 2.0 * (TOOL + GAP)
}

/// The whole block is the slider. What it says changes colour where it is filled.
#[allow(clippy::too_many_arguments)]
fn level(ui: &mut Ui, r: Rect, value: f32, label: &str, slide: Slide, fill: (Color, Color), glyph: char, mute: Option<bool>) {
    let c = ui.c;
    let v = value.clamp(0.0, 1.0);
    let number = format!("{:.0}", v * 100.0);
    let pic = rect(r.right() - 46.0, r.y, 46.0, 40.0);
    let full = rect(r.x, r.y, r.w * v, r.h);
    let empty = rect(full.right(), r.y, r.w - full.w, r.h);
    for (part, back, text) in [(empty, c.card, c.text), (full, fill.0, fill.1)] {
        if part.w <= 0.0 {
            continue;
        }
        ui.p.clip(part);
        ui.p.fill(r, ROUND, back);
        ui.text(label, rect(r.x + 14.0, r.y + 8.0, r.w - 64.0, 18.0), 12.0, 600, text);
        ui.text(&number, rect(r.x + 13.0, r.y + 25.0, r.w - 26.0, 42.0), 32.0, 700, text);
        ui.p.icon(glyph, pic, 16.0, text);
        ui.p.unclip();
    }
    let s = ui.spot(r, label, ROUND, Act::Slide(slide));
    (s.role, s.glow, s.value, s.way) = (Role::Slider, None, v, Some(Way::Flat));
    if let Some(m) = mute {
        ui.spot(pic.center(32.0, 32.0), if m { tr("Unmute") } else { tr("Mute") }, 16.0, Act::Mute).role = Role::Toggle(m);
    }
}

/// The round icon switches, the rest of the line leads further.
fn row(ui: &mut Ui, r: Rect, l: Link) {
    let c = ui.c;
    ui.spot(r.inset(3.0, 2.0), &format!("{}: {}", l.title, l.sub), 13.0, l.open);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(32.0).center(32.0, 32.0);
    ui.p.circle(i.cx(), i.cy(), 16.0, if l.on { c.accent } else { c.track });
    ui.p.icon(l.glyph, i, 15.0, if l.on { c.on_accent } else { c.text });
    if let Some(act) = l.flip {
        ui.spot(i, l.title, 16.0, act).role = Role::Toggle(l.on);
    }
    a.cut_left(11.0);
    ui.p.icon(g::RIGHT, a.cut_right(16.0), 11.0, c.faint);
    ui.text(l.title, rect(a.x, a.cy() - 17.0, a.w, 17.0), 13.0, 600, c.text);
    ui.text(l.sub, rect(a.x, a.cy(), a.w, 16.0), 11.5, 400, c.dim);
}

fn tool(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 13.0, if lit { c.accent } else { c.card });
    let (icon, text) = if lit { (c.on_accent, c.on_accent) } else { (c.text, c.dim) };
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 22.0), 17.0, icon);
    ui.center(label, rect(r.x + 3.0, r.bottom() - 24.0, r.w - 6.0, 16.0), 10.8, 400, text);
    let s = ui.spot(r, label, 13.0, act);
    s.tip = Some(label.into());
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let muted = st.sound.muted;
    let v = if muted { 0.0 } else { st.sound.volume };
    level(ui, a.cut_top(LEVEL), v, tr("Volume"), Slide::Volume, (c.accent, c.on_accent), volume_glyph(st), Some(muted));
    a.cut_top(GAP);
    if let Some(s) = brightness(st, ui.ctx) {
        // As light as the text, so that the two are told apart.
        let ink = if c.dark { Color::BLACK } else { Color::WHITE };
        level(ui, a.cut_top(LEVEL), s.level, tr("Brightness"), Slide::Brightness(s.monitor), (c.text, ink), g::SUN, None);
        a.cut_top(GAP);
    }
    let mut list = a.cut_top(4.0 * ROW);
    ui.p.fill(list, ROUND, c.card);
    for l in links(st) {
        row(ui, list.cut_top(ROW), l);
    }
    let mut all = tools(st, c.dark).into_iter();
    for _ in 0..2 {
        a.cut_top(GAP);
        for (r, (glyph, label, on, act)) in a.cut_top(TOOL).columns(4, GAP).into_iter().zip(all.by_ref()) {
            tool(ui, r, glyph, label, on, act);
        }
    }
    end(ui, a);
}
