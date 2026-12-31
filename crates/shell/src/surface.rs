//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_sprite, Countdown, Ctx, Drawn, Out, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{fade, go, scale, zoom};
use smooth_compose::parts::{glide, soft_edges, Caret, Dial, Frame, Lens, Look, Marquee, Mirror, Verse, Wave, Word};
use smooth_compose::play::{self, Drift};
use smooth_compose::{Bitmap, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::Color;
use smooth_core::config::Edge;
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

impl Cx<'_> {
    /// For a page that is larger or smaller than the others.
    pub fn zoomed(&self, by: f32) -> Cx<'_> {
        Cx { scale: self.scale * by, ..*self }
    }
}

/// About how tall a strip is.
const TILE: f32 = 480.0;
/// Exactly how tall, so that it ends where a pixel does. Strips that share a row of pixels show it as a line,
/// because what they paint is translucent.
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    followed: Option<(f32, f32)>,
    out: Out,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body { clip, scroller, strips: BTreeMap::new(), hover, ring: None, focus: None, caret: None, thumb, area, total, scroll: 0.0, followed: None, out: Out::default() })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let tile = tile(k);
        let last = ((self.total / tile).ceil() as i32 - 1).max(0);
        let from = (((self.scroll - tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let to = (((self.scroll + self.area.h + tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let y = i as f32 * tile;
            let h = tile.min(self.total - y).max(1.0);
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, cx.gfx.layer()?);
            }
            let l = &self.strips[&i];
            let out = &mut self.out;
            l.paint(self.area.w, h, k, |p| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            })?;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                if self.limit() > 0.0 {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the right edge where the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        self.thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: h * k })?;
        glide(&self.thumb, ((self.area.w - 4.0) * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    mirror: Option<Mirror>,
    dot: Option<Frame>,
}
impl Live {
    /// The picture, and the same one in the mirror: what happens to one happens to both.
    fn pictures(&self) -> impl Iterator<Item = &SpriteVisual> {
        self.pic.iter().map(|p| &p.1.visual).chain(self.mirror.iter().map(|m| &m.picture))
    }
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Look, Wave)>,
    dial: Option<(Countdown, Dial)>,
    /// Of which picture, how large and how round.
    drift: Option<(Rc<Bitmap>, Rect, f32, Drift)>,
    marquee: Option<(Rect, String, Marquee)>,
    verse: Option<(Vec<Word>, Verse)>,
    /// The further options of a page of settings were on show when it was painted last.
    more: bool,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

/// A picture behind a page comes closer and goes back once in this time.
const DRIFT: Duration = Duration::from_secs(36);

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            dial: None,
            drift: None,
            marquee: None,
            verse: None,
            more: cx.st.more,
            sprites: HashMap::new(),
            gone: vec![],
            turned: false,
            held: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        })?;
        self.out = out;
        self.parts(cx)?;
        self.sprites(cx)?;
        match self.out.body {
            Some((area, total)) => {
                if swap || self.body.as_ref().is_none_or(|b| b.area != area || b.total != total) {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total)?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    self.body = Some(b);
                }
                let b = self.body.as_mut().unwrap();
                b.paint(cx, w, true)?;
                if b.out.follow != b.followed {
                    let first = b.followed.is_none();
                    b.followed = b.out.follow;
                    if let Some((y, h)) = b.followed {
                        let spring = cx.motion.follow().filter(|_| !first).map(|_| Spring::new(9.0, 1.0));
                        b.go(cx, w, y + h / 2.0 - b.area.h * 0.42, spring)?;
                        // Nobody scrolled, so there is no need to show where that led.
                        fade(&b.thumb, None, 0.0, Duration::ZERO, Duration::ZERO)?;
                    }
                }
                // The way to them is at the very end, so what comes out would be out of sight.
                if cx.st.more && !self.more && !swap && matches!(w, What::Settings(_)) {
                    let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
                    b.go(cx, w, b.scroll + 220.0, spring)?;
                }
            }
            None => {
                if let Some(b) = self.body.take() {
                    if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        self.more = cx.st.more;
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.drift.clone() {
            Some((b, q)) => {
                let is = |d: &(Rc<Bitmap>, Rect, f32, Drift)| Rc::ptr_eq(&d.0, &b) && (d.1.w, d.1.h, d.2) == (area.0, area.1, q) && !d.3.stale();
                if !self.drift.as_ref().is_some_and(is) {
                    let time = if cx.motion.reduced { Duration::ZERO } else { DRIFT };
                    let d = Drift::new(cx.gfx, &b, area, k, q * k, time)?;
                    // Below all that is painted.
                    kids.InsertAtBottom(&d.visual)?;
                    if let Some(old) = self.drift.replace((b, self.size, q, d)) {
                        self.drop_part(&old.3.visual);
                    }
                }
            }
            None => {
                if let Some(d) = self.drift.take() {
                    self.drop_part(&d.3.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c, look)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, l, w)) if *at == r && *l == look => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.3.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c, look)?;
                        w.set(&cx.st.levels, Duration::from_millis(60))?;
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, look, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.drop_part(&w.3.visual);
                }
            }
        }
        if self.dial.as_ref().map(|d| d.0) != self.out.dial {
            if let Some(d) = self.dial.take() {
                self.drop_part(&d.1.visual);
            }
            if let Some(o) = self.out.dial {
                let d = Dial::new(cx.gfx, px(o.r, k), Countdown::LINE * k, o.share(), o.left(), pal.text)?;
                kids.InsertAtTop(&d.visual)?;
                self.dial = Some((o, d));
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        self.verse(cx)?;
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// The line being sung. Another one comes in word by word; the same one in another place or colour is there at once.
    fn verse(&mut self, cx: &Cx) -> Result<()> {
        let words = std::mem::take(&mut self.out.verse);
        if self.verse.as_ref().is_some_and(|v| v.0 == words && !v.1.stale()) {
            return Ok(());
        }
        let said = |w: &[Word]| w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        let old = self.verse.take();
        let same = old.as_ref().is_some_and(|o| said(&o.0) == said(&words));
        // Without the movements of Windows the words still fade: that is what this is for.
        let calm = cx.motion.reduced;
        let waited = old.as_ref().filter(|_| !same).map_or(vec![], |o| Verse::waited(&o.0, &words));
        if let Some((was, v)) = &old {
            if same {
                self.drop_part(&v.visual);
            } else {
                v.leave(was, !waited.is_empty(), cx.scale, calm)?;
                self.gone.push((self.root.clone(), v.visual.cast()?, Instant::now() + Verse::OUT));
            }
        }
        if !words.is_empty() {
            let v = Verse::new(cx.gfx, cx.scale, &words, &waited, calm, same)?;
            self.root.Children()?.InsertAtTop(&v.visual)?;
            self.verse = Some((words, v));
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, mirror: None, dot: None });
            let q = r.w.min(r.h) / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w || live.sprite.mirror != s.mirror;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if live.sprite.mirror != s.mirror {
                        if let Some(m) = live.mirror.take() {
                            holder.Children()?.Remove(&m.visual)?;
                        }
                    }
                    if s.mirror > 0.0 && live.mirror.is_none() {
                        let m = Mirror::new(cx.gfx, l, s.mirror)?;
                        holder.Children()?.InsertAtBottom(&m.visual)?;
                        live.mirror = Some(m);
                    }
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        if let Some(m) = &live.mirror {
                            m.size(r.w, r.h)?;
                        }
                    }
                    if fresh || changed {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let (x, y) = if s.draw == Drawn::Mark { (r.w / 2.0, r.h / 2.0) } else { self.ground(cx, r) };
                        for v in live.pictures() {
                            v.SetCenterPoint(Vector3 { X: x, Y: y, Z: 0.0 })?;
                        }
                    }
                    if fresh && s.magnify {
                        let (x, y) = self.ground(cx, r);
                        holder.SetCenterPoint(Vector3 { X: x, Y: y, Z: 0.0 })?;
                        // It answers the pointer and has a switch of its own, so it also works without animations.
                        if cx.st.bar().magnify {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH, cx.st.bar().edge.upright())?;
                        }
                    }
                    if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        for v in live.pictures() {
                            scale(v, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                        }
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, _)), _) => {
                    for v in l.pictures() {
                        zoom(v, None, 0.4, out)?;
                    }
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, down: bool, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            let (x, y) = if down { (s.r.x, x - s.r.h / 2.0) } else { (x - s.r.w / 2.0, s.r.y) };
            glide(&l.0, (x * k).round(), (y * k).round(), None)?;
        }
        Ok(())
    }

    /// The middle of the side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, r: Rect) -> (f32, f32) {
        match cx.st.bar().edge {
            Edge::Bottom => (r.w / 2.0, r.h),
            Edge::Top => (r.w / 2.0, 0.0),
            Edge::Left => (0.0, r.h / 2.0),
            Edge::Right => (r.w, r.h / 2.0),
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some(l) = self.sprites.get(key) else { return Ok(()) };
        l.pictures().try_for_each(|v| self.feel(cx, v.cast()?, p))
    }
    fn feel(&self, cx: &Cx, v: Visual, p: Poke) -> Result<()> {
        let up = if cx.st.bar().edge == Edge::Top { -cx.scale } else { cx.scale };
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is along the bar.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let edge = cx.st.bar().edge;
        let out = if matches!(edge, Edge::Bottom | Edge::Right) { 30.0 } else { -30.0 } * cx.scale;
        let axis = if edge.upright() { h!("Offset.X") } else { h!("Offset.Y") };
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let far = (edge.along(l.sprite.r.cx(), l.sprite.r.cy()) - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            for v in l.pictures() {
                go(v, axis, on.map(|_| out), 0.0, on, after)?;
                scale(v, on.map(|_| 0.3), 1.0, on, after)?;
            }
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        let mark = self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark);
        mark.iter().flat_map(|l| l.pictures()).try_for_each(|v| go(v, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO))
    }

    /// Hover and press share the same fill. Magnified icons move instead, including Start.
    fn pointer_glow(&self, cx: &Cx, p: Place) -> Option<(Place, Rect, f32)> {
        let s = self.spot(p)?;
        if s.pic.is_some() && cx.st.bar().magnify {
            return None;
        }
        Some((p, s.r, s.glow?))
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (_, r, q))) = at.zip(self.pointer_glow(cx, p)).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.3.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// A point of the page in the scrolled part, whether it can be seen or not.
    pub fn inside(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.body.as_ref().map(|b| (x - b.area.x, y - b.area.y + b.scroll))
    }
    pub fn bins(&self) -> Option<&crate::ui::Bins> {
        self.body.as_ref()?.out.bins.as_ref()
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.pointer_glow(cx, p));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.st.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &self.body {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    /// What has changed while it was out of sight.
    pub owed: u32,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// How much larger than usual the page is.
    pub zoom: f32,
}

