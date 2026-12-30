//! The edge of liquid glass: it shows the wallpaper as a thick lens would, drawn in from further inside.
//!
//! Nested rings each show the picture a little less displaced than the one around it, down to where
//! nothing is displaced and the glass is open. The rings follow the shape by themselves, like all of the
//! glass, and share one picture.
use crate::gfx::{Gfx, Layer};
use crate::glass::ui_color;
use crate::painter::Bitmap;
use smooth_shapes::color::Color;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::UI::Composition::*;

const RINGS: usize = 8;
/// How wide the edge is and how far it draws the picture in, in units of the interface.
const WIDE: f32 = 13.0;
const PULL: f32 = 18.0;

/// A strip of the wallpaper, as it is behind the bar.
pub struct Bend {
    gfx: Rc<Gfx>,
    picture: Layer,
    /// Where the strip is on the screen, in pixels.
    at: (f32, f32),
    scale: f32,
    /// By how round the glass is: the rings, and the light on them.
    masks: RefCell<HashMap<u32, Rc<Masks>>>,
}
struct Masks {
    rings: Vec<CompositionNineGridBrush>,
    light: CompositionNineGridBrush,
}

/// The rings on one piece of glass.
pub(crate) struct Rings {
    pub visual: ContainerVisual,
    of: Rc<Bend>,
    round: Cell<u32>,
    brushes: Vec<CompositionMaskBrush>,
    light: SpriteVisual,
}

/// How far a ring is displaced, and how much of a ring there is so deep in the glass.
fn pull(ring: usize) -> f32 {
    PULL * (1.0 - ring as f32 / (RINGS - 1) as f32).powi(2)
}
fn cover(ring: usize, deep: f32, wide: f32) -> f32 {
    let step = wide / RINGS as f32;
    let from = if ring == 0 { 1.0 } else { (deep / step - ring as f32 + 0.5).clamp(0.0, 1.0) };
    // Each ends under the one that covers it, so that only the last ones, which show what is there
    // anyway, are left where the glass opens.
    let under = if ring + 1 == RINGS { 1.0 } else { (ring as f32 + 2.5 - deep / step).clamp(0.0, 1.0) };
    from * under * ((wide - deep) / (step * 1.5)).clamp(0.0, 1.0)
}
/// The pixels of a mask that is stretched around the glass, by how much there is at each depth.
fn mask(inset: u32, round: f32, much: impl Fn(f32) -> f32) -> (u32, Vec<u8>) {
    let n = inset * 2 + 2;
    let half = n as f32 / 2.0;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (qx, qy) = ((x as f32 + 0.5 - half).abs() - half + round, (y as f32 + 0.5 - half).abs() - half + round);
            let deep = round - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
            out.extend_from_slice(&[(much(deep.max(0.0)) * 255.0).round() as u8; 4]);
        }
    }
    (n, out)
}

