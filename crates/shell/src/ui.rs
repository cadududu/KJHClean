//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::parts::{Look, Word};
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UP: char = '\u{E74A}';
    pub const LOWER: char = '\u{E74B}';
    pub const UNPIN: char = '\u{E77A}';
    pub const MINIMIZE: char = '\u{E921}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UNDO: char = '\u{E7A7}';
    pub const REDO: char = '\u{E7A6}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const LAPTOP: char = '\u{E7F8}';
    pub const MOUSE: char = '\u{E962}';
    pub const PAD: char = '\u{E7FC}';
    pub const PEN: char = '\u{E76D}';
    pub const PHONE: char = '\u{E8EA}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const PIECES: char = '\u{F0E2}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const SHOW: char = '\u{E7B3}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const NOTE: char = '\u{EC4F}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const DOWNLOAD: char = '\u{E74B}';
    pub const SAVE: char = '\u{E74E}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const MAIL: char = '\u{E715}';
    pub const SEND: char = '\u{E724}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

/// Where a slider starts and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From edge to edge, left to right.
    Flat,
    /// The same with round ends, which take no part in it.
    Thick,
    /// From the bottom to the top.
    Up,
}
impl Way {
    /// What a slider in `r` stands at when it is held at that point.
    pub fn value(self, r: Rect, x: f32, y: f32) -> f32 {
        let v = match self {
            Way::Flat => (x - r.x) / r.w,
            Way::Thick => (x - r.x - r.h / 2.0) / (r.w - r.h),
            Way::Up => (r.bottom() - y) / r.h,
        };
        v.clamp(0.0, 1.0)
    }
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// And which way it goes; without one, its height tells.
    pub way: Option<Way>,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
    /// How much of it is seen mirrored below; 0: nothing.
    pub mirror: f32,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// Four squares, as on the button of Windows.
    Panes,
    /// The mark of Start.
    Mark,
    /// The settings of this program.
    Gear,
    /// The first apps of a folder.
    Folder(Vec<Drawn>),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) | (Drawn::Gear, Drawn::Gear) | (Drawn::Panes, Drawn::Panes) => true,
            (Drawn::Folder(a), Drawn::Folder(b)) => a == b,
            _ => false,
        }
    }
}

/// The places of the editor of the islands.
#[derive(Clone, Default)]
pub struct Bins {
    pub bar: Rect,
    pub shelf: Rect,
    /// What is on the bar, in order.
    pub on: Vec<Rect>,
}
impl Bins {
    pub const GAP: f32 = 8.0;
    /// Where something dropped there goes: before one on the bar, off the bar, or nowhere.
    pub fn at(&self, x: f32, y: f32) -> Option<Option<(usize, Rect)>> {
        if self.bar.contains(x, y) {
            Some(Some(smooth_core::layout::among(&self.on, x, y, Self::GAP)))
        } else {
            self.shelf.contains(x, y).then_some(None)
        }
    }
}

