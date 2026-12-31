//! How makers with a receiver of their own tell the battery: what to ask, and what the answers mean. Only questions, no
//! changes. Where many share a language it goes by that and not by the model, so what comes out next is understood as well.
use crate::gadgets::{Charge, Kind};

/// Where a device can be asked, as it describes itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Place<'a> {
    pub maker: u16,
    pub product: u16,
    pub page: u16,
    pub usage: u16,
    /// The numbers of the kinds of message it takes.
    pub takes: &'a [u8],
    /// Length of a message to it and of one from it, with the number of its kind in front.
    pub long: (usize, usize),
    /// Length of one of its settings, which some use for questions.
    pub set: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    /// Headsets of HyperX, by Kingston at first and by HP today.
    HyperX,
    /// Cloud II Wireless, in the box of HP or in the longer one of Kingston.
    Cloud(bool),
    /// Mice of HyperX: Pulsefire Haste, Pulsefire Dart and Pulsefire Haste 2.
    Haste,
    Dart,
    Haste2,
    /// The chip of CompX, in mice of Pulsar, ATK, VXE, Kysona, DAREU, Hator and many more.
    CompX,
    /// The same chip where it is asked in one place and answers in another. Some count in tens.
    Beside(bool),
    /// Headsets of MCHOSE: V9, V9 PRO, V9 Turbo, S9, G9 and X9.
    Mchose,
    /// Mice and keyboards of Razer. The number stands for a generation, and only trying tells which.
    Razer(u8),
    Steel(Steel),
    /// Headsets of Corsair: Void and HS70.
    Void,
    /// Everything newer of Corsair.
    Bragi,
    /// The chip of Sinowealth: Glorious Model O, Lamzu Tachi, WLMouse Ying.
    Glorious,
    Vaxee,
    /// Keyboards with the receiver of SONiX: AJAZZ, AULA, EPOMAKER, NuPhy and more.
    Sonix,
    /// Keyboards of MonsGeek.
    Royuan,
    /// Controllers of the PlayStation 5 and 4, on the air or not. They tell without being asked.
    DualSense(bool),
    DualShock(bool),
}
/// SteelSeries changes its language with every line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steel {
    Arctis1,
    Arctis7,
    Arctis7Plus,
    Arctis9,
    Nova3,
    Nova5,
    Nova7,
    NovaPro,
    /// Aerox and Prime, with the question for the receiver or for the cable.
    Mouse(u8),
}

/// How a question gets there and the answer back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As a message.
    Written,
    /// As a message, the way Windows sends a setting, which is all that some listen to.
    Set,
    /// As a setting that is read again.
    Feature,
    /// As a setting, and the answer comes in the place beside it.
    Beside,
    /// There is no question.
    Listen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Something else, or damaged on the way.
    Nothing,
    /// The receiver is there, and the thing itself is off or asleep.
    Away,
    Here,
    Plugged(bool),
    Full(u8, Option<bool>),
}

/// Keyboards that answer the question of SONiX. Others would take it for something else.
#[rustfmt::skip]
const SONIX: &[(u16, u16)] = &[
    (0x05ac, 0x024f), (0x0c45, 0xfdfd), (0x0c45, 0xfefe), (0x0db0, 0x0ca0), (0x0db0, 0x8a8f), (0x19f5, 0x3245),
    (0x19f5, 0x32f5), (0x342d, 0xe407), (0x342d, 0xe411), (0x342d, 0xe471), (0x342d, 0xe479), (0x342d, 0xe485),
    (0x342d, 0xe487), (0x342d, 0xe489), (0x342d, 0xe49f), (0x342d, 0xe4bc), (0x342d, 0xe4c2), (0x342d, 0xe4c5),
    (0x342d, 0xe51a), (0x342d, 0xe537), (0x342d, 0xea80), (0x362d, 0xd028), (0x362d, 0xd030), (0x362d, 0xd101),
    (0x362d, 0xd107), (0x36b0, 0x2003), (0x36b0, 0x3005), (0x36b0, 0x3035), (0x36b0, 0x30bd), (0x36b0, 0x3122),
    (0x373b, 0x1053), (0x373b, 0x111f), (0x373b, 0x1151), (0x373b, 0x1193), (0x373b, 0x11ff), (0x388d, 0x0002),
    (0x388d, 0x0003), (0x55d4, 0x0664), (0x6d66, 0x8572), (0x6d66, 0x8888), (0xfffe, 0x003d), (0xfffe, 0x0047),
];

