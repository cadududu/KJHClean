//! How warm the parts of the computer are.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Graphics,
    Disk,
    /// Whatever the maker of the board calls a thermal zone. On some desktops it never moves.
    Board,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: Sensor,
    pub name: String,
    pub celsius: f32,
}

impl Part {
    /// `None` for what no sensor means: an empty reading, or one out of this world.
    pub fn new(kind: Sensor, name: &str, celsius: f32) -> Option<Part> {
        (celsius > 0.0 && celsius <= 125.0).then(|| Part { kind, name: name.trim().into(), celsius })
    }
    /// 0–1, where the colours of a load fit: from 0.8 on it is warm, from 0.92 on too hot.
    pub fn load(&self) -> f32 {
        let limit = match self.kind {
            Sensor::Graphics => 100.0,
            Sensor::Disk => 75.0,
            Sensor::Board => 105.0,
        };
        (self.celsius / limit).clamp(0.0, 1.0)
    }
}

/// The one that stands for all of them: the closest to its limit. The board only counts when nothing else speaks.
pub fn hottest(parts: &[Part]) -> Option<&Part> {
    parts.iter().max_by(|a, b| (a.kind != Sensor::Board).cmp(&(b.kind != Sensor::Board)).then(a.load().total_cmp(&b.load())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonsense_is_no_temperature() {
        for t in [0.0, -273.0, 6553.5, f32::NAN, f32::INFINITY] {
            assert_eq!(Part::new(Sensor::Graphics, "x", t), None, "{t}");
        }
        assert_eq!(Part::new(Sensor::Disk, " SSD ", 41.0).unwrap().name, "SSD");
    }
    #[test]
    fn the_closest_to_its_limit_stands_for_all() {
        let p = |k, t| Part::new(k, "", t).unwrap();
        let all = [p(Sensor::Board, 100.0), p(Sensor::Graphics, 65.0), p(Sensor::Disk, 62.0)];
        assert_eq!(hottest(&all), Some(&all[2]), "65 is nothing for a graphics card, 62 is warm for a disk");
        assert_eq!(hottest(&all[..1]), Some(&all[0]));
        assert_eq!(hottest(&[]), None);
    }
}
