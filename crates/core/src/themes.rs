//! Looks to choose from, and to pass on as a small file. A theme only says how things look: a file from a stranger
//! can change colours, and nothing else.
use crate::color::Color;
use crate::config::{Glass, Look, MotionSpeed, MotionStyle, Shadow, Theme};
use serde::{Deserialize, Serialize};

/// What the files end with.
pub const ENDING: &str = "kjhtheme";
/// Far more than one needs.
pub const LARGEST: u64 = 64 << 10;
/// How many of one's own are kept.
pub const MOST: usize = 24;
/// Every file says this, so that it is not mistaken for something else.
const MARK: &str = "kjh-theme";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin {
    pub name: String,
    pub theme: Theme,
    pub glass: Glass,
    pub tint: f32,
    pub accent: String,
    pub ground: String,
    pub shadow: Shadow,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
}
impl Default for Skin {
    fn default() -> Self {
        Skin::of(&Look::default(), "")
    }
}

impl Skin {
    pub fn of(l: &Look, name: &str) -> Skin {
        let mut s = Skin {
            name: name.into(),
            theme: l.theme,
            glass: l.glass,
            tint: l.tint,
            accent: l.accent.clone(),
            ground: l.ground.clone(),
            shadow: l.shadow,
            font: l.font.clone(),
            style: l.style,
            speed: l.speed,
        };
        s.repair();
        s
    }
    /// Everything it does not speak of stays as it is.
    pub fn wear(&self, l: &mut Look) {
        (l.theme, l.glass, l.tint, l.shadow, l.style, l.speed) = (self.theme, self.glass, self.tint, self.shadow, self.style, self.speed);
        (l.accent, l.ground, l.font) = (self.accent.clone(), self.ground.clone(), self.font.clone());
    }
    /// The same look, whatever it is called.
    pub fn alike(&self, o: &Skin) -> bool {
        let plain = |s: &Skin| Skin { name: String::new(), tint: 0.0, ..s.clone() };
        (self.tint - o.tint).abs() < 0.006 && plain(self) == plain(o)
    }
    pub fn repair(&mut self) {
        let short = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(n).collect::<String>().trim_end().to_string();
        self.name = short(&self.name, 40);
        self.font = short(&self.font, 80);
        self.tint = if self.tint.is_finite() { self.tint.clamp(0.3, 0.95) } else { 0.62 };
        if Color::parse(&self.accent).is_none() {
            self.accent.clear();
        }
        if Color::parse(&self.ground).is_none() {
            self.ground.clear();
        }
    }
    /// What goes into a file.
    pub fn text(&self) -> String {
        let mut t = toml::Table::try_from(self).unwrap_or_default();
        t.insert(MARK.into(), 1.into());
        t.insert("tint".into(), ((self.tint as f64 * 100.0).round() / 100.0).into());
        format!("# KJH Clean\n{t}")
    }
    /// `None` if this is no theme. What is missing or wrong in one is as in a fresh copy.
    pub fn parse(text: &str, name: &str) -> Option<Skin> {
        let t = text.trim_start_matches('\u{feff}').parse::<toml::Table>().ok()?;
        t.get(MARK)?.as_integer().filter(|v| *v > 0)?;
        let mut s: Skin = crate::config::lenient(&toml::Value::Table(t));
        s.repair();
        if s.name.is_empty() {
            s.name = name.into();
            s.repair();
        }
        Some(s)
    }
    /// A name for the file that Windows accepts.
    pub fn file(&self) -> String {
        let n: String = self.name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).collect();
        let n = n.trim_matches(['.', ' ']);
        format!("{}.{ENDING}", if n.is_empty() { "KJH Clean" } else { n })
    }
}

