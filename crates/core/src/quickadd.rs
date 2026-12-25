//! "Dentista amanhã 15h" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

// Without "ter", which is also a verb.
const DAYS: [&[&str]; 7] = [
    &["segunda", "seg", "monday"],
    &["terça", "terca", "tuesday"],
    &["quarta", "qua", "wednesday"],
    &["quinta", "qui", "thursday"],
    &["sexta", "sex", "friday"],
    &["sábado", "sabado", "sáb", "sab", "saturday"],
    &["domingo", "dom", "sunday"],
];
/// After these, `segunda` and the like count things instead of naming a day.
const COUNTED: [&str; 10] = ["via", "parcela", "vez", "fase", "parte", "etapa", "série", "serie", "edição", "dose"];

/// `15:30`, `15h`, `15h30`, `3pm`.
fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b, Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b, Some(false))
    } else {
        (t.as_str(), None)
    };
    let (h, m) = match body.split_once([':', '.', 'h']) {
        Some((h, "")) if body.ends_with('h') => (h.parse::<i64>().ok()?, 0),
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    Some(h * 60 + m)
}

/// `20` or `20/12`: the next day with that date.
fn date(tok: &str, today: Date) -> Option<Date> {
    let (d, m) = match tok.split_once('/') {
        Some((d, m)) => (d.parse::<u8>().ok()?, Some(m.parse::<u8>().ok().filter(|m| (1..=12).contains(m))?)),
        None => (tok.parse::<u8>().ok()?, None),
    };
    let first = Date::new(today.y, m.unwrap_or(today.m), 1);
    (0..24)
        .map(|n| first.add_months(if m.is_some() { n * 12 } else { n }))
        .filter(|f| (1..=f.month_len()).contains(&d))
        .map(|f| Date::new(f.y, f.m, d))
        .find(|x| *x >= today)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = None;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let clean = |i: usize| toks.get(i).map(|t| t.trim_matches([',', ';']).to_lowercase()).unwrap_or_default();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = clean(i);
        let next = clean(i + 1);
        i += 1;
        let before = words.last().map(|w| w.to_lowercase()).unwrap_or_default();
        if minutes.is_none() {
            // "3 pm", "15 h", and "às 20".
            let spaced = (["pm", "am", "h"].contains(&next.as_str())).then(|| time(&format!("{low}{next}"))).flatten();
            let bare = (before == "às").then(|| low.parse::<i64>().ok().filter(|h| (0..24).contains(h)).map(|h| h * 60)).flatten();
            if let Some(m) = spaced.or(time(&low)).or(bare) {
                minutes = Some(m);
                i += spaced.is_some() as usize;
                drop_joiner(&mut words);
                continue;
            }
        }
        if day.is_none() {
            let name = low.strip_suffix("-feira").unwrap_or(&low);
            let hit = match low.as_str() {
                "hoje" | "today" => Some(today),
                "amanhã" | "amanha" | "tomorrow" => Some(today.add(1)),
                "depois" if next == "de" && ["amanhã", "amanha"].contains(&clean(i + 1).as_str()) => {
                    i += 2;
                    Some(today.add(2))
                }
                _ if before == "dia" => date(&low, today),
                _ if COUNTED.contains(&next.as_str()) => None,
                _ => DAYS.iter().position(|n| n.contains(&name)).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = Some(d);
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day: day.unwrap_or(today), minutes })
}

/// The small words before a day or a time: `na sexta`, `no dia 20`, `às 15h`.
fn drop_joiner(words: &mut Vec<&str>) {
    while words.last().is_some_and(|w| ["às", "as", "em", "no", "na", "dia", "para", "pra", "at", "on", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `25`, `10m`, `1h 30m`, `1h30`, `90s`, `1:30`, `1 hora e 30 minutos` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase().replace(" e ", " ");
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut hours = false;
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hora" | "horas" | "hour" | "hours" => 3600,
            "m" | "min" | "mins" | "minuto" | "minutos" | "minutes" => 60,
            "s" | "seg" | "segundo" | "segundos" | "sec" | "secs" => 1,
            // The minutes of "1h30".
            "" if hours => 60,
            _ => return None,
        };
        hours = k == 3600;
        total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(k)?)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentista 15h"), Some(("Dentista".into(), t, Some(900))));
        assert_eq!(p("Dentista amanhã às 15h30"), Some(("Dentista".into(), t.add(1), Some(930))));
        assert_eq!(p("Jantar às 20"), Some(("Jantar".into(), t, Some(1200))));
        assert_eq!(p("Dentista at 3 pm tomorrow"), Some(("Dentista".into(), t.add(1), Some(900))));
        assert_eq!(p("Ligar para Ana na sexta"), Some(("Ligar para Ana".into(), t.add(1), None)));
        assert_eq!(p("Almoço quinta-feira 12:00"), Some(("Almoço".into(), t.add(7), Some(720))));
        assert_eq!(p("Mercado depois de amanhã"), Some(("Mercado".into(), t.add(2), None)));
        assert_eq!(p("Aluguel no dia 5"), Some(("Aluguel".into(), Date::new(2027, 1, 5), None)));
        assert_eq!(p("Prova dia 24/12 8h"), Some(("Prova".into(), t, Some(480))));
        assert_eq!(p("Pedir segunda via do boleto"), Some(("Pedir segunda via do boleto".into(), t, None)));
        assert_eq!(p("Comprar 2 ingressos"), Some(("Comprar 2 ingressos".into(), t, None)));
        assert_eq!(p("Hoje amanhã"), Some(("amanhã".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 5400),
            ("1 hora e 30 minutos", 5400),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("5 10", 0),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