pub fn tongue(p: &Place) -> Option<Tongue> {
    let own = p.page >= 0xff00;
    let id = (p.maker, p.product);
    Some(match p.maker {
        0x054c if (p.page, p.usage) == (1, 5) && p.long.1 >= 64 => match p.product {
            0x0ce6 | 0x0df2 => Tongue::DualSense(p.long.1 > 64),
            0x05c4 | 0x09cc => Tongue::DualShock(p.long.1 > 64),
            _ => return None,
        },
        // Its settings live beside the mouse itself, which is not listened to.
        0x1532 if p.set == 91 => Tongue::Razer(RAZERS[0]),
        _ if !own => return None,
        0x0951 | 0x03f0 if p.takes.contains(&0x66) && p.long.0 == 62 && p.long.1 >= 5 => Tongue::HyperX,
        0x03f0 if matches!(p.product, 0x0696 | 0x018b) && p.page == 0xff90 && p.long.0 == 52 && p.long.1 >= 8 => Tongue::Cloud(false),
        0x0951 if p.product == 0x1718 && p.page == 0xff13 && p.long.0 == 62 && p.long.1 >= 8 => Tongue::Cloud(true),
        0x03f0 if matches!(p.product, 0x028e | 0x048e) && p.page == 0xff00 && p.long == (65, 65) => Tongue::Haste,
        0x0951 if p.product == 0x16e1 && p.page == 0xff00 && p.long == (65, 65) => Tongue::Dart,
        0x03f0 if matches!(p.product, 0x0ab5 | 0x0f98 | 0x0d97) && p.page == 0xff00 && p.long.0 >= 64 && p.long.1 >= 8 => Tongue::Haste2,
        0x291d | 0x3837 if matches!(p.page, 0xff90 | 0xff82) && p.long.0 >= 3 && p.long.1 >= 4 => Tongue::Mchose,
        0x1038 if p.long.0 >= 3 && p.long.1 >= 3 => Tongue::Steel(steel(p.product)?),
        0x1b1c if p.page == 0xffc5 && p.takes.contains(&0xc9) && p.long.1 >= 5 => Tongue::Void,
        0x1b1c if (p.page, p.usage) == (0xff42, 1) && p.long.0 >= 64 && p.long.1 >= 64 => Tongue::Bragi,
        0x3057 if matches!(p.product, 0x1002 | 0x2002 | 0x1011) && (p.page, p.usage, p.set) == (0xff05, 1, 64) => Tongue::Vaxee,
        _ if matches!(id, (0x258a, 0x2022) | (0x37b0, 0x000c) | (0x36a7, 0xa874)) && p.set == 65 => Tongue::Glorious,
        _ if id == (0x3151, 0x4011) && (p.page, p.usage, p.set) == (0xffff, 2, 65) => Tongue::Royuan,
        _ if (p.page, p.usage, p.long) == (0xff60, 0x61, (33, 33)) && SONIX.contains(&id) => Tongue::Sonix,
        _ if p.takes.contains(&8) && p.long == (17, 17) && (matches!(p.maker, 0x3554 | 0x373b) || (p.page, p.usage) == (0xff02, 2)) => Tongue::CompX,
        _ if (p.page, p.usage, p.set) == (0xff02, 2, 17) => match id {
            (0x25a7, 0xfa07..=0xfa09) => Tongue::Beside(true),
            (0x260d, 0x1074 | 0x1090 | 0x1125) | (0x14a5, 0xc009) => Tongue::Beside(false),
            _ => return None,
        },
        _ => return None,
    })
}
fn steel(product: u16) -> Option<Steel> {
    Some(match product {
        0x12b3 | 0x12b6 | 0x12d5 | 0x12d7 => Steel::Arctis1,
        0x1260 | 0x12ad | 0x1252 => Steel::Arctis7,
        0x220e | 0x2212 | 0x2216 | 0x2236 => Steel::Arctis7Plus,
        0x12c2 => Steel::Arctis9,
        0x2269 | 0x226d => Steel::Nova3,
        // The newest Nova 7 answers like a Nova 5.
        0x2232 | 0x2253 | 0x22a1 => Steel::Nova5,
        0x2202 | 0x2206 | 0x220a | 0x223a | 0x227a => Steel::Nova7,
        0x12e0 | 0x12e5 | 0x225d => Steel::NovaPro,
        0x1838 | 0x1852 | 0x1858 | 0x1842 | 0x1848 | 0x1878 => Steel::Mouse(0xd2),
        0x183a | 0x1854 | 0x185a | 0x1840 | 0x184a | 0x187a => Steel::Mouse(0x92),
        _ => return None,
    })
}
/// The generations of Razer, newest first.
const RAZERS: [u8; 3] = [0x1f, 0x3f, 0xff];

