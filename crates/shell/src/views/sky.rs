//! The sky as small pictures of our own. The ones of the emoji font turn to mush at this size, and its fog is a pale square.
use smooth_compose::Painter;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::feeds::Sky;
use smooth_core::Rect;

/// Everything below is thought out on a field of 24 by 24, which is then put in the middle of the place there is.
const FIELD: f32 = 24.0;

/// One place on that field, and how much bigger than it things are.
#[derive(Clone, Copy)]
struct At {
    x: f32,
    y: f32,
    k: f32,
}
impl At {
    fn line(&self, p: &Painter, a: (f32, f32), b: (f32, f32), width: f32, col: Color) {
        p.line((self.x + a.0 * self.k, self.y + a.1 * self.k), (self.x + b.0 * self.k, self.y + b.1 * self.k), width * self.k, col);
    }
    fn circle(&self, p: &Painter, x: f32, y: f32, r: f32, col: Color) {
        p.circle(self.x + x * self.k, self.y + y * self.k, r * self.k, col);
    }
    fn sun(&self, p: &Painter, x: f32, y: f32, r: f32, col: Color) {
        self.circle(p, x, y, r, col);
        for i in 0..8 {
            let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let (from, to) = (r * 1.45, r * 1.85);
            self.line(p, (x + s * from, y + c * from), (x + s * to, y + c * to), r * 0.34, col);
        }
    }
    fn moon(&self, p: &Painter, x: f32, y: f32, r: f32, col: Color) {
        p.crescent(self.x + x * self.k, self.y + y * self.k, r * self.k, col);
    }
    /// `x` and `y` are its lower left corner, `s` is 1 for one that takes the whole width.
    fn cloud(&self, p: &Painter, x: f32, y: f32, s: f32, col: Color) {
        self.circle(p, x + 7.6 * s, y - 7.0 * s, 4.6 * s, col);
        self.circle(p, x + 13.4 * s, y - 8.0 * s, 5.6 * s, col);
        let k = self.k * s;
        p.fill(Rect { x: self.x + x * self.k, y: self.y + y * self.k - 8.0 * k, w: 21.0 * k, h: 8.0 * k }, 4.0 * k, col);
    }
}

/// The colour of a temperature in °C, from a cold blue to a warm red. The same one looks the same on every day.
pub fn warmth(c: &Palette, t: f32) -> Color {
    const SCALE: [(f32, u32, u32); 6] =
        [(0.0, 0x86a9e6, 0x4a76c4), (10.0, 0x84c3dc, 0x3f93b5), (18.0, 0x94cfae, 0x4a9e74), (25.0, 0xe9d28a, 0xc29a35), (31.0, 0xeeb07c, 0xcf7a3c), (38.0, 0xe58a7c, 0xc4523f)];
    let col = |i: usize| rgb(if c.dark { SCALE[i].1 } else { SCALE[i].2 });
    match SCALE.iter().position(|s| t < s.0) {
        Some(0) => col(0),
        Some(i) => col(i - 1).mix(col(i), (t - SCALE[i - 1].0) / (SCALE[i].0 - SCALE[i - 1].0)),
        None => col(SCALE.len() - 1),
    }
}

pub fn draw(p: &Painter, c: &Palette, r: Rect, sky: Sky, day: bool) {
    let k = r.w.min(r.h) / FIELD;
    let at = At { x: r.cx() - FIELD / 2.0 * k, y: r.cy() - FIELD / 2.0 * k, k };
    // On light glass a white cloud would not be seen.
    let pick = |dark: u32, light: u32| rgb(if c.dark { dark } else { light });
    let (sun, moon) = (pick(0xffc038, 0xf09a00), pick(0xffdc82, 0xd99a1c));
    let (cloud, grey, behind) = (pick(0xeef2fa, 0x8c9cb8), pick(0xb4bfd4, 0x74839f), pick(0x8794ae, 0xb4c0d4));
    let (drop, flake) = (pick(0x55a8ff, 0x1f7ae0), pick(0xa9d8ff, 0x3f9be8));
    match sky {
        Sky::Clear if day => at.sun(p, 12.0, 12.0, 5.6, sun),
        Sky::Clear => at.moon(p, 12.0, 12.0, 8.4, moon),
        Sky::Partly => {
            if day {
                at.sun(p, 15.6, 8.6, 4.2, sun);
            } else {
                at.moon(p, 16.0, 7.6, 5.8, moon);
            }
            at.cloud(p, 1.0, 21.0, 0.86, cloud);
        }
        Sky::Cloudy => {
            at.cloud(p, 9.0, 14.6, 0.68, behind);
            at.cloud(p, 1.0, 20.6, 0.9, cloud);
        }
        Sky::Fog => {
            at.cloud(p, 3.4, 13.6, 0.82, grey);
            at.line(p, (3.0, 16.8), (18.0, 16.8), 1.9, cloud);
            at.line(p, (6.4, 20.6), (21.0, 20.6), 1.9, cloud);
        }
        Sky::Rain => {
            at.cloud(p, 2.2, 15.4, 0.93, cloud);
            for x in [7.6, 12.6, 17.6] {
                at.line(p, (x, 18.2), (x - 1.6, 22.0), 2.0, drop);
            }
        }
        Sky::Snow => {
            at.cloud(p, 2.2, 15.4, 0.93, cloud);
            for (x, y) in [(6.6, 18.8), (12.0, 21.2), (17.4, 18.8)] {
                at.circle(p, x, y, 1.6, flake);
            }
        }
        Sky::Storm => {
            at.cloud(p, 2.2, 15.4, 0.93, grey);
            for (a, b) in [((13.4, 12.2), (10.2, 17.2)), ((10.2, 17.2), (14.0, 17.2)), ((14.0, 17.2), (11.0, 22.4))] {
                at.line(p, a, b, 2.1, sun);
            }
            at.line(p, (6.8, 18.2), (5.4, 21.6), 2.0, drop);
            at.line(p, (19.0, 18.2), (17.6, 21.6), 2.0, drop);
        }
    }
}
