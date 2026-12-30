//! Undo and redo for how it looks. Only what the appearance page can change goes back; everything else stays.
use crate::config::{Config, Corners, Style};
use crate::themes::Skin;
use std::time::{Duration, Instant};

/// How many changes can be taken back.
pub const STEPS: usize = 40;
/// Pushes of the same slider this close together are one change.
const PAUSE: Duration = Duration::from_millis(900);

/// All of the look at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Dress {
    skin: Skin,
    light: bool,
    shine: bool,
    corners: Corners,
    style: Style,
    thick: f32,
}
impl Dress {
    pub fn of(c: &Config) -> Dress {
        Dress { skin: Skin::of(&c.look, ""), light: c.look.light, shine: c.look.shine, corners: c.look.corners, style: c.bar.style, thick: c.bar.thick }
    }
    pub fn wear(&self, c: &mut Config) {
        self.skin.wear(&mut c.look);
        (c.look.light, c.look.shine, c.look.corners) = (self.light, self.shine, self.corners);
        (c.bar.style, c.bar.thick) = (self.style, self.thick);
    }
}

/// What changes in many little steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    Tint,
    Thick,
}

#[derive(Clone, Debug, Default)]
pub struct Dresses {
    back: Vec<Dress>,
    ahead: Vec<Dress>,
    last: Option<(Pull, Instant)>,
    /// The slider that is making the change right now, and whether it is still held.
    pub by: Option<(Pull, bool)>,
}
impl Dresses {
    /// It looked like that until now.
    pub fn record(&mut self, was: Dress, now: Instant) {
        let same = matches!((self.by, self.last), (Some((p, held)), Some((q, at))) if p == q && (held || now.duration_since(at) < PAUSE));
        self.last = self.by.map(|b| (b.0, now));
        if same {
            return;
        }
        self.ahead.clear();
        if self.back.len() == STEPS {
            self.back.remove(0);
        }
        self.back.push(was);
    }
    /// The slider was let go: the next pull is another change.
    pub fn rest(&mut self) {
        self.last = None;
    }
    pub fn can(&self, back: bool) -> bool {
        !if back { &self.back } else { &self.ahead }.is_empty()
    }
    /// One step back, or ahead again. `now` is what it is left for.
    pub fn step(&mut self, back: bool, now: Dress) -> Option<Dress> {
        let (from, to) = if back { (&mut self.back, &mut self.ahead) } else { (&mut self.ahead, &mut self.back) };
        let d = from.pop()?;
        to.push(now);
        self.last = None;
        Some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Island;

    /// What the program does with every change.
    fn change(c: &mut Config, h: &mut Dresses, at: Instant, f: impl FnOnce(&mut Config)) {
        let was = Dress::of(c);
        f(c);
        c.repair();
        if was != Dress::of(c) {
            h.record(was, at);
        }
    }
    fn step(c: &mut Config, h: &mut Dresses, back: bool) -> bool {
        h.step(back, Dress::of(c)).map(|d| d.wear(c)).is_some()
    }

    #[test]
    fn back_and_ahead_again() {
        let (mut c, mut h, t) = (Config::default(), Dresses::default(), Instant::now());
        let mut seen = vec![Dress::of(&c)];
        for s in crate::themes::ready().iter().skip(1) {
            change(&mut c, &mut h, t, |c| s.wear(&mut c.look));
            seen.push(Dress::of(&c));
        }
        change(&mut c, &mut h, t, |c| (c.bar.style, c.look.corners, c.look.shine, c.look.light) = (Style::Classic, Corners::Sharp, true, true));
        seen.push(Dress::of(&c));
        for d in seen.iter().rev().skip(1) {
            assert!(step(&mut c, &mut h, true) && Dress::of(&c) == *d);
        }
        assert!(!step(&mut c, &mut h, true) && !h.can(true) && h.can(false));
        assert_eq!(c, Config::default());
        for d in &seen[1..] {
            assert!(step(&mut c, &mut h, false) && Dress::of(&c) == *d);
        }
        assert!(!step(&mut c, &mut h, false));
        // A new change leaves the old way.
        step(&mut c, &mut h, true);
        change(&mut c, &mut h, t, |c| c.bar.thick = 60.0);
        assert!(!h.can(false) && h.can(true));
    }
    #[test]
    fn nothing_else_goes_back() {
        let (mut c, mut h, t) = (Config::default(), Dresses::default(), Instant::now());
        change(&mut c, &mut h, t, |c| c.look.accent = "#ff0000".into());
        change(&mut c, &mut h, t, |c| c.general.name = "Ana".into());
        change(&mut c, &mut h, t, |c| c.bar.order = vec![Island::Pill, Island::Apps]);
        let order = c.bar.order.clone();
        assert!(step(&mut c, &mut h, true) && !h.can(true));
        assert_eq!((c.look.accent.as_str(), c.general.name.as_str(), c.bar.order), ("", "Ana", order));
    }
    #[test]
    fn a_slider_is_one_change() {
        let (mut c, mut h, t) = (Config::default(), Dresses::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        // Held for long, with a rest in between.
        for (i, at) in [0, 20, 40, 5000].into_iter().enumerate() {
            h.by = Some((Pull::Thick, true));
            change(&mut c, &mut h, ms(at), |c| c.bar.thick = 50.0 + i as f32);
        }
        h.rest();
        // With the keys: quickly, then again later.
        for (i, at) in [5010, 5200, 5400, 7000].into_iter().enumerate() {
            h.by = Some((Pull::Thick, false));
            change(&mut c, &mut h, ms(at), |c| c.bar.thick = 56.0 + i as f32);
        }
        h.by = Some((Pull::Tint, false));
        change(&mut c, &mut h, ms(7010), |c| c.look.tint = 0.9);
        let mut all = vec![];
        while step(&mut c, &mut h, true) {
            all.push(c.bar.thick);
        }
        assert_eq!(all, [59.0, 58.0, 53.0, 46.0]);
    }
    #[test]
    fn it_does_not_grow_for_ever() {
        let (mut c, mut h, t) = (Config::default(), Dresses::default(), Instant::now());
        for i in 0..200 {
            change(&mut c, &mut h, t, |c| c.look.shine = i % 2 == 0);
        }
        assert_eq!((h.back.len(), h.ahead.len()), (STEPS, 0));
    }
}
