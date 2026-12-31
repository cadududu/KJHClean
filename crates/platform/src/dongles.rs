//! Batteries behind the receivers of many makers, each asked in its own language.
use crate::hid::{everything, Channel, Port};
use smooth_core::dongles::{battery, tongue, Place, Said, Tongue, Way};
use smooth_core::gadgets::{Gadget, Kind};
use smooth_core::i18n::tr;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer may take.
const WAIT: Duration = Duration::from_millis(300);
/// The same where a setting has to go through the air and come back.
const PAUSE: Duration = Duration::from_millis(100);
/// So long the last answer of one that sleeps is still good.
const SLEEP: Duration = Duration::from_secs(3600);
/// So long one that has no battery is left alone.
const REST: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Known {
    seen: BTreeMap<String, (Gadget, Instant)>,
    /// What a place turned out to speak, where only trying tells.
    speaks: BTreeMap<String, Tongue>,
    /// Asked in every way there is, and none was understood.
    silent: BTreeMap<String, Instant>,
}

fn speaks(p: &Port) -> Option<Tongue> {
    tongue(&Place { maker: p.maker, product: p.product, page: p.page, usage: p.usage, takes: &p.takes, long: p.long, set: p.set })
}

pub fn batteries() -> Vec<Gadget> {
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let Ok(mut known) = KNOWN.lock() else { return vec![] };
    let Known { seen, speaks: spoken, silent } = known.get_or_insert_default();
    let all = everything();
    let ports: Vec<(&Port, Tongue)> = all.iter().filter_map(|p| speaks(p).map(|t| (p, t))).collect();
    // Unplugged or asleep for too long.
    let there = |k: &String| ports.iter().any(|p| p.0.path == *k);
    seen.retain(|k, v| there(k) && v.1.elapsed() < SLEEP);
    spoken.retain(|k, _| there(k));
    silent.retain(|k, v| there(k) && v.elapsed() < REST);
    let mut done = vec![];
    for (p, t) in &ports {
        let who = (p.maker, p.product);
        if silent.contains_key(&p.path) || t.once() && done.contains(&who) {
            continue;
        }
        let tries = spoken.get(&p.path).map_or_else(|| t.tries(), |t| vec![*t]);
        let many = tries.len() > 1;
        let Some((t, told)) = tries.into_iter().find_map(|t| {
            let line = Line::open(p, t, &all)?;
            battery(t, |q, hear| line.ask(q, hear)).map(|b| (t, b))
        }) else {
            if many {
                silent.insert(p.path.clone(), Instant::now());
            }
            continue;
        };
        done.push(who);
        match told {
            Some((charge, plugged)) => {
                spoken.insert(p.path.clone(), t);
                seen.insert(p.path.clone(), (Gadget { name: name(&p.name, t), kind: t.kind(&p.name), charge, plugged }, Instant::now()));
            }
            None if t.switched_off() => {
                seen.remove(&p.path);
            }
            None => {}
        }
    }
    seen.values().map(|v| v.0.clone()).collect()
}

