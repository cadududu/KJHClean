//! The languages of the interface. The key of a text is the English one, as in the project this
//! comes from, so that its later changes stay easy to bring over.
use crate::config::Language;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

/// What is different from one language to the next, apart from the texts.
struct Speech {
    /// What Windows calls it, also for the right shapes of Chinese characters.
    locale: &'static str,
    /// One `English = translation` in each line; nothing for English itself.
    texts: &'static str,
    comma: bool,
    months: [&'static str; 12],
    /// From Monday.
    days: [&'static str; 7],
    short: [&'static str; 7],
}

const EAST: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];
const CHINESE: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const CHINESE_SHORT: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

/// In the order of `Language`, without its `Auto`.
static ALL: [Speech; 7] = [
    Speech {
        locale: "pt-BR",
        texts: include_str!("pt.txt"),
        comma: true,
        months: ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
        days: ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
        short: ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."],
    },
    Speech {
        locale: "en-US",
        texts: "",
        comma: false,
        months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        days: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        short: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    },
    Speech {
        locale: "es",
        texts: include_str!("es.txt"),
        comma: true,
        months: ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
        days: ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
        short: ["lun.", "mar.", "mié.", "jue.", "vie.", "sáb.", "dom."],
    },
    Speech {
        locale: "fr-FR",
        texts: include_str!("fr.txt"),
        comma: true,
        months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
        days: ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
        short: ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
    },
    Speech {
        locale: "ja-JP",
        texts: include_str!("ja.txt"),
        comma: false,
        months: EAST,
        days: ["月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日", "日曜日"],
        short: ["月", "火", "水", "木", "金", "土", "日"],
    },
    Speech { locale: "zh-CN", texts: include_str!("zh-hans.txt"), comma: false, months: EAST, days: CHINESE, short: CHINESE_SHORT },
    Speech { locale: "zh-TW", texts: include_str!("zh-hant.txt"), comma: false, months: EAST, days: CHINESE, short: ["週一", "週二", "週三", "週四", "週五", "週六", "週日"] },
];
static NOW: AtomicUsize = AtomicUsize::new(0);

/// Speak that language from now on. `windows`: the one of Windows, such as `pt-BR`, for `Auto`.
/// Texts that are on show already have to be asked for again.
pub fn speak(l: Language, windows: &str) {
    let l = if l == Language::Auto { of_windows(windows) } else { l };
    NOW.store(Language::ALL.iter().position(|x| *x == l).unwrap_or(1).max(1) - 1, Relaxed);
}
fn of_windows(name: &str) -> Language {
    let name = name.to_lowercase();
    match name.split('-').next().unwrap_or("") {
        "pt" => Language::Portuguese,
        "es" => Language::Spanish,
        "fr" => Language::French,
        "ja" => Language::Japanese,
        "zh" if ["hant", "tw", "hk", "mo"].iter().any(|x| name.split('-').any(|p| p == *x)) => Language::Traditional,
        "zh" => Language::Simplified,
        _ => Language::English,
    }
}
fn now() -> &'static Speech {
    &ALL[NOW.load(Relaxed)]
}
pub fn locale() -> &'static str {
    now().locale
}

type Table = HashMap<&'static str, &'static str>;
fn table(n: usize) -> &'static Table {
    static T: [OnceLock<Table>; 7] = [const { OnceLock::new() }; 7];
    T[n].get_or_init(|| ALL[n].texts.lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    table(NOW.load(Relaxed)).get(en).copied().unwrap_or(en)
}
pub fn known(en: &str) -> bool {
    table(0).contains_key(en)
}

/// `n` of something: `plural(5, "window", "windows")`.
pub fn plural(n: u64, one: &'static str, many: &'static str) -> String {
    // The French say none in the singular.
    let single = n == 1 || n == 0 && locale() == "fr-FR";
    format!("{n} {}", tr(if single { one } else { many }))
}
/// A number the way it is written here, some with a comma before the decimals.
pub fn comma(s: &str) -> String {
    if now().comma {
        s.replace('.', ",")
    } else {
        s.into()
    }
}

pub fn weekday(w: usize) -> &'static str {
    now().days[w % 7]
}
pub fn weekday_short(w: usize) -> &'static str {
    now().short[w % 7]
}
fn month(m: u8) -> &'static str {
    now().months[(m.max(1) as usize - 1) % 12]
}
/// `Dezembro de 2026`.
pub fn month_year(m: u8, y: i32) -> String {
    let month = month(m);
    match locale() {
        "pt-BR" | "es" => format!("{} de {y}", capital(month)),
        "ja-JP" | "zh-CN" | "zh-TW" => format!("{y}年{month}"),
        _ => format!("{} {y}", capital(month)),
    }
}
/// Names of days and months are written small in some languages, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `quinta-feira, 24 de dezembro`.
pub fn long_date(d: crate::date::Date) -> String {
    let (day, month, n) = (weekday(d.weekday()), month(d.m), d.d);
    match locale() {
        "pt-BR" if n == 1 => format!("{day}, 1º de {month}"),
        "pt-BR" | "es" => format!("{day}, {n} de {month}"),
        "fr-FR" if n == 1 => format!("{day} 1er {month}"),
        "fr-FR" => format!("{day} {n} {month}"),
        "ja-JP" | "zh-CN" | "zh-TW" => format!("{month}{n}日 {day}"),
        _ => format!("{day}, {month} {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    #[test]
    fn plurals_and_dates() {
        assert_eq!([0, 1, 2].map(|n| plural(n, "window", "windows")), ["0 janelas", "1 janela", "2 janelas"].map(String::from));
        assert_eq!((0..7).map(|d| capital(weekday_short(d))).collect::<String>(), "Seg.Ter.Qua.Qui.Sex.Sáb.Dom.");
        assert_eq!(long_date(Date::new(2026, 12, 24)), "quinta-feira, 24 de dezembro");
        assert_eq!(long_date(Date::new(2026, 12, 1)), "terça-feira, 1º de dezembro");
    }
    #[test]
    fn windows_says_which_language() {
        for (name, l) in [
            ("pt-PT", Language::Portuguese),
            ("en-GB", Language::English),
            ("de-DE", Language::English),
            ("es-MX", Language::Spanish),
            ("zh-CN", Language::Simplified),
            ("zh-Hans-SG", Language::Simplified),
            ("zh-Hant-TW", Language::Traditional),
            ("zh-HK", Language::Traditional),
            ("", Language::English),
        ] {
            assert_eq!(of_windows(name), l, "{name}");
        }
        assert_eq!(Language::ALL.len(), ALL.len() + 1);
    }
    /// A key written twice would hide one of its translations, and one that is missing would show in English.
    #[test]
    fn the_tables_are_sound() {
        for (n, s) in ALL.iter().enumerate().filter(|s| !s.1.texts.is_empty()) {
            let lines: Vec<_> = s.texts.lines().collect();
            assert_eq!(table(n).len(), lines.len(), "{}", s.locale);
            for (l, first) in lines.iter().zip(ALL[0].texts.lines()) {
                let (en, own) = l.split_once(" = ").unwrap();
                assert_eq!(en, first.split_once(" = ").unwrap().0, "{}", s.locale);
                assert!(!en.trim().is_empty() && !own.trim().is_empty(), "{l}");
                assert_eq!(en.matches("{}").count(), own.matches("{}").count(), "{l}");
            }
            assert_eq!(lines.len(), ALL[0].texts.lines().count(), "{}", s.locale);
        }
    }
}
