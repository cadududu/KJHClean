//! Start in blocks: the pins, the month, the song, what there is to do and recent files next to each other.
use super::start::{self, file, HEAD, PAD, TILE};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Block, Tile};
use smooth_core::i18n::{capital, long_date, month_year, tr, weekday_short};
use smooth_core::{hub, rect, Rect};
use smooth_platform::util::Known;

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
const PLAYER: f32 = 48.0;
const NOTE: f32 = 62.0;
const PLACE: f32 = 76.0;
const CHIP: f32 = 42.0;

pub fn name(b: Block) -> &'static str {
    match b {
        Block::Pinned => tr("Pinned"),
        Block::Calendar => tr("Calendar"),
        Block::Music => tr("Music"),
        Block::Todo => tr("To do"),
        Block::Recent => tr("Recent"),
        Block::Mixer => tr("Volume"),
        Block::Notes => tr("Notifications"),
        Block::Places => tr("Folders of Windows"),
    }
}
/// What a block looks like from afar.
fn glyph(b: Block) -> char {
    match b {
        Block::Pinned => g::PIN,
        Block::Calendar => g::CALENDAR,
        Block::Music => g::HEADPHONES,
        Block::Todo => g::TODO,
        Block::Recent => g::FILE,
        Block::Mixer => g::SPEAKER,
        Block::Notes => g::BELL,
        Block::Places => g::FOLDER,
    }
}
/// Blocks as a small picture, as large as they fit.
pub fn preview(ui: &Ui, r: Rect, tiles: &[Tile]) {
    let sizes: Vec<_> = tiles.iter().map(|t| (t.w, t.h)).collect();
    let (at, rows) = hub::pack(&sizes, hub::COLS);
    let one = (r.w / hub::COLS as f32, (r.h / rows.max(1) as f32).min(r.w / hub::COLS as f32 * 0.62));
    let top = r.cy() - one.1 * rows as f32 / 2.0;
    for (t, (x, y)) in tiles.iter().zip(at) {
        let q = rect(r.x + x as f32 * one.0, top + y as f32 * one.1, t.w as f32 * one.0, t.h as f32 * one.1).inset(1.5, 1.5);
        ui.p.fill(q, 4.0, ui.c.track);
        ui.p.icon(glyph(t.block), q, 11.0, ui.c.dim);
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
    let n = ((w / 90.0) as usize).max(1);
    (n, w / n as f32)
}
/// What a block, or its corner, is called while it is dragged.
const MOVE: &str = "block:";
const SIZE: &str = "size:";
fn held(st: &State) -> Option<(Block, bool, f32, f32)> {
    let (id, x, y) = st.carry.as_ref().filter(|_| st.arranging)?;
    let (n, size) = id.strip_prefix(MOVE).map(|n| (n, false)).or(id.strip_prefix(SIZE).map(|n| (n, true)))?;
    Some((*Block::ALL.get(n.parse::<usize>().ok()?)?, size, *x, *y))
}
/// The blocks as they will be when what is dragged is let go.
pub fn arranged(st: &State, room: f32) -> Vec<Tile> {
    let all = &st.cfg.hub.tiles;
    let Some((b, size, x, y)) = held(st) else { return all.clone() };
    // From where they were, so that nothing runs away from the pointer.
    let was = laid(st, room, all).0;
    if size {
        let Some((_, r)) = was.iter().find(|p| p.0 == b) else { return all.clone() };
        let cells = |long: f32, one: f32| ((long + GAP) / (one + GAP)).round().max(1.0) as usize;
        return hub::sized(all, b, cells(x - r.x, CELL.0).min(cols(room)), cells(y - r.y, CELL.1));
    }
    match was.iter().find(|p| p.1.inset(-GAP / 2.0, -GAP / 2.0).contains(x, y)) {
        Some((onto, _)) => hub::moved(all, b, *onto),
        None => all.clone(),
    }
}
/// Every block on show with its place, and how tall they are together.
pub fn places(st: &State, room: f32) -> (Vec<(Block, Rect)>, f32) {
    laid(st, room, &arranged(st, room))
}
fn laid(st: &State, room: f32, all: &[Tile]) -> (Vec<(Block, Rect)>, f32) {
    let cols = cols(room);
    let long = |n: usize, one: f32| n as f32 * (one + GAP) - GAP;
    let tiles: Vec<_> = all.iter().filter(|t| t.block != Block::Recent || st.cfg.search.recent).collect();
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
            Block::Mixer => mixer(ui, a, head),
            Block::Places => folders(ui, a),
            _ if ui.st.presenting() => ui.empty(a, g::HIDE, tr("Hidden while you present"), ""),
            Block::Todo => todo(ui, a, head),
            Block::Notes => notes(ui, a, head),
            _ => recent(ui, a),
        }
    }
}