impl Bend {
    pub fn new(gfx: &Rc<Gfx>, b: &Bitmap, at: (f32, f32), scale: f32) -> Result<Rc<Bend>> {
        let picture = gfx.layer()?;
        picture.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
        Ok(Rc::new(Bend { gfx: gfx.clone(), picture, at, scale, masks: RefCell::default() }))
    }
    fn masks(&self, round: u32) -> Result<Rc<Masks>> {
        if let Some(m) = self.masks.borrow().get(&round) {
            return Ok(m.clone());
        }
        let wide = WIDE * self.scale;
        let inset = round.max(wide.ceil() as u32);
        let nine = |much: &dyn Fn(f32) -> f32| -> Result<CompositionNineGridBrush> {
            let (n, px) = mask(inset, round as f32, much);
            let l = self.gfx.layer()?;
            l.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
            l.stretch()?;
            let b = self.gfx.compositor.CreateNineGridBrush()?;
            b.SetInsets(inset as f32)?;
            b.SetIsCenterHollow(true)?;
            b.SetSource(l.brush())?;
            Ok(b)
        };
        let m = Rc::new(Masks { rings: (0..RINGS).map(|i| nine(&move |d| cover(i, d, wide))).collect::<Result<_>>()?, light: nine(&|d| 0.26 * (1.0 - d / (wide * 0.5)).clamp(0.0, 1.0).powi(2))? });
        self.masks.borrow_mut().insert(round, m.clone());
        Ok(m)
    }
    /// `expr` makes a formula in which `g` is the shape of the glass.
    pub(crate) fn rings(self: &Rc<Self>, expr: impl Fn(&HSTRING) -> Result<ExpressionAnimation>) -> Result<Rings> {
        let c = &self.gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let (place, size) = (expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?, expr(h!("Vector2(g.w, g.h)"))?);
        let sprite = |b: Option<&CompositionMaskBrush>| -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &place)?;
            v.StartAnimation(h!("Size"), &size)?;
            if let Some(b) = b {
                v.SetBrush(b)?;
            }
            visual.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        let mut brushes = vec![];
        for i in 0..RINGS {
            let s = c.CreateSurfaceBrushWithSurface(&self.picture.brush().Surface()?)?;
            s.SetStretch(CompositionStretch::None)?;
            s.SetHorizontalAlignmentRatio(0.0)?;
            s.SetVerticalAlignmentRatio(0.0)?;
            // Larger around the middle of the glass, by as much as its edge is to be displaced.
            let d = pull(i) * self.scale;
            let k = |side: &str| format!("(1 / (1 - 2 * Min({d} / Max(g.{side}, 1), 0.38)))");
            let (kx, ky) = (k("w"), k("h"));
            s.StartAnimation(h!("CenterPoint"), &expr(h!("Vector2(g.w / 2, g.h / 2)"))?)?;
            s.StartAnimation(h!("Scale"), &expr(&HSTRING::from(format!("Vector2({kx}, {ky})")))?)?;
            let (x, y) = self.at;
            s.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector2({kx} * ({x} - g.px + g.w * g.ax), {ky} * ({y} - g.py + g.h * g.ay))")))?)?;
            let b = c.CreateMaskBrush()?;
            b.SetSource(&s)?;
            sprite(Some(&b))?;
            brushes.push(b);
        }
        let light = sprite(None)?;
        Ok(Rings { visual, of: self.clone(), round: Cell::new(u32::MAX), brushes, light })
    }
}
impl Rings {
    /// Fit the rings to glass that is `round` pixels round.
    pub fn fit(&self, round: f32) -> Result<()> {
        let round = round.max(0.0) as u32;
        if self.round.get() == round {
            return Ok(());
        }
        let m = self.of.masks(round)?;
        for (b, ring) in self.brushes.iter().zip(&m.rings) {
            b.SetMask(ring)?;
        }
        self.light.SetBrush(&m.light)?;
        self.round.set(round);
        Ok(())
    }
}

/// The line around liquid glass: light falls on it from one corner and leaves it at the other.
pub(crate) fn rim(c: &Compositor) -> Result<CompositionLinearGradientBrush> {
    let b = c.CreateLinearGradientBrush()?;
    b.SetStartPoint(windows_numerics::Vector2 { X: 0.0, Y: 0.0 })?;
    b.SetEndPoint(windows_numerics::Vector2 { X: 1.0, Y: 1.0 })?;
    for (at, a) in [(0.0, 0.85), (0.35, 0.30), (0.65, 0.22), (1.0, 0.65)] {
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a)))?)?;
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rings_bend_the_edge_and_leave_the_middle_open() {
        // Each is displaced less than the one around it, and the last not at all.
        assert!((1..RINGS).all(|i| pull(i) < pull(i - 1)));
        assert_eq!((pull(0), pull(RINGS - 1)), (PULL, 0.0));
        // The edge is whole, and nothing is left where the rings end.
        assert_eq!(cover(0, 0.0, WIDE), 1.0);
        assert!((0..RINGS).all(|i| cover(i, WIDE, WIDE) == 0.0));
        assert!((0..RINGS - 2).all(|i| cover(i, WIDE * 0.95, WIDE) == 0.0));
        // Nothing shows through before that.
        assert!((0..80).map(|d| d as f32 / 100.0 * WIDE).all(|d| (0..RINGS).any(|i| cover(i, d, WIDE) > 0.99)));
        let (n, px) = mask(20, 20.0, |d| cover(0, d, WIDE));
        let at = |x: u32, y: u32| px[((y * n + x) * 4) as usize];
        assert_eq!(n, 42);
        assert_eq!((at(21, 0), at(0, 21), at(21, 21)), (255, 255, 0));
    }
}