impl Tongue {
    /// What it could be instead, itself first.
    pub fn tries(self) -> Vec<Tongue> {
        match self {
            Tongue::Razer(_) => RAZERS.map(Tongue::Razer).into(),
            t => vec![t],
        }
    }
    /// Some say who they are only in their name.
    pub fn kind(self, name: &str) -> Kind {
        let name = name.to_lowercase();
        let has = |all: &[&str]| all.iter().any(|w| name.contains(w));
        match self {
            Tongue::HyperX | Tongue::Cloud(_) | Tongue::Mchose | Tongue::Void => Kind::Headphones,
            Tongue::Steel(Steel::Mouse(_)) => Kind::Mouse,
            Tongue::Steel(_) => Kind::Headphones,
            Tongue::DualSense(_) | Tongue::DualShock(_) => Kind::Pad,
            Tongue::Sonix | Tongue::Royuan => Kind::Keyboard,
            _ if has(&["keyboard", "blackwidow", "deathstalker", "huntsman", "ornata", "k57", "k63", "k70", "k100"]) => Kind::Keyboard,
            _ if has(&["headset", "hs80", "virtuoso", "void", "blackshark", "barracuda", "kraken"]) => Kind::Headphones,
            _ => Kind::Mouse,
        }
    }
    pub fn ways(self) -> &'static [Way] {
        match self {
            Tongue::HyperX | Tongue::CompX => &[Way::Set],
            Tongue::Razer(_) | Tongue::Glorious | Tongue::Vaxee | Tongue::Royuan => &[Way::Feature],
            Tongue::Beside(_) => &[Way::Beside],
            Tongue::DualSense(_) | Tongue::DualShock(_) => &[Way::Listen],
            _ => &[Way::Written, Way::Set],
        }
    }
    /// Whether a 0 has to go in front of a question where its first byte is not the number of a kind of message.
    pub fn bare(self) -> bool {
        matches!(self, Tongue::Haste | Tongue::Dart | Tongue::Haste2 | Tongue::Steel(_) | Tongue::Bragi | Tongue::Sonix)
    }
    /// It has several places that look alike, and one answer is enough.
    pub fn once(self) -> bool {
        matches!(self, Tongue::Razer(_) | Tongue::Steel(_) | Tongue::Bragi | Tongue::Glorious)
    }
    /// It says so when it is switched off. The others are only asleep.
    pub fn switched_off(self) -> bool {
        match self {
            Tongue::Steel(s) => !matches!(s, Steel::Mouse(_)),
            t => matches!(t, Tongue::HyperX | Tongue::Cloud(_) | Tongue::Void),
        }
    }
    /// In this order: is it there, is it being charged, how full is it.
    pub fn questions(self) -> Vec<Vec<u8>> {
        match self {
            Tongue::HyperX => [0x82, 0x8a, 0x89].map(|what| padded(&[0x66, what], 62)).into(),
            Tongue::Cloud(false) => [3, 2].map(|what| vec![0x06, 0xff, 0xbb, what]).into(),
            Tongue::Cloud(true) => [3, 2].map(|what| vec![0x06, 0, 2, 0, 0x9a, 0, 0, 0x68, 0x4a, 0x8e, 0x0a, 0, 0, 0, 0xbb, what]).into(),
            Tongue::Haste | Tongue::Dart => vec![vec![0x51]],
            Tongue::Haste2 => vec![vec![0x52, 1], vec![0x50, 2]],
            Tongue::CompX => [3, 4].map(compx).into(),
            Tongue::Beside(_) => vec![compx(4)],
            Tongue::Mchose => vec![vec![0x55, 0x65, 1]],
            Tongue::Razer(who) => [0x84, 0x80]
                .map(|what| {
                    let mut m = padded(&[0, 0, who, 0, 0, 0, 2, 7, what], 91);
                    m[89] = razer(&m);
                    m
                })
                .into(),
            Tongue::Steel(s) => match s {
                Steel::Arctis1 => vec![vec![0x06, 0x12]],
                Steel::Arctis7 => vec![vec![0x06, 0x14], vec![0x06, 0x18]],
                Steel::Arctis9 => vec![vec![0, 0x20]],
                Steel::NovaPro => vec![vec![0x06, 0xb0]],
                Steel::Mouse(what) => vec![vec![what]],
                Steel::Arctis7Plus | Steel::Nova3 | Steel::Nova5 | Steel::Nova7 => vec![vec![0xb0]],
            },
            Tongue::Void => vec![vec![0xc9, 0x64]],
            // The receiver, whether something is there, and then the first thing behind it.
            Tongue::Bragi => [[8, 2, 0x36, 0], [9, 2, 0x10, 0], [9, 2, 0x0f, 0]].map(Vec::from).into(),
            Tongue::Glorious => vec![padded(&[0, 0, 0, 2, 2, 0, 0x83], 65)],
            Tongue::Vaxee => [0x10, 0x0b].map(|what| padded(&[0x0e, 0xa5, what, 1, 1], 64)).into(),
            Tongue::Sonix => {
                let mut m = padded(&[0x20, 1], 32);
                m[31] = 0x21;
                vec![m]
            }
            Tongue::Royuan => vec![padded(&[0, 0xf7, 0, 0, 0, 0, 0, 0, 8], 65)],
            Tongue::DualSense(_) | Tongue::DualShock(_) => vec![vec![]],
        }
    }
    /// Whether question `n` may stay without an answer.
    fn optional(self, n: usize) -> bool {
        match self {
            Tongue::HyperX => n == 1,
            Tongue::Bragi => n < 2,
            Tongue::Cloud(_) | Tongue::Haste2 | Tongue::CompX | Tongue::Vaxee | Tongue::Razer(_) | Tongue::Steel(Steel::Arctis7) => n == 0,
            _ => false,
        }
    }
    /// What was said to question `n`.
    pub fn hear(self, n: usize, m: &[u8]) -> Said {
        self.told(n, m).unwrap_or(Said::Nothing)
    }
    fn told(self, n: usize, m: &[u8]) -> Option<Said> {
        let at = |i: usize| m.get(i).copied();
        let starts = |with: &[u8]| m.starts_with(with);
        // Nothing at all is how most of them say that they do not know.
        let full = |p: u8, plugged: Option<bool>| (1..=100).contains(&p).then_some(Said::Full(p, plugged));
        match self {
            Tongue::HyperX if starts(&[0x66]) => match (n, at(1)?) {
                (0, 0x82 | 0x0b) if at(2)? == 1 => Some(Said::Here),
                (0, 0x82 | 0x0b) => Some(Said::Away),
                (1, 0x8a | 0x0c) => Some(Said::Plugged(at(2)? == 1)),
                // It does not know yet when both are 0.
                (2, 0x89 | 0x0d) if (at(2)?, at(3)?) != (0, 0) && at(4)? <= 100 => Some(Said::Full(at(4)?, None)),
                _ => None,
            },
            Tongue::Cloud(_) if at(2)? == 0xbb => match (n, at(3)?) {
                (0, 3) => Some(Said::Plugged(at(4)? == 1)),
                (1, 2) => full(at(7)?, None),
                _ => None,
            },
            Tongue::Haste if starts(&[0x51]) && at(5)? <= 2 => full(at(4)?, Some(at(5)? != 0)),
            // Now and then it says something else that looks alike.
            Tongue::Dart if starts(&[0x51, 0, 0, 3]) => full(at(4)?, Some(at(5)? == 1)),
            Tongue::Haste2 if n == 0 && starts(&[0x53, 1]) => Some(if at(2)? == 0 { Said::Away } else { Said::Here }),
            Tongue::Haste2 if n == 1 && starts(&[0x51, 2]) => full(at(2)?, Some(matches!(at(3)?, 1 | 2))),
            Tongue::CompX if m.len() == 17 && m[0] == 8 && m[16] == check(&m[..16]) => match (n, m[1], m[6]) {
                (0, 3, 1) => Some(Said::Here),
                (0, 3, 0) => Some(Said::Away),
                (1, 4, p @ 0..=100) => Some(Said::Full(p, Some(m[7] == 1))),
                _ => None,
            },
            Tongue::Beside(tens) if m.len() == 17 && m[..3] == [9, 4, 0] && m[16] == check(&m[..16]) => full(if tens { m[6].checked_mul(10)? } else { m[6] }, Some(m[7] != 0)),
            Tongue::Mchose if starts(&[0x55, 0x65]) => match (at(2)?, at(3)?) {
                (_, 26) => Some(Said::Away),
                (p @ 0..=100, 0 | 2) => Some(Said::Full(p, Some(false))),
                (p @ 0..=100, 3 | 4) => Some(Said::Full(p, Some(true))),
                _ => None,
            },
            Tongue::Razer(who) if m.len() == 91 && m[2] == who && m[7] == 7 && m[8] == [0x84, 0x80][n.min(1)] => match (m[1], n) {
                (4, _) => Some(Said::Away),
                (2, 0) => Some(Said::Plugged(m[10] == 1)),
                (2, _) => full((m[10] as u16 * 100).div_ceil(255) as u8, None),
                _ => None,
            },
            Tongue::Steel(s) => steel_told(s, n, m),
            // 177 is there; the others are different ways to be looking for it.
            Tongue::Void if starts(&[0x64]) => match (at(3)?, at(4)?) {
                (177, 1..=5) => full((at(2)? & 0x7f).min(100), Some(at(4)? >= 4)),
                (38 | 49 | 51 | 52, _) => Some(Said::Away),
                _ => None,
            },
            // Who answers, the same question, and that nothing went wrong.
            Tongue::Bragi if m.starts_with(&[(n > 0) as u8, 2, 0]) => match n {
                0 => Some(if at(3)? & 2 != 0 { Said::Here } else { Said::Away }),
                1 => matches!(at(3)?, 1..=3).then_some(Said::Plugged(at(3)? != 2)),
                _ => {
                    let tenths = u16::from_le_bytes([at(3)?, at(4)?]);
                    (tenths <= 1000).then_some(())?;
                    full((tenths / 10) as u8, None)
                }
            },
            Tongue::Glorious if at(6)? == 0x83 => match at(1)? {
                0xa4 => Some(Said::Away),
                0xa1 | 0xa2 => full(at(8)?, Some(at(7)? != 0)),
                _ => None,
            },
            Tongue::Vaxee if starts(&[0x0e, 0xa5, [0x10, 0x0b][n.min(1)]]) && at(4)? == 1 => match n {
                0 => Some(Said::Plugged(at(5)? != 0)),
                _ => full(at(5)?.checked_mul(5)?, None),
            },
            Tongue::Sonix if starts(&[0x20, 1, 0]) => full(at(3)?, Some(false)),
            // It says that it is being charged when it is not.
            Tongue::Royuan if at(0)? == 0 && at(1)? != 0 => full(at(2)?, Some(false)),
            Tongue::DualSense(air) => {
                let b = if air { starts(&[0x31]).then(|| at(54))? } else { starts(&[1]).then(|| at(53))? }?;
                let level = ((b & 15) * 10 + 5).min(100);
                match b >> 4 {
                    0 => Some(Said::Full(level, Some(false))),
                    1 => Some(Said::Full(level, Some(true))),
                    2 => Some(Said::Full(100, Some(true))),
                    _ => None,
                }
            }
            Tongue::DualShock(air) => {
                let b = if air { starts(&[0x11]).then(|| at(32))? } else { starts(&[1]).then(|| at(30))? }?;
                (b & 15 <= 11).then_some(Said::Full(((b & 15) * 10 + 5).min(100), Some(b & 16 != 0)))
            }
            _ => None,
        }
    }
}

