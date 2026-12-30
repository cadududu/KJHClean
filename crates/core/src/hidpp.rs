//! The language Logitech devices speak, HID++ 2.0: what to ask for, and what the answers mean. Only questions, no changes.
use crate::gadgets::{Charge, Kind};

/// Every message is this long.
pub const LONG: usize = 20;
/// Tells our questions from those of other programs.
const US: u8 = 0x0b;

/// What a device can do has a number, and a place that differs from one device to the next.
pub const NAME: u16 = 0x0005;
pub const BATTERIES: [u16; 4] = [0x1004, 0x1000, 0x1001, 0x1f20];

pub fn ask(device: u8, place: u8, what: u8, with: &[u8]) -> [u8; LONG] {
    let mut m = [0; LONG];
    (m[0], m[1], m[2], m[3]) = (0x11, device, place, what << 4 | US);
    for (to, from) in m[4..].iter_mut().zip(with) {
        *to = *from;
    }
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Something else, for another program or about something that happened.
    NotOurs,
    Refused,
    Is([u8; LONG - 4]),
}
pub fn answer(asked: &[u8; LONG], got: &[u8]) -> Answer {
    if got.len() < LONG || got[0] != 0x11 || got[1] != asked[1] {
        return Answer::NotOurs;
    }
    if got[2] == 0xff && got[3] == asked[2] && got[4] == asked[3] {
        return Answer::Refused;
    }
    if got[2..4] != asked[2..4] {
        return Answer::NotOurs;
    }
    let mut p = [0; LONG - 4];
    p.copy_from_slice(&got[4..LONG]);
    Answer::Is(p)
}

/// The number of the question that a kind of battery answers.
pub fn question(battery: u16) -> u8 {
    (battery == 0x1004) as u8
}
/// How a full lithium cell loses its voltage, in steps of ten percent, the way the driver of Linux has it for such mice.
const CURVE: [(u16, u8); 11] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3537, 1)];
fn percent(mv: u16) -> Option<u8> {
    if !(3000..4500).contains(&mv) {
        return None;
    }
    let Some(at) = CURVE.iter().position(|c| mv >= c.0) else { return Some(1) };
    let Some(above) = at.checked_sub(1).map(|i| CURVE[i]) else { return Some(100) };
    let (v, p) = CURVE[at];
    Some(p + ((mv - v) as u32 * (above.1 - p) as u32 / (above.0 - v) as u32) as u8)
}
/// How full it is, and whether it is being charged.
pub fn charge(battery: u16, p: &[u8]) -> Option<(Charge, bool)> {
    let volts = u16::from_be_bytes([*p.first()?, *p.get(1)?]);
    let flags = *p.get(2)?;
    // Lithium cells, whose voltage says too little for a percentage.
    let step = |mv: u16| match mv {
        3000..3600 => Some(Charge::Step(0)),
        3600..3740 => Some(Charge::Step(1)),
        3740..3950 => Some(Charge::Step(2)),
        3950..4500 => Some(Charge::Step(3)),
        _ => None,
    };
    match battery {
        0x1000 => {
            let level = if flags == 3 { 100 } else { p[0] };
            (1..=100).contains(&level).then_some((Charge::Percent(level), matches!(flags, 1..=4)))
        }
        0x1001 => Some((Charge::Percent(percent(volts)?), flags & 0x80 != 0)),
        0x1004 => {
            let full = match (p[0], p[1]) {
                (1..=100, _) => Charge::Percent(p[0]),
                (0, 8..) => Charge::Step(3),
                (0, 4..) => Charge::Step(2),
                (0, 2..) => Charge::Step(1),
                (0, 1) => Charge::Step(0),
                _ => return None,
            };
            Some((full, matches!(flags, 1..=3)))
        }
        0x1f20 => Some((step(volts)?, matches!(flags, 3 | 7))),
        _ => None,
    }
}

pub fn kind(n: u8) -> Kind {
    match n {
        0 => Kind::Keyboard,
        3..=5 => Kind::Mouse,
        8 => Kind::Headphones,
        _ => Kind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answers_find_their_question() {
        let q = ask(1, 6, 1, &[7]);
        assert_eq!(q[..6], [0x11, 1, 6, 0x1b, 7, 0]);
        let with = |head: &[u8]| {
            let mut m = [0; LONG];
            m[..head.len()].copy_from_slice(head);
            answer(&q, &m)
        };
        assert!(matches!(with(&[0x11, 1, 6, 0x1b, 55]), Answer::Is(p) if p[0] == 55));
        assert_eq!(with(&[0x11, 1, 0xff, 6, 0x1b, 5]), Answer::Refused);
        // Another device, another program, a button, and half a message.
        for other in [&[0x11u8, 2, 6, 0x1b][..], &[0x11, 1, 6, 0x11], &[0x11, 1, 6, 0x00], &[0x10, 1, 6, 0x1b]] {
            assert_eq!(with(other), Answer::NotOurs);
        }
        assert_eq!(answer(&q, &q[..7]), Answer::NotOurs);
    }
    #[test]
    fn batteries_are_understood() {
        assert_eq!(charge(0x1004, &[55, 4, 0]), Some((Charge::Percent(55), false)));
        assert_eq!(charge(0x1004, &[0, 2, 1]), Some((Charge::Step(1), true)));
        assert_eq!(charge(0x1000, &[90, 50, 0]), Some((Charge::Percent(90), false)));
        assert_eq!(charge(0x1000, &[0, 0, 3]), Some((Charge::Percent(100), true)));
        assert_eq!(charge(0x1001, &[0x0f, 0xa0, 0x80]), Some((Charge::Percent(81), true)));
        assert_eq!([3100, 3537, 3671, 3811, 4186, 4300, 2000, 5000].map(percent), [Some(1), Some(1), Some(10), Some(50), Some(100), Some(100), None, None]);
        assert!((3500..4200).all(|v| percent(v) <= percent(v + 1)));
        assert_eq!(charge(0x1f20, &[0x0e, 0x74, 1]), Some((Charge::Step(1), false)));
        for nothing in [(0x1000, &[0, 0, 0][..]), (0x1001, &[0, 0, 0]), (0x1004, &[0, 0, 0]), (0x1004, &[200, 0, 0]), (0x1004, &[5]), (7, &[1, 2, 3])] {
            assert_eq!(charge(nothing.0, nothing.1), None, "{nothing:?}");
        }
    }
}
