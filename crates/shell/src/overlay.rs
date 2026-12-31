//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::line::{Along, Line};
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bend, Bitmap, Finish, Gfx, Glass, GlassStyle, Layer, Shape, Thumbs};
use smooth_core::color::{rgb, Color};
use smooth_core::config::{Edge, Glass as Look, Island, MotionSpeed, Shadow, Style};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use smooth_platform::taskbar::{At, Strip};
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// How wide the end of the bar is that shows the desktop.
const CORNER: f32 = 14.0;

/// Which island a panel grows out of, if it does.
pub fn grows_from(w: &What) -> Option<Island> {
    match w {
        What::Music | What::Code | What::Clips | What::Shot => Some(Island::Pill),
        // The clock is there.
        What::Home | What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// A piece of the glass under all islands, what takes it over the edge, and where it is.
struct Plate {
    glass: Glass,
    carrier: Carrier,
    rect: Rect,
    lit: bool,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    /// A notification, and the number next to it.
    Note,
    Count,
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    /// The glass the light is on.
    lit: Option<Slot>,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    strip: Option<Strip>,
    /// The one of the second row.
    across: Option<Strip>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    plates: Vec<Plate>,
    /// In the style that has it: the line under all islands, and what takes it over the edge.
    line: Option<(Line, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    note: Option<Surface>,
    count: Option<Surface>,
    /// The light behind a notification, and what that one says.
    beat: Option<(Touch, String)>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    /// The side the bar goes to when the island on the pointer is let go now.
    pub toward: Option<Edge>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Pictures on their way to the pill or into a program, and when they are there.
    flights: Vec<(ContainerVisual, Instant)>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    /// Every click on this screen is ours, and so is the pointer.
    pub caught: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        st.on(m.id);
        let scale = m.scale * st.cfg.size_on(&m.key).factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, other: !m.primary, tight: 0, left: 0, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st), Self::round(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            lit: None,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            strip: None,
            across: None,
            bar: vec![],
            carriers: vec![],
            plates: vec![],
            line: None,
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            note: None,
            count: None,
            beat: None,
            cargo: None,
            target: None,
            toward: None,
            leaving: vec![],
            flights: vec![],
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            caught: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        let much = match st.cfg.look.shadow {
            _ if st.cfg.look.light => return 0.0,
            Shadow::Off => return 0.0,
            Shadow::Soft => 1.0,
            Shadow::Strong => 1.9,
        };
        much * if st.pal.dark { 1.0 } else { 0.6 }
    }
    fn round(st: &State) -> (f32, f32) {
        (st.cfg.look.corners.panel(22.0), st.cfg.look.corners.bar(20.0))
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    /// The part of the screen the bar can be on, in pixels: x, y, width, height.
    pub fn behind(&self, st: &State) -> (u32, u32, u32, u32) {
        st.on(self.m.id);
        let (w, h) = (self.m.w.max(1) as u32, self.m.h.max(1) as u32);
        let deep = ((smooth_core::config::THICK.2 + 26.0) * self.scale) as u32;
        let (dw, dh) = (deep.min(w), deep.min(h));
        match st.bar().edge {
            Edge::Bottom => (0, h - dh, w, dh),
            Edge::Top => (0, 0, w, dh),
            Edge::Left => (0, 0, dw, h),
            Edge::Right => (w - dw, 0, dw, h),
        }
    }
    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour. For liquid glass it
    /// is the part `behind` the bar.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        st.on(self.m.id);
        let liquid = st.cfg.look.glass == Look::Liquid;
        // While the bar changes sides the picture may still be that of the old one.
        let (x, y, w, h) = self.behind(st);
        let bend = match wall {
            Some(b) if liquid && !solid && (b.w, b.h) == (w, h) => Some(Bend::new(&self.gfx, b, (x as f32, y as f32), self.scale)?),
            _ => None,
        };
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            _ if liquid => Backdrop::Live,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st), Self::round(st))?;
        self.style.bend = bend;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.count, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        for (_, s) in &self.bar {
            s.glass.shade(&self.style, matches!(s.what, What::Island(_)))?;
        }
        for p in &self.plates {
            p.glass.style(&self.style, &st.pal)?;
            p.glass.shade(&self.style, true)?;
        }
        self.target = None;
        Ok(())
    }

    /// It belongs here and has something to say, but there was no room for it.
    pub fn left_out(&self, st: &State, i: Island) -> bool {
        st.on(self.m.id);
        !self.bar.is_empty() && views::bar::present(st, i) && !self.bar.iter().any(|b| b.0 == i)
    }
    /// How many islands are on this screen, and whether all apps are among them.
    pub fn fits(&self, st: &State) -> (usize, bool) {
        st.on(self.m.id);
        let mut ctx = self.ctx;
        let n = layout::islands(st, &self.gfx.shared, &mut ctx, None).len();
        (n, ctx.apps >= st.shown().len())
    }
    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        st.on(self.m.id);
        if !on {
            (self.strip, self.across) = (None, None);
            return;
        }
        let (deep, second) = layout::rows(st, self.ctx.other);
        let deep = (deep * self.scale).round() as i32;
        let edge = match st.bar().edge {
            Edge::Bottom => At::Bottom,
            Edge::Top => At::Top,
            Edge::Left => At::Left,
            Edge::Right => At::Right,
        };
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, edge, deep);
        // A window can only have one of them.
        if let Some(deep) = second.map(|d| (d * self.scale).round() as i32) {
            let edge = if edge == At::Bottom { At::Top } else { At::Bottom };
            self.across.get_or_insert_with(|| Strip::new(self.input, win::STRIP)).set(&self.m, edge, deep);
        } else {
            self.across = None;
        }
    }
    /// The parts of the monitor the bar and the row across from it need, down to the edge: `left, top, right, bottom`.
    pub fn areas(&self, st: &State) -> impl Iterator<Item = (i32, i32, i32, i32)> {
        st.on(self.m.id);
        let (bar, second) = layout::seen(st, self.ctx.other);
        let edge = st.bar().edge;
        let over = if edge == Edge::Bottom { Edge::Top } else { Edge::Bottom };
        [Some(self.area(edge, bar)), second.map(|d| self.area(over, d))].into_iter().flatten()
    }
    fn area(&self, edge: Edge, deep: f32) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, (deep * self.scale).round() as i32);
        match edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
            Edge::Left => (m.x, m.y, m.x + h, m.y + m.h),
            Edge::Right => (m.x + m.w - h, m.y, m.x + m.w, m.y + m.h),
        }
    }
    pub fn forget_strip(&mut self) {
        (self.strip, self.across) = (None, None);
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        st.on(self.m.id);
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (mut panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.tip));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(&p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        if let Some(p) = panel.as_mut().filter(|p| p.what == What::Start) {
            // However it was opened, and wherever the bar has moved to since.
            p.from = layout::start_anchor(st, &places).unwrap_or(p.from);
        }
        let row: Vec<_> = places.iter().filter(|p| st.bar().afloat(p.0).is_none()).copied().collect();
        let under = layout::plates(st, self.ctx, &row);
        if self.alone && st.bar().spot(Island::Pill).is_none() {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                if st.bar().edge.upright() {
                    p.1.y = (layout::MARGIN + (self.ctx.h - layout::MARGIN * 2.0 - p.1.h) * st.bar().along.share()).round();
                } else {
                    p.1.x = (layout::MARGIN + (self.ctx.w - layout::MARGIN * 2.0 - p.1.w) * st.bar().along.share()).round();
                }
            }
        }
        // One that is away from the bar is on the pointer already.
        if let Some((i, x)) = shown.held.filter(|h| st.bar().afloat(h.0).is_none()) {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                if st.bar().edge.upright() {
                    p.1.y = x - p.1.h / 2.0;
                } else {
                    p.1.x = x - p.1.w / 2.0;
                }
            }
        }
        let edge = match st.bar().edge {
            Edge::Bottom => (0.5, 1.0),
            Edge::Top => (0.5, 0.0),
            Edge::Left => (0.0, 0.5),
            Edge::Right => (1.0, 0.5),
        };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|w| grows_from(w) == Some(*i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    let (was, flat) = (matches!(s.what, What::Island(_)), matches!(what, What::Island(_)));
                    // Out of sight nothing is painted, and what has changed waits. The apps are kept up to date: theirs
                    // would come and go before everybody's eyes otherwise.
                    let dirty = if self.side.shows(*i) || *i == Island::Apps {
                        dirty | std::mem::take(&mut s.owed)
                    } else {
                        s.owed |= dirty;
                        0
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if was != flat {
                        s.glass.shade(&self.style, flat)?;
                    }
                    if opens || held {
                        s.glass.lift(0.0, st.bar().edge.upright(), motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    s.glass.shade(&self.style, matches!(what, What::Island(_)))?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        self.lay(st, motion, under, edge, if panel.is_some() { motion.panel() } else { motion.retreat() }.filter(|_| !unseen))?;
        let front = places.iter().find(|p| p.0 == Island::Apps).and_then(|p| Some(st.bar().edge.along(p.1.x, p.1.y) + views::bar::front(st, self.ctx)?));
        self.trace(st, motion, front)?;
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        self.dress(st, motion, shown.held.map(|h| h.0));
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grows_from(&p.what).is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.bar().magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) => layout::moved(cx.ctx, s, st.moved),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(
                    st,
                    cx.ctx,
                    p.from,
                    s,
                    if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 9.0 + (views::bar::icon(st) * (st.bar().growth.factor() - 1.0)).round() } else { 9.0 },
                ),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => match st.bar().edge {
                            Edge::Bottom => (p.from.cx(), r.bottom()),
                            Edge::Top => (p.from.cx(), r.y),
                            Edge::Left => (r.x, p.from.cy()),
                            Edge::Right => (r.right(), p.from.cy()),
                        },
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        let clock = places.iter().find(|p| p.0 == Island::Status).map(|p| p.1).filter(|_| self.side != Side::Gone);
        // An island that has turned into a panel, or that is far from the bar, is in the way like any other panel.
        let taken: Vec<Rect> = if clock.is_some() && st.toast.is_some() { places.iter().map(|p| p.1).chain([&self.pop, &self.sheet].into_iter().flatten().map(|s| s.rect)).collect() } else { vec![] };
        let (note, count) = clock.and_then(|c| layout::note(st, &sh, self.ctx, c, &taken)).unzip();
        for (slot, what, want) in [(&mut self.note, What::Note, note), (&mut self.count, What::Count, count.flatten())] {
            match (slot.as_mut(), want) {
                (Some(s), Some(r)) => s.update(&cx, &what, r, dirty, motion.follow())?,
                (None, Some(r)) => {
                    let s = Surface::new(&cx, &self.style, size, &what, r, edge)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.pop_in(px(r, self.scale).center_point(), motion.popover())?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.beat(st, motion, note)?;
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// Light behind a notification that has just come up at `at`, if that is wanted.
    fn beat(&mut self, st: &State, motion: Motion, at: Option<Rect>) -> Result<()> {
        let news = st.toast.as_ref().zip(at).filter(|_| st.cfg.alerts.glow && !motion.popover().is_zero());
        let news = news.map(|(t, r)| (format!("{} {} {} {}", t.note.id, t.note.at, t.note.title, t.note.body), r));
        if self.beat.as_ref().map(|b| &b.1) == news.as_ref().map(|n| &n.0) {
            return Ok(());
        }
        if let Some((old, _)) = self.beat.take() {
            self.panels.Children()?.Remove(&old.visual)?;
        }
        if let Some((says, r)) = news {
            let r = px(r, self.scale);
            let col = lit(st.pal.accent);
            let light = Touch::behind(&self.gfx, (r.w, r.h), 64.0 * self.scale, col.alpha(0.75))?;
            // Under all panels.
            self.panels.Children()?.InsertAtBottom(&light.visual)?;
            light.beat(r.cx(), r.cy(), Duration::from_millis(2600))?;
            self.beat = Some((light, says));
        }
        Ok(())
    }
    /// Put the glass that lies under all islands where it belongs, or take it away.
    fn lay(&mut self, st: &State, motion: Motion, at: Vec<Rect>, anchor: (f32, f32), spring: Option<Spring>) -> Result<()> {
        // Each piece goes on as the one it covers most of, so that glass splits and joins where it lies.
        let mut old = std::mem::take(&mut self.plates);
        let mut rest = vec![];
        for r in at {
            let shared = |p: &Plate| {
                let long = |a: f32, b: f32, c: f32, d: f32| (b.min(d) - a.max(c)).max(0.0);
                long(p.rect.x, p.rect.right(), r.x, r.right()) * long(p.rect.y, p.rect.bottom(), r.y, r.bottom())
            };
            match (0..old.len()).max_by(|a, b| shared(&old[*a]).total_cmp(&shared(&old[*b]))) {
                Some(n) => {
                    let mut p = old.remove(n);
                    p.rect = r;
                    p.glass.move_to(Shape { rect: px(r, self.scale), radius: layout::plate_round(st, r) * self.scale }, spring)?;
                    self.plates.push(p);
                }
                None => rest.push(r),
            }
        }
        for p in old {
            self.bars.Children()?.Remove(&p.carrier.visual)?;
        }
        rest.into_iter().try_for_each(|r| self.slab(st, motion, r, anchor))
    }
    /// A new piece of it.
    fn slab(&mut self, st: &State, motion: Motion, r: Rect, anchor: (f32, f32)) -> Result<()> {
        let shape = Shape { rect: px(r, self.scale), radius: layout::plate_round(st, r) * self.scale };
        let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
        glass.style(&self.style, &st.pal)?;
        glass.shade(&self.style, true)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        glass.move_to(shape, None)?;
        glass.show()?;
        let carrier = Carrier::new(&self.gfx, &glass)?;
        carrier.stow()?;
        self.bars.Children()?.InsertAtBottom(&carrier.visual)?;
        if self.side == Side::Here {
            self.ferry(st, motion, true, &carrier);
        }
        self.plates.push(Plate { glass, carrier, rect: r, lit: false });
        Ok(())
    }
    /// The same for the line. `front`: where along the bar the app in use is.
    fn trace(&mut self, st: &State, motion: Motion, front: Option<f32>) -> Result<()> {
        if st.bar().style != Style::Line {
            if let Some((_, c)) = self.line.take() {
                self.bars.Children()?.Remove(&c.visual)?;
            }
            return Ok(());
        }
        let deep = layout::shade(st) * self.scale;
        if self.line.as_ref().is_none_or(|l| l.0.stale(&st.pal, deep)) {
            let along = match st.bar().edge {
                Edge::Bottom => Along::Bottom,
                Edge::Top => Along::Top,
                Edge::Left => Along::Left,
                Edge::Right => Along::Right,
            };
            let line = Line::new(&self.gfx, (self.m.w as f32, self.m.h as f32), along, deep, self.scale, &st.pal)?;
            match &mut self.line {
                // Other colours take the place of the old ones, wherever that is just now.
                Some((old, c)) => {
                    c.visual.Children()?.RemoveAll()?;
                    c.visual.Children()?.InsertAtTop(&line.visual)?;
                    *old = line;
                }
                None => {
                    let c = Carrier::of(&self.gfx, &line.visual)?;
                    c.stow()?;
                    self.bars.Children()?.InsertAtBottom(&c.visual)?;
                    self.line = Some((line, c));
                    if self.side == Side::Here {
                        self.bring(st, motion, true);
                    }
                }
            }
        }
        let share = st.timer.as_ref().map_or(0.0, |t| t.share());
        self.line.as_ref().map_or(Ok(()), |l| l.0.set(front.map(|x| x * self.scale), share, motion.follow()))
    }
    /// What lies under all islands comes over the edge or goes back. It never swings: there is nothing behind it to be seen.
    fn bring(&self, st: &State, motion: Motion, on: bool) {
        self.plates.iter().map(|p| &p.carrier).chain(self.line.as_ref().map(|l| &l.1)).for_each(|c| self.ferry(st, motion, on, c));
    }
    fn ferry(&self, st: &State, motion: Motion, on: bool, c: &Carrier) {
        let edge = st.bar().edge;
        let out = self.beyond(st);
        let away = if edge.upright() { Away { x: out, y: 0.0, scale: 1.0 } } else { Away { x: 0.0, y: out, scale: 1.0 } };
        let _ = if on { c.enter(away, motion.retreat(), Duration::ZERO, motion.content_out()) } else { c.leave(away, motion.sink(), Duration::ZERO, motion.popover()) };
    }
    /// So many pixels take the bar off the screen.
    fn beyond(&self, st: &State) -> f32 {
        let far = (layout::rows(st, self.ctx.other).0 + 18.0).max(76.0) * self.scale;
        if matches!(st.bar().edge, Edge::Bottom | Edge::Right) {
            far
        } else {
            -far
        }
    }
    /// Whether an island has glass of its own depends on the style, and on what it is just now.
    fn dress(&self, st: &State, motion: Motion, held: Option<Island>) {
        for (i, s) in &self.bar {
            let afloat = st.bar().afloat(*i).is_some();
            let bare = matches!(s.what, What::Island(_)) && !self.alone && held != Some(*i) && !afloat && layout::bare(st, s.rect, self.plates.iter().map(|p| p.rect));
            let _ = s.glass.strip(bare, if bare { motion.popover() } else { motion.content_out() });
            let _ = s.glass.finish(if self.live() && matches!(s.what, What::Island(_)) {
                if afloat {
                    layout::finish(st)
                } else {
                    layout::finish_of(st, s.rect)
                }
            } else {
                Finish::Full
            });
        }
        for p in &self.plates {
            let _ = p.glass.finish(if self.live() { layout::finish(st) } else { Finish::Full });
        }
    }
    /// Nothing but live glass can do without its blur or its edge: the others are what was asked for, or all that Windows allows.
    fn live(&self) -> bool {
        matches!(self.style.backdrop, Backdrop::Live)
    }
    /// The common glass at that point, between or around the islands.
    pub fn on_plate(&self, x: f32, y: f32) -> bool {
        self.side == Side::Here && self.plates.iter().any(|p| p.rect.contains(x, y))
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        st.on(self.m.id);
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() && self.toward.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        let to = to.or_else(|| self.toward.map(|e| px(crate::layout::strip(st, self.ctx, e), k).inset(3.0 * k, 3.0 * k)));
        let from = card.as_ref().map(|c| c.1).or_else(|| self.toward.map(|_| crate::layout::strip(st, self.ctx, st.bar().edge)));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some(r)) = (f.at(), from) {
                        f.go(px(r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        st.on(self.m.id);
        let r = self.pop.as_ref()?.rect;
        let r = match st.bar().edge {
            Edge::Bottom => rect(r.x, r.y, r.w, self.ctx.h - r.y),
            Edge::Top => rect(r.x, 0.0, r.w, r.bottom()),
            Edge::Left => rect(0.0, r.y, r.right(), r.h),
            Edge::Right => rect(r.x, r.y, self.ctx.w - r.x, r.h),
        };
        Some(self.on_desktop(r))
    }
    /// A part of this screen, on the desktop.
    pub fn on_desktop(&self, r: Rect) -> Rect {
        px(r, self.scale).offset(self.m.x as f32, self.m.y as f32)
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
        } else {
            self.thumbs_at = Some(Instant::now() + if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover() });
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let (w, h) = (self.m.w, self.m.h);
            v.push(match st.bar().edge {
                Edge::Bottom => (0, h - strip, w, h, 0),
                Edge::Top => (0, 0, w, strip, 0),
                Edge::Left => (0, 0, strip, h, 0),
                Edge::Right => (w - strip, 0, w, h, 0),
            });
            // Across from it only where its islands are: a title bar and its buttons may be next to them.
            for r in self.over_there(st) {
                let (a, b) = ((r.x * k) as i32, (r.right() * k) as i32);
                v.push(if st.bar().edge == Edge::Bottom { (a, 0, b, strip, 0) } else { (a, h - strip, b, h, 0) });
            }
        }
        for p in self.plates.iter().filter(|_| self.side == Side::Here) {
            let r = px(p.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (layout::plate_round(st, p.rect) * k) as i32));
        }
        if let Some(r) = self.corner(st) {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && self.docked(st, &b.1)).map(|b| b.1.rect).collect();
        for r in resting {
            let r = px(self.to_the_edge(st, r), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.note, &self.count].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (s.radius(st) * k) as i32));
        }
        if self.caught {
            v = vec![(0, 0, self.m.w, self.m.h, 0)];
        }
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
        }
    }

    /// The islands of the row across from the bar, whether they are shown or not.
    pub fn over_there<'a>(&'a self, st: &'a State) -> impl Iterator<Item = Rect> + 'a {
        self.bar.iter().filter(|b| matches!(b.1.what, What::Island(i) if st.bar().across(i))).map(|b| b.1.rect)
    }
    /// An island in its row, and not a panel or one that was left somewhere else.
    fn docked(&self, st: &State, s: &Surface) -> bool {
        matches!(s.what, What::Island(i) if st.bar().afloat(i).is_none())
    }
    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, r: Rect) -> Rect {
        match st.bar().edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
            Edge::Left => rect(0.0, r.y, r.cx(), r.h),
            Edge::Right => rect(r.cx(), r.y, self.ctx.w - r.cx(), r.h),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.note, &mut self.count, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    /// The settings follow the pointer. Nothing is painted for it.
    pub fn slide(&mut self, st: &State, motion: Motion) -> Result<()> {
        st.on(self.m.id);
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        if let Some(s) = &mut self.sheet {
            let r = layout::moved(self.ctx, (s.rect.w, s.rect.h), st.moved);
            let what = s.what.clone();
            s.update(&cx, &what, r, 0, None)?;
        }
        self.mask(st);
        Ok(())
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Note => self.note.as_ref(),
            Slot::Count => self.count.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        st.on(self.m.id);
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Note => self.note.as_mut(),
            Slot::Count => self.count.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale * surface.zoom, lens: &self.lens };
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    /// The end of the bar, where a click shows the desktop. Without a strip of its own the bar
    /// lies over other windows, and leaves their corners alone.
    pub fn corner(&self, st: &State) -> Option<Rect> {
        st.on(self.m.id);
        if !st.bar().corner || self.side != Side::Here || self.strip.is_none() {
            return None;
        }
        let (h, end) = (layout::depth(st, st.bar().edge), (self.ctx.w - CORNER, self.ctx.h - CORNER));
        Some(match st.bar().edge {
            Edge::Bottom => rect(end.0, self.ctx.h - h, CORNER, h),
            Edge::Top => rect(end.0, 0.0, CORNER, h),
            Edge::Left => rect(0.0, end.1, h, CORNER),
            Edge::Right => rect(self.ctx.w - h, end.1, h, CORNER),
        })
    }
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        st.on(self.m.id);
        let mut slots = vec![Slot::Menu, Slot::Note, Slot::Count, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                self.docked(st, f).then(|| self.to_the_edge(st, f.rect)).filter(|e| e.contains(x, y)).map(|_| {
                    if st.bar().edge.upright() {
                        (f.rect.w / 2.0, y - f.rect.y)
                    } else {
                        (x - f.rect.x, f.rect.h / 2.0)
                    }
                })
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.outside(f.page.place(p)?)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at that place along the bar, or no longer there.
    pub fn magnify(&self, edge: Edge, x: Option<f32>, speed: MotionSpeed, motion: Motion) {
        if let Some(x) = x {
            self.lens_to(edge, x);
        }
        let time = motion.popover().mul_f32(match speed {
            MotionSpeed::Relaxed => 2.2,
            MotionSpeed::Normal => 1.0,
            MotionSpeed::Snappy => 0.45,
        });
        let _ = self.lens.strength(x.is_some() as u8 as f32, time);
    }
    pub fn lens_to(&self, edge: Edge, x: f32) {
        let start = self.island(Island::Apps).map_or(0.0, |r| edge.along(r.x, r.y));
        let _ = self.lens.follow((x - start) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let edge = st.bar().edge;
        let x = from.unwrap_or(edge.along(self.ctx.w, self.ctx.h) / 2.0);
        let out = self.beyond(st);
        let away = |pull: f32, scale: f32| if edge.upright() { Away { x: out, y: pull, scale } } else { Away { x: pull, y: out, scale } };
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (edge.along(r.x, r.y) - x).max(x - edge.along(r.right(), r.bottom())).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().filter(|l| st.bar().afloat(l.0).is_none()).map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            if st.bar().afloat(i).is_some() {
                // Far from the edge it only comes and goes where it is.
                let here = Away { x: 0.0, y: 0.0, scale: 0.8 };
                let _ = if on { c.enter(here, motion.retreat(), Duration::ZERO, motion.content_out()) } else { c.leave(here, motion.sink(), Duration::ZERO, motion.popover()) };
                continue;
            }
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - edge.along(s.rect.cx(), s.rect.cy())) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - edge.along(s.rect.x, s.rect.y), after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(away(pull, 0.66 - 0.36 * near), motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(away(pull * 0.6, 0.72), motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        st.on(self.m.id);
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if (was == Side::Here) != (side == Side::Here) {
            self.bring(st, motion, side == Side::Here);
        }
        self.dress(st, motion, None);
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        st.on(self.m.id);
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// Over a game that hides the pointer, a panel takes the whole screen: the program under the pointer decides
    /// whether there is one to see.
    pub fn catch(&mut self, st: &State, on: bool) {
        st.on(self.m.id);
        if std::mem::replace(&mut self.caught, on) != on {
            self.mask(st);
            if on {
                win::show_pointer();
            }
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        st.on(self.m.id);
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let (x, w, h) = (x * self.scale, self.m.w as f32, self.m.h as f32);
        let (x, y) = match st.bar().edge {
            Edge::Bottom => (x, h),
            Edge::Top => (x, 0.0),
            Edge::Left => (0.0, x),
            Edge::Right => (w, x),
        };
        let _ = self.touch.at(x, y, time);
    }
    /// The light in the glass goes where the pointer is, or out.
    pub fn shine(&mut self, st: &State, pointer: Option<(f32, f32)>) {
        st.on(self.m.id);
        let at = pointer.and_then(|(x, y)| Some((self.hit(st, x, y)?.0, x * self.scale, y * self.scale)));
        // Without glass of its own there is nothing in an island for the light to fall on.
        let at = at.filter(|a| self.surface(a.0).is_some_and(|s| !s.glass.bare()));
        let slot = at.map(|a| a.0);
        let under = pointer.filter(|(x, y)| at.is_none() && self.on_plate(*x, *y));
        if at.is_none() && self.lit.is_none() && under.is_none() && !self.plates.iter().any(|p| p.lit) {
            return;
        }
        let white = smooth_core::color::Color::WHITE;
        // Light glass needs more of it to be seen at all.
        let colours = if st.pal.dark { (white.alpha(0.15), white.alpha(0.75)) } else { (white.alpha(0.6), white) };
        if let Some(s) = self.lit.filter(|l| Some(*l) != slot).and_then(|l| self.surface(l)) {
            let _ = s.glass.shine(None, 0.0, colours);
        }
        if let Some((s, (_, x, y))) = at.and_then(|a| Some((self.surface(a.0)?, a))) {
            let _ = s.glass.shine(Some((x, y)), (s.rect.h * 1.4).clamp(80.0, 180.0) * self.scale, colours);
        }
        self.lit = slot;
        let k = self.scale;
        for p in &mut self.plates {
            let under = under.filter(|(x, y)| p.rect.contains(*x, *y));
            if !p.lit && under.is_none() {
                continue;
            }
            p.lit = under.is_some();
            let _ = p.glass.shine(under.map(|(x, y)| (x * k, y * k)), 90.0 * k, colours);
        }
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        st.on(self.m.id);
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let by = if matches!(st.bar().edge, Edge::Bottom | Edge::Right) { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { by.round() } else { 0.0 }, st.bar().edge.upright(), motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.flights.push((v.root, Instant::now() + time));
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        st.on(self.m.id);
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.flights.push((v, Instant::now() + time));
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.count, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.flights.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.flights.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        (self.strip, self.across) = (None, None);
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

/// The same colour as light. What is black, grey or nearly so would look like a shadow, and turns blue.
fn lit(c: Color) -> Color {
    if c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b) < 0.12 {
        return rgb(0x5b9bff);
    }
    let (h, s, l) = c.hsl();
    Color::from_hsl(h, s, l.clamp(0.55, 0.75))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_is_never_dark() {
        for (from, blue) in [(0x000000, true), (0x181b20, true), (0xd0d0d4, true), (0x7a0010, false), (0x00ff80, false)] {
            let c = lit(rgb(from));
            assert!(c.r.max(c.g).max(c.b) > 0.6, "{from:06x} gives {}", c.hex());
            assert_eq!(c == rgb(0x5b9bff), blue, "{from:06x}");
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