fn steel_told(s: Steel, n: usize, m: &[u8]) -> Option<Said> {
    let at = |i: usize| m.get(i).copied();
    let full = |p: u8, plugged: bool| (1..=100).contains(&p).then_some(Said::Full(p, Some(plugged)));
    // 0 is nearly empty here, and still says that somebody is there.
    let of = |level: u8, most: u8, plugged: bool| (level <= most).then(|| Said::Full((level as u16 * 100 / most as u16).max(5) as u8, Some(plugged)));
    match (s, at(0)?, at(1)?) {
        (Steel::Arctis1, 0x06, 0x12) if at(2)? == 1 => Some(Said::Away),
        (Steel::Arctis1, 0x06, 0x12) => full(at(3)?, false),
        (Steel::Arctis7, 0x06, 0x14) if n == 0 => Some(if at(2)? == 3 { Said::Here } else { Said::Away }),
        (Steel::Arctis7, 0x06, 0x18) if n == 1 => full(at(2)?, false),
        (Steel::Arctis9, 0xaa, 1) => match at(3)? {
            v @ 0x64..=0x9a => of(v - 0x64, 0x9a - 0x64, at(4)? == 1),
            _ => Some(Said::Away),
        },
        (Steel::Arctis7Plus, 0xb0, 1) => Some(Said::Away),
        (Steel::Arctis7Plus, 0xb0, _) => of(at(2)?, 4, at(3)? == 1),
        (Steel::Nova3 | Steel::Nova5, 0xb0, 2) => Some(Said::Away),
        (Steel::Nova3, 0xb0, _) => full(at(3)?, false),
        (Steel::Nova5, 0xb0, _) => full(at(3)?, at(4)? == 1),
        (Steel::Nova7, 0xb0, _) if at(3)? == 0 => Some(Said::Away),
        (Steel::Nova7, 0xb0, _) => of(at(2)?, 4, at(3)? == 1),
        (Steel::NovaPro, 0x06, 0xb0) => match at(15)? {
            1 => Some(Said::Away),
            state @ (2 | 8) => of(at(6)?, 8, state == 2),
            _ => None,
        },
        // Steps of 5, and the highest bit while it is being charged.
        (Steel::Mouse(what), first, v) if first == what => full((v & 0x7f).checked_sub(1)?.checked_mul(5)?, v & 0x80 != 0),
        _ => None,
    }
}

