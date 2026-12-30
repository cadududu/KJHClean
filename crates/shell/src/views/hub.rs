//! Start in blocks: the pins, the month, the song, what there is to do and recent files next to each other.
use super::start::{self, file, HEAD, PAD, TILE};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Block;
use smooth_core::i18n::{capital, long_date, month_year, tr, weekday_short};
use smooth_core::{hub, rect, Rect};

/// One column and one row, and the air between them.
const CELL: (f32, f32) = (204.0, 116.0);
const GAP: f32 = 10.0;
/// Around what is in a block, and the line with its name.
const EDGE: f32 = 10.0;
const NAME: f32 = 26.0;
/// The month next to the day, and from which width on both have room.
const MONTH: f32 = 184.0;
const BOTH: f32 = 380.0;
const FIELD: f32 = 34.0;
const JOB: f32 = 34.0;
const FILE: f32 = 38.0;

pub fn name(b: Block) -> &'static str {
    match b {
        Block::Pinned => tr("Pinned"),
        Block::Calendar => tr("Calendar"),
        Block::Music => tr("Music"),
        Block::Todo => tr("To do"),
        Block::Recent => tr("Recent"),
    }
}
fn cols(room: f32) -> usize {
    (((room - 2.0 * PAD + GAP) / (CELL.0 + GAP)) as usize).clamp(1, hub::COLS)
}
/// How wide the panel is where there is this much room.
pub fn width(room: f32) -> f32 {
    2.0 * PAD + cols(room) as f32 * (CELL.0 + GAP) - GAP
}
/// How many pins stand next to each other in a block, and how wide each is.
fn across(w: f32) -> (usize, f32) {
    let w = w - 2.0 * EDGE;
    let n = ((w / 78.0) as usize).max(1);
    (n, w / n as f32)
}
/// Every block on show with its place, and how tall they are together.
pub fn places(st: &State, room: f32) -> (Vec<(Block, Rect)>, f32) {
    let cols = cols(room);
    let long = |n: usize, one: f32| n as f32 * (one + GAP) - GAP;
    let tiles: Vec<_> = st.cfg.hub.tiles.iter().filter(|t| t.block != Block::Recent || st.cfg.search.recent).collect();
    let sizes: Vec<_> = tiles
        .iter()
        .map(|t| {
            let w = t.w.min(cols);
            // All pins are within reach, however many there are.
            let least = match t.block {
                Block::Pinned => {
                    let rows = start::count(st).div_ceil(across(long(w, CELL.0)).0).max(1);
                    ((NAME + EDGE + rows as f32 * TILE + GAP) / (CELL.1 + GAP)).ceil() as usize
                }
                _ => 1,
            };
            (w, t.h.max(least))
        })
        .collect();
    let (at, rows) = hub::pack(&sizes, cols);
    let place = |((x, y), (w, h)): ((usize, usize), (usize, usize))| rect(x as f32 * (CELL.0 + GAP), y as f32 * (CELL.1 + GAP), long(w, CELL.0), long(h, CELL.1));
    let all = tiles.iter().map(|t| t.block).zip(at.into_iter().zip(sizes).map(place)).collect();
    (all, rows as f32 * (CELL.1 + GAP))
}
/// Where the pins are, if they have a block.
pub fn pins(st: &State, room: f32) -> Option<start::Grid> {
    let r = places(st, room).0.into_iter().find(|b| b.0 == Block::Pinned)?.1;
    let (cols, w) = across(r.w);
    Some(start::Grid { x: r.x + EDGE, y: r.y + EDGE / 2.0 + NAME, cols, w })
}

pub fn draw(ui: &mut Ui, room: f32) {
    for (b, r) in places(ui.st, room).0 {
        if b == Block::Music {
            music(ui, r);
            continue;
        }
        ui.card(r);
        let mut a = r.inset(EDGE, EDGE / 2.0);
        if b == Block::Calendar {
            calendar(ui, a);
            continue;
        }
        let head = a.cut_top(NAME).inset(4.0, 0.0);
        ui.text(name(b), head, 12.5, 600, ui.c.dim);
        match b {
            Block::Pinned if start::count(ui.st) == 0 => ui.text(tr("Right-click an app to pin it here"), a.cut_top(HEAD).inset(4.0, 0.0), 12.5, 400, ui.c.faint),
            Block::Pinned => {}
            _ if ui.st.presenting() => ui.empty(a, g::HIDE, tr("Hidden while you present"), ""),
            Block::Todo => todo(ui, a, head),
            _ => recent(ui, a),
        }
    }
}

fn music(ui: &mut Ui, r: Rect) {
    if ui.st.track.is_some() {
        return super::home::media(ui, r, None);
    }
    ui.card(r);
    ui.empty(r.offset(0.0, 8.0), g::HEADPHONES, tr("Nothing is playing"), "");
}

