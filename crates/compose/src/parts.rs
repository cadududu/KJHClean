//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, scale as zoom, span, ui_color};
use crate::painter::{Painter, TextStyle, MIRROR};
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// A Direct2D shape, for the compositor.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);
impl IGeometrySource2D_Impl for Source_Impl {}
impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// What dances to the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Bars,
    /// Many thin ones, highest in the middle.
    Thin,
    /// Two lines that swing.
    Curve,
    Dots,
}
impl Look {
    pub const ALL: [Look; 4] = [Look::Bars, Look::Thin, Look::Curve, Look::Dots];
}

pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    /// Each with how much of the colour it takes, and whether that is a line instead of a surface.
    shapes: Vec<(CompositionSpriteShape, f32, bool)>,
    /// How loud the bands are, or are about to be.
    tall: Cell<[f32; 5]>,
}
/// Less than this nobody sees: a quarter of a pixel.
const SEEN: f32 = 0.012;
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];
/// Thin bars and dots on either side of the middle one: which band moves them, and how much of the height is theirs.
const THIN: [f32; 5] = [1.0, 0.85, 0.68, 0.5, 0.34];
/// How many dots there are above and below the middle one.
const DOTS: [i32; 4] = [2, 2, 1, 0];
/// How loud it has to be for the first dot from the middle, and for the second.
const LOUD: [f32; 2] = [0.22, 0.55];
/// One of the lines that swing.
struct Swing {
    turns: f32,
    from: f32,
    /// How strong the colour is.
    alpha: f32,
    /// How much of which two bands goes into it.
    of: [(usize, f32); 2],
}
const CURVES: [Swing; 2] = [Swing { turns: 2.6, from: 1.9, alpha: 0.45, of: [(1, 0.5), (3, 0.4)] }, Swing { turns: 2.0, from: 0.0, alpha: 1.0, of: [(0, 0.6), (2, 0.4)] }];
/// The bands are rarely all loud at once, so without this the lines stay almost flat in most songs.
const HIGH: f32 = 1.6;
/// The music `still` shows, and the bar where nothing is to move.
pub const STILL: [f32; 5] = [0.95, 0.8, 0.7, 0.6, 0.3];

