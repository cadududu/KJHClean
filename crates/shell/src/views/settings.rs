//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use crate::update::Update;
use crate::views::bar::{PANES, START};
use smooth_core::color::Color;
use smooth_core::config::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::keys::{Keys, Shortcut, Trouble, WIN};
use smooth_core::themes::{self, Skin};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use smooth_platform::mail::State as MailState;
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
/// The air beside the words of a row. What lights up under the pointer reaches this far.
const EDGE: f32 = 10.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Islands => (g::PIECES, tr("Islands")),
        Page::Home => (g::HOME, tr("Pill and panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Calendars and accounts")),
        Page::Weather => (g::SUN, tr("Weather")),
        Page::Mail => (g::MAIL, tr("E-mail")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}
/// The place in the list on the left.
fn place(p: Page) -> (char, &'static str) {
    if p.service() {
        (g::LINK, tr("Accounts and services"))
    } else {
        page(p)
    }
}

fn facet(f: Facet) -> &'static str {
    match f {
        Facet::Themes => tr("Themes"),
        Facet::Colours => tr("Colours"),
        Facet::Shape => tr("Shape"),
        Facet::Motion => tr("Motion"),
    }
}

/// What is looked for in the settings.
fn query(st: &State) -> &str {
    st.draft(Field::Find).trim()
}
pub fn finding(st: &State) -> bool {
    !query(st).is_empty()
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let finding = finding(ui.st);
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(30.0).center(30.0, 30.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    let r = nav.cut_top(34.0);
    ui.field(r, Field::Find, tr("Find a setting"), Some(g::SEARCH), 13.0);
    if finding {
        ui.icon_button(rect(r.right() - 32.0, r.y + 2.0, 30.0, 30.0), g::CLOSE, tr("Clear the search"), Act::Open(What::Settings(p)));
    }
    nav.cut_top(8.0);
    // On a low screen they stand closer together.
    let step = (nav.h / Page::NAV.len() as f32).min(42.0);
    for x in Page::NAV {
        let r = nav.cut_top(step).inset(0.0, 1.5);
        let on = (x == p || x.service() && p.service()) && !finding;
        let (gl, name) = place(x);
        if on {
            ui.p.fill(r, 12.0, c.card);
            ui.p.fill(rect(r.x + 1.0, r.cy() - 8.0, 3.0, 16.0), 1.5, c.accent);
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    for (gl, name, act) in [(g::CLOSE, tr("Close"), Act::Close), (g::MINIMIZE, tr("Minimize"), Act::Tuck)] {
        let r = head.cut_right(34.0).center(32.0, 32.0);
        head.cut_right(4.0);
        ui.p.fill(r, 16.0, c.card);
        let away = matches!(act, Act::Tuck);
        let s = ui.icon_button(r, gl, name, act);
        if away {
            s.tip = Some(tr("Minimize: opening the settings again brings them back as they were").into());
        }
    }
    ui.text(if finding { tr("Search") } else { place(p).1 }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    if finding {
        let h = found(ui, rect(0.0, 0.0, a.w, 1e5), true);
        if h > 0.0 {
            ui.out.body = Some((a, h + 12.0));
        } else {
            ui.empty(a, g::SEARCH, tr("Nothing found"), query(ui.st));
        }
        return;
    }
    if p == Page::Look {
        facets(ui, a.cut_top(46.0));
    }
    if p.service() {
        let r = a.cut_top(46.0);
        let tabs = Page::SERVICES.map(|x| (page(x).1.to_string(), x == p, Act::Open(What::Settings(x))));
        ui.segments(rect(r.x, r.y, r.w, 36.0), &tabs);
    }
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, find: None, first: true };
        let f = l.ui.st.facet;
        rows(&mut l, p, f);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

/// The parts of the page, and the way back. They stay while the rest scrolls.
fn facets(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let mut r = rect(r.x, r.y, r.w, 36.0);
    let mut way = r.cut_right(76.0);
    way.cut_left(8.0);
    ui.segments(r, &Facet::ALL.map(|f| (facet(f).to_string(), f == st.facet, Act::Facet(f))));
    for (gl, name, back) in [(g::UNDO, tr("Undo"), true), (g::REDO, tr("Redo"), false)] {
        let q = way.cut_left(34.0).center(34.0, 34.0);
        // Without anything to do it stays in its place, so that the other one does not move.
        if st.looks.can(back) {
            ui.icon_button(q, gl, name, Act::Restyle(back));
        } else {
            ui.p.icon(gl, q, 15.0, ui.c.faint.alpha(ui.c.faint.a * 0.5));
            let s = ui.spot(q, name, 17.0, Act::None);
            (s.glow, s.detail) = (None, tr("Nothing yet").into());
        }
    }
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    if finding(ui.st) {
        found(ui, a, false);
    } else {
        let f = ui.st.facet;
        rows(&mut List { ui, a, dry: false, find: None, first: true }, p, f);
    }
}

/// The settings that were looked for, from all pages, ready to be used. Returns how tall the list is.
fn found(ui: &mut Ui, a: Rect, dry: bool) -> f32 {
    let mut find = Find { query: query(ui.st), a, dry, page: Page::General, facet: None, section: String::new(), headed: false };
    for p in Page::ALL {
        let parts: Vec<Option<Facet>> = if p == Page::Look { Facet::ALL.map(Some).into() } else { vec![None] };
        for f in parts {
            (find.page, find.facet, find.headed) = (p, f, false);
            find.section.clear();
            // Whatever the page draws by itself goes nowhere: only rows that were found have a place.
            let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, find: Some(find), first: true };
            let name = f.map_or(page(p).1, facet);
            if l.wanted(name, "", &[]) || f == Some(Facet::Themes) && l.wanted(page(p).1, "", &[]) {
                l.link(name, "");
            }
            rows(&mut l, p, f.unwrap_or_default());
            find = l.find.take().unwrap();
        }
    }
    a.h - find.a.h
}

/// Looking for settings: the rows of all pages run through this, and the ones that match get a place.
struct Find<'q> {
    query: &'q str,
    /// The room that is left.
    a: Rect,
    dry: bool,
    page: Page,
    facet: Option<Facet>,
    section: String,
    /// The name of the page is there already.
    headed: bool,
}
impl Find<'_> {
    /// Where it is, for people.
    fn at(&self) -> String {
        let p = page(self.page).1;
        match self.facet {
            Some(f) => format!("{p} · {}", facet(f)),
            None if self.page.service() => format!("{} · {p}", place(self.page).1),
            None => p.to_string(),
        }
    }
    fn go(&self) -> Act {
        self.facet.map_or(Act::Open(What::Settings(self.page)), Act::Facet)
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    find: Option<Find<'a>>,
    /// Nothing is above the next row that it had to be set apart from.
    first: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    /// Whether this row belongs in the list. `more`: other words it can be found by.
    fn wanted(&self, title: &str, sub: &str, more: &[&str]) -> bool {
        self.find.as_ref().is_none_or(|f| {
            let own: Vec<&str> = [title, sub, &f.section].into_iter().chain(more.iter().copied()).collect();
            smooth_core::search::within(f.query, &own, &f.at())
        })
    }
    /// The place for a row of that height.
    fn place(&mut self, h: f32) -> Option<Rect> {
        let Some(f) = &mut self.find else {
            let r = self.a.cut_top(h);
            return (!self.dry).then_some(r);
        };
        if !std::mem::replace(&mut f.headed, true) {
            f.a.cut_top(8.0);
            self.first = true;
            let r = f.a.cut_top(28.0).inset(EDGE, 0.0);
            if !f.dry {
                self.ui.text(&f.at(), r, 12.5, 600, self.ui.c.dim);
            }
        }
        let r = f.a.cut_top(h);
        (!f.dry).then_some(r)
    }
    /// Something that can only be used on its own page: the way there.
    fn link(&mut self, title: &str, sub: &str) {
        let Some(act) = self.find.as_ref().map(|f| f.go()) else { return };
        let label = tr("Open");
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.card(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail = title.into();
        }
    }
    fn section(&mut self, s: &str) {
        if let Some(f) = &mut self.find {
            f.section = s.into();
            return;
        }
        self.a.cut_top(if self.first { 2.0 } else { 14.0 });
        self.first = true;
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(EDGE, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// The frame of one setting, with a control of width `ctl`; returns the place for it.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if !self.wanted(title, sub, &[]) {
            return None;
        }
        self.card(title, sub, ctl)
    }
    /// The same, once it is known that it belongs in the list.
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.place(if sub.is_empty() { 48.0 } else { 58.0 });
        let first = std::mem::replace(&mut self.first, false);
        let r = r?;
        let c = self.ui.c;
        if !first {
            self.rule(r);
        }
        let r = r.inset(0.0, 2.0);
        if self.find.is_none() && self.ui.st.sought == Some(title) {
            self.ui.out.ring = Some((r, 12.0));
        }
        let q = r.inset(EDGE, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(q)
    }
    /// The thin line between two rows.
    fn rule(&self, r: Rect) {
        self.ui.p.fill(rect(r.x + EDGE, r.y, r.w - 2.0 * EDGE, 1.0), 0.0, self.ui.c.line);
    }
    /// What few people need, one click away. Whoever searches finds it like everything else.
    fn more(&mut self, f: impl FnOnce(&mut Self)) {
        if self.find.is_some() {
            return f(self);
        }
        let open = self.ui.st.more;
        self.a.cut_top(10.0);
        let r = self.a.cut_top(40.0);
        if !self.dry {
            let c = self.ui.c;
            let label = if open { tr("Fewer options") } else { tr("More options") };
            let w = self.ui.p.measure(label, 13.0, 600).ceil();
            let q = rect(r.x, r.y + 3.0, w + 2.0 * EDGE + 24.0, 34.0);
            self.ui.text(label, rect(q.x + EDGE, q.y, w + 2.0, q.h), 13.0, 600, c.dim);
            self.ui.p.icon(if open { g::CLOSE } else { g::DOWN }, rect(q.x + EDGE + w + 8.0, q.y, 14.0, q.h), 10.0, c.dim);
            self.ui.spot(q, label, 12.0, Act::More).role = Role::Toggle(open);
        }
        self.first = true;
        if open {
            f(self);
        }
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: impl Fn(&mut Config) + 'static) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    /// One that is of no use now, and why.
    fn barred(&mut self, title: &str, why: &str) {
        if let Some(q) = self.row(title, why, 44.0) {
            let c = self.ui.c;
            let t = rect(q.right() - 42.0, q.cy() - 12.0, 42.0, 24.0);
            self.ui.p.stroke(t, 12.0, 1.0, c.line);
            self.ui.p.circle(t.x + 12.0, t.cy(), 7.0, c.track);
        }
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(q) = self.row(title, sub, 44.0) {
            self.ui.toggle(q, on, title, act);
            // The whole card answers and lights up, not a box inside of it.
            if let Some(s) = self.ui.out.spots.last_mut() {
                (s.r, s.glow) = (q.inset(-EDGE, 0.0), Some(12.0));
            }
        }
    }
    /// Many things that are simply on or off, two in a row.
    fn grid(&mut self, all: Vec<(&str, bool, Act)>) {
        if self.find.is_some() {
            return all.into_iter().for_each(|(title, on, act)| self.switch(title, "", on, act));
        }
        let mut all = all.into_iter();
        while let Some(one) = all.next() {
            let line = self.a.cut_top(46.0);
            if !std::mem::replace(&mut self.first, false) && !self.dry {
                self.rule(line);
            }
            let line = line.inset(0.0, 2.0);
            for ((title, on, act), r) in [Some(one), all.next()].into_iter().flatten().zip(line.columns(2, 12.0)) {
                if self.dry {
                    continue;
                }
                let q = r.inset(EDGE, 0.0);
                self.ui.text(title, rect(q.x, q.y, q.w - 52.0, q.h), 13.5, 400, self.ui.c.text);
                self.ui.toggle(q, on, title, act);
                if let Some(s) = self.ui.out.spots.last_mut() {
                    (s.r, s.glow) = (r, Some(12.0));
                }
            }
        }
    }
    /// The islands as blocks: those on the bar, in order, and the others below. All of them can be dragged.
    fn islands(&mut self) {
        const H: f32 = 34.0;
        let (st, c) = (self.ui.st, self.ui.c);
        let ((bar, other, _), held) = (st.arranged(), st.pieces.held);
        let on = bar.islands(other);
        let off: Vec<Island> = Island::ALL.iter().copied().filter(|i| !on.contains(i)).collect();
        let mut bins = Bins::default();
        for (all, title) in [(on, tr("On the bar")), (&off[..], tr("Not on the bar"))] {
            let here = std::ptr::eq(all, on);
            self.section(title);
            if self.find.is_some() {
                for name in all.iter().map(|i| island_name(*i)) {
                    if self.wanted(name, "", &[]) {
                        self.link(name, title);
                    }
                }
                continue;
            }
            let room = self.a.w - 24.0;
            let wide = |i: &Island| self.ui.p.measure(island_name(*i), 13.0, 600) + if bar.loose(*i, other) { 28.0 } else { 46.0 };
            let widths: Vec<f32> = all.iter().map(|i| wide(i).ceil()).collect();
            let places = smooth_core::layout::flow(&widths, room, H, Bins::GAP);
            let zone = self.a.cut_top(places.last().map_or(H, |r| r.bottom()) + 24.0);
            if self.dry {
                continue;
            }
            if here {
                use smooth_core::color::rgb;
                self.ui.p.fill_gradient(zone, 16.0, &[(0.0, rgb(0x3d5a99)), (0.55, rgb(0x8a6aa8)), (1.0, rgb(0xd98a7a))], true);
            } else {
                self.ui.p.fill(zone, 16.0, c.well);
            }
            let places: Vec<Rect> = places.iter().map(|r| r.offset(zone.x + 12.0, zone.y + 12.0)).collect();
            for (i, r) in all.iter().copied().zip(&places) {
                let name = island_name(i);
                let gone = held.is_some_and(|h| h.0 == i);
                if !gone {
                    self.block(i, *r, here, other);
                } else {
                    self.ui.p.stroke(r.inset(1.0, 1.0), H / 2.0, 1.5, c.dim);
                }
                let s = self.ui.spot(*r, name, H / 2.0, Act::Piece(i));
                s.detail = title.into();
                if here {
                    s.role = Role::Radio(st.pieces.chosen == Some(i));
                }
            }
            if all.is_empty() {
                self.ui.center(tr("All of them are on the bar"), zone, 12.5, 400, c.faint);
            }
            if here {
                (bins.bar, bins.on) = (zone, places);
            } else {
                bins.shelf = zone;
            }
        }
        if self.dry {
            return;
        }
        if let Some((i, x, y)) = held {
            match bins.at(x, y) {
                Some(Some((_, line))) => self.ui.p.fill(line.center(3.0, line.h), 1.5, smooth_core::color::Color::WHITE),
                Some(None) if bar.loose(i, other) => self.ui.p.stroke(bins.shelf.inset(1.0, 1.0), 15.0, 2.0, c.accent),
                _ => {}
            }
        }
        self.ui.out.bins = Some(bins);
    }
    fn block(&mut self, i: Island, r: Rect, on: bool, other: bool) {
        let (st, c) = (self.ui.st, self.ui.c);
        let q = r.h / 2.0;
        self.ui.p.fill(r, q, if on { c.solid } else { c.raised });
        if on && st.pieces.chosen == Some(i) {
            self.ui.p.stroke(r.inset(1.0, 1.0), q - 1.0, 2.0, c.accent);
        }
        let mut a = r.inset(14.0, 0.0);
        if !st.cfg.bar.loose(i, other) {
            self.ui.p.icon(g::LOCK, a.cut_right(12.0), 11.0, c.dim);
        }
        self.ui.text(island_name(i), a, 13.0, 600, c.text);
    }
    /// What can be done with the island that was clicked, without dragging anything.
    fn chosen(&mut self) {
        if self.find.is_some() {
            return;
        }
        let st = self.ui.st;
        let (bar, other, _) = st.arranged();
        let on = bar.islands(other);
        let Some((i, at)) = st.pieces.chosen.and_then(|i| Some((i, on.iter().position(|x| *x == i)?))) else {
            return self.note(tr("Drag them where you want them, here or on the bar itself. Click one for more."));
        };
        let loose = bar.loose(i, other);
        let off = tr("Remove");
        let w = if loose { self.ui.p.measure(off, 13.0, 600) + 32.0 } else { 0.0 };
        let about = match i {
            Island::Call => tr("Only during calls: Discord, TeamSpeak, Mumble, Zoom"),
            _ if loose => "",
            _ => tr("Always on the bar"),
        };
        if let Some(mut q) = self.row(island_name(i), about, w + 84.0) {
            if loose {
                self.ui.button(q.cut_right(w).center(w, 32.0), None, off, Kind::Normal, Act::Arrange(i, None)).detail = island_name(i).into();
                q.cut_right(8.0);
            }
            for (gl, what, to) in [(g::RIGHT, tr("Move forward"), at + 2), (g::LEFT, tr("Move back"), at.saturating_sub(1))] {
                self.ui.icon_button(q.cut_right(34.0).center(32.0, 32.0), gl, what, Act::Arrange(i, Some(to))).detail = island_name(i).into();
            }
        }
        if i == Island::Downloads {
            self.note(tr("It is on the bar only while something is coming down."));
        }
        if i == Island::Safe {
            self.note(tr("It locks after 5 minutes without use and whenever Windows is locked. What is in it never leaves this PC."));
        }
        // Down the side of a screen all of them are as wide as the bar.
        if i.steps() > 0 && !bar.edge.upright() {
            let now = bar.small(i);
            let all = [tr("Normal"), tr("Small"), tr("Smallest")];
            let all: Vec<Pick> = (0..=i.steps())
                .map(|n| {
                    let to = move |c: &mut Config| {
                        c.bar.small.insert(i, n);
                    };
                    (all[n as usize], n == now, Rc::new(to) as Change)
                })
                .collect();
            self.pick(tr("Size"), "", &all);
        }
        if i.timely() {
            let when = match i {
                Island::Timer => tr("It comes while a timer is running"),
                Island::Todo => tr("It comes while there is something to do"),
                Island::Mail => tr("It comes while there are unread messages"),
                Island::Agenda => tr("It comes while something is ahead today"),
                Island::Devices => tr("It comes while a device is connected"),
                _ => tr("It comes while the safe is open"),
            };
            self.toggle(tr("Only when there is something to show"), when, self.ui.st.cfg.bar.timely.contains(&i), move |c| {
                if c.bar.timely.contains(&i) {
                    c.bar.timely.retain(|x| *x != i);
                } else {
                    c.bar.timely.push(i);
                }
            });
        }
        if loose {
            let now = self.ui.st.cfg.bar.rank(i);
            let to = |label, r: Rank| (label, r == now, Rc::new(move |c: &mut Config| _ = c.bar.ranks.insert(i, r)) as Change);
            self.pick(tr("When the bar is full"), tr("All of them get smaller first"), &[to(tr("Essential"), Rank::Essential), to(tr("Normal"), Rank::Normal), to(tr("Can leave first"), Rank::Low)]);
        }
    }
    /// Themes, three in a row. One's own can be written to a file or thrown away.
    fn skins(&mut self, all: &[Skin], own: bool) {
        let (st, c) = (self.ui.st, self.ui.c);
        let now = Skin::of(&st.cfg.look, "");
        if self.find.is_some() {
            for (n, s) in all.iter().enumerate() {
                let name = if own { s.name.as_str() } else { ready_name(n) };
                if self.wanted(name, "", &[]) {
                    self.switch(name, "", s.alike(&now), Act::Wear(s.clone()));
                }
            }
            return;
        }
        for (row, some) in all.chunks(3).enumerate() {
            let line = self.a.cut_top(118.0).inset(0.0, 4.0);
            if self.dry {
                continue;
            }
            for ((n, s), r) in some.iter().enumerate().map(|(i, s)| (row * 3 + i, s)).zip(line.columns(3, 8.0)) {
                let on = s.alike(&now);
                let name = if own { s.name.as_str() } else { ready_name(n) };
                self.ui.p.fill(r, 14.0, c.card);
                self.ui.spot(r, name, 14.0, Act::Wear(s.clone())).role = Role::Radio(on);
                let mut q = r.inset(6.0, 6.0);
                miniature(self.ui, q.cut_top(66.0), s);
                let mut q = q.inset(8.0, 0.0);
                if own {
                    for (gl, what, act) in [(g::DELETE, tr("Delete"), Act::DropTheme(n)), (g::SAVE, tr("Save as a file"), Act::KeepTheme(n))] {
                        self.ui.icon_button(q.cut_right(26.0).center(26.0, 26.0), gl, what, act).detail = name.into();
                    }
                }
                self.ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
                if on {
                    self.ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
                }
            }
        }
    }
    /// The looks of Quick settings side by side, each as a small picture of itself.
    fn quick_looks(&mut self) {
        let line = self.a.cut_top(248.0).inset(0.0, 4.0);
        if self.dry {
            return;
        }
        let (now, c) = (self.ui.st.cfg.home.quick, self.ui.c);
        for (look, r) in QuickLook::ALL.iter().copied().zip(line.columns(QuickLook::ALL.len(), 8.0)) {
            let on = look == now;
            let name = quick_look_name(look);
            self.ui.p.fill(r, 14.0, c.card);
            let mut q = r.inset(6.0, 6.0);
            let picture = q.cut_top(200.0);
            self.ui.p.fill(picture, 10.0, c.solid);
            super::quick::preview(self.ui, picture, look);
            self.ui.center(name, q, 13.0, if on { 600 } else { 400 }, c.text);
            if on {
                self.ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
            }
            self.ui.spot(r, name, 14.0, Act::Set(Rc::new(move |c| c.home.quick = look))).role = Role::Radio(on);
        }
    }
    /// Blocks for Start that are ready to use, each as a small picture of itself.
    fn models(&mut self) {
        use smooth_core::hub::Model;
        let name = |m| match m {
            Model::Usual => tr("Usual"),
            Model::Work => tr("Work"),
            Model::Music => tr("Music"),
            Model::Everything => tr("Everything"),
        };
        let set = |m: Model| Rc::new(move |c: &mut Config| c.hub.tiles = m.tiles()) as Change;
        let now = self.ui.st.cfg.hub.tiles.clone();
        if self.find.is_some() {
            return self.pick(tr("Ready to use"), "", &Model::ALL.map(|m| (name(m), now == m.tiles(), set(m))));
        }
        let line = self.a.cut_top(142.0).inset(0.0, 4.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        for (m, r) in Model::ALL.into_iter().zip(line.columns(Model::ALL.len(), 8.0)) {
            let on = now == m.tiles();
            self.ui.p.fill(r, 14.0, c.card);
            let mut q = r.inset(8.0, 8.0);
            let label = q.cut_bottom(24.0);
            super::hub::preview(self.ui, q, &m.tiles());
            self.ui.center(name(m), label, 13.0, if on { 600 } else { 400 }, c.text);
            if on {
                self.ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
            }
            self.ui.spot(r, name(m), 14.0, Act::Set(set(m))).role = Role::Radio(on);
        }
    }
    /// What dances to the music, each as a small picture of itself.
    fn dances(&mut self) {
        let title = tr("Drawing of the sound");
        let all = Dance::ALL.iter().map(|d| (*d, dance_name(*d)));
        let set = |d: Dance| Rc::new(move |c: &mut Config| c.home.dance = d) as Change;
        let now = self.ui.st.cfg.home.dance;
        if self.find.is_some() {
            return self.pick(title, "", &all.map(|(d, name)| (name, d == now, set(d))).collect::<Vec<_>>());
        }
        self.note(title);
        let line = self.a.cut_top(92.0).inset(0.0, 4.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        for ((d, name), r) in all.zip(line.columns(Dance::ALL.len(), 8.0)) {
            let on = d == now;
            self.ui.p.fill(r, 14.0, c.card);
            let mut q = r.inset(6.0, 6.0);
            let picture = q.cut_top(46.0);
            self.ui.p.fill(picture, 10.0, c.solid);
            smooth_compose::parts::Wave::still(self.ui.p, picture.center(41.0, 24.0), c.accent, super::look(d));
            self.ui.center(name, q, 13.0, if on { 600 } else { 400 }, c.text);
            if on {
                self.ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
            }
            self.ui.spot(r, name, 14.0, Act::Set(set(d))).role = Role::Radio(on);
        }
    }
    /// Where the islands gather, each way on a small screen.
    fn alignments(&mut self, now: Along, edge: Edge, set: impl Fn(Along) -> Change) {
        let title = tr("Alignment");
        let all = [Along::Left, Along::Middle, Along::Dock, Along::Right].map(|a| (a, along_name(a, edge.upright())));
        if self.find.is_some() {
            return self.pick(title, "", &all.map(|(a, name)| (name, a == now, set(a))));
        }
        self.note(title);
        let line = self.a.cut_top(92.0).inset(0.0, 4.0);
        if !self.dry {
            let c = self.ui.c;
            for ((a, name), r) in all.into_iter().zip(line.columns(all.len(), 8.0)) {
                let on = a == now;
                self.ui.p.fill(r, 14.0, c.card);
                let mut q = r.inset(6.0, 6.0);
                let picture = q.cut_top(46.0);
                self.ui.p.fill(picture, 10.0, c.solid);
                if a.share() == 0.5 {
                    // The middle of the screen, to see what stands there.
                    let m = if edge.upright() { rect(picture.x + 4.0, picture.cy() - 0.5, picture.w - 8.0, 1.0) } else { rect(picture.cx() - 0.5, picture.y + 4.0, 1.0, picture.h - 8.0) };
                    self.ui.p.fill(m, 0.0, c.track);
                }
                for (r, apps) in gathered(picture.inset(6.0, 6.0), a, edge) {
                    self.ui.p.fill(r, 2.5, if apps { c.accent } else { c.dim });
                }
                self.ui.center(name, q, 12.5, if on { 600 } else { 400 }, c.text);
                if on {
                    self.ui.p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, c.accent);
                }
                let s = self.ui.spot(r, name, 14.0, Act::Set(set(a)));
                (s.role, s.detail) = (Role::Radio(on), title.into());
            }
        }
        if now == Along::Dock {
            self.note(tr("The other islands no longer push the apps aside"));
        }
    }
    /// Where notifications come up, each place on a small screen.
    fn perches(&mut self) {
        let title = tr("Where notifications appear");
        let (now, edge) = (self.ui.st.cfg.alerts.perch, self.ui.st.cfg.bar.edge);
        if self.find.is_some() {
            if self.wanted(title, perch_name(now), &Perch::ALL.iter().map(|p| perch_name(*p)).collect::<Vec<_>>()) {
                self.link(title, perch_name(now));
            }
            return;
        }
        self.note(&format!("{title}: {}", perch_name(now)));
        let line = self.a.cut_top(68.0).inset(0.0, 4.0);
        if self.dry {
            return;
        }
        let c = self.ui.c;
        for (p, r) in Perch::ALL.iter().copied().zip(line.columns(Perch::ALL.len(), 8.0)) {
            let on = p == now;
            self.ui.p.fill(r, 12.0, c.card);
            let q = r.inset(6.0, 6.0);
            self.ui.p.fill(q, 8.0, c.solid);
            let bar = match edge {
                Edge::Bottom => rect(q.x + 10.0, q.bottom() - 6.0, q.w - 20.0, 3.0),
                Edge::Top => rect(q.x + 10.0, q.y + 3.0, q.w - 20.0, 3.0),
                Edge::Left => rect(q.x + 3.0, q.y + 8.0, 3.0, q.h - 16.0),
                Edge::Right => rect(q.right() - 6.0, q.y + 8.0, 3.0, q.h - 16.0),
            };
            self.ui.p.fill(bar, 1.5, c.track);
            match p.cell() {
                None => self.ui.p.icon(g::CLOCK, q, 16.0, c.accent),
                Some((column, upper)) => {
                    let (w, h) = (q.w * 0.3, 9.0);
                    let x = q.x + 10.0 + (q.w - 20.0 - w) * column as f32 / 2.0;
                    self.ui.p.fill(rect(x, if upper { q.y + 9.0 } else { q.bottom() - 9.0 - h }, w, h), 3.0, c.accent);
                }
            }
            if on {
                self.ui.p.stroke(r.inset(1.0, 1.0), 11.0, 2.0, c.accent);
            }
            let s = self.ui.spot(r, perch_name(p), 12.0, Act::Set(Rc::new(move |c| c.alerts.perch = p)));
            (s.role, s.detail, s.tip) = (Role::Radio(on), title.into(), Some(perch_name(p).into()));
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        if !self.wanted(title, sub, &items.iter().map(|i| i.0).collect::<Vec<_>>()) {
            return;
        }
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * EDGE) * 0.62);
        let Some(q) = self.card(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// One of many: what is chosen now, and a menu with all of them.
    fn choice(&mut self, title: &str, sub: &str, now: &str, m: Menu) {
        let all: Vec<&str> = match m {
            Menu::Language => Language::ALL.iter().map(|l| language_name(*l)).collect(),
            Menu::Style => Style::ALL.iter().map(|s| style_name(*s)).collect(),
            Menu::Glass => Glass::ALL.iter().map(|g| glass_name(*g)).collect(),
            Menu::Mark => Mark::ALL.iter().map(|m| mark_name(*m)).collect(),
            _ => vec![now],
        };
        if !self.wanted(title, sub, &all) {
            return;
        }
        let w = self.ui.p.measure(now, 13.0, 600).ceil() + 52.0;
        if let Some(q) = self.card(title, sub, w) {
            let c = self.ui.c;
            let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
            self.ui.p.fill(r, 16.0, c.track);
            self.ui.spot(r, title, 16.0, Act::Open(What::Menu(m))).detail = now.into();
            self.ui.text(now, rect(r.x + 16.0, r.y, w - 48.0, r.h), 13.0, 600, c.text);
            self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 16.0, r.h), 10.0, c.dim);
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        if self.find.is_some() {
            // One field is being typed in already.
            if self.wanted(title, sub, &[]) {
                self.link(title, sub);
            }
            return;
        }
        let w = (self.a.w - 2.0 * EDGE) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    /// The card that connects an e-mail account.
    fn mail(&mut self) {
        let r = self.a.cut_top(368.0).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        use smooth_core::color::rgb;
        let c = self.ui.c;
        self.ui.p.fill(r, 18.0, c.card);
        let mut a = r.inset(((r.w - 380.0) / 2.0).max(16.0), 20.0);
        let top = a.cut_top(76.0);
        // The one in the middle lies on top of the others.
        for (gl, dx, size, colour) in [(g::KEY, -48.0, 50.0, rgb(0x2f7fe0)), (g::SHIELD, 48.0, 50.0, rgb(0x8257e6)), (g::MAIL, 0.0, 66.0, c.accent)] {
            let q = rect(top.cx() + dx - size / 2.0, top.cy() - size / 2.0, size, size);
            self.ui.p.fill(q.inset(-3.0, -3.0), size * 0.28 + 3.0, c.solid);
            self.ui.p.fill(q, size * 0.28, colour);
            self.ui.p.icon(gl, q, size * 0.42, if gl == g::MAIL { c.on_accent } else { Color::WHITE });
        }
        a.cut_top(8.0);
        self.ui.center(tr("Your e-mail on the bar"), a.cut_top(26.0), 17.0, 600, c.text);
        self.ui.center(tr("Gmail, with an app password"), a.cut_top(22.0), 12.5, 400, c.dim);
        a.cut_top(12.0);
        self.ui.field(a.cut_top(42.0), Field::MailAddress, tr("Your address"), Some(g::MAIL), 13.5);
        a.cut_top(8.0);
        let r = a.cut_top(42.0);
        self.ui.secret(r, Field::MailPassword, tr("App password"), Some(g::LOCK), 13.5);
        a.cut_top(10.0);
        self.ui.button(a.cut_top(40.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::MailPassword));
        let typed = self.ui.st.draft(Field::MailPassword);
        let n = typed.chars().filter(|c| !c.is_whitespace()).count();
        let (says, ink) = if n == 0 || smooth_core::mail::app_password(typed).is_some() {
            (tr("It goes into the Windows vault, on this PC only").to_string(), c.faint)
        } else if n == 16 {
            (tr("An app password has only small letters").to_string(), c.text)
        } else {
            (tr("{} of 16 letters").replace("{}", &n.to_string()), c.text)
        };
        self.ui.center(&says, a.cut_top(28.0), 12.0, 400, ink);
    }
    /// What opens with which keys. A click waits for new ones.
    fn keys(&mut self, s: Shortcut) {
        let (st, title) = (self.ui.st, shortcut_name(s));
        if self.find.is_some() {
            // Its page says what is wrong with the keys that were pressed.
            if self.wanted(title, "", &[]) {
                self.link(title, &st.cfg.keys.get(s).label());
            }
            return;
        }
        let (now, on) = (st.cfg.keys.get(s), st.recording.is_some_and(|r| r.0 == s));
        let sub = if now.with & WIN != 0 && !st.cfg.general.win_key && s != Shortcut::Clips {
            tr("Waits for “Windows key” to be switched on below")
        } else if now.of_windows() && now != Keys::default().get(s) {
            tr("The Windows shortcut with these keys is replaced")
        } else {
            ""
        };
        let label = if on {
            tr("Press the keys…").into()
        } else if now.some() {
            now.label()
        } else {
            tr("None").to_string()
        };
        let w = self.ui.p.measure(&label, 12.5, 600).ceil() + 28.0;
        if let Some(q) = self.row(title, sub, w) {
            let c = self.ui.c;
            let r = rect(q.right() - w, q.cy() - 15.0, w, 30.0);
            self.ui.p.fill(r, 10.0, if on { c.accent } else { c.track });
            self.ui.center(
                &label,
                r,
                12.5,
                600,
                if on {
                    c.on_accent
                } else if now.some() {
                    c.text
                } else {
                    c.faint
                },
            );
            let spot = self.ui.spot(q.inset(-EDGE, 0.0), title, 12.0, Act::Record(s));
            spot.detail = label;
        }
    }
    /// What each screen does in its own way, where there is more than one.
    fn screens(&mut self) {
        let (st, all) = (self.ui.st, &self.ui.st.displays);
        let n = st.display.min(all.len().saturating_sub(1));
        let Some(m) = all.get(n).filter(|_| all.len() > 1) else { return };
        let (bar, key) = (&st.cfg.bar, &m.key);
        self.section(tr("Each screen"));
        if self.find.is_none() {
            let r = self.a.cut_top(42.0).inset(0.0, 3.0);
            if !self.dry {
                let name = |k: usize| if all[k].primary { tr("Main screen").into() } else { tr("Screen {}").replace("{}", &(k + 1).to_string()) };
                let v: Vec<_> = (0..all.len()).map(|k| (name(k), k == n, Act::Display(k))).collect();
                self.ui.segments(r, &v);
            }
        }
        let set = |f: fn(&mut smooth_core::config::Bar, &str)| {
            let k = key.clone();
            move |c: &mut Config| f(&mut c.bar, &k)
        };
        let own = bar.screens.contains_key(key);
        let size = format!("{} × {}", m.w, m.h);
        if !own {
            return self.toggle(tr("This screen is different"), &size, false, set(|b, k| b.own(k, true)));
        }
        self.toggle(tr("This screen is different"), &size, true, set(|b, k| b.own(k, false)));
        let here = bar.on(key);
        let on = |f: Rc<dyn Fn(&mut Own)>| {
            let k = key.clone();
            Rc::new(move |c: &mut Config| f(c.bar.screens.entry(k.clone()).or_default())) as Change
        };
        let side = |label, e: Edge| (label, here.edge == e, on(Rc::new(move |s| s.edge = Some(e))));
        self.pick(tr("Place on the screen"), "", &[side(tr("Bottom"), Edge::Bottom), side(tr("Top"), Edge::Top), side(tr("Left"), Edge::Left), side(tr("Right"), Edge::Right)]);
        self.alignments(here.along, here.edge, |a| on(Rc::new(move |s| s.along = Some(a))));
        let thick = |label, t: f32| (label, here.thick == t, on(Rc::new(move |s| s.thick = Some(t))));
        self.pick(tr("Thickness"), "", &[thick(tr("Small"), THICK.0), thick(tr("Normal"), THICK.1), thick(tr("Large"), 56.0)]);
        let now = st.cfg.size_on(key);
        let size = |label, z: Size| (label, now == z, on(Rc::new(move |s| s.size = Some(z))));
        self.pick(tr("Size"), "", &[size(tr("Small"), Size::Small), size(tr("Normal"), Size::Normal), size(tr("Large"), Size::Large), size(tr("Larger"), Size::Larger)]);
        let (row, k, other) = (bar.screens.get(key).is_some_and(|s| s.row.is_some()), key.clone(), !m.primary);
        self.toggle(tr("Its own islands"), tr("Choose them on the Islands page, or drag them there"), row, move |c| c.bar.own_row(&k, other, !row));
        let hide = |label, h: Hide| (label, here.hide == h, on(Rc::new(move |s| s.hide = Some(h))));
        self.pick(tr("Hide by itself"), "", &[hide(tr("Never"), Hide::Never), hide(tr("When in the way"), Hide::Covered), hide(tr("Always"), Hide::Always)]);
        let space = tr("Keep space for the bar");
        match st.unreserved(here.hide) {
            Some(why) => self.barred(space, tr(why)),
            None => self.toggle(
                space,
                tr("Maximised windows end above it"),
                here.reserve_space,
                set(|b, k| {
                    let on = !b.reserve_on(k);
                    b.screens.entry(k.into()).or_default().reserve_space = Some(on);
                }),
            ),
        }
        self.button(tr("Do the same on every screen"), "", tr("Copy"), {
            let k = key.clone();
            Act::Set(Rc::new(move |c| c.spread(&k)))
        });
    }
    fn note(&mut self, s: &str) {
        if self.find.is_some() {
            return;
        }
        let w = self.a.w - 2.0 * EDGE;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + EDGE, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn style_name(s: Style) -> &'static str {
    match s {
        Style::Islands => tr("Islands"),
        Style::Strip => tr("Strip"),
        Style::Bare => tr("No background"),
        Style::Classic => tr("Classic"),
        Style::Line => tr("Line"),
    }
}
pub fn mark_name(m: Mark) -> &'static str {
    match m {
        Mark::Grow => tr("Growing line"),
        Mark::Dot => tr("Dot"),
        Mark::Short => tr("Short line"),
        Mark::Ground => tr("Highlighted background"),
        Mark::Off => tr("Off"),
    }
}
pub fn glass_name(g: Glass) -> &'static str {
    match g {
        Glass::Live => tr("Live"),
        Glass::Wallpaper => tr("Wallpaper"),
        Glass::Solid => tr("Solid"),
        Glass::Flat => tr("Flat frosted"),
        Glass::Clear => tr("Crystal"),
        Glass::Liquid => tr("Liquid"),
    }
}
/// Each in its own words, so that it can be found by whoever does not understand the one that is on.
pub fn language_name(l: Language) -> &'static str {
    match l {
        Language::Auto => tr("Automatic"),
        Language::Portuguese => "Português",
        Language::English => "English",
        Language::Spanish => "Español",
        Language::French => "Français",
        Language::Japanese => "日本語",
        Language::Simplified => "简体中文",
        Language::Traditional => "繁體中文",
        Language::Russian => "Русский",
    }
}
/// In the order of `themes::ready`.
fn ready_name(n: usize) -> &'static str {
    let all = [
        tr("Original"),
        tr("Midnight"),
        tr("Snow"),
        tr("Clear glass"),
        tr("Graphite"),
        tr("Sunset"),
        tr("Forest"),
        tr("Lavender"),
        tr("Cherry"),
        tr("Pure black"),
        tr("Coffee"),
        tr("Plum"),
        tr("Paper"),
        tr("Mint"),
        tr("Peach"),
        tr("Pink"),
    ];
    all.get(n).copied().unwrap_or_default()
}
fn perch_name(p: Perch) -> &'static str {
    match p {
        Perch::Clock => tr("Near the clock"),
        Perch::TopLeft => tr("Top left"),
        Perch::Top => tr("Top centre"),
        Perch::TopRight => tr("Top right"),
        Perch::BottomLeft => tr("Bottom left"),
        Perch::Bottom => tr("Bottom centre"),
        Perch::BottomRight => tr("Bottom right"),
    }
}
fn dance_name(d: Dance) -> &'static str {
    match d {
        Dance::Bars => tr("Bars"),
        Dance::Thin => tr("Thin bars"),
        Dance::Curve => tr("Wave"),
        Dance::Dots => tr("Dots"),
    }
}
fn along_name(a: Along, upright: bool) -> &'static str {
    match (a, upright) {
        (Along::Left, false) => tr("Left"),
        (Along::Left, true) => tr("Top"),
        (Along::Middle, _) => tr("Centre of the bar"),
        (Along::Dock, _) => tr("Centre of the apps"),
        (Along::Right, false) => tr("Right"),
        (Along::Right, true) => tr("Bottom"),
    }
}
/// A few islands along the edge of a small screen, and which of them are the apps.
fn gathered(r: Rect, a: Along, edge: Edge) -> [(Rect, bool); 3] {
    const THICK: f32 = 5.0;
    let len = if edge.upright() { r.h } else { r.w };
    // More on one side of the apps than on the other, or both centres would look the same.
    let (long, gap) = ([0.07, 0.2, 0.34].map(|w| (w * len).round()), 0.03 * len);
    let all = long.iter().sum::<f32>() + 2.0 * gap;
    let mut at = match a {
        Along::Dock => (len - long[1]) / 2.0 - gap - long[0],
        _ => (len - all) * a.share(),
    };
    let mut n = 0;
    long.map(|w| {
        let from = at;
        at += w + gap;
        n += 1;
        let r = match edge {
            Edge::Bottom => rect(r.x + from, r.bottom() - THICK, w, THICK),
            Edge::Top => rect(r.x + from, r.y, w, THICK),
            Edge::Left => rect(r.x, r.y + from, THICK, w),
            Edge::Right => rect(r.right() - THICK, r.y + from, THICK, w),
        };
        (r, n == 2)
    })
}
fn quick_look_name(l: QuickLook) -> &'static str {
    match l {
        QuickLook::Lines => tr("Lines"),
        QuickLook::Before => tr("As before"),
        QuickLook::Blocks => tr("Blocks"),
        QuickLook::Shapes => tr("Shapes"),
    }
}

