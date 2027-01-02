//! The mouse and the keyboard.
use crate::acts::At;
use crate::app::{App, Tick, ADJUST};
use crate::overlay::{Cargo, Panel, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::ui::{Ctx, Role, Way};
use crate::uia::Ask;
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_core::config::{Afloat, Along, Island, Spacing, Spot, Style, AIR, FOLDER, PILL, SPOT_ZOOM, THICK, ZOOM};
use smooth_core::dress;
use smooth_core::edit::{Move, TextBox};
use smooth_core::i18n::tr;
use smooth_core::keys::{Combo, Shortcut};
use smooth_core::layout::drop_index;
use smooth_core::tasks::OWN;
use smooth_core::{rect, Rect};
use smooth_platform::{audio, clipboard, inner, keys, util, wins};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// The islands of the main screen, those of the others, which are away from the bar, which are joined, and their own places.
type Order = (Vec<Island>, Option<Vec<Island>>, BTreeMap<Island, Afloat>, Vec<(Island, Island)>, BTreeMap<Island, Spot>);

/// What the held mouse button is doing. Screens are given by their input window.
pub enum Grab {
    None,
    /// Pressed on a place; it counts when released on the same one.
    Press {
        win: isize,
        slot: Slot,
        place: Place,
        label: String,
        button: Button,
        x: f32,
        y: f32,
        drag: Option<String>,
        take: Option<u64>,
    },
    /// The slider, its box and which way it goes.
    Slide(Slide, Rect, Way),
    Text(Field, Slot),
    /// An app being moved along the bar.
    App(String, isize),
    /// And the islands as they were, here and on the other screens.
    /// With the lasting name of its screen.
    Island(Island, Order, String),
    /// An island in the editor of the settings.
    Piece(Island),
    /// A pin of Start.
    Pin(String),
    /// Pressed on an empty part of an island.
    Edge(Island, f32, f32),
    /// An edge of the pill or the apps being pulled.
    Width(Pull),
    /// A window hanging on the pointer by its picture.
    Window,
    /// The settings being moved, and where the pointer holds them.
    Sheet(f32, f32),
}

/// Pulling an edge outwards makes an island wider.
#[derive(Clone, Copy)]
pub struct Pull {
    /// The screen it is on.
    on: isize,
    what: Island,
    /// 1 for the right edge, -1 for the left one.
    side: f32,
    /// Where it began, and what it was then.
    x: f32,
    width: f32,
    spacing: Spacing,
    small: u8,
    /// Away from the bar, or in a place of its own there, all of it becomes larger or smaller.
    zoom: Option<f32>,
    /// Its middle along the bar, if it has a place of its own there, and the screen it is on.
    spot: Option<(f32, Ctx)>,
}
/// How far from its end an island can be pulled by it.
const EDGE: f32 = 9.0;
/// The apps have three sizes, this far apart, and so have the steps of the other islands.
const PULL_STEP: f32 = 36.0;

/// Pointer travel that turns a click into a drag.
const APP_DRAG: f32 = 5.0;
const ISLAND_DRAG: f32 = 9.0;
const TAKE_DRAG: f32 = 6.0;
/// A click on a preview may be a hurried one.
const WINDOW_DRAG: f32 = 14.0;
/// How far one notch of the wheel scrolls.
const NOTCH: f32 = 92.0;

impl App {
    fn index(&self, win: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.input == win)
    }

    pub fn input(&mut self, e: Ev) {
        match e {
            Ev::Move(h, x, y) => self.moved(h, x, y),
            Ev::Leave(h) => {
                // Automatic checks only pretend to have a pointer, so Windows says it is not here.
                if matches!(self.grab, Grab::None) && !self.run.hands_off {
                    if let Some(n) = self.index(h) {
                        self.point(n, None);
                        self.at_corner(n, None);
                        win::size_cursor(false);
                    }
                }
            }
            Ev::Press(h, b, x, y) => self.press(h, b, x, y),
            Ev::Release(h, b, x, y) => self.release(h, b, x, y),
            // Letting go ourselves also reports this, perhaps after the next press.
            Ev::Lost if !win::captured() => self.let_go(),
            Ev::Wheel(h, d, x, y) => self.wheel(h, d, x, y),
            Ev::Key(k) => self.key_down(k),
            Ev::Char(c) => self.typed(c),
            _ => {}
        }
    }

    // The mouse.

    /// The pointer moved on screen `n`; if the bar is away, see whether it is being called.
    fn at_the_edge(&mut self, n: usize) {
        // What is full screen has the edge to itself: a video has buttons there, and in a game the
        // pointer goes anywhere without being seen.
        if self.screens[n].side == Side::Here || self.waiting(Tick::Reveal) || self.covered.contains(&self.screens[n].m.id) {
            return;
        }
        let (x, y) = self.screens[n].point(self.last.0 - self.screens[n].m.x, self.last.1 - self.screens[n].m.y);
        let x = self.bar_on(&self.screens[n]).edge.along(x, y);
        self.screens[n].touched(&self.st, self.motion, x);
        self.after(Tick::Reveal, 30);
    }
    fn moved(&mut self, h: isize, x: i32, y: i32) {
        let Some(n) = self.index(h) else { return };
        self.last = (self.screens[n].m.x + x, self.screens[n].m.y + y);
        if matches!(self.grab, Grab::Window) {
            return self.haul();
        }
        self.at_the_edge(n);
        let (x, y) = self.screens[n].point(x, y);
        self.shine(n, Some((x, y)));
        let along = self.bar_on(&self.screens[n]).edge.along(x, y);
        match &self.grab {
            Grab::None => {
                self.at_corner(n, Some((x, y)));
                let pull = self.screens[n].hit(&self.st, x, y).and_then(|(s, _)| self.edge(n, s, x));
                win::size_cursor(pull.is_some());
                self.point(n, Some((x, y)));
                self.point_clip();
                self.point_window();
            }
            Grab::Press { slot, place, x: px, y: py, take: Some(id), button: Button::Left, .. } => {
                if (x - px).hypot(y - py) > TAKE_DRAG {
                    let (id, slot, place, scale) = (*id, *slot, *place, self.screens[n].scale);
                    self.grab = Grab::None;
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                    self.point(n, None);
                    self.take_out(id, scale);
                }
            }
            Grab::Press { slot, place, x: px, y: py, drag, button, .. } => {
                let far = (x - px).hypot(y - py);
                if *button != Button::Left {
                    return;
                }
                // Straight up or down it is the island that is meant, not its edge.
                let across = (y - py).abs() > ISLAND_DRAG && (y - py).abs() > (x - px).abs();
                if let Some(p) = self.edge(n, *slot, *px).filter(|_| drag.is_none() && !across) {
                    if (x - px).abs() > APP_DRAG {
                        let (slot, place) = (*slot, *place);
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        self.hide_tip();
                        self.give_way();
                        self.stay(n);
                        self.grab = Grab::Width(p);
                        self.pull(p, x);
                    }
                    return;
                }
                match (slot, drag.clone()) {
                    (Slot::Bar(_), _) if self.st.locked() && self.is_island(n, *slot) => {}
                    (Slot::Pop, Some(_)) if self.st.locked() && matches!(self.panel(), Some(What::Folder(_))) => {}
                    (Slot::Bar(Island::Apps), Some(key)) if far > APP_DRAG => {
                        let place = *place;
                        self.hide_tip();
                        self.feel(n, Slot::Bar(Island::Apps), place, None);
                        // An open folder closes for it, and an app out of it is on the bar by itself.
                        if let Some(f) = self.st.unfolded.take() {
                            self.dirty |= topic::APPS | topic::VIEW;
                            if self.st.folder_of(&key).is_some_and(|x| x.id == f) {
                                self.set(|c| c.bar.ungroup(&key));
                            }
                        }
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, along);
                    }
                    (Slot::Bar(i), None) if far > ISLAND_DRAG && self.is_island(n, *slot) => {
                        let (i, place) = (*i, *place);
                        self.squeeze(n, Slot::Bar(i), false);
                        self.feel(n, Slot::Bar(i), place, None);
                        self.lift_island(n, i, (x, y));
                    }
                    (Slot::Sheet, None) if far > APP_DRAG && self.piece(n, *place).is_some() => {
                        let place = *place;
                        let Some(i) = self.piece(n, place) else { return };
                        self.feel(n, Slot::Sheet, place, None);
                        self.hide_tip();
                        self.grab = Grab::Piece(i);
                        self.drag_piece(n, i, x, y);
                    }
                    (slot, Some(key)) if far > ISLAND_DRAG && self.panel() == Some(&What::Start) => {
                        let (slot, place) = (*slot, *place);
                        self.squeeze(n, slot, false);
                        self.feel(n, slot, place, None);
                        self.hide_tip();
                        self.grab = Grab::Pin(key);
                        self.drag_pin(n, x, y);
                    }
                    // Pulled out of its folder, it is on the bar at once.
                    (Slot::Pop, Some(key)) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Folder(_))) => {
                        let place = *place;
                        self.feel(n, Slot::Pop, place, None);
                        self.close(false);
                        self.set(|c| c.bar.ungroup(&key));
                        self.grab = Grab::App(key, h);
                        self.drag_app(n, along);
                    }
                    (Slot::Pop | Slot::Sheet, None) if far > WINDOW_DRAG && matches!(self.panel(), Some(What::Windows(_) | What::Switcher)) => {
                        let (slot, place, px, py) = (*slot, *place, *px, *py);
                        let Some((Act::Window(win), r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.act.clone(), r)) else { return };
                        let switching = slot == Slot::Sheet;
                        // The switcher covers the middle of the screen, so only the window's own place in it takes it back.
                        let home = if switching { self.screens[n].on_desktop(r) } else { self.screens[n].nest(&self.st).unwrap_or_default() };
                        // Its picture in the switcher may be larger or smaller than the one that is carried.
                        let size = crate::views::widgets::PREVIEW;
                        let grip = if switching { ((px - r.x) / r.w * size.0, (py - r.y) / r.h * size.1) } else { (px - r.x, py - r.y) };
                        self.feel(n, slot, place, None);
                        if switching {
                            // From here on, letting go of Alt goes nowhere.
                            self.end_switch();
                        } else {
                            self.close(false);
                        }
                        self.point(n, None);
                        // An earlier press does not count.
                        util::pressed(VK_ESCAPE);
                        self.grab = Grab::Window;
                        self.shown.cargo = Some(Cargo { win, at: self.last, grip, home, to: None });
                        self.haul();
                    }
                    _ => {}
                }
            }
            Grab::Slide(s, r, way) => {
                let (s, v) = (s.clone(), way.value(*r, x, y));
                self.slide_to(&s, v);
            }
            Grab::Text(f, slot) => {
                let (f, slot) = (*f, *slot);
                self.place_caret(n, slot, f, x, true);
            }
            Grab::App(..) => self.drag_app(n, along),
            Grab::Island(i, ..) => {
                let i = *i;
                self.drag_island(n, i, (x, y));
            }
            Grab::Piece(i) => {
                let i = *i;
                self.drag_piece(n, i, x, y);
            }
            Grab::Pin(_) => self.drag_pin(n, x, y),
            Grab::Width(p) => {
                let p = *p;
                self.pull(p, x);
            }
            Grab::Edge(i, px, py) => {
                let across = (y - py).abs() > ISLAND_DRAG && (y - py).abs() > (x - px).abs();
                if let Some(p) = self.edge(n, Slot::Bar(*i), *px).filter(|_| !across) {
                    if (x - px).abs() > APP_DRAG {
                        self.stay(n);
                        self.grab = Grab::Width(p);
                        self.pull(p, x);
                    }
                    return;
                }
                if (x - px).hypot(y - py) > ISLAND_DRAG {
                    let i = *i;
                    self.lift_island(n, i, (x, y));
                }
            }
            Grab::Sheet(gx, gy) => {
                let at = (x - gx, y - gy);
                let Some(r) = self.screens[n].surface(Slot::Sheet).map(|s| s.rect) else { return };
                let (ctx, size) = (self.screens[n].ctx, (r.w, r.h));
                let home = crate::layout::middle(ctx, size);
                // Only as far as it goes, so that it turns back at once.
                let to = crate::layout::moved(ctx, size, (at.0 - home.x, at.1 - home.y));
                self.st.moved = (to.x - home.x, to.y - home.y);
                if self.screens[n].slide(&self.st, self.motion).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
            Grab::Window => {}
        }
    }

    /// The window on the pointer follows it, and where it would go is marked.
    pub fn haul(&mut self) {
        let Some(mut c) = self.shown.cargo else { return };
        // The keyboard belongs to another program, so nobody tells us about its keys.
        self.later(Tick::Haul, 60);
        if util::pressed(VK_ESCAPE) || !wins::exists(c.win) {
            win::capture(None);
            return self.let_go();
        }
        c.at = self.last;
        let (x, y) = c.at;
        let glass = |s: &crate::overlay::Overlay| {
            let (x, y) = s.point(x - s.m.x, y - s.m.y);
            s.hit(&self.st, x, y).is_some()
        };
        let back = c.home.contains(x as f32, y as f32) || self.screens.iter().any(glass);
        c.to = if back { None } else { wins::landing(c.win, x, y) };
        self.shown.cargo = Some(c);
        if self.dirty == 0 {
            // Nothing else has changed, so there is no need to look at everything.
            self.aside();
            for s in &mut self.screens {
                if s.haul(&self.st, self.motion, Some(&c), 0).is_err() {
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn drop_window(&mut self) {
        self.dirty |= topic::VIEW;
        let Some((win, to)) = self.shown.cargo.take().and_then(|c| Some((c.win, c.to?))) else { return };
        if wins::move_to(win, &to) {
            if !self.run.hands_off {
                wins::front(win);
            }
            self.after(Tick::Windows, 200);
        } else {
            self.say(tr("This window stays where it is"), tr("It runs as administrator, so Windows does not let others move it."));
        }
    }

    /// The light in the glass follows the pointer, a hundred times a second and no more, however fast the mouse talks.
    fn shine(&mut self, n: usize, at: Option<(f32, f32)>) {
        let on = self.st.cfg.look.shine && !self.motion.reduced;
        if on && at.is_some() {
            if self.shone.elapsed() < Duration::from_millis(8) {
                return;
            }
            self.shone = Instant::now();
        }
        self.screens[n].shine(&self.st, at.filter(|_| on));
    }
    /// The pointer is at a point of screen `n`, or has left it.
    pub fn point(&mut self, n: usize, at: Option<(f32, f32)>) {
        if at.is_none() {
            self.shine(n, None);
        }
        let (win, edge) = (self.screens[n].input, self.bar_on(&self.screens[n]).edge);
        let hit = at.and_then(|(x, y)| self.screens[n].hit(&self.st, x, y)).map(|(s, p)| (win, s, p));
        self.pointer = at.map(|(x, y)| (win, x, y));
        let over_apps = matches!(hit, Some((_, Slot::Bar(Island::Apps), _)));
        if hit == self.hover {
            if let (true, Some((x, y))) = (over_apps, at) {
                self.screens[n].lens_to(edge, edge.along(x, y));
            }
            return;
        }
        let was = std::mem::replace(&mut self.hover, hit);
        // Another surface than before: that one loses its highlight.
        if let Some((w, slot, _)) = was.filter(|w| hit.is_none_or(|h| (h.0, h.1) != (w.0, w.1))) {
            if let Some(k) = self.index(w) {
                let _ = self.screens[k].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, None));
                if let Slot::Bar(i) = slot {
                    self.screens[k].lift(&self.st, i, false, self.motion);
                }
                if slot == Slot::Bar(Island::Apps) {
                    self.screens[k].magnify(edge, None, self.st.cfg.bar.magnify_speed, self.motion);
                }
            }
        }
        if let Some((_, slot, place)) = hit {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
            if let (Slot::Bar(i), true) = (slot, was.is_none_or(|w| (w.0, w.1) != (win, slot))) {
                self.screens[n].lift(&self.st, i, true, self.motion);
            }
            if over_apps && !matches!(was, Some((w, Slot::Bar(Island::Apps), _)) if w == win) {
                self.screens[n].magnify(edge, at.map(|(x, y)| edge.along(x, y)), self.st.cfg.bar.magnify_speed, self.motion);
            }
        }
        let on_pill = |h: Option<(isize, Slot, Option<Place>)>| h.filter(|h| h.1 == Slot::Bar(Island::Pill)).map(|h| h.0);
        let wait = self.st.cfg.bar.music_keys * 1000;
        match (on_pill(was), on_pill(hit)) {
            (a, b) if a == b => {}
            (_, Some(_)) if wait > 0 => self.later(Tick::Controls, wait),
            // A moment longer, for a pointer that slips off.
            (_, None) if self.st.controls => self.later(Tick::Controls, 500),
            _ => self.cancel(Tick::Controls),
        }
        let spot = hit.and_then(|(_, s, p)| self.screens[n].spot(s, p?)).map(|(s, _)| s.clone());
        win::text_cursor(spot.as_ref().is_some_and(|s| s.role == Role::Field));
        self.previews(hit, spot.map(|s| (s.act, s.tip)));
    }

    /// Pointing chooses in the switcher, but only with a pointer that moves: it opens where the pointer
    /// happens to be, and Windows then also says that it moved.
    fn point_window(&mut self) {
        if self.panel() != Some(&What::Switcher) || self.last == self.rest {
            return;
        }
        self.rest = self.last;
        let Some((h, slot, Some(place))) = self.hover else { return };
        let Some(&Act::Window(w)) = self.index(h).and_then(|n| self.screens[n].spot(slot, place)).map(|(s, _)| &s.act) else { return };
        if let Some(i) = self.st.switch.iter().position(|x| *x == w).filter(|i| *i != self.st.selected) {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }

    /// The buttons for the song come and go with the pointer.
    pub fn controls(&mut self) {
        if !matches!(self.grab, Grab::None) {
            // Not under a finger that is already down.
            return self.later(Tick::Controls, 300);
        }
        let on = self.st.cfg.bar.music_keys > 0 && matches!(self.hover, Some((_, Slot::Bar(Island::Pill), _)));
        if std::mem::replace(&mut self.st.controls, on) != on {
            self.dirty |= topic::VIEW;
        }
    }

    /// Tooltips, and pictures of an app's windows when pointing at it.
    fn previews(&mut self, hit: Option<(isize, Slot, Option<Place>)>, spot: Option<(Act, Option<String>)>) {
        self.hide_tip();
        // Whoever has just called the bar is still looking for something, not pointing at it.
        let calling = self.revealed.is_some() && self.screens.iter().any(|s| self.at_edge(s));
        let rest = if calling { 1000 } else { 450 };
        let windows = match &spot {
            Some((Act::App(id), _)) if matches!(hit, Some((_, Slot::Bar(_), _))) => self.st.tasks.iter().find(|t| t.id == *id).filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()),
            _ => None,
        };
        if self.soft {
            let over_it = matches!(hit, Some((_, s, _)) if s == Slot::Pop || matches!(s, Slot::Bar(i) if self.shown.panel.as_ref().is_some_and(|p| crate::overlay::grows_from(&p.what) == Some(i))));
            match (&windows, self.panel()) {
                (Some(a), Some(What::Windows(b))) if a == b => self.cancel(Tick::Unhover),
                // From one app to the next without waiting.
                (Some(_), Some(What::Windows(_))) => {
                    self.cancel(Tick::Unhover);
                    self.after(Tick::Tip, 60);
                }
                _ if over_it => self.cancel(Tick::Unhover),
                _ => self.after(Tick::Unhover, 260),
            }
            if windows.is_none() && spot.as_ref().is_some_and(|s| s.1.is_some()) {
                self.after(Tick::Tip, rest);
            }
        } else if self.shown.panel.is_none() && matches!(spot, Some((Act::Open(What::Shot), _))) {
            // Long enough for a pointer that only passes by.
            self.after(Tick::Tip, 140);
        } else if windows.is_some() && self.shown.panel.is_none() || windows.is_none() && spot.is_some_and(|s| s.1.is_some()) {
            self.after(Tick::Tip, rest);
        }
    }
    fn hide_tip(&mut self) {
        self.cancel(Tick::Tip);
        if self.shown.tip.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer has rested on something long enough.
    pub fn show_tip(&mut self) {
        if let Some(s) = self.corner.and_then(|n| self.screens.get(n)) {
            if let Some(from) = s.corner(&self.st).filter(|_| self.shown.panel.is_none() && self.shown.menu.is_none()) {
                self.shown.tip = Some(Panel { what: What::Tip(tr("Show the desktop").into()), monitor: s.m.id, from });
                self.dirty |= topic::VIEW;
            }
            return;
        }
        let Some((win, slot, Some(place))) = self.hover else { return };
        let Some(n) = self.index(win) else { return };
        if !matches!(self.grab, Grab::None) || self.shown.menu.is_some() {
            return;
        }
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        let mon = self.screens[n].m.id;
        if let (Act::App(id), Slot::Bar(_)) = (&s.act, slot) {
            if self.st.tasks.iter().any(|t| t.id == *id && !t.windows.is_empty()) {
                if self.soft || self.shown.panel.is_none() {
                    self.open_soft(What::Windows(id.clone()), mon, r);
                }
                return;
            }
        }
        if matches!(s.act, Act::Open(What::Shot)) && self.shown.panel.is_none() {
            return self.open_soft(What::Shot, mon, r);
        }
        if let Some(t) = s.tip.filter(|t| !t.is_empty()) {
            if self.soft {
                self.close(false);
            }
            self.shown.tip = Some(Panel { what: What::Tip(t), monitor: mon, from: r });
            self.dirty |= topic::VIEW;
        }
    }

    fn press(&mut self, h: isize, button: Button, x: i32, y: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            // Any other button means "never mind".
            win::capture(None);
            return self.let_go();
        }
        let (x, y) = self.screens[n].point(x, y);
        self.point(n, Some((x, y)));
        self.hide_tip();
        self.show_focus(None);
        let hit = self.screens[n].hit(&self.st, x, y);
        if self.shown.menu.is_some() && !matches!(hit, Some((Slot::Menu, _))) {
            self.close_menu();
            // The menu was in the way of whatever is under it: this click only closed it.
            return;
        }
        let Some((slot, place)) = hit else {
            if button == Button::Left && self.in_corner(n, x, y) {
                self.give_way();
                wins::toggle_desktop();
            } else if self.screens[n].caught && !self.screens[n].on_plate(x, y) {
                // Back to the game.
                self.close(true);
            } else if self.screens[n].on_plate(x, y) {
                match button {
                    Button::Right => self.open_menu(What::Menu(Menu::Bar(None, self.screens[n].ctx.other)), self.screens[n].m.id, x, y),
                    _ => self.give_way(),
                }
            }
            return;
        };
        if slot == Slot::Sheet && self.stays() && !self.run.hands_off {
            // Somebody was in another window and comes back.
            let front = wins::foreground();
            if front != h {
                self.come_back(front);
                win::focus(h);
            }
        }
        let Some((spot, r)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, r)| (s.clone(), r)) else {
            // On an empty part of the bar the right button still means the bar's menu.
            if self.is_island(n, slot) && button == Button::Right {
                let of = if let Slot::Bar(i) = slot { Some(i) } else { None };
                self.open_menu(What::Menu(Menu::Bar(of, self.screens[n].ctx.other)), self.screens[n].m.id, x, y);
            } else {
                self.set_field(self.home_field());
                if let (Slot::Bar(i), Button::Left, true) = (slot, button, self.is_island(n, slot) && !self.st.locked()) {
                    win::capture(Some(h));
                    self.grab = Grab::Edge(i, x, y);
                }
                if let (Slot::Sheet, Button::Left, Some(What::Settings(_))) = (slot, button, self.panel()) {
                    if let Some(r) = self.screens[n].surface(slot).map(|s| s.rect) {
                        win::capture(Some(h));
                        self.grab = Grab::Sheet(x - r.x, y - r.y);
                    }
                }
            }
            return;
        };
        let place = place.unwrap();
        // Using a panel that opened by itself makes it stay, and gives it the keyboard.
        if self.soft && button == Button::Left && matches!(spot.act, Act::Field(_)) {
            self.keep_open(h);
        }
        win::capture(Some(h));
        self.grab = match (&spot.act, button) {
            (Act::Slide(s), Button::Left) => {
                let way = spot.way.unwrap_or(if spot.r.h > 26.0 { Way::Thick } else { Way::Flat });
                self.slide_to(s, way.value(r, x, y));
                Grab::Slide(s.clone(), r, way)
            }
            (Act::Field(f), Button::Left) => {
                self.set_field(Some(*f));
                self.place_caret(n, slot, *f, x, win::held(VK_SHIFT));
                Grab::Text(*f, slot)
            }
            _ => {
                if button == Button::Left && matches!(slot, Slot::Bar(_)) {
                    self.squeeze(n, slot, true);
                }
                self.feel(n, slot, place, Some((x, y)));
                Grab::Press { win: h, slot, place, label: spot.label.clone(), button, x, y, drag: spot.drag.clone(), take: spot.take }
            }
        };
    }
    /// What was pressed gives way and lights up at that point; `None` when it is let go.
    fn feel(&mut self, n: usize, slot: Slot, place: Place, at: Option<(f32, f32)>) {
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            s.page.press(cx, place, at.map(|(x, y)| s.within(x, y)))?;
            match s.page.spot(place).and_then(|p| p.pic.as_ref()) {
                Some(key) => s.page.poke(cx, key, if at.is_some() { Poke::Down } else { Poke::Up }),
                None => Ok(()),
            }
        });
    }
    /// A panel that has grown out of an island takes its place, but is not the bar.
    fn is_island(&self, n: usize, slot: Slot) -> bool {
        matches!(slot, Slot::Bar(_)) && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(_)))
    }
    /// The glass gives way a little under the finger.
    fn squeeze(&mut self, n: usize, slot: Slot, down: bool) {
        let on = if down { self.motion.feedback() } else { self.motion.bounce() };
        let island = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(i)) if *i != Island::Apps);
        // Letting go always counts, whatever the island has become since.
        if !down || island && !self.motion.reduced {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |_, s| s.glass.press(down, on));
        }
    }

    fn release(&mut self, h: isize, button: Button, x: i32, y: i32) {
        let Some(n) = self.index(h) else { return };
        if matches!(self.grab, Grab::Window) {
            self.moved(h, x, y);
        }
        let (x, y) = self.screens[n].point(x, y);
        let monitor = self.screens[n].m.id;
        let grab = std::mem::replace(&mut self.grab, Grab::None);
        if self.st.adjusting {
            self.later(Tick::Adjust, ADJUST);
        }
        win::capture(None);
        match grab {
            Grab::Press { win, slot, place, label, button: b, .. } if win == h && b == button => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
                let hit = self.screens[n].hit(&self.st, x, y);
                let Some((spot, from)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
                // The page may have changed in the meantime; then this is a different button.
                if hit != Some((slot, Some(place))) || spot.label != label {
                    return;
                }
                let at = At { monitor, slot, from, x, y };
                match button {
                    Button::Left => self.act(spot.act, at),
                    Button::Right => {
                        // The menu is about this one, so the card next to the results should be too.
                        if let Act::Result(i) = spot.act {
                            self.st.selected = i;
                            self.dirty |= topic::SEARCH;
                        }
                        let act = match (&spot.alt, slot) {
                            (Act::None, _) if self.is_island(n, slot) => Act::Open(What::Menu(Menu::Bar(if let Slot::Bar(i) = slot { Some(i) } else { None }, self.screens[n].ctx.other))),
                            // Straight to the menu of the program itself.
                            (Act::Open(What::Menu(Menu::Tray(k))), _) if win::held(VK_SHIFT) => Act::TrayMore(*k),
                            _ => spot.alt,
                        };
                        self.act(act, at);
                    }
                    Button::Middle => match spot.act {
                        Act::App(id) => self.act(Act::NewWindow(id), at),
                        Act::Window(w) => self.act(Act::CloseWindow(w), at),
                        _ => {}
                    },
                }
            }
            Grab::Press { slot, place, .. } => {
                self.squeeze(n, slot, false);
                self.feel(n, slot, place, None);
            }
            Grab::Slide(s, ..) => {
                self.slide_end(&s);
                self.st.looks.rest();
            }
            Grab::App(id, _) => self.drop_app(n, &id),
            Grab::Island(i, was, _) => {
                (self.shown.held, self.st.held) = (None, None);
                self.dirty |= topic::VIEW;
                let onto = self.st.fuse;
                self.beside(None);
                // On its way the maximised windows stayed as they were.
                self.reserve_again();
                if let Some(e) = self.screens[n].toward.take() {
                    // This was about the whole bar, so what was joined stays so.
                    let key = self.screens[n].m.key.clone();
                    self.set(|c| {
                        c.bar.move_to(&key, e);
                        c.bar.change(&key, |b| b.joins = was.3);
                    });
                } else if let Some(onto) = onto {
                    let other = self.screens[n].ctx.other;
                    self.set_on(n, |b| b.join(i, onto, other));
                }
            }
            Grab::Piece(i) => {
                self.drag_piece(n, i, x, y);
                self.drop_piece(n);
            }
            Grab::Pin(id) => self.drop_pin(n, &id),
            Grab::Window => self.drop_window(),
            // It is as large as it is going to be.
            Grab::Width(..) => self.reserve_again(),
            // On its way nobody was told where it is; screen readers have to know now.
            Grab::Sheet(..) => self.dirty |= topic::VIEW,
            _ => {}
        }
        // What was pressed may have taken the bar off this screen.
        if let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) {
            self.point(n, Some((x, y)));
        }
    }
    /// The button was released where we could not see it.
    pub fn let_go(&mut self) {
        // Nobody let it go on purpose, so nothing goes into a folder.
        self.st.merge = None;
        match std::mem::replace(&mut self.grab, Grab::None) {
            Grab::None => {}
            Grab::Press { win, slot, place, .. } => {
                if let Some(n) = self.index(win) {
                    self.squeeze(n, slot, false);
                    self.feel(n, slot, place, None);
                }
            }
            Grab::Slide(s, ..) => {
                self.slide_end(&s);
                self.st.looks.rest();
            }
            Grab::App(id, win) => {
                if let Some(n) = self.index(win) {
                    self.drop_app(n, &id);
                }
            }
            Grab::Island(_, was, key) => {
                (self.shown.held, self.st.held) = (None, None);
                self.screens.iter_mut().for_each(|s| s.toward = None);
                self.dirty |= topic::VIEW;
                self.beside(None);
                self.put_back(&key, was);
            }
            Grab::Pin(_) => {
                self.st.carry = None;
                self.dirty |= topic::SEARCH;
            }
            Grab::Piece(_) => {
                self.st.pieces.held = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Window => {
                self.shown.cargo = None;
                self.dirty |= topic::VIEW;
            }
            Grab::Sheet(..) => self.dirty |= topic::VIEW,
            Grab::Width(..) => self.reserve_again(),
            Grab::Text(..) | Grab::Edge(..) => {}
        }
    }

    /// The edge at `x`, if it is one that can be pulled.
    fn edge(&self, n: usize, slot: Slot, x: f32) -> Option<Pull> {
        let Slot::Bar(what) = slot else { return None };
        if self.st.locked() {
            return None;
        }
        let bar = self.bar_on(&self.screens[n]);
        let spot = bar.apart && bar.afloat(what).is_none();
        let zoom = bar.afloat(what).map(|a| a.zoom).or_else(|| (spot && !what.fixed()).then(|| bar.spot(what).map_or(1.0, |s| s.zoom)));
        if !matches!(what, Island::Pill | Island::Apps) && what.steps() == 0 && zoom.is_none() {
            return None;
        }
        // At the sides everything is as wide as the bar.
        if bar.edge.upright() && zoom.is_none() {
            return None;
        }
        // Only what follows the setting: a notification is as wide as it needs to be.
        if !self.is_island(n, slot) || what == Island::Pill && !matches!(self.st.pill(), Pill::Media | Pill::Idle) {
            return None;
        }
        let r = self.screens[n].surface(slot)?.rect;
        let side = if x - r.x < EDGE {
            -1.0
        } else if r.right() - x < EDGE {
            1.0
        } else {
            return None;
        };
        Some(Pull {
            what,
            side,
            x,
            width: r.w,
            on: self.screens[n].m.id,
            spacing: bar.between_apps(),
            small: bar.small(what),
            zoom,
            spot: spot.then(|| (bar.edge.along(r.cx(), r.cy()), self.screens[n].ctx)),
        })
    }
    fn pull(&mut self, p: Pull, x: f32) {
        // In the middle of the screen both ends move, so that the edge stays under the pointer.
        self.st.on(p.on);
        let (along, edge) = (self.st.bar().along, self.st.bar().edge);
        let both = if along == Along::Middle || p.spot.is_some() { 2.0 } else { 1.0 };
        let more = (x - p.x) * p.side;
        let key = self.st.screen();
        if let (Some(was), Some((middle, ctx))) = (p.zoom, p.spot) {
            let zoom = (was * (p.width + more * 2.0) / p.width).clamp(SPOT_ZOOM.0, SPOT_ZOOM.1);
            // At the sides of the screen its place goes by how high it is, which is not what is pulled.
            let at = (!edge.upright()).then(|| crate::layout::share(ctx, edge, middle, p.width * zoom / was));
            return self.set(|c| {
                c.bar.change(&key, |b| {
                    let s = b.spots.entry(p.what).or_default();
                    *s = Spot { at: at.unwrap_or(s.at), zoom };
                })
            });
        }
        if let Some(was) = p.zoom {
            // Its middle stays where it is, so both sides move.
            let zoom = (was * (p.width + more * 2.0) / p.width).clamp(ZOOM.0, ZOOM.1);
            return self.set(|c| {
                c.bar.change(&key, |b| {
                    if let Some(a) = b.afloat.get_mut(&p.what) {
                        a.zoom = zoom;
                    }
                })
            });
        }
        if p.what == Island::Apps {
            let s = p.spacing.step((more / PULL_STEP).round() as i32);
            if s != self.st.cfg.bar.between_apps() {
                self.set(|c| c.bar.app_spacing = Some(s));
            }
        } else if p.what != Island::Pill {
            let n = (p.small as i32 - (more / PULL_STEP).round() as i32).clamp(0, p.what.steps() as i32) as u8;
            if n != self.st.cfg.bar.small(p.what) {
                self.set(|c| {
                    if n == 0 {
                        c.bar.small.remove(&p.what);
                    } else {
                        c.bar.small.insert(p.what, n);
                    }
                });
            }
        } else {
            let w = (p.width + more * both).round().clamp(PILL.0, PILL.1);
            if w != self.st.cfg.bar.pill_width {
                self.set(|c| {
                    c.bar.pill_width = w;
                    if let Some((middle, ctx)) = p.spot {
                        c.bar.change(&key, |b| b.spots.entry(p.what).or_default().at = crate::layout::share(ctx, edge, middle, w));
                    }
                });
            }
        }
    }
    fn in_corner(&self, n: usize, x: f32, y: f32) -> bool {
        self.screens[n].corner(&self.st).is_some_and(|r| r.contains(x, y)) && self.screens[n].hit(&self.st, x, y).is_none()
    }
    /// The end of the bar says what it is for.
    fn at_corner(&mut self, n: usize, at: Option<(f32, f32)>) {
        let on = at.filter(|(x, y)| self.in_corner(n, *x, *y)).map(|_| n);
        if on != self.corner {
            // Whatever was pointed at before goes first, and takes its own tip with it.
            self.point(n, at);
            self.corner = on;
            if on.is_none() {
                self.hide_tip();
                self.hover = None;
            } else {
                self.after(Tick::Tip, 450);
            }
        }
    }

    pub fn slide_to(&mut self, s: &Slide, v: f32) {
        let held = matches!(self.grab, Grab::Slide(..));
        self.st.looks.by = match s {
            Slide::Tint => Some((dress::Pull::Tint, held)),
            Slide::Thick => Some((dress::Pull::Thick, held)),
            _ => None,
        };
        match s {
            Slide::Volume => {
                if self.st.sound.muted && v > 0.0 {
                    let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                }
                (self.st.sound.volume, self.st.sound.muted) = (v, false);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
                self.dirty |= topic::SOUND;
            }
            Slide::App(exe) => {
                self.st.wish = None;
                for x in self.st.sound.sessions.iter_mut().filter(|x| x.exe == *exe) {
                    (x.volume, x.muted) = (v, false);
                }
                let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), v));
                self.dirty |= topic::SOUND;
            }
            Slide::Inner(exe) => {
                self.st.inner = Some(inner::Level { value: v, sure: false });
                let unmute = self.st.sound.sessions.iter().any(|x| x.exe == *exe && x.muted);
                self.st.wish = Some(Wish { value: v, at: Instant::now(), unmute });
                let _ = self.to.inner.send(inner::Cmd::Set(v));
                self.dirty |= topic::SOUND;
            }
            Slide::Brightness(m) => {
                for x in self.st.screens.iter_mut().filter(|x| x.monitor == *m) {
                    x.level = v;
                }
                let _ = self.to.light.send(smooth_platform::power::Cmd::Set(*m, v));
                self.dirty |= topic::SOUND;
            }
            Slide::Seek => {
                if let Some(t) = &mut self.st.track {
                    (t.position, t.at) = (t.duration * v as f64, Instant::now());
                    self.dirty |= topic::MEDIA;
                }
            }
            Slide::Tint => self.set(|c| c.look.tint = 0.3 + 0.65 * v),
            Slide::Thick => self.set(|c| c.bar.thick = THICK.0 + (THICK.2 - THICK.0) * v),
            Slide::Air => self.set(|c| c.bar.air = AIR.0 + (AIR.2 - AIR.0) * v),
        }
        self.st.looks.by = None;
    }
    fn slide_end(&mut self, s: &Slide) {
        // A song is moved once, when the finger lifts.
        if let (Slide::Seek, Some(t)) = (s, &self.st.track) {
            let _ = self.to.media.send(smooth_platform::media::Cmd::Seek(t.position));
        }
        // So do the maximised windows.
        if matches!(s, Slide::Thick | Slide::Air) {
            self.reserve_again();
        }
    }

    fn drag_app(&mut self, n: usize, x: f32) {
        let Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let (scale, edge) = (self.screens[n].scale, self.bar_on(&self.screens[n]).edge);
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry(&id, x - edge.along(s.rect.x, s.rect.y), edge.upright(), scale)
        });
        // The others make room.
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return };
        let centres: Vec<(String, f32)> = s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, edge.along(p.r.cx() + s.rect.x, p.r.cy() + s.rect.y)))).collect();
        // Until the bar is painted again it may show other ones, and their places would mean nothing.
        if !centres.iter().map(|c| c.0.as_str()).eq(self.st.entries().iter().take(centres.len()).map(|e| e.id())) {
            return;
        }
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        // Over the middle of another one it may go into a folder with it; only past that they change places.
        let reach = if id.starts_with(FOLDER) || id == OWN { 0.0 } else { crate::views::bar::slot(&self.st) * 0.3 };
        let over = centres.iter().find(|c| c.0 != id && c.0 != OWN && (c.1 - x).abs() < reach).map(|c| c.0.clone());
        if over != self.over {
            self.cancel(Tick::Merge);
            if over.is_some() {
                self.after(Tick::Merge, 180);
            }
            if self.st.merge.take().is_some() {
                self.dirty |= topic::APPS;
            }
            self.over = over;
        }
        let past = |(i, c): (usize, &(String, f32))| {
            c.1 + if i > from {
                reach
            } else if i < from {
                -reach
            } else {
                0.0
            }
        };
        let to = drop_index(&centres.iter().enumerate().map(past).collect::<Vec<_>>(), from, x);
        if to != from {
            self.st.order = smooth_core::tasks::reorder(&self.st.order, &self.st.entries(), from, to);
            self.windows();
        }
    }
    fn drop_app(&mut self, n: usize, id: &str) {
        self.cancel(Tick::Merge);
        self.over = None;
        if let Some(onto) = self.st.merge.take() {
            self.join(id, &onto);
        }
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    /// Put an app into a folder with another one, or into a folder that is there already.
    fn join(&mut self, id: &str, onto: &str) {
        let mut pins = self.st.pins().to_vec();
        for a in [onto, id] {
            // What is in a folder stays there, open or not.
            if !a.starts_with(FOLDER) && !pins.iter().any(|p| p == a) {
                pins.push(a.into());
            }
        }
        self.set(|c| {
            c.bar.pins = Some(pins);
            c.bar.group(id, onto, tr("Folder"));
        });
        // The one that was dragged takes its place behind the others.
        let entries = self.st.entries();
        self.st.order = smooth_core::tasks::reorder(&self.st.order, &entries, 0, 0);
    }
    /// An island is on the pointer from now on.
    fn lift_island(&mut self, n: usize, i: Island, at: (f32, f32)) {
        self.hide_tip();
        self.give_way();
        let bar = self.bar_on(&self.screens[n]);
        let was = (bar.order.clone(), bar.others.clone(), bar.afloat.clone(), bar.joins.clone(), bar.spots.clone());
        let joined = !bar.apart && bar.joins.iter().any(|j| j.0 == i || j.1 == i);
        self.grab = Grab::Island(i, was, self.screens[n].m.key.clone());
        // Pulled off the others, it is on its own again.
        if joined {
            self.set_on(n, |b| b.part(i));
        }
        self.stay(n);
        self.drag_island(n, i, at);
    }
    /// Every island keeps the place it has now, so that the others stay where they are when one of them moves.
    fn stay(&mut self, n: usize) {
        if !self.st.cfg.bar.apart {
            return;
        }
        let s = &self.screens[n];
        let bar = self.bar_on(s);
        let edge = bar.edge;
        let now: Vec<_> = s
            .bar
            .iter()
            .filter(|b| bar.afloat(b.0).is_none() && bar.spot(b.0).is_none())
            .map(|b| (b.0, crate::layout::share(s.ctx, edge, edge.along(b.1.rect.cx(), b.1.rect.cy()), edge.along(b.1.rect.w, b.1.rect.h))))
            .collect();
        if !now.is_empty() {
            self.set_on(n, |b| b.spots.extend(now.iter().map(|(i, at)| (*i, Spot { at: *at, zoom: 1.0 }))));
        }
    }
    /// The islands stand as they did before one was picked up.
    fn put_back(&mut self, screen: &str, was: Order) {
        self.set(|c| c.bar.change(screen, |b| (b.order, b.others, b.afloat, b.joins, b.spots) = was));
    }
    /// Change the islands as they are on that screen.
    fn set_on(&mut self, n: usize, f: impl FnOnce(&mut smooth_core::config::Bar)) {
        let key = self.screens[n].m.key.clone();
        self.set(|c| c.bar.change(&key, f));
    }
    /// A dragged island is over the middle of that one, or of none. It takes a moment until they would be joined.
    fn beside(&mut self, i: Option<Island>) {
        if i == self.beside {
            return;
        }
        self.beside = i;
        self.cancel(Tick::Merge);
        if i.is_some() {
            self.after(Tick::Merge, 180);
        }
        if self.st.fuse.take().is_some() {
            self.dirty |= topic::ALL;
        }
    }
    fn drag_island(&mut self, n: usize, i: Island, at: (f32, f32)) {
        let x = self.bar_on(&self.screens[n]).edge.along(at.0, at.1);
        self.shown.held = Some((i, x));
        self.st.held = Some(i);
        self.dirty |= topic::VIEW;
        let edge = self.bar_on(&self.screens[n]).edge;
        // Far from the bar it takes all of it along.
        let ctx = self.screens[n].ctx;
        let free = self.st.cfg.bar.free && i.floats();
        self.screens[n].toward = if free { None } else { crate::layout::toward(&self.st, ctx, edge, at.0, at.1) };
        if crate::layout::away(&self.st, ctx, edge, at.0, at.1) {
            self.beside(None);
            // It is about the whole bar now. Whatever it passed on its way out keeps its place.
            if let Grab::Island(_, was, key) = &self.grab {
                let (mut was, key) = (was.clone(), key.clone());
                was.3 = self.bar_on(&self.screens[n]).joins.clone();
                if free {
                    // This one alone: it stays where it is let go, or in the row across from the bar.
                    let across = crate::layout::across(&self.st, ctx, at.1);
                    let a = was.2.entry(i).or_default();
                    *a = Afloat { x: at.0 / ctx.w, y: at.1 / ctx.h, zoom: a.zoom, across };
                }
                self.put_back(&key, was);
            }
            return;
        }
        if self.bar_on(&self.screens[n]).afloat(i).is_some() {
            self.set_on(n, |b| _ = b.afloat.remove(&i));
        }
        if self.st.cfg.bar.apart {
            // It stays right there, and takes no place in the order.
            self.beside(None);
            let w = self.screens[n].island(i).map_or(0.0, |r| edge.along(r.w, r.h));
            let at = crate::layout::share(ctx, edge, x, w);
            return self.set_on(n, |b| b.spots.entry(i).or_default().at = at);
        }
        let other = self.screens[n].ctx.other;
        let bar = self.bar_on(&self.screens[n]);
        let now = bar.islands(other).to_vec();
        let place = |k: Island| now.iter().position(|o| *o == k);
        // Over the middle of another one it may be joined with it; only past that they change places.
        let joins = bar.style == Style::Islands;
        let reach = |r: Rect| if joins { (edge.along(r.w, r.h) * 0.25).min(36.0) } else { 0.0 };
        let middle = |r: Rect| edge.along(r.cx(), r.cy());
        let row = || self.screens[n].bar.iter().filter(|b| b.0 != i && bar.afloat(b.0).is_none()).map(|b| (b.0, b.1.rect));
        let over = row().find(|b| (middle(b.1) - x).abs() < reach(b.1)).map(|b| b.0);
        // The first island past the pointer comes after it.
        let next = self.screens[n]
            .bar
            .iter()
            .filter(|b| b.0 != i && bar.afloat(b.0).is_none())
            .filter(|b| middle(b.1.rect) + if place(b.0) > place(i) { reach(b.1.rect) } else { -reach(b.1.rect) } > x)
            .min_by(|a, b| edge.along(a.1.rect.x, a.1.rect.y).total_cmp(&edge.along(b.1.rect.x, b.1.rect.y)))
            .map(|b| b.0);
        self.beside(over);
        let was = now.clone();
        let mut order = now;
        order.retain(|o| *o != i);
        let at = next.and_then(|k| order.iter().position(|o| *o == k)).unwrap_or(order.len());
        order.insert(at, i);
        if order != was {
            self.set_on(n, |b| *b.islands_mut(other) = order);
        }
    }

    fn drag_pin(&mut self, n: usize, x: f32, y: f32) {
        let Grab::Pin(id) = &self.grab else { return };
        let of = |s: &crate::overlay::Overlay, slot| s.surface(slot).and_then(|s| s.page.inside(x - s.rect.x, y - s.rect.y));
        let at = of(&self.screens[n], Slot::Pop).or(of(&self.screens[n], Slot::Sheet));
        self.st.carry = at.map(|(x, y)| (id.clone(), x, y));
        self.dirty |= topic::SEARCH;
    }
    fn drop_pin(&mut self, n: usize, id: &str) {
        use smooth_core::start::Aim;
        if self.st.arranging {
            let tiles = crate::views::hub::arranged(&self.st, crate::layout::free(&self.st, self.screens[n].ctx).0);
            self.st.carry = None;
            self.dirty |= topic::SEARCH;
            return self.set_blocks(tiles);
        }
        let aim = crate::views::start::aimed(&self.st, self.screens[n].ctx);
        self.st.carry = None;
        self.dirty |= topic::SEARCH;
        let Some(aim) = aim else { return };
        let pins = crate::views::start::pinned(&self.st);
        let bar = &self.st.cfg.bar;
        if let Some(f) = crate::views::start::opened(&self.st).map(|f| f.id.clone()) {
            let Aim::Before(to) = aim else { return };
            // In a folder only its own order counts.
            let shown = crate::views::start::inside(&self.st);
            let apps = smooth_core::start::put(&shown, &[], id, to);
            self.set(|c| {
                if let Some(f) = c.bar.start_folders.iter_mut().find(|x| x.id == f) {
                    // What is not pinned any more stays behind the others.
                    let rest: Vec<_> = f.apps.iter().filter(|a| !apps.contains(a)).cloned().collect();
                    f.apps = apps.into_iter().chain(rest).collect();
                }
            });
            return;
        }
        match aim {
            Aim::Before(to) => {
                let v = smooth_core::start::put(&pins, &bar.start_folders, id, to);
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Aim::Onto(i) => {
                let Some(onto) = smooth_core::start::places(&pins, &bar.start_folders).get(i).map(|p| p.id().to_string()) else { return };
                self.set(|c| {
                    c.bar.start_pins = Some(pins);
                    c.bar.start_group(id, &onto, tr("Folder"));
                });
            }
        }
    }

    /// The island in the editor at that place.
    fn piece(&self, n: usize, p: Place) -> Option<Island> {
        match self.screens[n].spot(Slot::Sheet, p)?.0.act {
            Act::Piece(i) => Some(i),
            _ => None,
        }
    }
    fn drag_piece(&mut self, n: usize, i: Island, x: f32, y: f32) {
        let at = self.screens[n].surface(Slot::Sheet).and_then(|s| s.page.inside(x - s.rect.x, y - s.rect.y));
        self.st.pieces.held = at.map(|(x, y)| (i, x, y));
        self.dirty |= topic::VIEW;
    }
    fn drop_piece(&mut self, n: usize) {
        self.dirty |= topic::VIEW;
        let Some((i, x, y)) = self.st.pieces.held.take() else { return };
        let to = self.screens[n].surface(Slot::Sheet).and_then(|s| s.page.bins()?.at(x, y));
        if let Some(to) = to {
            self.arrange(i, to.map(|t| t.0));
            self.st.pieces.chosen = Some(i);
        }
    }
    /// Put an island before the one with that number on the bar that is being edited, or take it off.
    pub fn arrange(&mut self, i: Island, to: Option<usize>) {
        let (bar, other, key) = self.st.arranged();
        let key = key.to_string();
        if to.is_none() && !bar.loose(i, other) {
            return;
        }
        let was = bar.islands(other).to_vec();
        let mut now = was.clone();
        smooth_core::layout::arrange(&mut now, i, to);
        if now != was {
            let undo = &mut self.st.pieces.undo;
            // Twenty steps back are plenty.
            if undo.len() == 20 {
                undo.remove(0);
            }
            undo.push([was, now.clone()]);
            self.set(|c| {
                c.bar.change(&key, |b| {
                    *b.islands_mut(other) = now;
                    if !b.has(i) {
                        b.afloat.remove(&i);
                    }
                })
            });
        }
    }

    fn wheel(&mut self, h: isize, delta: i32, x: i32, y: i32) {
        let Some(n) = self.index(h) else { return };
        let (x, y) = self.screens[n].point(x, y);
        let Some((slot, place)) = self.screens[n].hit(&self.st, x, y) else { return };
        if self.st.cfg.bar.wheel && matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Apps))) {
            let app = place.and_then(|p| self.screens[n].spot(slot, p)).and_then(|s| s.0.drag.clone());
            return self.wheel_app(app, delta);
        }
        let bar = matches!(self.screens[n].surface(slot).map(|s| &s.what), Some(What::Island(Island::Pill | Island::Status | Island::Volume)));
        if bar {
            // Fine wheels send many small steps.
            self.turned += delta;
            let steps = self.turned / 60;
            if steps != 0 {
                self.turned -= steps * 60;
                self.volume(steps);
            }
            return;
        }
        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, -delta as f32 / 120.0 * NOTCH)
        });
        self.hover = None;
        self.point(n, Some((x, y)));
        self.point_clip();
    }
    /// The same for one app. The pill shows it once the app has answered: one that plays nothing has no volume.
    fn wheel_app(&mut self, app: Option<String>, delta: i32) {
        let Some(app) = app else { return };
        if self.wheeled.as_ref() != Some(&app) {
            self.turned = 0;
        }
        self.turned += delta;
        let steps = self.turned / 60;
        self.turned -= steps * 60;
        let programs = if steps == 0 { vec![] } else { self.st.programs(&app) };
        self.wheeled = Some(app);
        if !programs.is_empty() {
            let _ = self.to.audio.send(audio::Cmd::SessionStep(programs, steps));
        }
    }
    /// Louder or quieter, and show how much.
    pub fn volume(&mut self, steps: i32) {
        let _ = self.to.audio.send(audio::Cmd::Step(steps));
        self.st.sound.volume = (self.st.sound.volume + steps as f32 / 100.0).clamp(0.0, 1.0);
        if steps > 0 {
            self.st.sound.muted = false;
        }
        self.volume_shown();
    }
    fn volume_shown(&mut self) {
        self.st.volume_app = None;
        self.st.volume_until = Some(Instant::now() + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::PILL;
    }

    // Text.

    /// The field that has the caret when nothing else does.
    fn home_field(&self) -> Option<Field> {
        match self.panel()? {
            What::Start => Some(Field::Search),
            What::Clips => Some(Field::Clips),
            What::Widget(Island::Safe) if self.st.safe.many() && self.st.safe.page == SafePage::List && !self.st.presenting() => Some(Field::SafeFind),
            _ => None,
        }
    }
    pub fn set_field(&mut self, f: Option<Field>) {
        if self.st.field == f {
            return;
        }
        self.commit_field();
        self.st.field = f;
        if let Some(f) = f {
            self.st.drafts.entry(f).or_default();
        }
        self.dirty |= topic::EDIT;
    }
    fn place_caret(&mut self, n: usize, slot: Slot, f: Field, x: f32, select: bool) {
        let Some((left, size)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(f).map(|(r, q)| (r.x + s.rect.x, q))) else { return };
        let sh = self.gfx.shared.clone();
        let hides = self.st.hides(f);
        let Some(t) = self.st.drafts.get_mut(&f) else { return };
        let shown = if hides { "•".repeat(t.len()) } else { t.text.clone() };
        t.place(sh.char_at(&shown, size, 400, x - left), select);
        self.dirty |= topic::EDIT;
    }
    /// Typing into a field; `true` when it changed the text.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let host = self.link_host();
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = t.selected();
                // A password is never copied out.
                if !s.is_empty() && !f.secret() {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(host) {
                    t.insert(&s);
                }
            }
            _ => return false,
        }
        self.dirty |= topic::EDIT;
        self.st.drafts[&f].text != before
    }
    pub fn typed(&mut self, c: char) {
        if c.is_control() || win::held(VK_CONTROL) && !win::held(VK_MENU) {
            return;
        }
        if self.shown.menu.is_some() {
            return;
        }
        if self.st.field.is_none() {
            // In the settings the space bar presses what has the focus.
            let find = matches!(self.panel(), Some(What::Settings(_))) && !c.is_whitespace();
            self.set_field(self.home_field().or(find.then_some(Field::Find)));
        }
        let Some(f) = self.st.field else { return };
        self.show_focus(None);
        self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
        self.dirty |= topic::EDIT;
        self.edited(f);
    }
    /// The text of a field is different now.
    pub fn edited(&mut self, f: Field) {
        match f {
            Field::Search => {
                (self.st.results, self.st.selected) = (crate::search::results(&self.st, self.st.draft(f)), 0);
                self.later(Tick::Files, 120);
                self.dirty |= topic::SEARCH;
            }
            Field::Town => self.later(Tick::Towns, 350),
            Field::Filter => self.filter_switcher(),
            Field::Clips => self.first_clip(),
            Field::SafeName | Field::SafeUser | Field::SafePassword => self.safe_used(),
            Field::SafeFind => {
                self.safe_used();
                self.dirty |= topic::SAFE;
            }
            _ => {}
        }
    }

    // The keyboard.

    fn key_down(&mut self, k: u16) {
        let k = VIRTUAL_KEY(k);
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        if self.shown.panel.is_none() && self.shown.menu.is_none() {
            return;
        }
        let menu = self.shown.menu.is_some();
        let searching = self.panel() == Some(&What::Start) && !self.st.draft(Field::Search).trim().is_empty();
        match k {
            // What is being dragged stays where it was, and nothing closes.
            VK_ESCAPE if matches!(self.grab, Grab::Piece(_) | Grab::Pin(_)) => {
                win::capture(None);
                return self.let_go();
            }
            VK_ESCAPE if menu => return self.close_menu(),
            VK_ESCAPE => {
                match self.st.field {
                    Some(f) if !self.st.draft(f).is_empty() && matches!(f, Field::Search | Field::Filter | Field::Clips | Field::Find | Field::SafeFind) => {
                        self.st.drafts.insert(f, TextBox::default());
                        self.dirty |= topic::EDIT;
                        self.edited(f);
                    }
                    _ if self.panel() == Some(&What::Widget(Island::Safe)) && self.st.safe.page != SafePage::List => self.safe_act(SafeAct::Back),
                    Some(f) if f.secret() => {
                        self.set_field(None);
                        self.forget_password();
                        self.dirty |= topic::VIEW;
                    }
                    _ if self.panel() == Some(&What::Start) && self.st.arranging => self.act(Act::ArrangeBlocks, self.keyboard()),
                    _ if self.panel() == Some(&What::Start) && self.st.start_folder.is_some() => self.start_folder(None),
                    _ if self.st.reading.is_some() => self.stop_reading(),
                    _ => self.close(true),
                }
                return;
            }
            VK_Z | VK_Y if ctrl && !menu && self.st.field.is_none() && self.panel() == Some(&What::Settings(Page::Look)) => {
                return self.look_back(k == VK_Z && !shift);
            }
            VK_Z if ctrl && !menu && !searching && self.panel() == Some(&What::Start) && self.st.arranging => return self.act(Act::BlocksUndo, self.keyboard()),
            VK_F if ctrl && !menu && matches!(self.panel(), Some(What::Settings(_))) => {
                self.show_focus(None);
                return self.set_field(Some(Field::Find));
            }
            _ if self.clips_key(k, ctrl) => return,
            VK_TAB => return self.step(if shift { -1 } else { 1 }),
            VK_UP | VK_DOWN if menu => return self.step(if k == VK_UP { -1 } else { 1 }),
            VK_UP | VK_DOWN if searching && self.focus.is_none() => {
                let n = self.st.results.len().min(crate::views::start::ROWS);
                if n > 0 {
                    self.st.selected = (self.st.selected + if k == VK_UP { n - 1 } else { 1 }) % n;
                    self.dirty |= topic::SEARCH;
                }
                return;
            }
            VK_RETURN if self.focus.is_none() => {
                if searching {
                    let hit = self.st.results.get(self.st.selected).cloned();
                    if let Some(h) = hit {
                        let admin = h.more.iter().find(|m| ctrl && matches!(m.2, Act::Admin(_))).map(|m| m.2.clone());
                        self.act(admin.unwrap_or(h.act), self.keyboard());
                    }
                } else if let Some(f) = self.st.field {
                    self.submit(f);
                } else if let Some(What::Welcome(n)) = self.panel() {
                    let next = if *n < 2 { Act::Open(What::Welcome(n + 1)) } else { Act::Close };
                    self.act(next, self.keyboard());
                }
                return;
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => return self.press_focus(false),
            VK_APPS | VK_F10 if (k == VK_APPS || shift) && !menu => return self.press_focus(true),
            _ => {}
        }
        if let (Some(f), None) = (self.st.field, self.focus) {
            if self.edit_key(f, k, ctrl, shift) {
                self.edited(f);
            }
            if !matches!(k, VK_UP | VK_DOWN) {
                return;
            }
        }
        match k {
            VK_LEFT | VK_RIGHT if self.nudge(if k == VK_LEFT { -0.05 } else { 0.05 }) => {}
            VK_LEFT => self.go(-1.0, 0.0),
            VK_RIGHT => self.go(1.0, 0.0),
            VK_UP => self.go(0.0, -1.0),
            VK_DOWN => self.go(0.0, 1.0),
            _ => {}
        }
    }
    /// An action started from the keyboard happens on the open panel.
    pub fn keyboard(&self) -> At {
        let monitor = self.shown.panel.as_ref().map_or(self.st.monitor, |p| p.monitor);
        let r = self.screens.iter().find(|s| s.m.id == monitor).and_then(|s| s.island(Island::Pill)).unwrap_or_default();
        At { monitor, slot: Slot::Pop, from: r, x: r.cx(), y: r.y }
    }
    /// The surface that has the keyboard.
    pub fn front(&self) -> Option<(usize, Slot)> {
        let p = self.shown.menu.as_ref().or(self.shown.panel.as_ref())?;
        let n = self.screens.iter().position(|s| s.m.id == p.monitor)?;
        let slot = [Slot::Menu, Slot::Sheet, Slot::Pop].into_iter().find(|s| self.screens[n].surface(*s).is_some());
        Some((n, slot.or_else(|| crate::overlay::grows_from(&p.what).map(Slot::Bar))?))
    }
    /// Move the focus along the reading order.
    fn step(&mut self, by: isize) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = s.page.order();
        if all.is_empty() {
            return;
        }
        let now = self.focus.filter(|f| f.1 == slot).and_then(|f| all.iter().position(|p| *p == f.2));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            // From a field to what comes after it.
            None => {
                let field = self.st.field.and_then(|f| all.iter().position(|p| matches!(s.page.spot(*p).map(|s| &s.act), Some(Act::Field(g)) if *g == f)));
                field.map_or(0, |i| (i + 1) % all.len())
            }
        };
        self.focus_on(n, slot, all[next]);
    }
    /// Move the focus to the nearest place in a direction.
    fn go(&mut self, dx: f32, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all: Vec<(Place, Rect)> = s.page.order().into_iter().filter_map(|p| Some((p, s.page.place(p)?))).collect();
        let here = match self.focus.filter(|f| f.1 == slot).and_then(|f| s.page.place(f.2)) {
            Some(r) => r,
            None => match self.st.field.and_then(|f| s.page.edit(f)) {
                Some((r, _)) => r,
                None => return self.step(1),
            },
        };
        let best = all
            .into_iter()
            .filter_map(|(p, r)| {
                let (ox, oy) = (r.cx() - here.cx(), r.cy() - here.cy());
                let (along, across) = if dx != 0.0 { (ox * dx, (oy.abs() - (r.h + here.h) / 2.0).max(0.0)) } else { (oy * dy, (ox.abs() - (r.w + here.w) / 2.0).max(0.0)) };
                let edge = if dx != 0.0 { along - (r.w + here.w) / 2.0 } else { along - (r.h + here.h) / 2.0 };
                (edge > -4.0 && along > 1.0).then(|| (p, edge.max(0.0) + across * 3.0 + if dx != 0.0 { oy.abs() } else { ox.abs() } * 0.2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, _)) = best {
            self.focus_on(n, slot, p);
        }
    }
    fn focus_on(&mut self, n: usize, slot: Slot, p: Place) {
        let act = self.screens[n].spot(slot, p).map(|s| s.0.act.clone());
        if let Some(Act::Field(f)) = act {
            // A field shows its own caret.
            self.show_focus(None);
            self.set_field(Some(f));
            return;
        }
        if self.st.field.is_some() && self.st.field != self.home_field() {
            self.set_field(None);
        }
        self.show_focus(Some((self.screens[n].input, slot, p)));
    }
    pub fn show_focus(&mut self, f: Option<(isize, Slot, Place)>) {
        if f.is_none() && self.focus.is_none() {
            return;
        }
        if let Some((w, slot, _)) = self.focus.filter(|o| f.is_none_or(|n| (n.0, n.1) != (o.0, o.1))) {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), None));
            }
        }
        self.focus = f;
        if let Some((w, slot, p)) = f {
            if let Some(n) = self.index(w) {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.focus(cx, &s.what.clone(), Some(p)));
            }
        }
        crate::uia::focused(self);
    }
    fn press_focus(&mut self, menu: bool) {
        let Some((w, slot, p)) = self.focus else { return };
        let Some(n) = self.index(w) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, p).map(|(s, r)| (s.clone(), r)) else { return };
        let act = if menu { s.alt } else { s.act };
        let (x, y) = if matches!(act, Act::Tray(_) | Act::TrayMore(_)) { r.center_point() } else { (r.x, r.bottom()) };
        self.act(act, At { monitor: self.screens[n].m.id, slot, from: r, x, y });
    }
    /// Arrow keys on a slider change it.
    fn nudge(&mut self, by: f32) -> bool {
        let Some((w, slot, p)) = self.focus else { return false };
        let Some(n) = self.index(w) else { return false };
        let Some((Act::Slide(s), v)) = self.screens[n].spot(slot, p).map(|(s, _)| (s.act.clone(), s.value)) else { return false };
        self.slide_to(&s, (v + by).clamp(0.0, 1.0));
        self.slide_end(&s);
        true
    }
    /// After repainting: places have new numbers or are gone, and pages may be new.
    pub fn check_focus(&mut self) {
        // A list changed under its chrome: a place kept by number would be another control.
        let swapped: Vec<(isize, Slot)> = self.screens.iter_mut().flat_map(|s| s.swapped().into_iter().map(move |slot| (s.input, slot))).collect();
        if self.focus.is_some_and(|f| swapped.contains(&(f.0, f.1))) {
            self.show_focus(None);
        }
        if self.hover.is_some_and(|h| swapped.contains(&(h.0, h.1))) {
            self.hover = None;
        }
        if std::mem::take(&mut self.focus_tray) && self.panel() == Some(&What::Quick(Quick::Main)) && self.shown.menu.is_none() {
            if let Some((n, slot)) = self.front() {
                let p = self.screens[n].surface(slot).and_then(|s| first_tray(s.page.order().into_iter().filter_map(|p| Some((p, &s.page.spot(p)?.act)))));
                if let Some(p) = p {
                    self.focus_on(n, slot, p);
                }
            }
        } else if let Some((w, slot, p)) = self.focus {
            let there = self.index(w).is_some_and(|n| self.screens[n].spot(slot, p).is_some());
            self.show_focus(there.then_some((w, slot, p)));
        }
        if let (Some((w, x, y)), Grab::None) = (self.pointer, &self.grab) {
            if let Some(n) = self.index(w) {
                let over = self.hover;
                let hit = self.screens[n].hit(&self.st, x, y).map(|(s, p)| (w, s, p));
                if hit == over {
                    if let Some((_, slot, place)) = over {
                        let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.hover(cx, place));
                    }
                } else {
                    self.point(n, Some((x, y)));
                }
            }
        }
        if self.st.field.is_some() {
            if let Some((n, slot)) = self.front() {
                let s = &self.screens[n];
                if let Some(r) = s.surface(slot).and_then(|f| Some(f.page.caret()?.offset(f.rect.x, f.rect.y))) {
                    let r = crate::surface::px(r, s.scale);
                    win::caret(s.input, r.x as i32, r.y as i32, r.h as i32);
                }
            }
        }
    }

    // Keys pressed anywhere, from the hook.

    pub fn key(&mut self, k: keys::Key) {
        use keys::Key;
        let toggle = |a: &mut App, w: What| {
            if a.panel() == Some(&w) && !a.soft {
                a.close(true)
            } else {
                a.open(w, Some(a.here()), None)
            }
        };
        match k {
            Key::Typing => self.after(Tick::Typing, 120),
            Key::Win => {
                if self.shown.panel.is_some() && !self.soft && !self.stays() && self.panel() != Some(&What::Start) {
                    self.close(true)
                } else {
                    toggle(self, What::Start)
                }
            }
            Key::Pressed(n) => self.recorded(Combo::unpack(n)),
            // What comes after them is another one for the search.
            Key::Bound(n) => match Shortcut::ALL.get(n).copied().unwrap_or(Shortcut::Search) {
                Shortcut::Search => toggle(self, What::Start),
                Shortcut::Clips => toggle(self, What::Clips),
                Shortcut::Quick => toggle(self, What::Quick(Quick::Main)),
                Shortcut::Tray => {
                    self.open(What::Quick(Quick::Main), Some(self.here()), None);
                    // The icons only have places once Quick settings has been painted.
                    self.focus_tray = true;
                }
                Shortcut::Home => toggle(self, What::Home),
                Shortcut::Todo => self.act(Act::Todos, self.keyboard()),
                Shortcut::Settings if matches!(self.panel(), Some(What::Settings(_))) => self.close(true),
                Shortcut::Settings => self.settings(Some(self.here())),
            },
            Key::App(n, new) => {
                let entries = self.st.entries();
                let Some(e) = entries.get(n) else { return };
                let (id, folder) = (e.id().to_string(), e.folder.is_some());
                if folder {
                    let here = self.here();
                    if self.st.unfolded.as_ref() == Some(&id) && self.st.cfg.bar.unfold {
                        self.st.unfolded = None;
                        self.dirty |= topic::APPS | topic::VIEW;
                    } else if !self.unfold(&id, here) {
                        toggle(self, What::Folder(id));
                    }
                } else if id == OWN {
                    self.act(Act::Own, self.keyboard());
                } else {
                    self.act(if new { Act::NewWindow(id) } else { Act::App(id) }, self.keyboard());
                }
            }
            Key::VolumeUp => self.volume(2),
            Key::VolumeDown => self.volume(-2),
            Key::Mute => {
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.st.sound.muted ^= true;
                self.volume_shown();
            }
            Key::Switch(back) => {
                if self.st.switch.is_empty() {
                    self.windows();
                    self.switch_all = self.st.wins.iter().map(|w| w.hwnd).collect();
                    self.st.switch = self.switch_all.clone();
                    self.st.selected = 0;
                    self.rest = util::cursor();
                    self.st.drafts.remove(&Field::Filter);
                    // A quick press switches at once, without showing anything.
                    self.after(Tick::Switcher, 90);
                }
                self.choose(if back { -1 } else { 1 });
            }
            Key::SwitchKey(k) => self.switch_key(VIRTUAL_KEY(k)),
            Key::SwitchDone => {
                let to = self.st.switch.get(self.st.selected).copied();
                self.end_switch();
                if let Some(h) = to {
                    wins::activate(h);
                }
            }
        }
    }
    fn choose(&mut self, by: isize) {
        let n = self.st.switch.len();
        if n > 0 {
            self.st.selected = (self.st.selected as isize + by).rem_euclid(n as isize) as usize;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_switcher(&mut self) {
        if keys::SWITCHING.load(Relaxed) && !self.switch_all.is_empty() {
            self.open(What::Switcher, Some(self.here()), None);
        }
    }
    pub fn end_switch(&mut self) {
        self.cancel(Tick::Switcher);
        keys::SWITCHING.store(false, Relaxed);
        self.st.switch.clear();
        self.switch_all.clear();
        if self.panel() == Some(&What::Switcher) {
            self.close(false);
        }
    }
    fn switch_key(&mut self, k: VIRTUAL_KEY) {
        let filter = !self.st.draft(Field::Filter).is_empty();
        match k {
            VK_ESCAPE => return self.end_switch(),
            VK_LEFT => return self.choose(-1),
            VK_RIGHT => return self.choose(1),
            VK_UP | VK_DOWN => return self.go_switcher(if k == VK_UP { -1.0 } else { 1.0 }),
            VK_DELETE => {
                if let Some(h) = self.st.switch.get(self.st.selected).copied() {
                    wins::close(h);
                    self.st.switch.retain(|x| *x != h);
                    self.switch_all.retain(|x| *x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::VIEW;
                }
                return;
            }
            VK_RETURN => return self.key(keys::Key::SwitchDone),
            VIRTUAL_KEY(0x31..=0x39) if !filter => {
                let i = (k.0 - VK_1.0) as usize;
                if i < self.st.switch.len() {
                    self.st.selected = i;
                    self.key(keys::Key::SwitchDone);
                }
                return;
            }
            VK_BACK => self.st.drafts.entry(Field::Filter).or_default().delete(Move::Left),
            _ => {
                let c = unsafe { char::from_u32(MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) & 0xffff) };
                let Some(c) = c.filter(|c| c.is_alphanumeric() || *c == ' ') else { return };
                self.st.drafts.entry(Field::Filter).or_default().insert(&c.to_lowercase().to_string());
            }
        }
        self.filter_switcher();
    }
    /// One row up or down.
    fn go_switcher(&mut self, dy: f32) {
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let all = &self.st.switch;
        let tiles: Vec<_> = s.page.out.spots.iter().filter_map(|s| if let Act::Window(w) = s.act { Some((all.iter().position(|x| *x == w)?, s.r)) } else { None }).collect();
        let Some(here) = tiles.iter().find(|t| t.0 == self.st.selected).map(|t| t.1) else { return };
        let d = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
        let best = tiles.iter().filter(|t| (t.1.y - here.y) * dy > 1.0).min_by(|a, b| d(&a.1).total_cmp(&d(&b.1))).map(|t| t.0);
        // Past the last row there may be another page.
        let next = || if dy > 0.0 { tiles.last().map(|t| t.0 + 1).filter(|i| *i < all.len()) } else { tiles.first()?.0.checked_sub(1) };
        if let Some(i) = best.or_else(next) {
            self.st.selected = i;
            self.dirty |= topic::VIEW;
        }
    }
    fn filter_switcher(&mut self) {
        let q = self.st.draft(Field::Filter).trim().to_string();
        let st = &self.st;
        let fits = |h: &isize| {
            let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) else { return false };
            let app = st.owner.get(h).map(|o| st.app_name(o)).unwrap_or_default();
            q.is_empty() || smooth_core::search::score(&q, &app).max(smooth_core::search::score(&q, &w.title)).is_some()
        };
        let v: Vec<isize> = self.switch_all.iter().filter(|h| fits(h)).copied().collect();
        self.st.switch = v;
        self.st.selected = 0;
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.waiting(Tick::Switcher) {
            self.later(Tick::Switcher, 0);
        }
    }

    /// Put a panel that opened by itself under the user's control.
    fn keep_open(&mut self, h: isize) {
        self.soft = false;
        self.cancel(Tick::Unhover);
        if !self.run.hands_off {
            win::focus(h);
        }
    }

    // Dragging from other programs.

    pub fn dragged(&mut self, h: isize, at: Option<(i32, i32)>) {
        let Some(n) = self.index(h) else { return };
        match at {
            Some((x, y)) => {
                self.at_the_edge(n);
                let (x, y) = self.screens[n].point(x, y);
                let on_pill = matches!(self.screens[n].hit(&self.st, x, y), Some((Slot::Bar(Island::Pill), _)));
                if on_pill && self.shown.panel.is_none() && self.st.cfg.home.stash {
                    (self.st.tab, self.st.day) = (Tab::Stash, self.st.today());
                    if let (m, Some(r)) = (self.screens[n].m.id, self.screens[n].island(Island::Pill)) {
                        self.open_soft(What::Home, m, r);
                    }
                }
                self.cancel(Tick::Unhover);
            }
            None => self.after(Tick::Unhover, 350),
        }
    }
    pub fn dropped(&mut self, _h: isize, files: Vec<String>, text: Option<String>) {
        use smooth_core::stash::StashKind;
        if !files.is_empty() {
            self.keep(StashKind::Files(files));
        } else if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            self.keep(StashKind::Text(t));
        }
        self.after(Tick::Unhover, 1200);
    }
    /// Asked for by a screen reader.
    pub fn asked(&mut self, h: isize, id: usize, what: Ask) {
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let Some(n) = self.index(h) else { return };
        let Some((s, r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (what, &s.act) {
            (Ask::Focus, _) => self.focus_on(n, slot, place),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, v);
                self.slide_end(x);
            }
            (Ask::Text(t), Act::Field(f)) => {
                self.set_field(Some(*f));
                self.st.drafts.insert(*f, TextBox::new(&t));
                self.dirty |= topic::EDIT;
                self.edited(*f);
            }
            _ => self.act(s.act, At { monitor: self.screens[n].m.id, slot, from: r, x: r.x, y: r.bottom() }),
        }
    }

    /// Beside the pointer, far enough for its shadow not to change the colour being picked.
    pub fn cursor_tip(&mut self, text: String) {
        let (x, y) = util::cursor();
        let id = util::monitor_at(x, y);
        let Some(s) = self.screens.iter().find(|s| s.m.id == id) else { return };
        let (ux, uy) = s.point(x - s.m.x, y - s.m.y);
        let side = if ux + 180.0 > s.ctx.w { -90.0 } else { 90.0 };
        self.shown.tip = Some(Panel { what: What::Tip(text), monitor: id, from: rect(ux + side - 20.0, uy + 10.0, 40.0, 20.0) });
        self.dirty |= topic::VIEW;
    }
}

fn first_tray<'a>(mut spots: impl Iterator<Item = (Place, &'a Act)>) -> Option<Place> {
    spots.find_map(|(p, a)| matches!(a, Act::Tray(_)).then_some(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_b_skips_controls_and_hidden_icons() {
        let controls = [(Place::Chrome(0), &Act::Wifi(true))];
        assert_eq!(first_tray(controls.into_iter()), None);
        let icons = [(Place::Chrome(1), &Act::Tray(3)), (Place::Chrome(2), &Act::Tray(6))];
        assert_eq!(first_tray(controls.into_iter().chain(icons)), Some(Place::Chrome(1)));
    }
}