fn padded(m: &[u8], long: usize) -> Vec<u8> {
    let mut m = m.to_vec();
    m.resize(long, 0);
    m
}
fn compx(what: u8) -> Vec<u8> {
    let mut m = padded(&[8, what], 17);
    m[16] = check(&m[..16]);
    m
}
/// The last byte makes all of them add up to 0x55.
fn check(m: &[u8]) -> u8 {
    m.iter().fold(0x55, |a, b| a.wrapping_sub(*b))
}
/// What Razer puts at the end, with the 0 in front of a message not counted.
fn razer(m: &[u8]) -> u8 {
    m[3..89].iter().fold(0, |a, b| a ^ b)
}

/// Ask everything there is to ask with `ask`, which sends a question and hands over each message until one is an answer.
/// `Some(None)` when it is off, `None` when it does not answer.
pub fn battery(t: Tongue, mut ask: impl FnMut(&[u8], &dyn Fn(&[u8]) -> Said) -> Said) -> Option<Option<(Charge, bool)>> {
    let mut plugged = false;
    for (n, q) in t.questions().iter().enumerate() {
        match ask(q, &|m| t.hear(n, m)) {
            Said::Away => return Some(None),
            Said::Plugged(p) => plugged = p,
            Said::Full(p, also) => return Some(Some((Charge::Percent(p), also.unwrap_or(plugged)))),
            Said::Here => {}
            Said::Nothing if t.optional(n) => {}
            Said::Nothing => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(head: &[u8]) -> Vec<u8> {
        let mut m = padded(head, 17);
        m[16] = check(&m[..16]);
        m
    }

    fn at(maker: u16, product: u16, page: u16, usage: u16, takes: &[u8], long: (usize, usize)) -> Option<Tongue> {
        tongue(&Place { maker, product, page, usage, takes, long, set: 0 })
    }
    fn set(maker: u16, product: u16, page: u16, usage: u16, set: usize) -> Option<Tongue> {
        tongue(&Place { maker, product, page, usage, set, ..Default::default() })
    }

    #[test]
    fn makers_are_told_apart() {
        assert_eq!(at(0x03f0, 1, 0xff00, 1, &[0x66], (62, 62)), Some(Tongue::HyperX));
        assert_eq!(at(0x3554, 1, 0xff00, 1, &[8], (17, 17)), Some(Tongue::CompX));
        assert_eq!(at(0x291d, 1, 0xff90, 1, &[0x55], (64, 64)), Some(Tongue::Mchose));
        assert_eq!(at(0x291d, 1, 0xff90, 1, &[], (64, 64)), Some(Tongue::Mchose), "some do not say what they take");
        assert_eq!(at(0x3837, 1, 0xff07, 1, &[0x55], (64, 64)), None, "the V9 Pro 2 speaks another way");
        // A printer of HP, another kind of message, another length, another maker.
        for (m, t, l) in [(0x03f0, 1, (62, 62)), (0x3554, 9, (17, 17)), (0x373b, 8, (65, 65)), (0x046d, 8, (17, 17))] {
            assert_eq!(at(m, 1, 0xff00, 1, &[t], l), None);
        }
        // Whoever built the chip of CompX in, but only where that chip has its own place.
        assert_eq!(at(0x3662, 0x2012, 0xff02, 2, &[8], (17, 17)), Some(Tongue::CompX));
        assert_eq!(at(0x3662, 0x2012, 0xff02, 1, &[8], (17, 17)), None);
        assert_eq!(at(0x342d, 0xe479, 0xff60, 0x61, &[0], (33, 33)), Some(Tongue::Sonix));
        assert_eq!(at(0x1234, 0xe479, 0xff60, 0x61, &[0], (33, 33)), None, "another keyboard");
        assert_eq!(at(0x1038, 0x2202, 0xffc0, 1, &[0], (65, 65)), Some(Tongue::Steel(Steel::Nova7)));
        assert_eq!(at(0x1038, 0x1280, 0xffc0, 1, &[0], (65, 65)), None, "on a cable, without a battery");
        assert_eq!(at(0x054c, 0x0ce6, 1, 5, &[2], (48, 64)), Some(Tongue::DualSense(false)));
        assert_eq!(at(0x054c, 0x09cc, 1, 5, &[2], (547, 547)), Some(Tongue::DualShock(true)));
        assert_eq!(set(0x1532, 1, 1, 2, 91), Some(Tongue::Razer(0x1f)));
        assert_eq!(set(0x1532, 1, 1, 2, 0), None);
        assert_eq!(set(0x25a7, 0xfa07, 0xff02, 2, 17), Some(Tongue::Beside(true)));
        assert_eq!(set(0x25a7, 0xfa7b, 0xff02, 2, 17), None, "counts another way");
        assert_eq!(set(0x258a, 0x2022, 0xffff, 1, 65), Some(Tongue::Glorious));
        assert_eq!(set(0x258a, 0x0049, 0xffff, 1, 65), None);
    }
    /// Every language with one good conversation, and its answers to noise.
    #[test]
    fn everybody_is_understood() {
        fn talk(t: Tongue, all: &[&[u8]]) -> Option<Option<(Charge, bool)>> {
            let long = if matches!(t, Tongue::Razer(_)) { 91 } else { 64 };
            let all: Vec<_> = all.iter().map(|m| if m.len() == 17 { m.to_vec() } else { padded(m, long) }).collect();
            battery(t, |_, hear| all.iter().map(|m| hear(m)).find(|s| *s != Said::Nothing).unwrap_or(Said::Nothing))
        }
        let is = |p, plugged| Some(Some((Charge::Percent(p), plugged)));
        let steel = Tongue::Steel;
        let r = Tongue::Razer(0x1f);
        assert_eq!(talk(r, &[&[0, 2, 0x1f, 0, 0, 0, 2, 7, 0x84, 0, 1], &[0, 2, 0x1f, 0, 0, 0, 2, 7, 0x80, 0, 255]]), is(100, true));
        assert_eq!(talk(r, &[&[0, 2, 0x1f, 0, 0, 0, 2, 7, 0x80, 0, 127]]), is(50, false));
        assert_eq!(talk(r, &[&[0, 4, 0x1f, 0, 0, 0, 2, 7, 0x84]]), Some(None), "asleep");
        // Not done yet, not known, on a cable for good, and an answer to another program.
        for other in [[0, 1, 0x1f, 7, 0x80, 90], [0, 5, 0x1f, 7, 0x80, 90], [0, 2, 0x1f, 7, 0x80, 0], [0, 2, 0x3f, 7, 0x80, 90], [0, 2, 0x1f, 3, 0x80, 90]] {
            let [a, b, c, d, e, f] = other;
            assert_eq!(talk(r, &[&[a, b, c, 0, 0, 0, 2, d, e, 0, f]]), None);
        }
        assert_eq!(talk(steel(Steel::Arctis1), &[&[6, 0x12, 3, 80]]), is(80, false));
        assert_eq!(talk(steel(Steel::Arctis1), &[&[6, 0x12, 1, 80]]), Some(None));
        assert_eq!(talk(steel(Steel::Arctis7), &[&[6, 0x14, 3], &[6, 0x18, 66]]), is(66, false));
        assert_eq!(talk(steel(Steel::Arctis7), &[&[6, 0x18, 66]]), is(66, false));
        assert_eq!(talk(steel(Steel::Arctis7Plus), &[&[0xb0, 3, 3, 1]]), is(75, true));
        assert_eq!(talk(steel(Steel::Arctis9), &[&[0xaa, 1, 0, 0x7f, 0]]), is(50, false));
        assert_eq!(talk(steel(Steel::Nova3), &[&[0xb0, 3, 0, 44]]), is(44, false));
        assert_eq!(talk(steel(Steel::Nova5), &[&[0xb0, 3, 0, 73, 1]]), is(73, true));
        assert_eq!(talk(steel(Steel::Nova7), &[&[0xb0, 0, 2, 3]]), is(50, false));
        assert_eq!(talk(steel(Steel::Nova7), &[&[0xb0, 0, 2, 0]]), Some(None));
        assert_eq!(talk(steel(Steel::NovaPro), &[&[6, 0xb0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 8]]), is(50, false));
        assert_eq!(talk(steel(Steel::Mouse(0xd2)), &[&[0xd2, 0x80 | 15]]), is(70, true));
        assert_eq!(talk(steel(Steel::Mouse(0xd2)), &[&[0xd2, 0xff]]), None);
        assert_eq!(talk(Tongue::Void, &[&[0x64, 0, 0x80 | 60, 177, 1]]), is(60, false));
        assert_eq!(talk(Tongue::Void, &[&[0x64, 0, 0, 51, 0]]), Some(None));
        assert_eq!(talk(Tongue::Bragi, &[&[0, 2, 0, 2], &[1, 2, 0, 0x52, 3]]), is(85, false));
        assert_eq!(talk(Tongue::Bragi, &[&[0, 2, 0, 0]]), Some(None));
        // The two answers look alike, and the first one must not become the level.
        assert_eq!(talk(Tongue::Bragi, &[&[1, 2, 0, 1]]), None);
        assert_eq!(talk(Tongue::Cloud(false), &[&[11, 0, 0xbb, 3, 1], &[11, 0, 0xbb, 2, 0, 0, 0, 90]]), is(90, true));
        assert_eq!(talk(Tongue::Haste, &[&[0x51, 0, 0, 0, 90, 2]]), is(90, true));
        assert_eq!(talk(Tongue::Dart, &[&[0x51, 0, 0, 3, 69, 0]]), is(69, false));
        assert_eq!(talk(Tongue::Dart, &[&[0x51, 0, 2, 0xec, 5, 0]]), None);
        assert_eq!(talk(Tongue::Haste2, &[&[0x53, 1, 1], &[0x51, 2, 40, 0]]), is(40, false));
        assert_eq!(talk(Tongue::Haste2, &[&[0x53, 1, 0]]), Some(None));
        // As one was heard: 80%.
        let areson = [9, 4, 0, 0, 0, 2, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x3e];
        assert_eq!(talk(Tongue::Beside(true), &[&areson]), is(80, false));
        assert_eq!(talk(Tongue::CompX, &[&[8, 4, 0, 0, 0, 2, 0x28, 0, 0x0e, 0xce, 0, 0, 0, 0, 0, 0, 0x43]]), is(40, false));
        assert_eq!(talk(Tongue::Glorious, &[&[0, 0xa1, 0, 2, 2, 0, 0x83, 0, 77]]), is(77, false));
        assert_eq!(talk(Tongue::Glorious, &[&[0, 0xa4, 0, 2, 2, 0, 0x83]]), Some(None));
        assert_eq!(talk(Tongue::Vaxee, &[&[14, 0xa5, 0x10, 1, 1, 1], &[14, 0xa5, 0x0b, 1, 1, 14]]), is(70, true));
        assert_eq!(talk(Tongue::Sonix, &[&[0x20, 1, 0, 55]]), is(55, false));
        assert_eq!(talk(Tongue::Royuan, &[&[0, 0x34, 0x34, 0, 1, 1, 1]]), is(52, false));
        let pad = |first, place: usize, b| {
            let mut m = vec![0; 64];
            (m[0], m[place]) = (first, b);
            m
        };
        assert_eq!(talk(Tongue::DualSense(false), &[&pad(1, 53, 0x18)]), is(85, true));
        assert_eq!(talk(Tongue::DualSense(true), &[&pad(0x31, 54, 0x04)]), is(45, false));
        assert_eq!(talk(Tongue::DualSense(true), &[&pad(1, 53, 0x04)]), None, "the short message has no battery in it");
        assert_eq!(talk(Tongue::DualShock(false), &[&pad(1, 30, 0x1b)]), is(100, true));
        // Nobody makes a battery out of silence, or of its own question.
        for t in [r, Tongue::Void, Tongue::Bragi, Tongue::Cloud(true), Tongue::Haste, Tongue::Glorious, Tongue::Vaxee, Tongue::Sonix, Tongue::Royuan, Tongue::Beside(false)] {
            assert_eq!(talk(t, &[&[]]), None, "{t:?}");
            let q = t.questions();
            assert_eq!(talk(t, &q.iter().map(|q| &q[..]).collect::<Vec<_>>()), None, "{t:?}");
        }
    }
    #[test]
    fn names_tell_the_kind() {
        let r = Tongue::Razer(0x1f);
        assert_eq!([r.kind("Razer Viper V3 Pro"), r.kind("Razer BlackWidow V4"), Tongue::Bragi.kind("CORSAIR HS80 RGB Wireless")], [Kind::Mouse, Kind::Keyboard, Kind::Headphones]);
    }
    #[test]
    fn questions_only_ask() {
        let q = Tongue::CompX.questions();
        assert_eq!((q[0][..3].to_vec(), q[0][16], q[1][16]), (vec![8, 3, 0], 0x4a, 0x49));
        let q = Tongue::HyperX.questions();
        assert!(q.iter().all(|m| m.len() == 62 && m[0] == 0x66 && m[1] >= 0x80 && m[2..].iter().all(|b| *b == 0)));
    }
    #[test]
    fn headsets_of_mchose() {
        let say = |m: &[u8]| battery(Tongue::Mchose, |_, hear| hear(m));
        assert_eq!(say(&[0x55, 0x65, 20, 2, 0]), Some(Some((Charge::Percent(20), false))));
        assert_eq!(say(&[0x55, 0x65, 20, 0]), Some(Some((Charge::Percent(20), false))));
        assert_eq!(say(&[0x55, 0x65, 80, 3]), Some(Some((Charge::Percent(80), true))));
        assert_eq!(say(&[0x55, 0x65, 0, 26]), Some(None));
        for other in [&[0x55, 0x65, 101, 2][..], &[0x55, 0x65, 50, 9], &[0x55, 0x64, 50, 2], &[0x55, 0x65, 50]] {
            assert_eq!(say(other), None);
        }
    }
    #[test]
    fn answers_are_understood() {
        let say = |t: Tongue, all: &[Vec<u8>]| battery(t, |_, hear| all.iter().map(|m| hear(m)).find(|s| *s != Said::Nothing).unwrap_or(Said::Nothing));
        let h = |a: &[u8]| padded(a, 62);
        let hyperx = [h(&[0x66, 0x0b, 1]), h(&[0x66, 0x8a, 1]), h(&[0x66, 0x0d, 1, 0, 64])];
        assert_eq!(say(Tongue::HyperX, &hyperx), Some(Some((Charge::Percent(64), true))));
        assert_eq!(say(Tongue::HyperX, &[hyperx[0].clone(), hyperx[2].clone()]), Some(Some((Charge::Percent(64), false))));
        assert_eq!(say(Tongue::HyperX, &[h(&[0x66, 0x82, 0])]), Some(None));
        assert_eq!(say(Tongue::HyperX, &[hyperx[0].clone(), h(&[0x66, 0x89, 0, 0, 64])]), None);
        let on = reply(&[8, 3, 0, 0, 0, 0, 1]);
        assert_eq!(say(Tongue::CompX, &[on.clone(), reply(&[8, 4, 0, 0, 0, 0, 87, 1, 0x0f, 0xa0])]), Some(Some((Charge::Percent(87), true))));
        assert_eq!(say(Tongue::CompX, &[reply(&[8, 3])]), Some(None));
        // Damaged, too much, and nobody there.
        let mut bad = reply(&[8, 4, 0, 0, 0, 0, 87]);
        bad[6] = 88;
        assert_eq!(say(Tongue::CompX, &[on.clone(), bad]), None);
        assert_eq!(say(Tongue::CompX, &[on, reply(&[8, 4, 0, 0, 0, 0, 200])]), None);
        assert_eq!(say(Tongue::HyperX, &[]), None);
    }
}