/// Points of a line, from -1 to 1, that comes to rest at both ends.
fn swing(turns: f32, from: f32) -> impl Iterator<Item = (f32, f32)> {
    use std::f32::consts::{PI, TAU};
    (0..=36).map(move |i| i as f32 / 36.0).map(move |t| (t, (t * TAU * turns + from).sin() * (t * PI).sin()))
}
/// The middle of each column and which one it is, counted from the middle.
fn columns(n: i32, w: f32) -> impl Iterator<Item = (f32, usize)> {
    let step = w / n as f32;
    (0..n).map(move |i| ((i as f32 + 0.5) * step, (i - n / 2).unsigned_abs() as usize))
}
/// How thick a dot is, and how far apart they are above each other.
fn dots(w: f32, h: f32) -> (f32, f32) {
    let q = (w / 7.0 * 0.33).max(1.0);
    (q, (w / 7.0).min((h / 2.0 - q) / 2.0))
}

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color, look: Look) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        for n in BAR {
            props.InsertScalar(n, 0.0)?;
        }
        let follow = |on: &CompositionObject, name: &HSTRING, e: String| {
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
            e.SetReferenceParameter(h!("p"), &props)?;
            on.StartAnimation(name, &e)
        };
        let mut shapes = vec![];
        // A bar of this width around `x`, as high as the band says.
        let bar = |x: f32, w: f32, most: f32, band: usize| {
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let tall = format!("({w} + {} * p.{})", (most - w).max(0.0), BAR[band]);
            follow(&geo.cast()?, h!("Size"), format!("Vector2({w}, {tall})"))?;
            follow(&geo.cast()?, h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))?;
            c.CreateSpriteShapeWithGeometry(&geo)
        };
        match look {
            Look::Bars => {
                let step = r.w / BAR.len() as f32;
                let w = (step * 0.62).round().max(2.0);
                for i in 0..BAR.len() {
                    shapes.push((bar((i as f32 * step + (step - w) / 2.0).round(), w, r.h, i)?, 1.0, false));
                }
            }
            Look::Thin => {
                let w = (r.w / 9.0 * 0.55).round().max(2.0);
                for (x, n) in columns(9, r.w) {
                    shapes.push((bar((x - w / 2.0).round(), w, r.h * THIN[n], n)?, 1.0, false));
                }
            }
            Look::Curve => {
                let line = r.h * 0.09;
                for Swing { turns, from, alpha, of: [a, b] } in CURVES {
                    let path = unsafe {
                        let g = gfx.factory.CreatePathGeometry()?;
                        let s = g.Open()?;
                        let mut all = swing(turns, from).map(|(t, y)| v2(line + t * (r.w - 2.0 * line), y * (r.h / 2.0 - line)));
                        s.BeginFigure(all.next().unwrap_or_default(), D2D1_FIGURE_BEGIN_HOLLOW);
                        s.AddLines(&all.collect::<Vec<_>>());
                        s.EndFigure(D2D1_FIGURE_END_OPEN);
                        s.Close()?;
                        CompositionPath::Create(&IGeometrySource2D::from(Source(g.cast()?)))?
                    };
                    let s = c.CreateSpriteShapeWithGeometry(&c.CreatePathGeometryWithPath(&path)?)?;
                    s.SetStrokeThickness(line)?;
                    s.SetIsStrokeNonScaling(true)?;
                    s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                    s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
                    s.SetStrokeLineJoin(CompositionStrokeLineJoin::Round)?;
                    s.SetOffset(v2(0.0, r.h / 2.0))?;
                    // Never quite flat, or a line without height may not be drawn.
                    follow(&s.cast()?, h!("Scale"), format!("Vector2(1, Min(1, 0.03 + {HIGH} * ({} * p.{} + {} * p.{})))", a.1, BAR[a.0], b.1, BAR[b.0]))?;
                    shapes.push((s, alpha, true));
                }
            }
            Look::Dots => {
                let (q, step) = dots(r.w, r.h);
                for (x, n) in columns(7, r.w) {
                    for k in 0..=DOTS[n] {
                        let geo = c.CreateEllipseGeometry()?;
                        if k == 0 {
                            geo.SetRadius(v2(q, q))?;
                        } else {
                            let size = format!("({q} * Clamp((p.{} - {}) * 5, 0, 1))", BAR[n], LOUD[k as usize - 1]);
                            follow(&geo.cast()?, h!("Radius"), format!("Vector2({size}, {size})"))?;
                        }
                        // The one above and the one below are always the same.
                        for up in if k == 0 { &[0.0][..] } else { &[-1.0, 1.0] } {
                            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                            s.SetOffset(v2(x, r.h / 2.0 + up * k as f32 * step))?;
                            shapes.push((s, 1.0, false));
                        }
                    }
                }
            }
        }
        for s in &shapes {
            visual.Shapes()?.Append(&s.0)?;
        }
        let w = Wave { visual, props, shapes, tall: Cell::new([0.0; 5]) };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        self.shapes.iter().try_for_each(|(s, alpha, line)| {
            let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col.alpha(col.a * alpha)))?;
            if *line {
                s.SetStrokeBrush(&b)
            } else {
                s.SetFillBrush(&b)
            }
        })
    }
    /// The same as a picture, in the middle of a song.
    pub fn still(p: &Painter, r: Rect, col: Color, look: Look) {
        let bar = |x: f32, w: f32, h: f32| p.fill(rect(x - w / 2.0, r.cy() - h / 2.0, w, h), w / 2.0, col);
        match look {
            Look::Bars => {
                for (i, v) in [0.45, 0.8, 1.0, 0.6, 0.3].into_iter().enumerate() {
                    bar(r.x + (i as f32 + 0.5) * r.w / 5.0, r.w / 5.0 * 0.62, r.h * v);
                }
            }
            Look::Thin => {
                for (x, n) in columns(9, r.w) {
                    bar(r.x + x, r.w / 9.0 * 0.55, r.h * THIN[n] * STILL[n]);
                }
            }
            Look::Curve => {
                for Swing { turns, from, alpha, of: [a, b] } in CURVES {
                    let v = a.1 * STILL[a.0] + b.1 * STILL[b.0];
                    p.chart(r.inset(r.h * 0.09, r.h * 0.09), &swing(turns, from).map(|(_, y)| 0.5 - y * v / 2.0).collect::<Vec<_>>(), r.h * 0.09, col.alpha(col.a * alpha), false);
                }
            }
            Look::Dots => {
                let (q, step) = dots(r.w, r.h);
                for (x, n) in columns(7, r.w) {
                    for k in -DOTS[n]..=DOTS[n] {
                        if k == 0 || STILL[n] > LOUD[k.unsigned_abs() as usize - 1] {
                            p.circle(r.x + x, r.cy() + k as f32 * step, q, col);
                        }
                    }
                }
            }
        }
    }
    /// Loudness of each band, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let mut tall = self.tall.get();
        let new: Vec<_> = BAR.iter().zip(levels).zip(&mut tall).filter(|((_, v), t)| (**v - **t).abs() >= SEEN || **v == 0.0 && **t != 0.0).collect();
        if new.is_empty() {
            return Ok(());
        }
        let c = self.props.Compositor()?;
        let even = c.CreateLinearEasingFunction()?;
        for ((n, v), t) in new {
            *t = *v;
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &even)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        self.tall.set(tall);
        Ok(())
    }
}

