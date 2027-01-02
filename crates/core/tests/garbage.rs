//! Every parser gets damaged versions of what it expects. None may panic or run for long: what
//! they read comes from the network, from other programs and from people.
use smooth_core::date::Date;
use smooth_core::*;

/// Small and repeatable (xorshift).
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn damage(seed: &str, d: &mut Dice) -> String {
    const BITS: &[&str] = &["€", "ż", "😀", "\u{0}", "\u{301}", "-", "9999999999999999999", "\"", ":", ";", "=", ",", "\n", "", " ", "0", "{", "[", "(", "^", "e", "."];
    let mut c: Vec<char> = seed.chars().collect();
    for _ in 0..1 + d.roll(4) {
        let at = d.roll(c.len() + 1);
        match d.roll(4) {
            0 => c.truncate(at),
            1 if at < c.len() => drop(c.remove(at)),
            2 if at < c.len() => {
                let to = (at + d.roll(12)).min(c.len());
                let piece: Vec<char> = c[at..to].to_vec();
                c.splice(at..at, piece);
            }
            _ => drop(c.splice(at..at, BITS[d.roll(BITS.len())].chars())),
        }
    }
    c.into_iter().collect()
}

fn feed(seeds: &[&str], mut f: impl FnMut(&str)) {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    for s in seeds {
        f(s);
        for _ in 0..4000 {
            f(&damage(s, &mut d));
        }
    }
}

#[test]
fn calendars() {
    let (from, to) = (Date::new(2026, 12, 1), Date::new(2027, 2, 1));
    feed(
        &[
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Stand\\, up\nDTSTART;TZID=Europe/Warsaw:20261130T093000\nDTEND:20261130T100000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,-1FR;UNTIL=20270101\nEXDATE:20261225T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nSUMMARY:x\nDTSTART;VALUE=DATE:19900315\nDURATION:P1DT2H\nRRULE:FREQ=MONTHLY;COUNT=400;BYDAY=2TU\nRECURRENCE-ID:20261223T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nDTSTART:20260101\nRRULE:FREQ=DAILY\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20240229\nRRULE:FREQ=YEARLY\nEND:VEVENT",
        ],
        |t| drop(ics::events(t, from, to, &|x| x + 3600)),
    );
}