/// Those that come with the program. The settings have their names in every language, in this order.
pub fn ready() -> Vec<Skin> {
    let one = |name: &str, theme, glass, tint, accent: &str, shadow, style| Skin { name: name.into(), theme, glass, tint, accent: accent.into(), shadow, style, ..Skin::default() };
    let on = |ground: &str, s: Skin| Skin { ground: ground.into(), ..s };
    use {Glass::*, MotionStyle::*, Shadow::*};
    let (dark, light) = (Theme::Dark, Theme::Light);
    vec![
        Skin { name: "Original".into(), ..Skin::default() },
        one("Midnight", dark, Live, 0.82, "#7aa2f7", Strong, Springy),
        one("Snow", light, Live, 0.7, "#2dd4bf", Soft, Springy),
        one("Clear glass", dark, Live, 0.3, "", Soft, Springy),
        one("Graphite", dark, Solid, 0.95, "#a1a1aa", Off, Calm),
        one("Sunset", dark, Live, 0.6, "#fb923c", Strong, Springy),
        one("Forest", dark, Wallpaper, 0.75, "#4ade80", Soft, Calm),
        one("Lavender", light, Live, 0.6, "#a78bfa", Soft, Calm),
        one("Cherry", dark, Live, 0.72, "#fb7185", Soft, Springy),
        on("#000000", one("Pure black", dark, Solid, 0.95, "#7dd3fc", Off, Springy)),
        on("#3b2a20", one("Coffee", dark, Live, 0.85, "#e0a878", Soft, Springy)),
        on("#3a1f3d", one("Plum", dark, Live, 0.85, "#d8a0e8", Soft, Springy)),
        on("#f3ead8", one("Paper", light, Live, 0.85, "#b4652f", Soft, Calm)),
        on("#cdeedd", one("Mint", light, Live, 0.85, "#0f8f6a", Soft, Springy)),
        on("#ffdcc8", one("Peach", light, Live, 0.85, "#e0663c", Soft, Springy)),
        on("#ffd3e2", one("Pink", light, Live, 0.85, "#d63f7d", Soft, Springy)),
    ]
}

/// A name nobody in the list has yet.
pub fn free_name(all: &[Skin], name: &str) -> String {
    let taken = |n: &str| all.iter().any(|s| s.name.to_lowercase() == n.to_lowercase());
    if !taken(name) {
        return name.into();
    }
    let short: String = name.chars().take(36).collect();
    (2..).map(|i| format!("{} {i}", short.trim_end())).find(|n| !taken(n)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn through_a_file_and_back() {
        for s in ready() {
            let back = Skin::parse(&s.text(), "x").unwrap();
            assert!(back.alike(&s) && back.name == s.name, "{}", s.text());
            let mut look = Look { light: true, ..Look::default() };
            s.wear(&mut look);
            assert!(Skin::of(&look, "").alike(&s) && look.light);
        }
        let all = ready();
        assert!((0..all.len()).all(|i| (0..i).all(|k| !all[i].alike(&all[k]))), "each is different");
    }
    #[test]
    fn files_from_strangers() {
        for t in ["", "name = \"x\"", "kjh-theme = 0", "kjh-theme = \"1\"", "<html>", "kjh-theme = 1\nname = ", "[kjh-theme]\na = 1"] {
            assert_eq!(Skin::parse(t, "x"), None, "{t}");
        }
        // Wrong values fall back one by one, and what does not belong there is not even looked at.
        let t = "\u{feff}kjh-theme = 1\nname = \"  A\\u0007\\nB  \"\ntheme = \"dark\"\nglass = 7\ntint = inf\naccent = \"javascript:\"\nground = \"url(x)\"\nfont = [1]\nstyle = \"calm\"\n[feeds]\ncalendars = [\"https://x\"]\n[general]\nwin_key = false";
        let s = Skin::parse(t, "x").unwrap();
        assert_eq!(s, Skin { name: "AB".into(), theme: Theme::Dark, style: MotionStyle::Calm, ..Skin::default() });
        assert_eq!(Skin::parse("kjh-theme = 1", "From the file").unwrap().name, "From the file");
        let long = format!("kjh-theme = 1\nname = \"{}\"\nfont = \"{}\"", "é".repeat(5000), "f".repeat(5000));
        let s = Skin::parse(&long, "").unwrap();
        assert_eq!((s.name.chars().count(), s.font.len()), (40, 80));
    }
    #[test]
    fn names() {
        let named = |n: &str| Skin { name: n.into(), ..Skin::default() };
        assert_eq!(named("a/b: c?").file(), "a-b- c-.kjhtheme");
        assert_eq!(named(" .. ").file(), "KJH Clean.kjhtheme");
        assert_eq!(free_name(&[named("Azul"), named("azul 2")], "AZUL"), "AZUL 3");
        assert_eq!(free_name(&[], "Azul"), "Azul");
    }
}
