//! Things with a battery of their own.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Laptop,
    Headphones,
    Mouse,
    Keyboard,
    Pad,
    Pen,
    Phone,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    Percent(u8),
    /// Some only say one of four: 0 is empty, 3 is full.
    Step(u8),
}
impl Charge {
    /// 0–1, for a ring.
    pub fn share(self) -> f32 {
        match self {
            Charge::Percent(p) => p.min(100) as f32 / 100.0,
            Charge::Step(s) => [0.05, 0.2, 0.6, 1.0][s.min(3) as usize],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gadget {
    pub name: String,
    pub kind: Kind,
    pub charge: Charge,
    pub plugged: bool,
}

impl Kind {
    /// From the class of device classic Bluetooth announces: its major and minor part.
    pub fn of_class(major: u32, minor: u32) -> Kind {
        match (major, minor) {
            (2, _) => Kind::Phone,
            // Loudspeakers and car kits are in here too, but few of them have a battery to tell of.
            (4, _) => Kind::Headphones,
            // The upper two bits: keyboard, pointer or both. Below them, what else it is.
            (5, m) => match (m >> 4 & 3, m & 15) {
                (1 | 3, _) => Kind::Keyboard,
                (_, 1 | 2) => Kind::Pad,
                (_, 5 | 7) => Kind::Pen,
                (2, _) => Kind::Mouse,
                _ => Kind::Other,
            },
            _ => Kind::Other,
        }
    }
    /// From the appearance Bluetooth LE announces: ten bits of category, six of what exactly.
    pub fn of_appearance(a: u32) -> Kind {
        match (a >> 6, a & 63) {
            (1, _) => Kind::Phone,
            (15, 1) => Kind::Keyboard,
            (15, 2) => Kind::Mouse,
            (15, 3 | 4) => Kind::Pad,
            (15, 5 | 7) => Kind::Pen,
            (37, _) => Kind::Headphones,
            _ => Kind::Other,
        }
    }
}

/// This computer first, then whatever needs a charger soonest.
pub fn sort(all: &mut [Gadget]) {
    all.sort_by(|a, b| (a.kind != Kind::Laptop).cmp(&(b.kind != Kind::Laptop)).then(a.charge.share().total_cmp(&b.charge.share())).then(a.name.cmp(&b.name)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bluetooth_says_what_it_is() {
        assert_eq!(
            [(4, 6), (5, 0x10), (5, 0x20), (5, 0x30), (5, 2), (2, 3), (1, 3)].map(|(a, b)| Kind::of_class(a, b)),
            [Kind::Headphones, Kind::Keyboard, Kind::Mouse, Kind::Keyboard, Kind::Pad, Kind::Phone, Kind::Other]
        );
        assert_eq!([961, 962, 964, 967, 0x941, 64, 0].map(Kind::of_appearance), [Kind::Keyboard, Kind::Mouse, Kind::Pad, Kind::Pen, Kind::Headphones, Kind::Phone, Kind::Other]);
    }
    #[test]
    fn the_emptiest_comes_right_after_this_computer() {
        let g = |name: &str, kind, charge| Gadget { name: name.into(), kind, charge, plugged: false };
        let mut all = [g("a", Kind::Mouse, Charge::Percent(55)), g("b", Kind::Pad, Charge::Step(1)), g("c", Kind::Laptop, Charge::Percent(84))];
        sort(&mut all);
        assert_eq!(all.map(|g| g.name).join(""), "cba");
        assert!(Charge::Step(9).share() <= 1.0 && Charge::Percent(255).share() <= 1.0);
    }
}