/// The blocks that are not on show.
fn missing(st: &State) -> Vec<Block> {
    let there = |b: Block| st.cfg.hub.tiles.iter().any(|t| t.block == b) && (b != Block::Recent || st.cfg.search.recent);
    Block::ALL.iter().copied().filter(|b| !there(*b)).collect()
}
/// How tall the list of them is.
pub fn spare(st: &State, room: f32) -> f32 {
    match missing(st).len() {
        0 => 0.0,
        n => NAME + n.div_ceil(cols(room)) as f32 * CHIP,
    }
}
/// What moves the blocks, changes their size, takes them away and adds others. It covers what they do otherwise.
pub fn arrange(ui: &mut Ui, room: f32) {
    let (st, c) = (ui.st, ui.c);
    ui.out.spots.clear();
    let (all, high) = places(st, room);
    let held = held(st);
    let number = |b: Block| Block::ALL.iter().position(|x| *x == b).unwrap_or(0);
    for (b, r) in all {
        let on = held.is_some_and(|h| h.0 == b);
        ui.p.fill(r, 16.0, c.solid.alpha(0.45));
        ui.p.stroke(r.inset(1.0, 1.0), 15.0, if on { 2.0 } else { 1.2 }, if on { c.accent } else { c.faint });
        ui.spot(r, name(b), 16.0, Act::None).drag = Some(format!("{MOVE}{}", number(b)));
        let x = rect(r.right() - 34.0, r.y + 6.0, 28.0, 28.0);
        ui.p.circle(x.cx(), x.cy(), 14.0, c.solid);
        ui.icon_button(x, g::CLOSE, tr("Remove"), Act::Block(b)).detail = name(b).into();
        let q = rect(r.right() - 32.0, r.bottom() - 32.0, 30.0, 30.0);
        for (x, y) in [(0.0, 0.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 6.0), (6.0, -6.0), (6.0, 6.0)] {
            ui.p.circle(q.cx() + x, q.cy() + y, 1.7, if on { c.accent } else { c.text });
        }
        let s = ui.spot(q, tr("Resize"), 9.0, Act::None);
        s.drag = Some(format!("{SIZE}{}", number(b)));
        s.detail = name(b).into();
    }
    let more = missing(st);
    if !more.is_empty() {
        let mut a = ui.p.area();
        a.cut_top(high);
        ui.text(tr("Add a block"), a.cut_top(NAME).inset(6.0, 0.0), 12.5, 600, c.dim);
        for row in more.chunks(cols(room)) {
            for (b, r) in row.iter().zip(a.cut_top(CHIP).columns(cols(room), GAP)) {
                ui.button(r.inset(0.0, 3.0), Some(glyph(*b)), name(*b), Kind::Normal, Act::Block(*b));
            }
        }
    }
    if let Some((b, false, x, y)) = held {
        let r = rect(x - 24.0, y - 24.0, 48.0, 48.0);
        ui.p.fill(r, 16.0, c.accent);
        ui.p.icon(glyph(b), r, 18.0, c.on_accent);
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
    let st = ui.st;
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
        more(ui, head, st.todos.len() - fit, What::Home);
    }
}
/// How many do not fit, and the way to where they all are.
fn more(ui: &mut Ui, head: Rect, n: usize, to: What) {
    let r = rect(head.right() - 40.0, head.y + 2.0, 40.0, head.h - 4.0);
    ui.spot(r, tr("Show everything"), 8.0, Act::Open(to));
    ui.center(&format!("+{n}"), r, 12.0, 600, ui.c.dim);
}

/// The PC and the apps that make a sound, each with its own volume.
fn mixer(ui: &mut Ui, mut a: Rect, head: Rect) {
    use super::bar::volume_glyph;
    use super::quick::{level, player, LEVEL};
    let (st, c) = (ui.st, ui.c);
    let muted = st.sound.muted;
    level(ui, a.cut_top(LEVEL), if muted { 0.0 } else { st.sound.volume }, volume_glyph(st), tr("Volume"), Slide::Volume, Some(muted));
    let all = &st.sound.sessions;
    let fit = (a.h / PLAYER) as usize;
    for s in all.iter().take(fit) {
        player(ui, a.cut_top(PLAYER), s);
    }
    if all.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(30.0).inset(4.0, 0.0), 12.5, 400, c.faint);
    }
    if all.len() > fit {
        more(ui, head, all.len() - fit, What::Quick(Quick::Sound));
    }
}

fn notes(ui: &mut Ui, mut a: Rect, head: Rect) {
    let st = ui.st;
    if st.notes_denied {
        let r = a.cut_bottom(32.0).center(160.0, 28.0);
        ui.text(tr("Windows is not sharing notifications"), a.inset(4.0, 0.0), 12.5, 400, ui.c.dim);
        ui.button(r, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        return;
    }
    if st.notes.is_empty() {
        return ui.empty(a, g::BELL, tr("No notifications"), "");
    }
    let mut head = head;
    ui.icon_button(head.cut_right(24.0).center(24.0, 24.0), g::DELETE, tr("Clear all notifications"), Act::NotesClear);
    let fit = (a.h / NOTE) as usize;
    for n in st.notes.iter().take(fit) {
        super::home::note(ui, a.cut_top(NOTE), n);
    }
    if st.notes.len() > fit {
        more(ui, head, st.notes.len() - fit, What::Home);
    }
}

pub fn place(p: Known) -> &'static str {
    match p {
        Known::Desktop => tr("Desktop"),
        Known::Downloads => tr("Downloads"),
        Known::Documents => tr("Documents"),
        Known::Pictures => tr("Pictures"),
        Known::Music => tr("Music"),
        Known::Videos => tr("Videos"),
    }
}
/// The folders of the user, wherever they were moved to.
fn folders(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let cols = ((a.w / 62.0) as usize).max(1);
    for row in st.places.chunks(cols).take((a.h / PLACE) as usize) {
        for ((p, path), r) in row.iter().zip(a.cut_top(PLACE).columns(cols, 0.0)) {
            let q = r.inset(1.0, 1.0);
            ui.spot(q, place(*p), 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
            ui.picture(&IconRef::File(path.clone()), rect(q.cx() - 17.0, q.y + 8.0, 34.0, 34.0));
            ui.center(place(*p), rect(q.x, q.bottom() - 26.0, q.w, 18.0), 11.0, 400, ui.c.text);
        }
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