/// A ring that empties by itself while time runs out, clockwise from the top.
pub struct Dial {
    pub visual: ShapeVisual,
}
impl Dial {
    /// `share` of it is full now, and nothing after `left`.
    pub fn new(gfx: &Gfx, r: Rect, line: f32, share: f32, left: Duration, col: Color) -> Result<Dial> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        // It begins at the top and goes round like a clock.
        let geo = c.CreateEllipseGeometry()?;
        geo.SetCenter(v2(r.w / 2.0, r.h / 2.0))?;
        geo.SetRadius(v2((r.w - line) / 2.0, (r.h - line) / 2.0))?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        shape.SetStrokeThickness(line)?;
        shape.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        shape.SetStrokeStartCap(CompositionStrokeCap::Round)?;
        shape.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        visual.Shapes()?.Append(&shape)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, share.clamp(0.0, 1.0))?;
        a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(left.max(Duration::from_millis(1))))?;
        geo.StartAnimation(h!("TrimEnd"), &a)?;
        Ok(Dial { visual })
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// One word of a line that comes a word at a time.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub r: Rect,
    pub style: TextStyle,
    /// Of the line that comes next: it is there after all the others.
    pub late: bool,
}
/// Lines of a song. The words of a new one rise into their places one after the other, while the old one leaves.
/// The one that was waiting below is there already, so it only moves up and grows into its new look.
pub struct Verse {
    pub visual: ContainerVisual,
    layers: Vec<Layer>,
}
impl Verse {
    /// How long the old one takes to leave.
    pub const OUT: Duration = Duration::from_millis(220);
    /// How far a word moves, before scaling.
    const RISE: f32 = 7.0;
    /// The words that waited in `old`, when they are what is sung in `new`.
    pub fn waited<'w>(old: &'w [Word], new: &[Word]) -> Vec<&'w Word> {
        let late: Vec<&Word> = old.iter().filter(|w| w.late).collect();
        let sung = || new.iter().filter(|w| !w.late);
        let same = late.len() == sung().count() && late.iter().zip(sung()).all(|(a, b)| a.text == b.text);
        if same {
            late
        } else {
            vec![]
        }
    }
    /// `calm`: nothing moves, the words only fade in. `still`: it is there at once. `waited`: where the sung words come from.
    pub fn new(gfx: &Rc<Gfx>, scale: f32, words: &[Word], waited: &[&Word], calm: bool, still: bool) -> Result<Verse> {
        /// Letters may reach a little out of their place.
        const AIR: f32 = 3.0;
        let drawn = |w: &Word| -> Result<Layer> {
            let l = gfx.layer()?;
            l.paint(w.r.w + AIR * 2.0, w.r.h, scale, |p| p.text(&w.text, rect(AIR, 0.0, w.r.w + AIR, w.r.h), w.style))?;
            Ok(l)
        };
        let ms = Duration::from_millis;
        let visual = gfx.compositor.CreateContainerVisual()?;
        let kids = visual.Children()?;
        let mut layers = vec![];
        let n = words.iter().filter(|w| !w.late).count();
        // A long line does not take longer than somebody needs to sing it.
        let step = if waited.is_empty() { (420.0 / n.max(1) as f32).min(75.0) } else { 0.0 };
        let mut seen = 0;
        for (i, w) in words.iter().enumerate() {
            let l = drawn(w)?;
            let (x, y) = (((w.r.x - AIR) * scale).round(), (w.r.y * scale).round());
            l.visual.SetOffset(v3(x, y))?;
            kids.InsertAtTop(&l.visual)?;
            let from = if w.late || still || calm { None } else { waited.get(seen) };
            seen += usize::from(!w.late);
            if let Some(o) = from {
                // Both looks go the same way in one another's place. The old one stays until the new one covers it.
                let grown = w.style.size / o.style.size;
                let (ox, oy) = ((o.r.x - AIR) * scale, o.r.y * scale);
                let g = drawn(o)?;
                g.visual.SetOffset(v3(ox, oy))?;
                kids.InsertAtBottom(&g.visual)?;
                let on = Some(Spring::new(11.0, 1.0));
                let air = AIR * scale * (grown - 1.0);
                // Words stand in the middle of their rows, and those are not always as high.
                let (up, down) = ((w.r.cy() - o.r.h * grown / 2.0) * scale, (o.r.cy() - w.r.h / grown / 2.0) * scale);
                for (v, from, to, size) in [(&g.visual, (ox, oy), (x - air, up), (1.0, grown)), (&l.visual, (ox + air / grown, down), (x, y), (1.0 / grown, 1.0))] {
                    go(v, h!("Offset.X"), Some(from.0), to.0, on, Duration::ZERO)?;
                    go(v, h!("Offset.Y"), Some(from.1), to.1, on, Duration::ZERO)?;
                    zoom(v, Some(size.0), size.1, on, Duration::ZERO)?;
                }
                fade(&l.visual, Some(0.0), 1.0, ms(240), Duration::ZERO)?;
                fade(&g.visual, Some(1.0), 0.0, ms(200), ms(90))?;
                layers.push(g);
            } else if !still {
                let after = ms(if w.late {
                    if waited.is_empty() {
                        60 + (n as f32 * step) as u64
                    } else {
                        160
                    }
                } else {
                    60 + (i as f32 * step) as u64
                });
                fade(&l.visual, Some(0.0), 1.0, ms(460), after)?;
                if !calm {
                    go(&l.visual, h!("Offset.Y"), Some(y + Self::RISE * scale), y, Some(Spring::new(13.0, 1.0)), after)?;
                }
            }
            layers.push(l);
        }
        Ok(Verse { visual, layers })
    }
    /// `taken`: the line that waited goes on in the new one, so here it is gone at once.
    pub fn leave(&self, words: &[Word], taken: bool, scale: f32, calm: bool) -> Result<()> {
        if taken && !calm {
            // The words that wait were added last.
            let late = words.iter().filter(|w| w.late).count();
            for l in self.layers.iter().rev().take(late) {
                fade(&l.visual, None, 0.0, Duration::ZERO, Duration::ZERO)?;
            }
        }
        fade(&self.visual, None, 0.0, Self::OUT, Duration::ZERO)?;
        if !calm {
            go(&self.visual, h!("Offset.Y"), Some(0.0), -Self::RISE * scale, Some(Spring::new(16.0, 1.0)), Duration::ZERO)?;
        }
        Ok(())
    }
    pub fn stale(&self) -> bool {
        self.layers.iter().any(Layer::stale)
    }
}