/// A desktop with the bar on it, as this theme shows it: in the style, with the corners and as thick as it is.
fn miniature(ui: &mut Ui, r: Rect, s: &Skin) {
    use smooth_core::color::{rgb, Palette};
    let dark = match s.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::Auto => ui.st.look.dark,
    };
    let c = Palette::new(dark, Color::parse(&s.accent).unwrap_or(ui.st.accent), s.tint).over(Color::parse(&s.ground));
    let (bar, corners) = (&ui.st.cfg.bar, ui.st.cfg.look.corners);
    ui.p.fill_gradient(r, 10.0, &[(0.0, rgb(0x3d5a99)), (0.55, rgb(0x8a6aa8)), (1.0, rgb(0xd98a7a))], true);
    let (style, high) = (bar.style, (bar.thick * 0.48).round());
    // At half the size corners are half as round.
    let round = corners.bar(bar.thick / 2.0) * high / bar.thick;
    // The line belongs to the edge of the screen, so there the bar stands at the bottom.
    let y = if style == Style::Line { r.bottom() - high - 6.0 } else { r.cy() - high / 2.0 };
    let bar = rect(r.x + 10.0, y, r.w - 20.0, high);
    let glass = match s.glass {
        Glass::Solid => c.solid,
        Glass::Clear | Glass::Liquid => c.tint.0.alpha(c.tint.0.a * smooth_compose::glass::BREATH),
        _ => c.tint.0,
    };
    let deep = match s.shadow {
        _ if matches!(s.glass, Glass::Flat | Glass::Clear | Glass::Liquid) => 0.0,
        Shadow::Off => 0.0,
        Shadow::Soft => 0.12,
        Shadow::Strong => 0.28,
    };
    let plate = |i: Rect, round: f32| {
        ui.p.fill(rect(i.x - 1.0, i.y + 1.0, i.w + 2.0, i.h + 2.0), round + 1.0, Color::BLACK.alpha(deep));
        ui.p.fill(i, round, glass);
    };
    match style {
        Style::Strip => plate(bar, round),
        Style::Classic => plate(rect(r.x, bar.y, r.w, bar.h), 0.0),
        Style::Line => {
            use smooth_compose::line;
            let top = bar.y - 14.0;
            ui.p.fill_gradient(rect(r.x, top, r.w, r.bottom() - top), 10.0, &line::shade(&c), false);
            let (track, full) = line::colours(&c);
            let long = rect(r.x + 9.0, r.bottom() - 4.0, r.w - 18.0, 1.0);
            ui.p.fill(long, 0.0, track);
            ui.p.fill(rect(long.x, long.y - 0.5, long.w * 0.6, 2.0), 0.0, full);
        }
        Style::Islands | Style::Bare => {}
    }
    let island = |x: f32, w: f32| {
        let i = rect(x, bar.y, w, bar.h);
        if style == Style::Islands {
            plate(i, round);
        }
        i
    };
    let clock = island(bar.x, 38.0);
    ui.p.fill(rect(clock.x + 9.0, clock.cy() - 2.0, 20.0, 4.0), 2.0, c.text);
    let apps = island(bar.right() - 50.0, 50.0);
    for (i, col) in [c.accent, c.dim, c.dim].into_iter().enumerate() {
        ui.p.circle(apps.x + 13.0 + i as f32 * 12.0, apps.cy(), 4.0, col);
    }
    let pill = island(clock.right() + 6.0, apps.x - clock.right() - 12.0);
    ui.p.circle(pill.x + 12.0, pill.cy(), 5.0, c.accent);
    ui.p.fill(rect(pill.x + 22.0, pill.cy() - 2.0, (pill.w - 32.0).max(0.0), 4.0), 2.0, c.dim);
}
fn shortcut_name(s: Shortcut) -> &'static str {
    match s {
        Shortcut::Search => tr("Start and search"),
        Shortcut::Quick => tr("Quick settings"),
        Shortcut::Tray => tr("Apps in the background"),
        Shortcut::Clips => tr("What you copied"),
        Shortcut::Home => tr("Main panel"),
        Shortcut::Todo => tr("To do"),
        Shortcut::Settings => tr("Settings"),
    }
}
pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Rings => tr("PC in rings"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Downloads => tr("Downloads"),
        Island::Mail => tr("E-mail"),
        Island::Safe => tr("Passwords"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Custom => tr("Custom widgets"),
        Island::Tray => tr("Background apps"),
        Island::Agenda => tr("Next event"),
        Island::Todo => tr("To do"),
        Island::Timer => tr("Timer and focus"),
        Island::Clocks => tr("World clock"),
        Island::Battery => tr("Battery"),
        Island::Volume => tr("Volume"),
        Island::Call => tr("Call"),
        Island::Weather => tr("Weather"),
        Island::Temperature => tr("Temperature"),
        Island::Devices => tr("Device batteries"),
    }
}

