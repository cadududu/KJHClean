//! The interface speaks Brazilian Portuguese. The key of a text is the English one, as in the
//! project this comes from, so that its later changes stay easy to bring over.
use std::collections::HashMap;
use std::sync::OnceLock;

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pt.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    table().get(en).copied().unwrap_or(en)
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}

/// `n` of something: `plural(5, "janela", "janelas")`.
pub fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
/// A number the way it is written here, with a comma before the decimals.
pub fn comma(s: &str) -> String {
    s.replace('.', ",")
}

const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const DAYS: [&str; 7] = ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"];
const SHORT: [&str; 7] = ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."];

pub fn weekday(w: usize) -> &'static str {
    DAYS[w % 7]
}
pub fn weekday_short(w: usize) -> &'static str {
    SHORT[w % 7]
}
pub fn month(m: u8) -> &'static str {
    MONTHS[(m.max(1) as usize - 1) % 12]
}
/// Names of days and months are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `quinta-feira, 24 de dezembro`.
pub fn long_date(d: crate::date::Date) -> String {
    let day = if d.d == 1 { "1º".to_string() } else { d.d.to_string() };
    format!("{}, {day} de {}", weekday(d.weekday()), month(d.m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    #[test]
    fn plurals_and_dates() {
        assert_eq!([0, 1, 2].map(|n| plural(n, "arquivo", "arquivos")), ["0 arquivos", "1 arquivo", "2 arquivos"].map(String::from));
        assert_eq!((0..7).map(|d| capital(weekday_short(d))).collect::<String>(), "Seg.Ter.Qua.Qui.Sex.Sáb.Dom.");
        assert_eq!(long_date(Date::new(2026, 12, 24)), "quinta-feira, 24 de dezembro");
        assert_eq!(long_date(Date::new(2026, 12, 1)), "terça-feira, 1º de dezembro");
    }
    /// A key written twice would hide one of its translations.
    #[test]
    fn the_table_is_sound() {
        let lines: Vec<_> = include_str!("pt.txt").lines().collect();
        assert_eq!(table().len(), lines.len());
        for l in lines {
            let (en, pt) = l.split_once(" = ").unwrap();
            assert!(!en.trim().is_empty() && !pt.trim().is_empty(), "{l}");
            assert_eq!(en.matches("{}").count(), pt.matches("{}").count(), "{l}");
        }
    }
}