/// What is painted on a layer once more, upside down below it and fading. It shares the pixels
/// of the layer, and its picture moves in the mirror as the layer moves outside of it.
pub struct Mirror {
    pub visual: ContainerVisual,
    pub picture: SpriteVisual,
}
impl Mirror {
    pub fn new(gfx: &Gfx, of: &Layer, share: f32) -> Result<Mirror> {
        let c = &gfx.compositor;
        let g = c.CreateLinearGradientBrush()?;
        g.SetStartPoint(v2(0.0, 0.0))?;
        g.SetEndPoint(v2(0.0, 1.0))?;
        for (at, a) in [(0.0, 0.0), (1.0 - share, 0.0), (1.0, MIRROR)] {
            g.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a)))?)?;
        }
        let b = c.CreateMaskBrush()?;
        b.SetSource(of.brush())?;
        b.SetMask(&g)?;
        let (visual, picture) = (c.CreateContainerVisual()?, c.CreateSpriteVisual()?);
        picture.SetBrush(&b)?;
        visual.Children()?.InsertAtTop(&picture)?;
        visual.SetScale(Vector3 { X: 1.0, Y: -1.0, Z: 1.0 })?;
        Ok(Mirror { visual, picture })
    }
    /// The size of the layer, whose lower edge is where the mirror begins.
    pub fn size(&self, w: f32, h: f32) -> Result<()> {
        self.visual.SetSize(v2(w, h))?;
        self.visual.SetCenterPoint(v3(0.0, h))?;
        self.picture.SetSize(v2(w, h))
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates, downwards if `down`) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32, down: bool) -> Result<()> {
        let c = v.Compositor()?;
        let axis = if down { "Y" } else { "X" };
        let near = format!("Max(0, 1 - Abs(this.Target.Offset.{axis} + this.Target.Size.{axis} / 2 - l.x) / r)");
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