fn todo(ui: &mut Ui, mut a: Rect, head: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.field(a.cut_bottom(FIELD), Field::Todo, tr("Add a to-do"), Some(g::ADD), 12.5);
    a.cut_bottom(4.0);
    if st.todos.is_empty() {
        return ui.empty(a, g::TODO, tr("All done"), "");
    }
    // What is still to be done comes first.
    let (open, done): (Vec<_>, Vec<_>) = (0..st.todos.len()).partition(|i| !st.todos[*i].done);
    let fit = (a.h / JOB) as usize;
    for i in open.iter().chain(&done).take(fit) {
        super::home::todo(ui, a.cut_top(JOB), *i);
    }
    if st.todos.len() > fit {
        let more = format!("+{}", st.todos.len() - fit);
        let r = rect(head.right() - 40.0, head.y + 2.0, 40.0, head.h - 4.0);
        ui.spot(r, tr("Show everything"), 8.0, Act::Open(What::Home));
        ui.center(&more, r, 12.0, 600, c.dim);
    }
}

fn recent(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    if st.recent.is_empty() {
        return ui.empty(a, g::FILE, tr("Nothing here yet"), "");
    }
    let cols = if a.w > BOTH { 2 } else { 1 };
    for row in st.recent.chunks(cols).take((a.h / FILE) as usize) {
        for (f, r) in row.iter().zip(a.cut_top(FILE).columns(cols, 6.0)) {
            file(ui, r.inset(0.0, 1.0), f);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    if a.w < BOTH {
        return month(ui, a);
    }
    month(ui, a.cut_left(MONTH));
    a.cut_left(14.0);
    day(ui, a);
}
fn month(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut head = a.cut_top(NAME + 2.0);
    ui.icon_button(head.cut_right(26.0).center(24.0, 24.0), g::RIGHT, tr("Later"), Act::Day(st.day.add_months(1)));
    ui.icon_button(head.cut_right(26.0).center(24.0, 24.0), g::LEFT, tr("Earlier"), Act::Day(st.day.add_months(-1)));
    if st.day != today {
        ui.spot(head.inset(0.0, 2.0), tr("Today"), 8.0, Act::Day(today));
    }
    ui.text(&capital(&month_year(st.day.m, st.day.y)), head.inset(4.0, 0.0), 12.5, 600, c.text);
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1).week_start(st.cfg.general.week_starts_monday);
    for (i, r) in a.cut_top(18.0).columns(7, 0.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 10.5, 400, c.faint);
    }
    let high = a.h / 6.0;
    for week in 0..6 {
        for (i, r) in a.cut_top(high).columns(7, 0.0).into_iter().enumerate() {
            let d = first.add(week * 7 + i as i64);
            let (on, one) = (d == st.day, (r.w.min(r.h) - 1.0).min(34.0));
            let q = r.center(one, one);
            if on {
                ui.p.fill(q, one * 0.34, c.accent);
            } else if d == today {
                ui.p.stroke(q, one * 0.34, 1.4, c.accent);
            }
            let ink = match () {
                _ if on => c.on_accent,
                _ if d.m != st.day.m => c.faint,
                _ => c.text,
            };
            ui.center(&d.d.to_string(), q.offset(0.0, -1.0), 12.0, 600, ink);
            if !st.agenda(d).is_empty() {
                ui.p.circle(q.cx(), q.bottom() - 3.5, 1.5, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), one * 0.34, Act::Day(d)).role = Role::Radio(on);
        }
    }
}
fn day(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.text(&capital(&long_date(st.day)), a.cut_top(NAME + 2.0), 12.5, 600, c.dim);
    let hint = if st.day == st.today() { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    a.cut_bottom(4.0);
    ui.field(a.cut_bottom(FIELD), Field::Agenda, hint, Some(g::ADD), 12.5);
    a.cut_bottom(4.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        return ui.text(tr("Nothing planned"), a.cut_top(30.0), 12.5, 400, c.faint);
    }
    let fit = (a.h / 40.0) as usize;
    for (i, e) in list.iter().take(fit).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        let (when, past) = super::home::when(st, e);
        ui.p.fill(rect(r.x, r.y + 5.0, 3.0, r.h - 10.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(11.0);
        if let Some(k) = e.4 {
            ui.icon_button(r.cut_right(26.0).center(24.0, 24.0), g::CLOSE, tr("Delete"), Act::EventDelete(k));
        }
        if i + 1 == fit && list.len() > fit {
            ui.right(&format!("+{}", list.len() - fit), r.cut_right(30.0), 12.0, 600, c.dim);
        }
        ui.text(&e.2, rect(r.x, r.y + 1.0, r.w, 18.0), 12.5, 600, if past { c.dim } else { c.text });
        ui.text(&when, rect(r.x, r.y + 18.0, r.w, 16.0), 11.0, 400, c.faint);
    }
}
