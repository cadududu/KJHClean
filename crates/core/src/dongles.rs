//! How makers with a receiver of their own tell the battery: what to ask, and what the answers mean. Only questions, no
//! changes. It goes by the language and not by the model, so what a maker brings out next is understood as well.
use crate::gadgets::{Charge, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    /// Headsets of HyperX, by Kingston at first and by HP today.
    HyperX,
    /// The chip of CompX, in mice of Pulsar, ATK, VXE, Kysona and many more.
    CompX,
    /// Headsets of MCHOSE: V9, V9 PRO, V9 Turbo, S9, G9 and X9.
    Mchose,
}
/// Kingston, HP, CompX, ATK, MCHOSE twice.
pub const MAKERS: [u16; 6] = [0x0951, 0x03f0, 0x3554, 0x373b, 0x291d, 0x3837];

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

/// `takes` are the kinds of message a place understands, `long` the length of one to it and of one from it.
pub fn tongue(maker: u16, page: u16, takes: &[u8], long: (usize, usize)) -> Option<Tongue> {
    match maker {
        0x0951 | 0x03f0 if takes.contains(&0x66) && long.0 == 62 && long.1 >= 5 => Some(Tongue::HyperX),
        0x3554 | 0x373b if takes.contains(&8) && long == (17, 17) => Some(Tongue::CompX),
        0x291d | 0x3837 if matches!(page, 0xff90 | 0xff82) && long.0 >= 3 && long.1 >= 4 => Some(Tongue::Mchose),
        _ => None,
    }
}

impl Tongue {
    pub fn kind(self) -> Kind {
        match self {
            Tongue::HyperX | Tongue::Mchose => Kind::Headphones,
            Tongue::CompX => Kind::Mouse,
        }
    }
    /// In this order: is it there, is it being charged, how full is it.
    pub fn questions(self) -> Vec<Vec<u8>> {
        match self {
            Tongue::HyperX => [0x82, 0x8a, 0x89].map(|what| padded(&[0x66, what], 62)).into(),
            Tongue::CompX => [3, 4]
                .map(|what| {
                    let mut m = padded(&[8, what], 17);
                    m[16] = check(&m[..16]);
                    m
                })
                .into(),
            Tongue::Mchose => vec![vec![0x55, 0x65, 1]],
        }
    }
    /// What was said to question `n`.
    pub fn hear(self, n: usize, m: &[u8]) -> Said {
        match self {
            Tongue::HyperX if m.len() >= 5 && m[0] == 0x66 => match (n, m[1]) {
                (0, 0x82 | 0x0b) if m[2] == 1 => Said::Here,
                (0, 0x82 | 0x0b) => Said::Away,
                (1, 0x8a | 0x0c) => Said::Plugged(m[2] == 1),
                // It does not know yet when both are 0.
                (2, 0x89 | 0x0d) if (m[2], m[3]) != (0, 0) && m[4] <= 100 => Said::Full(m[4], None),
                _ => Said::Nothing,
            },
            Tongue::CompX if m.len() == 17 && m[0] == 8 && m[16] == check(&m[..16]) => match (n, m[1], m[6]) {
                (0, 3, 1) => Said::Here,
                (0, 3, 0) => Said::Away,
                (1, 4, p @ 0..=100) => Said::Full(p, Some(m[7] == 1)),
                _ => Said::Nothing,
            },
            Tongue::Mchose if m.len() >= 4 && m[..2] == [0x55, 0x65] => match (m[2], m[3]) {
                (_, 26) => Said::Away,
                (p @ 0..=100, 0 | 2) => Said::Full(p, Some(false)),
                (p @ 0..=100, 3 | 4) => Said::Full(p, Some(true)),
                _ => Said::Nothing,
            },
            _ => Said::Nothing,
        }
    }
}

fn padded(m: &[u8], long: usize) -> Vec<u8> {
    let mut m = m.to_vec();
    m.resize(long, 0);
    m
}
/// The last byte makes all of them add up to 0x55.
fn check(m: &[u8]) -> u8 {
    m.iter().fold(0x55, |a, b| a.wrapping_sub(*b))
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
            // Whether it is being charged can stay unknown.
            Said::Here => {}
            Said::Nothing if n == 1 && t == Tongue::HyperX => {}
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

    #[test]
    fn makers_are_told_apart() {
        assert_eq!(tongue(0x03f0, 0xff00, &[0x66], (62, 62)), Some(Tongue::HyperX));
        assert_eq!(tongue(0x3554, 0xff00, &[8], (17, 17)), Some(Tongue::CompX));
        assert_eq!(tongue(0x291d, 0xff90, &[0x55], (64, 64)), Some(Tongue::Mchose));
        assert_eq!(tongue(0x291d, 0xff90, &[], (64, 64)), Some(Tongue::Mchose), "some do not say what they take");
        assert_eq!(tongue(0x3837, 0xff07, &[0x55], (64, 64)), None, "the V9 Pro 2 speaks another way");
        // A printer of HP, another kind of message, another length, another maker.
        for (m, t, l) in [(0x03f0, 1, (62, 62)), (0x3554, 9, (17, 17)), (0x373b, 8, (65, 65)), (0x046d, 8, (17, 17))] {
            assert_eq!(tongue(m, 0xff00, &[t], l), None);
        }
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
