//! Start and search are one panel: typing turns the first into the second.
use super::hub;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Folder;
use smooth_core::i18n::tr;
use smooth_core::start::{places, Aim, Place};
use smooth_core::{rect, Rect};

pub const PAD: f32 = 18.0;
const COLS: usize = 6;
pub const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The line above the pins.
pub const HEAD: f32 = 30.0;
/// How wide the panel is.
const W: f32 = 640.0;
/// The way back and the name of an open folder.
const NAME: f32 = 48.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else what Windows has in its Start menu or on its taskbar.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None if !st.windows_pins.is_empty() => st.windows_pins.clone(),
        None => st.pins().to_vec(),
    }
}
/// The folder that is open, unless its apps have been taken out meanwhile.
pub fn opened(st: &State) -> Option<&Folder> {
    let id = st.start_folder.as_ref()?;
    st.cfg.bar.start_folders.iter().find(|f| f.id == *id)
}
/// The apps in it that are pinned, in its own order.
pub fn inside(st: &State) -> Vec<String> {
    let Some(f) = opened(st) else { return vec![] };
    let pins = pinned(st);
    f.apps.iter().filter(|a| pins.contains(a)).cloned().collect()
}
/// Where the pins are in the list.
pub struct Grid {
    pub x: f32,
    pub y: f32,
    pub cols: usize,
    /// How wide each is.
    pub w: f32,
}
impl Grid {
    fn cell(&self, i: usize) -> Rect {
        rect(self.x + (i % self.cols) as f32 * self.w, self.y + (i / self.cols) as f32 * TILE, self.w, TILE)
    }
}
fn width(st: &State, ctx: Ctx) -> f32 {
    let room = crate::layout::free(st, ctx).0;
    if st.cfg.hub.on {
        hub::width(room).min(room)
    } else {
        W.min(room)
    }
}
/// Apps next to each other across all of the panel.
fn across(st: &State, ctx: Ctx) -> usize {
    if st.cfg.hub.on {
        (((width(st, ctx) - 2.0 * PAD) / 100.0) as usize).max(1)
    } else {
        COLS
    }
}
fn grid(st: &State, ctx: Ctx) -> Option<Grid> {
    let blocks = st.cfg.hub.on && opened(st).is_none();
    if blocks {
        return hub::pins(st, crate::layout::free(st, ctx).0);
    }
    let cols = across(st, ctx);
    let y = if opened(st).is_some() { 0.0 } else { HEAD };
    Some(Grid { x: 0.0, y, cols, w: (width(st, ctx) - 2.0 * PAD) / cols as f32 })
}
/// How many places there are above the rest.
pub fn count(st: &State) -> usize {
    match opened(st) {
        Some(_) => inside(st).len(),
        None => places(&pinned(st), &st.cfg.bar.start_folders).len(),
    }
}
/// Where the pin that is being dragged would go.
pub fn aimed(st: &State, ctx: Ctx) -> Option<Aim> {
    let (id, x, y) = st.carry.as_ref()?;
    let pins = pinned(st);
    let g = grid(st, ctx)?;
    let (n, from, joins) = match opened(st) {
        Some(_) => {
            let all = inside(st);
            (all.len(), all.iter().position(|a| a == id)?, false)
        }
        None => {
            let all = places(&pins, &st.cfg.bar.start_folders);
            let from = all.iter().position(|p| p.id() == id)?;
            (all.len(), from, all[from].folder.is_none())
        }
    };
    smooth_core::start::aim(n, g.cols, (x - g.x) / g.w, (y - g.y) / TILE, from, joins)
}
/// The apps listed below the pins.
fn listed(st: &State) -> Vec<&smooth_platform::apps::App> {
    st.apps.iter().filter(|a| !a.tool).collect()
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    // An open folder leaves the panel as it is.
    let pins = places(&pinned(st), &st.cfg.bar.start_folders).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = recent(st).div_ceil(2) as f32;
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = match listed(st).is_empty() {
        true => 0.0,
        false if st.all_apps => 34.0 + 2.4 * TILE,
        false => 34.0,
    };
    let list = if st.cfg.hub.on {
        let room = crate::layout::free(st, ctx).0;
        hub::places(st, room).1 + if st.arranging { hub::spare(st, room) } else { apps }
    } else {
        HEAD + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps
    };
    // It leaves the bar free.
    let high = crate::layout::free(st, ctx).1;
    (width(st, ctx), (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(high))
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    if opened(st).is_some() {
        let mut head = a.cut_top(NAME);
        head.cut_bottom(10.0);
        ui.icon_button(head.cut_left(38.0).center(36.0, 36.0), g::BACK, tr("Back"), Act::StartFolder(None));
        head.cut_left(8.0);
        ui.field(head.cut_left(300.0), Field::Folder, tr("Name of the folder"), None, 13.5);
        ui.out.body = Some((a, count(st).div_ceil(across(st, ui.ctx)).max(1) as f32 * TILE));
        return foot_line(ui, foot);
    }
    let above = if st.cfg.hub.on {
        let room = crate::layout::free(st, ui.ctx).0;
        hub::places(st, room).1 + if st.arranging { hub::spare(st, room) } else { 0.0 }
    } else {
        HEAD + count(st).div_ceil(COLS).max(1) as f32 * TILE + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
    };
    let list = above
        + match listed(st).len() {
            _ if st.arranging => 0.0,
            0 => 0.0,
            n if st.all_apps => 34.0 + n.div_ceil(across(st, ui.ctx)) as f32 * TILE,
            _ => 34.0,
        };
    ui.out.body = Some((a, list));

    foot_line(ui, foot);
}
/// Who is signed in, and the way out.
fn foot_line(ui: &mut Ui, mut foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.arranging {
        ui.button(foot.cut_right(ui.p.measure(tr("Done"), 13.0, 600) + 44.0).inset(0.0, 3.0), None, tr("Done"), Kind::Primary, Act::ArrangeBlocks);
        foot.cut_right(8.0);
        if !st.blocks.is_empty() {
            ui.button(foot.cut_right(ui.p.measure(tr("Undo"), 13.0, 600) + 56.0).inset(0.0, 3.0), Some(g::UNDO), tr("Undo"), Kind::Normal, Act::BlocksUndo);
            foot.cut_right(8.0);
        }
        return ui.text(tr("Drag a block to move it, or its corner to resize it"), foot.inset(6.0, 0.0), 12.5, 400, c.dim);
    }
    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = st.cfg.general.name.as_str();
    match name.chars().next() {
        Some(i) => ui.center(&i.to_uppercase().collect::<String>(), pic, 13.5, 600, c.on_accent),
        None => ui.p.icon(g::PERSON, pic, 14.0, c.on_accent),
    }
    ui.text(if name.is_empty() { tr("Account settings") } else { name }, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
    if st.cfg.hub.on && opened(st).is_none() {
        let l = tr("Arrange the blocks");
        ui.icon_button(foot.cut_right(40.0).center(36.0, 36.0), g::EDIT, l, Act::ArrangeBlocks).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent && !st.presenting() {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let cols = across(st, ui.ctx);
    if opened(st).is_some() {
        let apps = inside(st);
        for row in apps.chunks(cols) {
            for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
                tile(ui, r, id);
                carried(ui, id);
            }
        }
        return carry(ui);
    }
    let pins = pinned(st);
    if st.cfg.hub.on {
        let room = crate::layout::free(st, ui.ctx).0;
        hub::draw(ui, room);
        a.cut_top(hub::places(st, room).1);
    } else {
        ui.text(tr("Pinned"), a.cut_top(HEAD).inset(6.0, 0.0), 13.0, 600, c.dim);
        if pins.is_empty() {
            ui.text(tr("Right-click an app to pin it here"), a.inset(6.0, 0.0).cut_top(TILE), 13.0, 400, c.faint);
        }
        a.cut_top(count(st).div_ceil(COLS).max(1) as f32 * TILE);
    }
    if let Some(g) = grid(st, ui.ctx) {
        for (i, p) in places(&pins, &st.cfg.bar.start_folders).iter().enumerate() {
            pin(ui, g.cell(i), p);
            carried(ui, p.id());
        }
    }
    if st.cfg.hub.on && st.arranging {
        return hub::arrange(ui, crate::layout::free(st, ui.ctx).0);
    }
    if recent(st) > 0 && !st.cfg.hub.on {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for (f, r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                file(ui, r.inset(2.0, 2.0), f);
            }
        }
    }
    // The list takes a moment after the start.
    let apps = listed(st);
    if !apps.is_empty() {
        // Only the heading, until a click brings the list.
        let mut r = a.cut_top(34.0).cut_left(ui.p.measure(tr("All apps"), 13.0, 600) + 44.0);
        ui.spot(r.inset(0.0, 3.0), tr("All apps"), 9.0, Act::AllApps).role = Role::Toggle(st.all_apps);
        ui.p.icon(g::DOWN, r.cut_right(24.0), 9.0, c.dim);
        ui.text(tr("All apps"), r.inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in apps.chunks(cols).filter(|_| st.all_apps) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            tile(ui, r, &app.id);
        }
    }
    carry(ui);
}

/// A file and how long ago it was used.
pub fn file(ui: &mut Ui, mut r: Rect, f: &smooth_platform::apps::Recent) {
    ui.spot(r, &f.name, 12.0, Act::Url(f.path.clone())).alt = Act::Open(What::Menu(Menu::File(f.path.clone())));
    r.cut_left(8.0);
    ui.picture(&IconRef::File(f.path.clone()), r.cut_left(28.0).center(26.0, 26.0));
    r.cut_left(10.0);
    let y = r.cy() - 18.0;
    ui.text(&f.name, rect(r.x, y, r.w, 18.0), 12.5, 400, ui.c.text);
    ui.text(&super::home::ago(ui.st, f.at), rect(r.x, y + 18.0, r.w, 16.0), 11.0, 400, ui.c.faint);
}

/// An app or a folder among the pins.
fn pin(ui: &mut Ui, r: Rect, p: &Place) {
    let Some(f) = p.folder else { return tile(ui, r, p.id()) };
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &f.name, 16.0, Act::StartFolder(Some(f.id.clone()))).alt = Act::Open(What::Menu(Menu::StartFolder(f.id.clone())));
    draw_sprite(ui.p, &ui.c, &portraits(ui.st, p), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&f.name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}
fn portraits(st: &State, p: &Place) -> Drawn {
    Drawn::Folder(p.apps.iter().take(4).map(|a| super::bar::portrait(st, a)).collect())
}
/// What was painted last can be dragged under this name.
fn carried(ui: &mut Ui, id: &str) {
    if let Some(s) = ui.out.spots.last_mut() {
        s.drag = Some(id.into());
    }
}
/// The pin on the pointer, on top of everything, and a mark where it would go.
fn carry(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some((id, x, y)) = &st.carry else { return };
    let Some(g) = grid(st, ui.ctx) else { return };
    match aimed(st, ui.ctx) {
        Some(Aim::Onto(i)) => ui.p.stroke(g.cell(i).inset(5.0, 4.0), 15.0, 2.0, c.accent),
        // After the last one of a full row it is still that row.
        Some(Aim::Before(i)) => {
            let (r, after) = if i > 0 && i % g.cols == 0 && i == count(st) { (g.cell(i - 1), true) } else { (g.cell(i), false) };
            let x = if after { r.right() - 2.0 } else { r.x + 1.0 };
            ui.p.fill(rect(x - 1.5, r.y + 14.0, 3.0, r.h - 28.0), 1.5, c.accent);
        }
        None => {}
    }
    let r = rect(x - 24.0, y - 24.0, 48.0, 48.0);
    ui.p.fill(r.inset(-4.0, -4.0), 16.0, c.solid);
    let pins = pinned(st);
    match places(&pins, &st.cfg.bar.start_folders).iter().find(|p| p.folder.is_some() && p.id() == id) {
        Some(p) => draw_sprite(ui.p, &c, &portraits(st, p), r.inset(4.0, 4.0)),
        None => {
            let key = st.cfg.bar.icons.get(id).map_or(id.as_str(), |s| s.as_str());
            ui.picture(&IconRef::App(key.into()), r.inset(4.0, 4.0));
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