/// The page of glass at `r`, in its own units.
fn inner(r: Rect, zoom: f32) -> Rect {
    rect(r.x / zoom, r.y / zoom, r.w / zoom, r.h / zoom)
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.style(style, &cx.st.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let zoom = crate::layout::zoom(cx.st, what);
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what), swapped: false, owed: 0, page: Page::new(cx, &glass)?, glass, old: vec![], rect: r, zoom };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(&cx.zoomed(zoom), &s.glass, what, inner(r, zoom), false)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: self.round(cx.st, r) * cx.scale }
    }
    fn round(&self, st: &State, r: Rect) -> f32 {
        views::radius(st, &self.what, inner(r, self.zoom)) * self.zoom
    }
    pub fn radius(&self, st: &State) -> f32 {
        self.round(st, self.rect)
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        self.what = what.clone();
        self.zoom = crate::layout::zoom(cx.st, what);
        // The glass goes by the screen, what is on it by its own measure.
        let (screen, whole) = (cx, r);
        let (cx, r) = (&cx.zoomed(self.zoom), inner(r, self.zoom));
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, true)?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = Frame::new(cx.gfx, (px(r, cx.scale).w, px(r, cx.scale).h), (2.0 * cx.scale).round(), cx.st.pal.accent)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.root.Children()?.InsertAtTop(&f.visual)?;
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            next.paint(cx, &self.glass, what, r, false)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || dirty & views::topics(what) != 0 {
            self.page.paint(cx, &self.glass, what, r, false)?;
        }
        self.rect = whole;
        self.glass.move_to(self.shape(screen, whole), spring)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.paint(&cx.zoomed(self.zoom), &self.glass, &self.what, inner(self.rect, self.zoom), false)?;
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then(|| self.within(x, y))
    }
    /// The same wherever it is.
    pub fn within(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.rect.x) / self.zoom, (y - self.rect.y) / self.zoom)
    }
    /// A part of the page on the overlay.
    pub fn outside(&self, r: Rect) -> Rect {
        let z = self.zoom;
        rect(self.rect.x + r.x * z, self.rect.y + r.y * z, r.w * z, r.h * z)
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_meet_without_sharing_a_row_or_leaving_one_out() {
        for percent in 50..=400 {
            let k = percent as f32 / 100.0;
            let one = smooth_compose::gfx::pixels(tile(k), k);
            for i in 0..12 {
                let top = |i: i32| (i as f32 * tile(k) * k).round() as i32;
                assert_eq!(top(i) + one, top(i + 1), "strip {i} at {percent} %");
            }
        }
    }
    /// With the real compositor: another choice in the settings is what is seen in the pill from then on.
    #[test]
    fn another_drawing_of_the_sound_takes_the_place_of_the_old_one() {
        use smooth_core::config::{Dance, Island};
        use windows::Win32::System::WinRT::*;
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED).unwrap();
            let _queue =
                CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })
                    .unwrap();
            let gfx = Gfx::new().unwrap();
            let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
            let mut st = State::new(Default::default(), look);
            st.track = Some(smooth_platform::media::Track {
                app: "player.exe".into(),
                title: "Song".into(),
                artist: "Somebody".into(),
                cover: None,
                playing: true,
                position: 0.0,
                duration: 0.0,
                at: Instant::now(),
                can_next: false,
                can_prev: false,
                can_seek: false,
                shuffle: None,
                repeat: None,
                sources: 1,
            });
            let (lens, glass) = (Lens::new(&gfx).unwrap(), Glass::new(&gfx, (1920.0, 1080.0)).unwrap());
            fn cx<'a>(gfx: &'a Rc<Gfx>, st: &'a State, lens: &'a Lens) -> Cx<'a> {
                Cx { gfx, st, motion: Motion::default(), ctx: Ctx { apps: 0, monitor: 0, other: false, tight: 0, left: 0, w: 1920.0, h: 1080.0 }, scale: 1.0, lens }
            }
            let mut page = Page::new(&cx(&gfx, &st, &lens), &glass).unwrap();
            let at = rect(0.0, 0.0, 330.0, 46.0);
            let mut parts = None;
            for d in Dance::ALL.iter().copied().chain([Dance::Bars]) {
                st.cfg.home.dance = d;
                page.paint(&cx(&gfx, &st, &lens), &glass, &What::Island(Island::Pill), at, false).unwrap();
                assert_eq!(page.wave.as_ref().map(|w| w.2), Some(views::look(d)), "{d:?}");
                page.levels(&[0.9, 0.7, 0.5, 0.4, 0.3], Duration::from_millis(60));
                let n = page.root.Children().unwrap().Count().unwrap();
                assert_eq!(*parts.get_or_insert(n), n, "{d:?}: the old one is gone");
            }
            // The words of a song: another line sends the old one away, and a paint in between leaves both alone.
            (st.cfg.home.lyrics, st.cfg.home.words) = (true, true);
            for (i, line) in ["one two", "one two", "three", ""].into_iter().enumerate() {
                st.lyrics = (!line.is_empty()).then(|| smooth_core::lyrics::Lyrics { lines: vec![(0.0, line.into())] });
                page.paint(&cx(&gfx, &st, &lens), &glass, &What::Island(Island::Pill), at, false).unwrap();
                let said: Vec<_> = page.verse.iter().flat_map(|v| &v.0).map(|w| w.text.clone()).collect();
                assert_eq!((said.join(" ").as_str(), page.gone.len()), (line, [0, 0, 1, 2][i]), "{i}");
            }
            // The line that waits below is taken along word by word when it is sung.
            let shown = |page: &mut Page, st: &mut State, lines: &[(f64, &str)]| {
                st.lyrics = Some(smooth_core::lyrics::Lyrics { lines: lines.iter().map(|(t, l)| (*t, l.to_string())).collect() });
                page.paint(&cx(&gfx, st, &lens), &glass, &What::Island(Island::Pill), at, false).unwrap();
                page.verse.as_ref().unwrap().0.clone()
            };
            let old = shown(&mut page, &mut st, &[(0.0, "one"), (9000.0, "two three")]);
            assert_eq!(old.iter().filter(|w| w.late).count(), 2);
            let new = shown(&mut page, &mut st, &[(0.0, "two three"), (9000.0, "four")]);
            assert_eq!(Verse::waited(&old, &new).len(), 2);
            assert!(Verse::waited(&new, &old).is_empty());
        }
    }
}
