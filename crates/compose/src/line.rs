//! The bar as a glowing line along the edge of the screen. It rises a little under the app in use and
//! fills up as time passes. It is painted once, in two small pieces; after that the compositor only moves
//! and cuts them. Sizes are physical pixels.
use crate::glass::{go, ui_color};
use crate::{Gfx, Layer, Painter};
use smooth_motion::Spring;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// In units of the interface: how high the pieces are, how wide the rise is, how high, and how far the line is
/// from the edge of the screen.
pub const HIGH: f32 = 24.0;
pub const WIDE: f32 = 120.0;
const RISE: f32 = 6.0;
const OFF: f32 = 4.0;

/// The side of the screen it runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Bottom,
    Top,
    Left,
    Right,
}

/// One piece of the line across all of `p`, `HIGH * k` high, flat or with the rise in its middle.
/// `glow`: with light around it.
pub fn draw(p: &mut Painter, k: f32, rise: bool, col: Color, glow: bool) {
    let a = p.area();
    p.clip(a);
    // The ends lie outside, so that the pieces meet without a seam.
    let (over, up, values): (f32, f32, &[f32]) = if rise { (44.0 * k, RISE * k, &[0.0, 0.0, 1.0, 0.0, 0.0]) } else { (10.0 * k, 1.0, &[0.0, 0.0]) };
    let at = rect(-over, a.h - OFF * k - up, a.w + over * 2.0, up);
    let halo: &[(f32, f32)] = if glow { &[(11.0, 0.08), (7.0, 0.14), (4.0, 0.28)] } else { &[] };
    for (width, much) in halo {
        p.chart(at, values, width * k, col.alpha(col.a * much), false);
    }
    p.chart(at, values, if glow { 2.0 } else { 1.5 } * k, col, false);
    p.unclip();
}
/// The shade behind the bar, from its inner side to the edge of the screen, so that the words on it can be read.
pub fn shade(c: &Palette) -> [(f32, Color); 3] {
    [(0.0, c.solid.alpha(0.0)), (0.5, c.solid.alpha(0.62)), (1.0, c.solid.alpha(0.88))]
}
/// The colours of the whole line and of its full part.
pub fn colours(c: &Palette) -> (Color, Color) {
    (c.text.alpha(0.26), c.accent)
}

/// The whole line, or its full part. What moves is one long piece with the rise in it.
struct Row {
    clip: InsetClip,
    mover: ContainerVisual,
    pieces: [Layer; 2],
}
impl Row {
    fn new(gfx: &Rc<Gfx>, host: &ContainerVisual, (long, high): (f32, f32), k: f32, col: Color, glow: bool) -> Result<Row> {
        let c = &gfx.compositor;
        let (view, mover) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        view.SetSize(Vector2 { X: long, Y: high })?;
        let clip = c.CreateInsetClip()?;
        view.SetClip(&clip)?;
        view.Children()?.InsertAtTop(&mover)?;
        host.Children()?.InsertAtTop(&view)?;
        let wide = (WIDE * k).round();
        let (rise, flat) = (gfx.layer()?, gfx.layer()?);
        rise.paint(wide, high, 1.0, |p| draw(p, k, true, col, glow))?;
        flat.paint(8.0, high, 1.0, |p| draw(p, k, false, col, glow))?;
        flat.stretch()?;
        // Wherever the rise is, the flat parts next to it reach over both ends of the screen.
        for (piece, x, w) in [(&flat, -long, long), (&rise, 0.0, wide), (&flat, wide, long)] {
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(piece.brush())?;
            v.SetSize(Vector2 { X: w, Y: high })?;
            v.SetOffset(Vector3 { X: x, Y: 0.0, Z: 0.0 })?;
            mover.Children()?.InsertAtTop(&v)?;
        }
        Ok(Row { clip, mover, pieces: [rise, flat] })
    }
}