/// A ring around something that goes away by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Countdown {
    pub r: Rect,
    pub until: std::time::Instant,
    /// How long a full ring lasts.
    pub whole: std::time::Duration,
}
impl Countdown {
    pub const LINE: f32 = 2.5;
    pub fn left(&self) -> std::time::Duration {
        self.until.saturating_duration_since(std::time::Instant::now())
    }
    pub fn share(&self) -> f32 {
        (self.left().as_secs_f32() / self.whole.as_secs_f32().max(0.001)).clamp(0.0, 1.0)
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub bins: Option<Bins>,
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color, Look)>,
    pub dial: Option<Countdown>,
    pub thumbs: Vec<(isize, Rect)>,
    /// A picture behind the whole page that never quite stands still, and how round its corners are.
    pub drift: Option<(Rc<Bitmap>, f32)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Lines of a song, word by word.
    pub verse: Vec<Word>,
    /// In the scrolled part: what it follows, whenever that changes. The top and how tall it is.
    pub follow: Option<(f32, f32)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    /// Not the main screen.
    pub other: bool,
    /// How many steps smaller than chosen each island is, for lack of room: two bits for each.
    pub tight: u64,
    /// The islands there was no room for at all, one bit for each.
    pub left: u32,
    pub w: f32,
    pub h: f32,
}
impl Ctx {
    /// How many steps smaller than usual an island is here.
    pub fn small(&self, st: &State, i: smooth_core::config::Island) -> u8 {
        (st.bar().small(i) + (self.tight >> (i as u64 * 2) & 3) as u8).min(i.steps())
    }
    pub fn squeeze(&mut self, i: smooth_core::config::Island) {
        self.tight += 1 << (i as u64 * 2);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            way: None,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    pub fn toggle(&mut self, r: Rect, on: bool, label: &str, act: Act) {
        let t = rect(r.right() - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
        let s = self.spot(r, label, 12.0, act);
        s.role = Role::Toggle(on);
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        self.field_until(r, f, placeholder, glyph, size, 0.0);
    }
    /// A field for a password, with an eye at its end that shows what is in it.
    pub fn secret(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        self.field_until(r, f, placeholder, glyph, size, r.h - 8.0);
        let eye = rect(r.right() - r.h, r.y, r.h, r.h);
        let on = !self.st.hides(f);
        self.icon_button(
            eye.center(30.0, 30.0),
            if on { g::HIDE } else { g::SHOW },
            if on { smooth_core::i18n::tr("Hide the password") } else { smooth_core::i18n::tr("Show the password") },
            Act::Peek,
        );
    }
    /// `end`: room at the right that the words leave free.
    fn field_until(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32, end: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        a.cut_right(end);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = self.st.hides(f);
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(t.text.clone());
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| self.p.measure(&mask(t.before(at)), size, 400);
        let caret = x(t.caret);
        let marked = t.selection();
        let marked = (marked.0 != marked.1).then(|| (x(marked.0), x(marked.1)));
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Folder(list) => {
            p.fill(r, r.h * 0.28, c.raised);
            p.stroke(r, r.h * 0.28, 1.0, c.line);
            let (s, gap) = (r.h * 0.34, r.h * 0.08);
            // One row alone stands in the middle.
            let down = if list.len() > 2 { 0.0 } else { (s + gap) / 2.0 };
            for (i, d) in list.iter().take(4).enumerate() {
                let at = |n: usize, mid: f32| mid + if n == 0 { -s - gap / 2.0 } else { gap / 2.0 };
                draw_sprite(p, c, d, rect(at(i % 2, r.cx()), at(i / 2, r.cy()) + down, s, s));
            }
        }
        // Four drops around a point.
        Drawn::Panes => {
            let (s, gap) = ((r.h * 0.37).round(), (r.h * 0.05).max(1.0));
            let blue = smooth_core::color::rgb(if c.dark { 0x4cc2ff } else { 0x0078d4 });
            for (x, y) in [(-s - gap / 2.0, -s - gap / 2.0), (gap / 2.0, -s - gap / 2.0), (-s - gap / 2.0, gap / 2.0), (gap / 2.0, gap / 2.0)] {
                p.fill(rect(r.cx() + x, r.cy() + y, s, s), 1.2, blue);
            }
        }
        Drawn::Gear => {
            use smooth_core::color::{rgb, Color};
            p.fill_gradient(r, r.h * 0.24, &[(0.0, rgb(0x4a7dff)), (1.0, rgb(0x7c4dff))], false);
            p.icon(g::SETTINGS, r, r.h * 0.56, Color::WHITE);
        }
        Drawn::Mark => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
/// With another digit, where somebody watches it move.
pub fn exact(n: u64) -> String {
    if (1 << 30..100 << 30).contains(&n) {
        format!("{} GB", smooth_core::i18n::comma(&format!("{:.2}", n as f64 / 1073741824.0)))
    } else {
        bytes(n)
    }
}
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {u}", smooth_core::i18n::comma(&s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sliders_reach_both_ends() {
        let r = rect(10.0, 20.0, 100.0, 40.0);
        let at = |w: Way, x, y| (w.value(r, x, y) * 100.0).round();
        assert_eq!((at(Way::Flat, 10.0, 0.0), at(Way::Flat, 60.0, 0.0), at(Way::Flat, 300.0, 0.0)), (0.0, 50.0, 100.0));
        // The round ends count as the ends.
        assert_eq!((at(Way::Thick, 30.0, 0.0), at(Way::Thick, 60.0, 0.0), at(Way::Thick, 90.0, 0.0)), (0.0, 50.0, 100.0));
        assert_eq!((at(Way::Up, 0.0, 60.0), at(Way::Up, 0.0, 30.0), at(Way::Up, 0.0, 0.0)), (0.0, 75.0, 100.0));
    }
}