fn rows(l: &mut List, p: Page, part: Facet) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            if st.trial {
                l.section(tr("Only trying"));
                l.button(tr("Nothing is saved"), tr("Your own settings and data stay as they were"), tr("Stop trying"), Act::TryEnd(false));
                l.button(tr("Do you like it?"), tr("Saves these settings and starts KJH Clean for good"), tr("Keep it like this"), Act::TryEnd(true));
            }
            l.section(tr("Basics"));
            l.choice(tr("Language"), "", language_name(cfg.general.language), Menu::Language);
            l.field(tr("What to call you"), tr("In the greeting and in Start; empty shows no name"), Field::Name, tr("Your name"));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Seconds on the clock"), tr("On the bar and in the main panel"), cfg.general.seconds, |c| c.general.seconds ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            let clean = cfg.general.clean_start && st.autostart;
            l.switch(tr("Start without the old taskbar"), tr("From the next time you sign in, only this bar appears"), clean, Act::CleanStart(!clean));
            if clean {
                l.note(tr("With this on, Windows no longer makes programs wait their turn at the start. All of them open at once, so signing in may be slower."));
            }
            l.more(|l| {
                l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
                l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            });
            l.section(tr("Games"));
            l.toggle(tr("Step aside for games"), tr("Hides everything while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
            if cfg.games.step_aside {
                if cfg.general.win_key {
                    l.toggle(tr("Windows key in games"), tr("Opens this Start menu over the game. Off, the whole keyboard is left to the game"), cfg.games.win_key, |c| c.games.win_key ^= true);
                }
                l.toggle(tr("Keep the bar on the other monitors"), tr("It only hides on the screen the game is on"), cfg.games.elsewhere, |c| c.games.elsewhere ^= true);
                if st.wins.iter().any(|w| !w.exe.is_empty()) {
                    l.choice(tr("A game that was not recognised"), tr("Open it first, then pick it here"), tr("Choose…"), Menu::Games);
                }
                let mut said: Vec<_> = cfg.games.exes.iter().map(|e| (e, true)).chain(cfg.games.not.iter().map(|e| (e, false))).collect();
                // In the same place whichever it is.
                said.sort();
                for (exe, game) in said {
                    let say = |to: Option<bool>| {
                        let exe = exe.clone();
                        Rc::new(move |c: &mut Config| c.games.say(&exe, to)) as Change
                    };
                    l.pick(exe, "", &[(tr("Game"), game, say(Some(true))), (tr("Not a game"), !game, say(Some(false))), (tr("Automatic"), false, say(None))]);
                }
            }
        }
        Page::Look => match part {
            Facet::Themes => {
                l.note(tr("A theme changes colours, glass, shadows, typeface and motion, and nothing else."));
                l.section(tr("Ready to use"));
                l.skins(&themes::ready(), false);
                l.section(tr("Your themes"));
                l.skins(&cfg.themes, true);
                l.field(tr("Save the look you have now"), tr("Write a name and press Enter"), Field::Theme, tr("Name of the theme"));
                l.button(tr("Open a theme"), tr("A .kjhtheme file that somebody gave you"), tr("Choose…"), Act::OpenTheme);
                if !cfg.themes.is_empty() {
                    l.note(tr("To give one to somebody, save it as a file. It holds the look only, nothing about you."));
                }
            }
            Facet::Colours => {
                if cfg.look.light {
                    l.note(tr("Background, shadows and motion wait until you switch lite mode off."));
                }
                l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
                accent(l);
                ground(l);
                l.choice(tr("Background"), tr("Live blurs what is behind; wallpaper costs less"), glass_name(cfg.look.glass), Menu::Glass);
                if cfg.look.glass == Glass::Clear {
                    l.note(tr("The bar shows what is behind it without blur, so how well the words can be read depends on that. Panels stay blurred."));
                }
                if cfg.look.glass == Glass::Liquid {
                    l.note(tr("Clear in the middle, and the edge bends the wallpaper like a lens. It uses a little more memory. Panels stay blurred."));
                }
                if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
                }
                l.pick(tr("Shadows"), "", picks!(cfg.look.shadow, look.shadow; tr("Off") => Shadow::Off, tr("Soft") => Shadow::Soft, tr("Strong") => Shadow::Strong));
                l.toggle(tr("Light that follows the mouse"), tr("A soft glow in the glass under the pointer"), cfg.look.shine, |c| c.look.shine ^= true);
            }
            Facet::Shape => {
                l.choice(tr("Bar style"), "", style_name(cfg.bar.style), Menu::Style);
                if cfg.bar.style == Style::Bare {
                    l.note(tr("Without a background, how well the words can be read depends on what is behind them."));
                }
                if cfg.bar.style == Style::Line {
                    l.note(tr("A line along the edge of the screen rises under the app in use and fills up while a timer runs."));
                }
                l.pick(
                    tr("Corners"),
                    tr("Of the bar and of the panels"),
                    picks!(cfg.look.corners, look.corners; tr("Round") => Corners::Round, tr("Gentle") => Corners::Soft, tr("Sharp") => Corners::Sharp),
                );
                let much = tr("{} pixels, originally 46").replace("{}", &cfg.bar.thick.to_string());
                if let Some(q) = l.row(tr("Thickness"), &much, 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.bar.thick - THICK.0) / (THICK.2 - THICK.0), None, tr("Thickness"), Slide::Thick);
                }
                l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            }
            Facet::Motion => {
                l.section(tr("Performance"));
                l.toggle(tr("Lite mode"), tr("No animations, blur or shadows, and fewer measurements"), cfg.look.light, |c| c.look.light ^= true);
                if cfg.look.light {
                    l.note(tr("Background, shadows and motion wait until you switch lite mode off."));
                }
                l.section(tr("Motion"));
                l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
                l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
                if !st.look.animations {
                    l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
                }
            }
        },
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(
                tr("Place on the screen"),
                tr("Or pull an island on the bar to that side"),
                picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top, tr("Left") => Edge::Left, tr("Right") => Edge::Right),
            );
            l.alignments(cfg.bar.along, cfg.bar.edge, |a| Rc::new(move |c: &mut Config| c.bar.along = a));
            let far = tr("Distance from the edge");
            if cfg.bar.style == Style::Classic {
                l.barred(far, tr("The classic style always touches the edge"));
            } else if let Some(q) = l.row(far, &tr("{} pixels, originally 8").replace("{}", &cfg.bar.air.to_string()), 230.0) {
                l.ui.slider(rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0), (cfg.bar.air - AIR.0) / (AIR.2 - AIR.0), None, far, Slide::Air);
            }
            l.toggle(tr("Lock the layout"), tr("Dragging changes nothing on the bar until you allow it in its menu"), cfg.bar.locked, |c| c.bar.locked ^= true);
            l.toggle(tr("Islands anywhere along the bar"), tr("Drag each one to where you want it, away from the others. Pull the side of a widget to change its size"), cfg.bar.apart, |c| {
                c.bar.apart ^= true
            });
            if cfg.bar.apart && (!cfg.bar.spots.is_empty() || cfg.bar.screens.values().any(|s| s.row.as_ref().is_some_and(|r| !r.spots.is_empty()))) {
                l.button(
                    tr("Islands with a place of their own"),
                    tr("They do not follow the alignment"),
                    tr("Put back"),
                    Act::Set(Rc::new(|c| {
                        c.bar.spots.clear();
                        c.bar.screens.values_mut().flat_map(|s| &mut s.row).for_each(|r| r.spots.clear());
                    })),
                );
            }
            l.toggle(
                tr("Widgets anywhere on the screen"),
                tr("Drag one off the bar and leave it there, or at the other edge to start a second row. Pull its side to make it larger"),
                cfg.bar.free,
                |c| c.bar.free ^= true,
            );
            if cfg.bar.free && (!cfg.bar.afloat.is_empty() || cfg.bar.screens.values().any(|s| s.row.as_ref().is_some_and(|r| !r.afloat.is_empty()))) {
                l.button(
                    tr("Widgets away from the bar"),
                    "",
                    tr("Put back"),
                    Act::Set(Rc::new(|c| {
                        c.bar.afloat.clear();
                        c.bar.screens.values_mut().flat_map(|s| &mut s.row).for_each(|r| r.afloat.clear());
                    })),
                );
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => {}
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.screens();
            l.section(tr("Apps"));
            l.pick(tr("Size of the icons"), "", picks!(cfg.bar.picture, bar.picture; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large));
            l.pick(
                tr("Space between apps"),
                "",
                picks!(Some(cfg.bar.between_apps()), bar.app_spacing; tr("Compact") => Some(Spacing::Compact), tr("Normal") => Some(Spacing::Normal), tr("Wide") => Some(Spacing::Wide)),
            );
            l.choice(tr("Mark of open apps"), tr("When off, only an app that calls for you is marked"), mark_name(cfg.bar.mark), Menu::Mark);
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            if cfg.bar.magnify {
                l.pick(tr("How much they grow"), "", picks!(cfg.bar.growth, bar.growth; tr("A little") => Growth::Soft, tr("Normal") => Growth::Normal, tr("A lot") => Growth::Strong));
                l.pick(
                    tr("How fast they grow"),
                    "",
                    picks!(cfg.bar.magnify_speed, bar.magnify_speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy),
                );
            }
            l.toggle(tr("Open folders inside the bar"), tr("The apps appear next to the folder. Without room for them, the panel opens"), cfg.bar.unfold, |c| c.bar.unfold ^= true);
            if cfg.bar.edge.upright() {
                l.barred(tr("Reflection of the icons"), tr("Only with the bar at the top or bottom: at the side one icon would cover the reflection of the other"));
            } else {
                l.toggle(tr("Reflection of the icons"), tr("Each icon mirrored under itself, on a bar at the top or bottom"), cfg.bar.reflect, |c| c.bar.reflect ^= true);
            }
            l.toggle(tr("Volume of one app with the wheel"), tr("Turn the wheel over an app that is playing"), cfg.bar.wheel, |c| c.bar.wheel ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
            l.more(|l| {
                l.pick(
                    tr("Spacing"),
                    if cfg.bar.app_spacing.is_some() { tr("Between the islands") } else { tr("Between the islands and between the apps") },
                    picks!(cfg.bar.spacing, bar.spacing; tr("Compact") => Spacing::Compact, tr("Normal") => Spacing::Normal, tr("Wide") => Spacing::Wide),
                );
                l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
                let (space, corner) = (tr("Keep space for the bar"), tr("Show the desktop from the corner"));
                match st.unreserved(cfg.bar.hide) {
                    Some(why) => l.barred(space, tr(why)),
                    None => l.toggle(space, tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                }
                if st.unreserved(cfg.bar.hide).is_some() || !cfg.bar.reserve_space {
                    l.barred(corner, tr("Only with space kept for the bar"));
                } else {
                    l.toggle(corner, tr("Click the very end of the bar"), cfg.bar.corner, |c| c.bar.corner ^= true);
                }
                l.toggle(tr("Leave when something is full screen"), tr("Videos, presentations and games, as the taskbar of Windows does"), !cfg.bar.over_full, |c| c.bar.over_full ^= true);
                l.toggle(tr("Keyboard language"), tr("When Windows has more than one. A click changes to the next"), cfg.bar.typing, |c| c.bar.typing ^= true);
                l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            });
        }
        Page::Islands => {
            let (arranged, other, screen) = st.arranged();
            let rows = st.rows();
            if rows.len() > 1 {
                let r = l.a.cut_top(42.0).inset(0.0, 3.0);
                if !l.dry {
                    let name = |m: Option<&smooth_platform::util::Monitor>, o: bool| match m {
                        _ if !o => tr("Main screen").into(),
                        None => tr("Other screens").into(),
                        Some(m) => tr("Screen {}").replace("{}", &(st.displays.iter().position(|d| d.id == m.id).unwrap_or(0) + 1).to_string()),
                    };
                    let v: Vec<_> = rows.iter().map(|(m, o, key)| (name(*m, *o), (*o, *key) == (other, screen), Act::ArrangeOther(*o, key.to_string()))).collect();
                    l.ui.segments(r, &v);
                }
            }
            l.islands();
            l.a.cut_top(6.0);
            l.chosen();
            if st.has(Island::Call) || l.find.is_some() {
                l.toggle(tr("Mute inside TeamSpeak"), tr("The microphone of the Call island also shows as muted there. TeamSpeak 5 or newer"), cfg.bar.teamspeak, |c| c.bar.teamspeak ^= true);
                if cfg.bar.teamspeak {
                    use smooth_platform::teamspeak::Step;
                    l.note(match l.ui.st.teamspeak {
                        None => tr("Now: TeamSpeak is not open, or the Call island is not on the bar."),
                        Some(Step::Silent) => tr("Now: TeamSpeak does not answer. Switch on its Remote Apps."),
                        Some(Step::Asked) => tr("Now: the request is in TeamSpeak, under Settings, Remote Apps. Allow it there."),
                        Some(Step::Allowed) => tr("Now: allowed by TeamSpeak. If the button does not mute it yet, do steps 2 and 3."),
                        Some(Step::Refused) => tr("Now: TeamSpeak refused. Switch this off and on again to ask once more."),
                    });
                    l.note(tr("Once only: 1. In TeamSpeak, under Settings, Remote Apps, switch them on. The request of KJH Clean comes within a few seconds; allow it. 2. Join a server. In the settings of TeamSpeak, under Key bindings, Microphone, choose Toggle and click +. 3. Click Send, below, go back to TeamSpeak and let it wait for a key. The button arrives 5 seconds later."));
                    if l.ui.st.teamspeak == Some(Step::Allowed) {
                        l.button(tr("Button for the key bindings of TeamSpeak"), tr("It is pressed there once, 5 seconds after the click"), tr("Send"), Act::CallBind);
                    }
                }
            }
            // Only while nothing else has changed them since.
            if st.pieces.undo.last().is_some_and(|u| u[1] == arranged.islands(other)) {
                l.button(tr("Last change"), "", tr("Undo"), Act::ArrangeUndo);
            }
            if cfg.bar.all_screens {
                l.toggle(tr("Other screens have their own islands"), tr("Choose them above, or drag them there"), cfg.bar.others.is_some(), |c| {
                    c.bar.others = if c.bar.others.is_some() { None } else { Some(c.bar.order.clone()) }
                });
            }
            if let (Some((i, x, y)), false) = (st.pieces.held, l.dry) {
                // On top of everything, but the line that shows where it goes stays in sight.
                let w = l.ui.p.measure(island_name(i), 13.0, 600) + if arranged.loose(i, other) { 28.0 } else { 46.0 };
                let r = rect(x - w / 2.0, y + 8.0, w, 34.0);
                l.ui.p.fill(rect(r.x - 2.0, r.y + 2.0, r.w + 4.0, r.h + 2.0), 19.0, smooth_core::color::Color::BLACK.alpha(0.3));
                l.block(i, r, true, other);
            }
        }
        Page::Home => {
            l.section(tr("Style of Quick settings"));
            l.quick_looks();
            l.section(tr("In the menu of the clock"));
            let flip = |f: fn(&mut Config)| Act::Set(Rc::new(f));
            l.grid(vec![
                (tr("Stash"), cfg.home.stash, flip(|c| c.home.stash ^= true)),
                (tr("To do"), cfg.home.todo, flip(|c| c.home.todo ^= true)),
                (tr("Notifications"), cfg.home.notifications, flip(|c| c.home.notifications ^= true)),
                (tr("Calendar"), cfg.home.calendar, flip(|c| c.home.calendar ^= true)),
                (tr("Timer and focus"), cfg.home.joined_timer, flip(|c| c.home.joined_timer ^= true)),
            ]);
            l.pick(
                tr("Brightness"),
                tr("Many desktop monitors do not obey it"),
                picks!(cfg.bar.brightness, bar.brightness; tr("Only on laptops") => Light::Laptop, tr("Always") => Light::Always, tr("Never") => Light::Never),
            );
            l.section(tr("Music"));
            l.pick(
                tr("Show what is playing"),
                tr("Music leaves out videos"),
                picks!(cfg.home.playing, home.playing; tr("Music") => Players::Music, "Spotify" => Players::Spotify, tr("All") => Players::All),
            );
            // None of them is chosen once its edge has been pulled.
            l.pick(tr("Width of the pill"), tr("Pull its edge on the bar to change it"), picks!(cfg.bar.pill_width, bar.pill_width; tr("Small") => 240.0, tr("Normal") => 0.0, tr("Large") => 420.0));
            l.dances();
            l.toggle(tr("Cover as the background"), tr("It fills the whole card, behind the buttons"), cfg.home.backdrop, |c| c.home.backdrop ^= true);
            if cfg.home.backdrop {
                l.toggle(tr("Moving cover"), tr("The background comes closer and goes back, slowly"), cfg.home.drift, |c| c.home.drift ^= true);
            }
            l.toggle(tr("Lyrics"), tr("Synced words from LRCLIB; sends the song title and artist"), cfg.home.lyrics, |c| c.home.lyrics ^= true);
            if cfg.home.lyrics {
                l.toggle(tr("Only the lyrics in the pill"), tr("The line being sung and the next one, instead of the name of the song"), cfg.home.words, |c| c.home.words ^= true);
            }
            l.more(|l| {
                l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
                l.pick(tr("Music buttons"), tr("Rest the pointer on the song"), picks!(cfg.bar.music_keys, bar.music_keys; tr("Off") => 0, "1 s" => 1, "2 s" => 2, "3 s" => 3));
                l.pick(tr("Length of a focus"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            });
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            if cfg.bar.start_pins.is_some() {
                l.button(
                    tr("Bring the pins back from Windows"),
                    tr("Replaces the ones you chose here"),
                    tr("Bring back"),
                    Act::Set(Rc::new(|c| (c.bar.start_pins, c.bar.start_folders) = (None, vec![]))),
                );
            }
            l.toggle(tr("Start in blocks"), tr("Pinned apps, the month, music, to-dos and recent files side by side"), cfg.hub.on, |c| c.hub.on ^= true);
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            let own = cfg.bar.icons.get(START).map(|s| s.as_str());
            l.pick(
                tr("Start button"),
                "",
                &[
                    (tr("Original"), own.is_none(), Rc::new(|c: &mut Config| drop(c.bar.icons.remove(START))) as Change),
                    (tr("Like Windows"), own == Some(PANES), Rc::new(|c: &mut Config| drop(c.bar.icons.insert(START.into(), PANES.into()))) as Change),
                ],
            );
            l.button(tr("Your own picture"), tr("PNG, ICO, JPG, WEBP or BMP"), tr("Choose…"), Act::ChooseIcon(START.into()));
            if cfg.hub.on {
                l.section(tr("Blocks"));
                l.models();
                for &b in Block::ALL.iter().filter(|b| **b != Block::Recent || cfg.search.recent) {
                    l.toggle(super::hub::name(b), "", cfg.hub.tiles.iter().any(|t| t.block == b), move |c| smooth_core::hub::switch(&mut c.hub.tiles, b));
                }
            }
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.perches();
            l.toggle(tr("Soft glow"), tr("Light behind a notification when it comes"), cfg.alerts.glow, |c| c.alerts.glow ^= true);
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Your shortcuts"));
            match st.recording {
                None => l.note(tr("Click on one to change its keys. They need Win, or Ctrl and Alt.")),
                Some((_, None)) => l.note(tr("Press the new keys. Esc cancels, Delete leaves it without any.")),
                Some((_, Some(Trouble::Unfit))) => l.note(tr("Not these: hold Win, or Ctrl and Alt, and press a letter, a digit or an F key.")),
                Some((_, Some(Trouble::Taken))) => l.note(tr("Not these: Windows or the bar needs them. Try others.")),
                Some((_, Some(Trouble::Used(o)))) => l.note(&tr("Already in use for “{}”. Try others.").replace("{}", shortcut_name(o))),
            }
            for s in Shortcut::ALL {
                l.keys(s);
            }
            if cfg.keys != Keys::default() {
                l.button(tr("Original shortcuts"), "", tr("Restore"), Act::Set(Rc::new(|c| c.keys = Keys::default())));
            }
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9 and the shortcuts above that use it"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                tr("What you copied"),
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
            l.more(|l| {
                l.section(tr("Other shortcuts"));
                for (k, t) in [
                    ("Win", tr("Start and search")),
                    ("Win + 1…9", tr("Open or switch to an app on the bar")),
                    ("Win + Shift + 1…9", tr("New window of that app")),
                    ("Alt + Tab", tr("Switch windows")),
                    ("Ctrl + ↵", tr("Open a result as administrator")),
                    ("Esc", tr("Close")),
                ] {
                    if let Some(q) = l.row(t, "", 190.0) {
                        let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                        let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                        l.ui.p.fill(r, 8.0, l.ui.c.track);
                        l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                    }
                }
            });
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            let (on, main) = (st.on_main(Island::Ai), st.main_screen());
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| c.bar.change(&main, |b| if on { b.order.retain(|x| *x != Island::Ai) } else { b.order.push(Island::Ai) }))));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
            l.pick(
                tr("Agents of T3 Code"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.more(|l| {
                l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
                l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
                l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
                l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            });
        }
        Page::Weather => {
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo and the nearest airport once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            let (on, main) = (st.on_main(Island::Weather), st.main_screen());
            l.switch(
                tr("Show on the bar"),
                "",
                on,
                Act::Set(Rc::new(move |c| c.bar.change(&main, |b| if on { b.order.retain(|x| *x != Island::Weather) } else { b.order.insert(0, Island::Weather) }))),
            );
            l.pick(tr("What it shows"), "", picks!(cfg.weather.detail, weather.detail; tr("Minimal") => Detailed::Simple, tr("Detailed") => Detailed::Full, tr("My choice") => Detailed::Own));
            if cfg.weather.detail == Detailed::Own {
                let all = Part::ALL.iter().copied().map(|p| {
                    let name = match p {
                        Part::Town => tr("Town"),
                        Part::Sky => tr("Sky"),
                        Part::Feels => tr("Feels like"),
                        Part::Range => tr("Lowest and highest"),
                        Part::Rain => tr("Chance of rain"),
                        Part::Wind => tr("Wind"),
                        Part::Humidity => tr("Humidity"),
                    };
                    let on = cfg.weather.parts.contains(&p);
                    (name, on, Act::Set(Rc::new(move |c: &mut Config| if on { c.weather.parts.retain(|x| *x != p) } else { c.weather.parts.push(p) })))
                });
                l.grid(all.collect());
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
        }
        Page::Feeds => {
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Custom widgets"));
            if cfg.widgets.is_empty() {
                l.note(tr("Add [[widgets]] entries to config.toml: name, source (JSON file or https address), path, unit and link. At most twelve, refreshed at most every five minutes."));
            } else {
                for w in &cfg.widgets {
                    l.row(&w.name, &w.source, 0.0);
                }
            }
            let (on, main) = (st.on_main(Island::Custom), st.main_screen());
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| c.bar.change(&main, |b| if on { b.order.retain(|x| *x != Island::Custom) } else { b.order.push(Island::Custom) }))));
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Mail => {
            for (address, now) in &st.mail {
                let how = match now {
                    MailState::Connecting => tr("Connecting…"),
                    MailState::Connected => tr("Connected. New codes appear in the pill"),
                    MailState::Refused => tr("Google did not accept it. Remove it and connect again"),
                    MailState::Offline => tr("No connection. It tries again by itself"),
                };
                // Others see the screen.
                let name = if st.presenting() { "•••@gmail.com" } else { address };
                l.button(name, how, tr("Remove"), Act::MailRemove(address.clone()));
            }
            if !st.mail.is_empty() {
                let (on, main) = (st.on_main(Island::Mail), st.main_screen());
                let show = move |c: &mut Config| c.bar.change(&main, |b| if on { b.order.retain(|x| *x != Island::Mail) } else { b.order.push(Island::Mail) });
                l.switch(tr("Show on the bar"), tr("The newest messages of the inbox, and how many are unread"), on, Act::Set(Rc::new(show)));
            }
            if !st.mail.is_empty() {
                l.toggle(tr("Tell me about new e-mails"), tr("Who wrote and the subject. Advertising and social networks stay quiet"), cfg.alerts.mail, |c| c.alerts.mail ^= true);
            }
            if !cfg.alerts.codes {
                l.toggle(tr("Offer login codes"), tr("Switched off, so codes from e-mails are not shown either"), false, |c| c.alerts.codes = true);
            }
            l.a.cut_top(8.0);
            l.mail();
            l.section(tr("How to get an app password"));
            l.note(tr("Google gives them to accounts with 2-Step Verification. Create one named KJH Clean, copy the 16 letters and paste them above. You can cancel it there at any time."));
            l.button(tr("App passwords"), "myaccount.google.com", tr("Open page"), Act::Url("https://myaccount.google.com/apppasswords".into()));
            l.section(tr("What it does with your e-mail"));
            l.note(tr("It looks at new messages in the inbox to find a login code, and forgets them. It deletes nothing, sends only the replies you write, and marks as read only what you open here. This PC talks to Google directly."));
            l.note(tr("While it is on the bar, it also shows who wrote and the subject of the 50 newest messages. They stay in memory and are never saved."));
            l.note(tr("A message opens with its words only. Pictures are never loaded, so the sender does not find out that you read it."));
        }
        Page::Privacy => {
            l.section(tr("While others see your screen"));
            l.toggle(tr("Presentation"), tr("Hides notifications, codes, what you copied, lists, window titles and previews"), cfg.alerts.presenting, |c| c.alerts.presenting ^= true);
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.pick(
                tr("Forget what I copied after"),
                tr("What you pinned stays. Login codes are never saved"),
                picks!(cfg.feeds.clipboard_days, feeds.clipboard_days; tr("1 day") => 1, tr("7 days") => 7, tr("30 days") => 30, tr("Never") => 0),
            );
            l.button(tr("Delete everything I copied"), tr("Only what you pinned is kept"), tr("Delete now"), Act::StashClear);
            l.section(tr("What goes online"));
            l.note(tr("Whether there is a new version, from GitHub, unless you switch it off. Only what you switch on: weather (Open-Meteo, aviationweather.gov), lyrics (LRCLIB), calendars and widgets at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            if !st.mail.is_empty() {
                l.note(tr(
                    "It looks at new messages in the inbox to find a login code, and forgets them. It deletes nothing, sends only the replies you write, and marks as read only what you open here. This PC talks to Google directly.",
                ));
            }
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let title = format!("{} {}", tr("Version"), env!("CARGO_PKG_VERSION"));
            let found = |v: &str| tr("Version {} is out").replace("{}", v);
            let (state, button) = match &st.update {
                Update::Unknown => (String::new(), tr("Look for updates")),
                Update::Looking => (tr("Looking…").to_string(), tr("Look for updates")),
                Update::None => (tr("This is the newest version").to_string(), tr("Look for updates")),
                Update::Found(v) => (found(v), tr("Update now")),
                Update::Ready(v, _) => (found(v), tr("Update now")),
                Update::Failed => (tr("The update did not work. Nothing was changed").to_string(), tr("Look for updates")),
            };
            l.button(&title, &state, button, Act::Update);
            l.pick(
                tr("Updates"),
                tr("Asks GitHub every six hours; installs while you are away"),
                picks!(cfg.general.updates, general.updates; tr("Automatic") => Updates::Install, tr("Only tell me") => Updates::Tell, tr("Off") => Updates::Off),
            );
            l.note(tr("Free software under the GPL 3.0 licence. Based on Smooth, by its contributors (github.com/fursonek/smooth). Not connected with Microsoft."));
            if !st.trial {
                l.button(tr("Try without saving"), tr("Beside the Windows taskbar, and everything is forgotten afterwards"), tr("Try"), Act::Try);
            }
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
            if crate::install::installed() {
                l.button(tr("Remove from this computer"), tr("Asks first. It is also under Installed apps in Windows"), tr("Uninstall"), Act::Leave);
            }
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let all = ["#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    swatches(l, (tr("Accent"), tr("Automatic follows the wallpaper")), &st.cfg.look.accent, &all, st.accent, |c| &mut c.look.accent);
}
/// Dark ones for the dark theme and light ones for the light one; any other would be made to fit.
fn ground(l: &mut List) {
    let st = l.ui.st;
    let all = if st.pal.dark { ["#000000", "#3b2a20", "#3a1f3d", "#1b2a4a", "#16382a", "#451c26", "#2b2b31"] } else { ["#f3ead8", "#cdeedd", "#ffdcc8", "#ffd3e2", "#d3e6fb", "#e2dafa", "#e4e4e8"] };
    let auto = smooth_core::color::Palette::new(st.pal.dark, st.pal.accent, st.cfg.look.tint).solid;
    swatches(l, (tr("Colour of the glass"), tr("Automatic takes a hint of the accent")), &st.cfg.look.ground, &all, auto, |c| &mut c.look.ground);
}
/// Colours to choose from, after the automatic one.
fn swatches(l: &mut List, (title, sub): (&str, &str), cur: &str, all: &[&str], auto: Color, at: fn(&mut Config) -> &mut String) {
    let mut choices = vec![""];
    choices.extend(all);
    // One that came with a theme.
    if !choices.contains(&cur) {
        choices.push(cur);
    }
    let Some(q) = l.row(title, sub, choices.len() as f32 * 31.0 + 11.0) else { return };
    let c = l.ui.c;
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let col = Color::parse(hex).unwrap_or(auto);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        // Some are hardly another colour than the card.
        l.ui.p.ring(r.cx(), r.cy(), 10.0, 1.0, 1.0, c.line, c.line);
        if hex.is_empty() {
            let ink = smooth_core::color::rgb(0x101014);
            l.ui.center("A", r, 11.0, 600, if col.contrast(ink) >= col.contrast(Color::WHITE) { ink } else { Color::WHITE });
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = if hex.is_empty() { tr("Automatic") } else { hex };
        let s = l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| *at(c) = v.clone())));
        (s.role, s.detail) = (Role::Radio(*hex == cur), title.into());
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_small_screens_show_the_alignment() {
        for edge in Edge::ALL.iter().copied() {
            let r = rect(10.0, 20.0, 120.0, 34.0);
            let along = |q: Rect| if edge.upright() { (q.y, q.bottom()) } else { (q.x, q.right()) };
            let (from, to) = along(r);
            let ends = |a| {
                let v = gathered(r, a, edge);
                assert!(v.iter().all(|(q, _)| along(*q).0 >= from - 0.5 && along(*q).1 <= to + 0.5), "{edge:?} {a:?}");
                (along(v[0].0).0, along(v[1].0), along(v[2].0).1)
            };
            let near = |a: f32, b: f32| (a - b).abs() < 0.6;
            assert!(near(ends(Along::Left).0, from) && near(ends(Along::Right).2, to));
            let (a, _, b) = ends(Along::Middle);
            assert!(near(a + b, from + to));
            let (_, (a, b), _) = ends(Along::Dock);
            assert!(near(a + b, from + to));
        }
    }
}