pub struct Line {
    pub visual: ContainerVisual,
    whole: Row,
    full: Row,
    long: f32,
    scale: f32,
    look: (f32, Color, Color, Color),
    /// Where the rise is, and how much is full.
    at: Cell<Option<f32>>,
    share: Cell<Option<f32>>,
}

impl Line {
    /// `screen`: its size. `deep`: how far the shade reaches into it.
    pub fn new(gfx: &Rc<Gfx>, screen: (f32, f32), along: Along, deep: f32, k: f32, p: &Palette) -> Result<Line> {
        let c = &gfx.compositor;
        let (long, across) = if matches!(along, Along::Left | Along::Right) { (screen.1, screen.0) } else { screen };
        let (deep, high) = (deep.round(), (HIGH * k).round());
        // Everything inside is made for the bottom edge and turned as a whole.
        let visual = c.CreateContainerVisual()?;
        let (turn, flip, x, y) = match along {
            Along::Bottom => (0.0, (1.0, 1.0), 0.0, across - deep),
            Along::Top => (0.0, (1.0, -1.0), 0.0, deep),
            Along::Left => (90.0, (1.0, 1.0), deep, 0.0),
            Along::Right => (-90.0, (-1.0, 1.0), across - deep, 0.0),
        };
        visual.SetRotationAngleInDegrees(turn)?;
        visual.SetScale(Vector3 { X: flip.0, Y: flip.1, Z: 1.0 })?;
        visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;

        let dark = c.CreateLinearGradientBrush()?;
        dark.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        dark.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, col) in shade(p) {
            dark.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        let back = c.CreateSpriteVisual()?;
        back.SetSize(Vector2 { X: long, Y: deep })?;
        back.SetBrush(&dark)?;
        visual.Children()?.InsertAtTop(&back)?;

        let rows = c.CreateContainerVisual()?;
        rows.SetOffset(Vector3 { X: 0.0, Y: deep - high, Z: 0.0 })?;
        visual.Children()?.InsertAtTop(&rows)?;
        let (track, gold) = colours(p);
        let whole = Row::new(gfx, &rows, (long, high), k, track, false)?;
        let full = Row::new(gfx, &rows, (long, high), k, gold, true)?;
        Ok(Line { visual, whole, full, long, scale: k, look: Self::look(p, deep), at: Cell::new(None), share: Cell::new(None) })
    }
    fn look(p: &Palette, deep: f32) -> (f32, Color, Color, Color) {
        (deep.round(), p.solid, p.text, p.accent)
    }
    /// It has to be made again: for other colours, a thicker bar, or because the graphics device was replaced.
    pub fn stale(&self, p: &Palette, deep: f32) -> bool {
        self.look != Self::look(p, deep) || [&self.whole, &self.full].iter().any(|r| r.pieces.iter().any(Layer::stale))
    }
    /// Rise at that place along the edge, or nowhere, and be full up to `share`, 0–1.
    pub fn set(&self, at: Option<f32>, share: f32, on: Option<Spring>) -> Result<()> {
        let wide = (WIDE * self.scale).round();
        // Nowhere: it waits before the start of the screen.
        let x = at.map_or(-wide, |x| (x - wide / 2.0).round());
        let was = self.at.replace(Some(x));
        if was != Some(x) {
            for r in [&self.whole, &self.full] {
                go(&r.mover, h!("Offset.X"), None, x, on.filter(|_| was.is_some()), Duration::ZERO)?;
            }
        }
        let rest = (self.long * (1.0 - share.clamp(0.0, 1.0))).round();
        let was = self.share.replace(Some(rest));
        if was != Some(rest) {
            // The seconds pass by themselves. Only a start or an end is far enough to be seen moving.
            let far = was.is_some_and(|w| (w - rest).abs() > 12.0 * self.scale);
            go(&self.full.clip, h!("RightInset"), None, rest, on.filter(|_| far), Duration::ZERO)?;
        }
        Ok(())
    }
}
