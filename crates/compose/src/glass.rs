//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::bend::{self, Bend, Rings};
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

/// What of the glass is to be seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finish {
    #[default]
    Full,
    /// Neither edge nor shadow.
    Flat,
    /// No blur and no shadow, and only a breath of colour.
    Clear,
    /// Clear, with an edge that bends the wallpaper like a lens.
    Liquid,
}
impl Finish {
    /// Whether what is behind it is seen as it is.
    pub fn open(self) -> bool {
        matches!(self, Finish::Clear | Finish::Liquid)
    }
}
/// How much of the colour is left in clear glass.
pub const BREATH: f32 = 0.4;

pub struct GlassStyle {
    pub backdrop: Backdrop,
    /// Under panels, which float high.
    pub shadow: (CompositionNineGridBrush, f32),
    /// Under the islands of the bar. It ends before the next island: a shadow on a neighbour is dirt.
    pub low: (CompositionNineGridBrush, f32),
    /// For the edge of liquid glass, once the wallpaper is known.
    pub bend: Option<Rc<Bend>>,
    scale: f32,
}

impl GlassStyle {
    /// `round`: the corners of the shadows, under panels and under the islands.
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32, round: (f32, f32)) -> Result<GlassStyle> {
        let high = Self::shadow(gfx, (32.0 * scale).round(), (round.0 * scale).round(), 0.30 * strength, 0.10 * strength)?;
        let low = Self::shadow(gfx, (9.0 * scale).round(), (round.1 * scale).round(), 0.16 * strength, 0.06 * strength)?;
        Ok(GlassStyle { backdrop, shadow: high, low, bend: None, scale })
    }
    fn shadow(gfx: &Rc<Gfx>, reach: f32, corner: f32, soft: f32, tight: f32) -> Result<(CompositionNineGridBrush, f32)> {
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, soft, tight);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok((nine, reach))
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, soft: f32, tight: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let a = shade(d, reach, soft, tight);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// How dark a shadow is `d` away from the edge: a wide soft fall-off plus a tight contact shadow.
pub fn shade(d: f32, reach: f32, soft: f32, tight: f32) -> f32 {
    let wide = (1.0 - (d / reach).clamp(0.0, 1.0)).powi(3) * soft;
    let near = (1.0 - (d / (reach * 0.25)).clamp(0.0, 1.0)).powi(2) * tight;
    (wide + near).clamp(0.0, 1.0)
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    /// Only what is on it can be seen, not the glass.
    bare: Cell<bool>,
    fade_until: Cell<Option<Instant>>,
    finish: Cell<Finish>,
    /// The colour, whole and as a breath.
    tints: RefCell<Option<[CompositionLinearGradientBrush; 2]>>,
    /// The line around it, as usual and on liquid glass.
    rims: RefCell<Option<[CompositionLinearGradientBrush; 2]>>,
    bend: RefCell<Option<Rc<Bend>>>,
    /// Only on glass that has been liquid.
    rings: RefCell<Option<Rings>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    /// Only on glass the pointer has been over.
    shine: RefCell<Option<Shine>>,
}

