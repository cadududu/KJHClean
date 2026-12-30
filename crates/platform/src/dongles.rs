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

fn ask(c: &Channel, t: Tongue, (to, long): (usize, usize), q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
    let until = Instant::now() + WAIT;
    let mut q = q.to_vec();
    q.resize(to, 0);
    // The others only listen to what comes as a setting.
    let sent = if t == Tongue::Mchose { c.pass(&mut q, true, until).is_some() } else { c.send(&q) };
    if !sent {
        return Said::Nothing;
    }
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        let mut m = vec![0; long];
        let Some(n) = c.pass(&mut m, false, until) else { break };
        match hear(&m[..n.min(long)]) {
            Said::Nothing => {}
            s => return s,
        }
    }
    Said::Nothing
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
        }
    }
    #[test]
    fn receivers_have_no_name() {
        assert_eq!(name("HyperX Cloud III Wireless", Tongue::HyperX), "HyperX Cloud III Wireless");
        assert_eq!(name("2.4G Wireless Receiver", Tongue::HyperX), "HyperX");
    }
}
