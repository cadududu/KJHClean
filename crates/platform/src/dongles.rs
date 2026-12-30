//! Batteries behind the receivers of HyperX, MCHOSE and of the many makers that use the chip of CompX.
use crate::hid::{ports, Channel, Port};
use smooth_core::dongles::{battery, tongue, Said, Tongue, MAKERS};
use smooth_core::gadgets::Gadget;
use smooth_core::i18n::tr;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer may take.
const WAIT: Duration = Duration::from_millis(300);
/// So long the last answer of one that sleeps is still good.
const SLEEP: Duration = Duration::from_secs(3600);

pub fn batteries() -> Vec<Gadget> {
    static SEEN: Mutex<BTreeMap<String, (Gadget, Instant)>> = Mutex::new(BTreeMap::new());
    let Ok(mut seen) = SEEN.lock() else { return vec![] };
    let ports: Vec<(Port, Tongue)> = ports(&MAKERS).into_iter().filter_map(|p| tongue(p.maker, p.page, &p.takes, p.long).map(|t| (p, t))).collect();
    // Unplugged or asleep for too long.
    seen.retain(|k, v| ports.iter().any(|p| p.0.path == *k) && v.1.elapsed() < SLEEP);
    for (p, t) in &ports {
        let Some(c) = Channel::open(&p.path) else { continue };
        match battery(*t, |q, hear| ask(&c, *t, p.long, q, hear)) {
            Some(Some((charge, plugged))) => {
                let g = Gadget { name: name(&p.name, *t), kind: t.kind(), charge, plugged };
                seen.insert(p.path.clone(), (g, Instant::now()));
            }
            // A headset says so when it is switched off. A mouse is only asleep.
            Some(None) if *t == Tongue::HyperX => {
                seen.remove(&p.path);
            }
            _ => {}
        }
    }
    seen.values().map(|v| v.0.clone()).collect()
}

fn ask(c: &Channel, t: Tongue, long: (usize, usize), q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
    ways(t).iter().map(|w| talk(c, *w, long, q, hear)).find(|s| *s != Said::Nothing).unwrap_or(Said::Nothing)
}
/// How a question goes out: written, or as a setting, which is all that most of them listen to.
#[derive(Clone, Copy, Debug)]
enum Way {
    Written,
    Set,
}
fn ways(t: Tongue) -> &'static [Way] {
    if t == Tongue::Mchose {
        &[Way::Written, Way::Set]
    } else {
        &[Way::Set]
    }
}
fn talk(c: &Channel, w: Way, (to, long): (usize, usize), q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
    let mut q = q.to_vec();
    q.resize(to, 0);
    let sent = match w {
        Way::Written => c.pass(&mut q, true, Instant::now() + WAIT).is_some(),
        Way::Set => c.send(&q),
    };
    let until = Instant::now() + WAIT;
    while sent && Instant::now() < until {
        let mut m = vec![0; long];
        let Some(n) = c.pass(&mut m, false, until) else { break };
        match hear(&m[..n.min(long)]) {
            Said::Nothing => {}
            s => return s,
        }
    }
    Said::Nothing
}

/// What is connected and what it answers, for somebody who wants to know why a battery is missing. No serial numbers and
/// no keyboards, and it goes nowhere by itself.
pub fn describe() -> String {
    let mut out = String::new();
    for p in crate::hid::everything() {
        let takes = p.takes.iter().map(|t| format!("{t:02x}")).collect::<Vec<_>>().join(" ");
        out += &format!("{:04x}:{:04x} {:04x}:{:04x} out {} [{takes}] in {} {}\r\n", p.maker, p.product, p.page, p.usage, p.long.0, p.long.1, p.name);
        let Some(t) = tongue(p.maker, p.page, &p.takes, p.long).filter(|_| p.page >= 0xff00) else { continue };
        let Some(c) = Channel::open(&p.path) else {
            out += "  cannot be opened\r\n";
            continue;
        };
        for (n, q) in t.questions().iter().enumerate() {
            for w in ways(t) {
                let heard = std::cell::RefCell::new(vec![]);
                let said = talk(&c, *w, p.long, q, &|m| {
                    heard.borrow_mut().push(m.iter().take(12).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "));
                    t.hear(n, m)
                });
                out += &format!("  {t:?} {n} {w:?}: {said:?} {:?}\r\n", heard.borrow());
            }
        }
    }
    out
}

/// Some receivers only give their own name, which says nothing about what is behind them.
fn name(told: &str, t: Tongue) -> String {
    let low = told.to_lowercase();
    if !told.is_empty() && !["receiver", "dongle", "2.4g"].iter().any(|w| low.contains(w)) {
        return told.into();
    }
    match t {
        Tongue::HyperX => "HyperX".into(),
        Tongue::Mchose => "MCHOSE".into(),
        Tongue::CompX => tr("Mouse").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Where there is no receiver this says so at once.
    #[test]
    fn asking_is_harmless() {
        for _ in 0..2 {
            assert!(batteries().iter().all(|g| !g.name.is_empty()));
            println!("{}", describe());
        }
    }
    #[test]
    fn receivers_have_no_name() {
        assert_eq!(name("HyperX Cloud III Wireless", Tongue::HyperX), "HyperX Cloud III Wireless");
        assert_eq!(name("2.4G Wireless Receiver", Tongue::HyperX), "HyperX");
    }
}