#[test]
fn network_answers() {
    feed(&[r#"{"syncedLyrics":"[00:01.50] Um\n[00:03.00][01:10.2] Dois\n[ar:x]","plainLyrics":"Um"}"#], |t| _ = lyrics::from_lrclib(t).map(|l| l.at(2.0).map(str::len)));
    feed(&[r#"[{"trackName":"Um (ao vivo)","artistName":"A & B","duration":100.5,"syncedLyrics":"[00:01.50] Um"}]"#, "Um (ao vivo) - x [y]"], |t| {
        _ = (lyrics::from_search(t, "Um (ao vivo)", "B", 100.0), lyrics::from_search("[]", t, t, 100.0), lyrics::search_url(t, t));
    });
    feed(&["[00:01.50] Um\n[00:03.00][01:10.2] Dois"], |t| assert!(lyrics::parse_lrc(t).iter().all(|l| l.0.is_finite())));
    feed(&[r#"{"a":{"b":[1,{"c":"R$ 12,50"}]}}"#], |t| drop(widgets::extract(t, "a.b.1.c")));
    feed(&["a.b.1.c"], |t| drop(widgets::extract(r#"{"a":{"b":[1,{"c":2}]}}"#, t)));
    feed(&[r#"{"results":[{"name":"London","latitude":51.5,"longitude":-0.1,"country":"UK","admin1":"England"}]}"#], |t| drop(feeds::towns(t)));
    feed(
        &[
            r#"{"current":{"temperature_2m":1.5,"apparent_temperature":-2,"relative_humidity_2m":80,"wind_speed_10m":12,"weather_code":3,"is_day":1},"hourly":{"time":["2026-12-24T00:00"],"temperature_2m":[1],"weather_code":[61],"precipitation_probability":[40]},"daily":{"time":["2026-12-24"],"temperature_2m_min":[0],"temperature_2m_max":[4],"weather_code":[0]}}"#,
        ],
        |t| drop(feeds::weather(t)),
    );
    feed(&[r#"[{"lat":-23.5,"lon":-46.6,"obsTime":1000,"wxString":"-RA BR","cover":"BKN"}]"#], |t| assert!(feeds::observed(t, 0.0, 0.0, 1000).is_none_or(|_| t.contains("lat"))));
    feed(&[r#"<td data-date="2026-12-24" id="c-1" data-level="2"></td><tool-tip for="c-1">13 contributions on December 24th.</tool-tip>"#], |t| drop(feeds::contributions(t)));
    feed(&["\"libraryfolders\"\n{\n \"0\"\n {\n  \"path\"\t\t\"C:\\\\Games\"\n }\n}"], |t| assert!(feeds::vdf(t, "path").len() < 100));
}

#[test]
fn plan_limits() {
    let look = |p: usage::Plan| {
        for w in &p.windows {
            let _ = (w.current(1_782_290_000), w.runs_out(1_782_290_000), w.gone(1_782_290_000));
        }
        let _ = p.main(Default::default(), 1_782_290_000);
    };
    feed(&[r#"{"rate_limits":{"five_hour":{"used_percentage":58.2,"resets_at":1782300000},"seven_day":{"used_percentage":34,"resets_at":1782900000}},"model":{"display_name":"x"}}"#], |t| {
        usage::claude(t, 1_782_290_000).into_iter().for_each(look)
    });
    feed(
        &[
            r#"{"displayName":"Work","driver":"cursor","instanceId":"cursor_work","enabled":true,"usageLimits":{"checkedAt":"2026-12-24T21:05:33.309Z","windows":[{"label":"Overall","usedPercent":66.6,"resetsAt":"2027-01-16T12:10:54.000Z","windowDurationMins":44640}],"resetCredits":{"availableCount":1}}}"#,
            r#"[{"name":"Budget","windows":[{"label":"Tokens","used":40,"of":200,"resets_at":"2027-02-01T00:00:00+02:00","minutes":43200}]}]"#,
        ],
        |t| usage::own(t, "file", 0).into_iter().for_each(look),
    );
    feed(&[r#"<toast><visual><image placement="appLogoOverride" hint-crop="circle" src="file:///C%3A/a%C4%85.png"/></visual></toast>"#], |t| drop(smooth_core::toast::face(t)));
    feed(
        &[
            r#"<toast launch="a"><actions><input id="t" type="text"/><action content="Send" arguments="s" hint-inputId="t"/><action content="Go" activationType="protocol" arguments="app:go"/></actions></toast><x:ToastNotificationActivation ToastActivatorCLSID="a"/>"#,
        ],
        |t| drop((smooth_core::toast::offers(t), smooth_core::toast::activator(t))),
    );
    feed(
        &[
            r#"{"timestamp":"2026-12-24T10:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":81.0,"window_minutes":300,"resets_at":1782300000},"secondary":{"used_percent":61.0,"window_minutes":10080,"resets_in_seconds":4000},"plan_type":"plus"}}}"#,
        ],
        |t| drop(usage::codex(t, 0)),
    );
}

#[test]
fn typed_text() {
    let today = Date::new(2026, 12, 24);
    feed(&["Dentist at 3 pm tomorrow", "Dentista amanhã às 15h30", "Almoço na quinta 12:00", "Reunião depois de amanhã ao meio-dia", "1h 30m", "uma hora e meia"], |t| {
        let _ = (quickadd::parse(t, today), quickadd::duration(t));
    });
    feed(&["2*(3+4)^2/sqrt(2)", "15% of 80", "15% de 1.250,50", "-2^-3^2"], |t| drop(calc::eval(t).map(calc::show)));
    feed(&["From: =?UTF-8?Q?a=C3=A9?= <a@b>\nSubject: =?UTF-8?B?U2V1?= code\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/html\nContent-Transfer-Encoding: quoted-printable\n\n<p>code &#52;8=\n2913<!-- x --></p>\n--b--"], |t| drop((mail::code(&mail::read(t.as_bytes())), mail::Page::new(t.as_bytes()))));
    feed(&["* 1 FETCH (X-GM-THRID 12 UID 4 FLAGS (\\Seen) INTERNALDATE \"17-Jul-2026 02:44:25 -0700\" BODY[] {3})"], |t| drop(mail::Letter::new(t, b"Subject: a")));
    feed(&["Your code is 482 913", "Seu código é 4829-13, válido por 5 minutos", "G-482913 is your verification code"], |t| drop(codes::find(t)));
    feed(&["yt lo fi", "github.com/x?a=b", "wiki São Paulo"], |t| {
        let _ = (search::score(t, "Visual Studio Code"), search::score("code", t), search::shortcut(t), search::as_url(t), search::encode(t));
    });
    feed(&["10 km em milhas", "32,5 °F para °C", "2 xícaras em ml"], |t| drop(convert::convert(t)));
    let mut c = config::Config::default();
    c.bar.group("a", "b", "Pasta");
    c.bar.group("c", "folder:1", "");
    c.widgets.push(Default::default());
    let filled = toml::to_string_pretty(&c).unwrap();
    let text = toml_of(&config::Config::default());
    feed(&[&text, &filled], |t| {
        let c = config::Config::parse(t);
        assert!(c.bar.order.contains(&config::Island::Apps) && (0.3..=0.95).contains(&c.look.tint));
    });
}

fn toml_of(c: &config::Config) -> String {
    let p = std::env::temp_dir().join(format!("smooth-garbage-{}.toml", std::process::id()));
    c.save(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    let _ = std::fs::remove_file(p);
    t
}

#[test]
fn text_fields() {
    use edit::{Move, TextBox};
    let mut d = Dice(7);
    let mut t = TextBox::new("zażółć 😀 gęślą\u{301} jaźń");
    for _ in 0..20_000 {
        let m = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End][d.roll(6)];
        match d.roll(6) {
            0 => t.insert(["a", "", "😀\u{301}", "x y\nz", "ż"][d.roll(5)]),
            1 => t.delete(m),
            2 => t.place(d.roll(60), d.roll(2) == 0),
            3 => t.select_all(),
            _ => t.go(m, d.roll(2) == 0),
        }
        let (a, b) = t.selection();
        assert!(a <= b && b <= t.len());
        let _ = (t.selected(), t.before(b));
    }
}

/// Whatever is dragged where, no app gets lost or appears twice, and the file reads back the same.
#[test]
fn folders_never_lose_an_app() {
    use config::Config;
    use tasks::{entries, reorder, Task};
    let mut d = Dice(0x5DEE_CE66_D1CE_4E5B);
    let ids: Vec<String> = (0..9).map(|n| format!("app{n}")).collect();
    for _ in 0..300 {
        let (mut c, mut order) = (Config::default(), ids.clone());
        for _ in 0..40 {
            let tasks: Vec<Task> = order.iter().map(|id| Task { id: id.clone(), ..Default::default() }).collect();
            let folders = c.bar.folders.clone();
            let list = entries(&tasks, &folders);
            let (a, b) = (d.roll(list.len()), d.roll(list.len()));
            match d.roll(4) {
                0 | 1 => {
                    order = reorder(&order, &list, a, b);
                }
                2 => c.bar.group(list[a].id(), list[b].id(), "Pasta"),
                _ => c.bar.ungroup(&ids[d.roll(ids.len())]),
            }
            c.repair();
            let tasks: Vec<Task> = order.iter().map(|id| Task { id: id.clone(), ..Default::default() }).collect();
            let mut all: Vec<&str> =
                entries(&tasks, &c.bar.folders).iter().flat_map(|e| e.tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>()).map(|t| ids.iter().find(|i| *i == t).unwrap().as_str()).collect();
            all.sort();
            assert_eq!(all, ids);
            assert!(c.bar.folders.iter().all(|f| f.apps.len() > 1));
        }
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
}
/// However many islands there are and wherever they gather, they keep their distance and stay on the screen if they fit.
#[test]
fn islands_never_overlap() {
    use layout::{row, Item};
    let mut d = Dice(77);
    for _ in 0..3000 {
        let items: Vec<Item<usize>> = (0..1 + d.roll(12)).map(|kind| Item { kind, w: 36.0 + d.roll(260) as f32 }).collect();
        let (gap, width) = ([6.0, 10.0, 16.0][d.roll(3)], 800.0 + d.roll(3000) as f32);
        let total = items.iter().map(|i| i.w).sum::<f32>() + gap * (items.len() - 1) as f32;
        for share in [0.0, 0.5, 1.0] {
            let p = row(&items, width, gap, share, 8.0);
            assert!(p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - gap).abs() < 0.01));
            if total <= width - 16.0 {
                assert!(p[0].x >= 7.0 && p.last().unwrap().x + p.last().unwrap().w <= width - 7.0);
            }
        }
    }
}