/// Somebody to talk to, in a language.
struct Line<'a> {
    to: Channel,
    /// Where the answers come from, when that is another place.
    from: Option<Channel>,
    port: &'a Port,
    tongue: Tongue,
}
impl<'a> Line<'a> {
    fn open(port: &'a Port, tongue: Tongue, all: &[Port]) -> Option<Line<'a>> {
        let (to, from) = match tongue.ways()[0] {
            Way::Written | Way::Set => (Channel::open(&port.path)?, None),
            Way::Listen => (Channel::ear(&port.path)?, None),
            Way::Feature => (Channel::quiet(&port.path)?, None),
            Way::Beside => {
                let mut beside = all.iter().filter(|o| (o.maker, o.product, o.page, o.usage, o.long.1) == (port.maker, port.product, 0xff01, 0, 17));
                // With two of them nobody knows which belongs to which.
                let (Some(one), None) = (beside.next(), beside.next()) else { return None };
                (Channel::quiet(&port.path)?, Some(Channel::ear(&one.path)?))
            }
        };
        Some(Line { to, from, port, tongue })
    }
    fn ask(&self, q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
        self.tongue.ways().iter().map(|w| self.talk(*w, q, hear)).find(|s| *s != Said::Nothing).unwrap_or(Said::Nothing)
    }
    fn talk(&self, way: Way, q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
        let mut q = q.to_vec();
        // Where messages have no number, Windows wants a 0 in front, and puts one in front of the answers.
        let bare = self.tongue.bare() && q.first().is_some_and(|f| !self.port.takes.contains(f));
        if bare && q[0] != 0 {
            q.insert(0, 0);
        }
        if way == Way::Feature {
            return self.setting(&q, hear);
        }
        q.resize(if way == Way::Beside { self.port.set } else { self.port.long.0 }, 0);
        let sent = match way {
            Way::Written => self.to.pass(&mut q, true, Instant::now() + WAIT).is_some(),
            Way::Set => self.to.send(&q),
            Way::Beside => self.to.put(&q),
            Way::Feature | Way::Listen => true,
        };
        let from = self.from.as_ref().unwrap_or(&self.to);
        let long = if self.from.is_some() { 17 } else { self.port.long.1 };
        let until = Instant::now() + if way == Way::Beside { WAIT * 3 } else { WAIT };
        while sent && Instant::now() < until {
            let mut m = vec![0; long];
            let Some(n) = from.pass(&mut m, false, until) else { break };
            let m = &m[..n.min(long)];
            match hear(if bare && m.first() == Some(&0) { &m[1..] } else { m }) {
                Said::Nothing => {}
                s => return s,
            }
        }
        Said::Nothing
    }
    fn setting(&self, q: &[u8], hear: &dyn Fn(&[u8]) -> Said) -> Said {
        if !self.to.put(q) {
            return Said::Nothing;
        }
        for _ in 0..3 {
            std::thread::sleep(PAUSE);
            let mut m = vec![0; self.port.set];
            m[0] = q[0];
            if !self.to.get(&mut m) {
                break;
            }
            match hear(&m) {
                Said::Nothing => {}
                s => return s,
            }
        }
        Said::Nothing
    }
}

/// What is connected and what it answers, for somebody who wants to know why a battery is missing. No serial numbers and
/// no keyboards, and it goes nowhere by itself.
pub fn describe() -> String {
    let mut out = String::new();
    let all = everything();
    for p in &all {
        let takes = p.takes.iter().map(|t| format!("{t:02x}")).collect::<Vec<_>>().join(" ");
        out += &format!("{:04x}:{:04x} {:04x}:{:04x} out {} [{takes}] in {} set {} {}\r\n", p.maker, p.product, p.page, p.usage, p.long.0, p.long.1, p.set, p.name);
        for t in speaks(p).map(|t| t.tries()).unwrap_or_default() {
            let Some(line) = Line::open(p, t, &all) else {
                out += "  cannot be opened\r\n";
                continue;
            };
            // What a controller tells by itself has its buttons in it.
            let pad = t.kind("") == Kind::Pad;
            for (n, q) in t.questions().iter().enumerate() {
                for w in t.ways() {
                    let heard = std::cell::RefCell::new(vec![]);
                    let said = line.talk(*w, q, &|m| {
                        if !pad && heard.borrow().len() < 8 {
                            heard.borrow_mut().push(m.iter().take(20).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "));
                        }
                        t.hear(n, m)
                    });
                    out += &format!("  {t:?} {n} {w:?}: {said:?} {:?}\r\n", heard.borrow());
                }
            }
        }
    }
    out
}

/// Some receivers only give their own name, which says nothing about what is behind them.
fn name(told: &str, t: Tongue) -> String {
    let low = told.to_lowercase();
    match t {
        // Both call themselves by the same words.
        Tongue::DualSense(_) => return "DualSense".into(),
        Tongue::DualShock(_) => return "DualShock 4".into(),
        _ if !told.is_empty() && !["receiver", "dongle", "2.4g", "wireless device", "wireless link"].iter().any(|w| low.contains(w)) => return told.into(),
        _ => {}
    }
    match t {
        Tongue::HyperX | Tongue::Cloud(_) | Tongue::Haste | Tongue::Dart | Tongue::Haste2 => "HyperX".into(),
        Tongue::Mchose => "MCHOSE".into(),
        Tongue::Razer(_) => "Razer".into(),
        Tongue::Steel(_) => "SteelSeries".into(),
        Tongue::Void | Tongue::Bragi => "Corsair".into(),
        Tongue::Vaxee => "VAXEE".into(),
        _ if t.kind(told) == Kind::Keyboard => tr("Keyboard").into(),
        _ => tr("Mouse").into(),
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
        assert_eq!(name("", Tongue::Razer(0x1f)), "Razer");
        assert_eq!(name("Wireless Controller", Tongue::DualShock(true)), "DualShock 4");
    }
}