/// A light in the glass, and the edge that catches it. Both only change their place, so nothing is painted again.
struct Shine {
    spot: SpriteVisual,
    edge: ShapeVisual,
    ring: CompositionRadialGradientBrush,
    on: Cell<bool>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, g.h / 2) - 0.5, 0), Max(Min(g.r, g.h / 2) - 0.5, 0))"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            bare: Cell::new(false),
            fade_until: Cell::new(None),
            finish: Cell::new(Finish::Full),
            tints: RefCell::new(None),
            rims: RefCell::new(None),
            bend: RefCell::new(None),
            rings: RefCell::new(None),
            frost: RefCell::new(None),
            shine: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Let light fall on the glass at a point of the overlay, `reach` pixels around it, or go out again.
    /// The colours are those of the glass and of its edge right there.
    pub fn shine(&self, at: Option<(f32, f32)>, reach: f32, colours: (Color, Color)) -> Result<()> {
        let mut shine = self.shine.borrow_mut();
        let Some((x, y)) = at else {
            // At no opacity at all the compositor leaves it out.
            if let Some(s) = shine.as_ref().filter(|s| s.on.replace(false)) {
                fade(&s.spot, None, 0.0, Duration::from_millis(320), Duration::ZERO)?;
                fade(&s.edge, None, 0.0, Duration::from_millis(320), Duration::ZERO)?;
            }
            return Ok(());
        };
        if shine.is_none() {
            *shine = Some(self.lamp(colours)?);
        }
        let s = shine.as_ref().unwrap();
        s.spot.SetSize(Vector2 { X: reach * 2.0, Y: reach * 2.0 })?;
        s.spot.SetOffset(Vector3 { X: x - reach, Y: y - reach, Z: 0.0 })?;
        s.ring.SetEllipseRadius(Vector2 { X: reach, Y: reach })?;
        s.ring.SetEllipseCenter(Vector2 { X: x, Y: y })?;
        if !s.on.replace(true) {
            fade(&s.spot, None, 1.0, Duration::from_millis(180), Duration::ZERO)?;
            fade(&s.edge, None, 1.0, Duration::from_millis(180), Duration::ZERO)?;
        }
        Ok(())
    }
    fn lamp(&self, (inside, edge): (Color, Color)) -> Result<Shine> {
        let c = &self.gfx.compositor;
        let light = |col: Color| -> Result<CompositionRadialGradientBrush> {
            let b = c.CreateRadialGradientBrush()?;
            for (at, k) in [(0.0, 1.0), (0.3, 0.62), (0.65, 0.17), (1.0, 0.0)] {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * k)))?)?;
            }
            Ok(b)
        };
        let spot = c.CreateSpriteVisual()?;
        spot.SetBrush(&light(inside)?)?;
        spot.SetOpacity(0.0)?;
        self.tint.Parent()?.Children()?.InsertAbove(&spot, &self.tint)?;
        let ring = light(edge)?;
        ring.SetMappingMode(CompositionMappingMode::Absolute)?;
        // The same line as the rim, so it follows the shape by itself.
        let line = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.Geometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        shape.SetStrokeBrush(&ring)?;
        let edge = c.CreateShapeVisual()?;
        edge.SetSize(self.rim.Size()?)?;
        edge.SetOpacity(0.0)?;
        edge.Shapes()?.Append(&shape)?;
        self.root.Children()?.InsertAbove(&edge, &self.rim)?;
        Ok(Shine { spot, edge, ring, on: Cell::new(false) })
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        // Its colours may have changed too. The next movement brings it back.
        if let Some(s) = self.shine.take() {
            s.spot.Parent()?.Children()?.Remove(&s.spot)?;
            s.edge.Parent()?.Children()?.Remove(&s.edge)?;
        }
        match &s.backdrop {
            Backdrop::Live => {
                // Raw blur washes colours out; put some life back.
                let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                brush.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
                self.backdrop.SetBrush(&brush)?;
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, 20.0 * s.scale))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let tint = |much: f32| -> Result<CompositionLinearGradientBrush> {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            for (at, col) in [(0.0, p.tint.0), (1.0, p.tint.1)] {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * much)))?)?;
            }
            Ok(b)
        };
        self.tints.replace(Some([tint(1.0)?, tint(BREATH)?]));
        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rims.replace(Some([rim, bend::rim(c)?]));
        if let Some(r) = self.rings.take() {
            self.tint.Parent()?.Children()?.Remove(&r.visual)?;
        }
        self.bend.replace(s.bend.clone());
        self.wear(self.finish.get())?;

        self.shade(s, false)
    }
    /// Show more or less of the glass. A new style keeps it.
    pub fn finish(&self, f: Finish) -> Result<()> {
        if self.finish.replace(f) == f {
            return Ok(());
        }
        self.wear(f)
    }
    fn wear(&self, f: Finish) -> Result<()> {
        // Hidden and not faded: `strip` has the opacity.
        self.backdrop.SetIsVisible(!f.open())?;
        self.rim.SetIsVisible(f != Finish::Flat)?;
        self.shadow.SetIsVisible(f == Finish::Full)?;
        if let Some([usual, liquid]) = &*self.rims.borrow() {
            self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(if f == Finish::Liquid { liquid } else { usual })?;
        }
        if let Some([whole, breath]) = &*self.tints.borrow() {
            self.tint.SetBrush(if f.open() { breath } else { whole })?;
        }
        self.flow(f)
    }
    /// The bent edge, which is only made for glass that shows it.
    fn flow(&self, f: Finish) -> Result<()> {
        let mut rings = self.rings.borrow_mut();
        if let (Finish::Liquid, None, Some(b)) = (f, &*rings, &*self.bend.borrow()) {
            let r = b.rings(|e| self.expr(e))?;
            r.visual.SetOpacity(if self.bare.get() { 0.0 } else { 1.0 })?;
            self.tint.Parent()?.Children()?.InsertBelow(&r.visual, &self.tint)?;
            *rings = Some(r);
        }
        let Some(r) = &*rings else { return Ok(()) };
        r.visual.SetIsVisible(f == Finish::Liquid)?;
        if f == Finish::Liquid {
            let s = self.target();
            r.fit(s.radius.min(s.rect.h / 2.0).min(s.rect.w / 2.0))?;
        }
        Ok(())
    }
    /// The shadow of an island that lies `flat` in the bar, or of a panel above everything.
    pub fn shade(&self, s: &GlassStyle, flat: bool) -> Result<()> {
        let (brush, r) = if flat { &s.low } else { &s.shadow };
        let r = *r;
        let expr = |e: &HSTRING| self.expr(e);
        self.shadow.SetBrush(brush)?;
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {}, 0)", (r * 0.2).round())))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        if let Some(l) = &*self.shine.borrow() {
            l.edge.SetSize(s)?;
        }
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        drop(vals);
        self.flow(self.finish.get())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, by: f32, sideways: bool, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(by) == by {
            return Ok(());
        }
        go(&self.root, if sideways { h!("Offset.X") } else { h!("Offset.Y") }, None, by, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Take the glass away from under its content, or put it back.
    pub fn strip(&self, bare: bool, time: Duration) -> Result<()> {
        if self.bare.replace(bare) == bare {
            return Ok(());
        }
        let to = if bare { 0.0 } else { 1.0 };
        for v in [&self.backdrop, &self.tint, &self.shadow] {
            fade(v, None, to, time, Duration::ZERO)?;
        }
        if let Some(r) = &*self.rings.borrow() {
            fade(&r.visual, None, to, time, Duration::ZERO)?;
        }
        fade(&self.rim, None, to, time, Duration::ZERO)
    }
    pub fn bare(&self) -> bool {
        self.bare.get()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
