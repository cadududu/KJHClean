//! Shortcuts that can be chosen: a key together with Win, or with Ctrl and Alt.
use serde::{Deserialize, Serialize};

/// Written like `Win+Shift+A`; empty for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Combo {
    /// Which of the keys below are held.
    pub with: u8,
    /// The number Windows has for the key.
    pub key: u16,
}
pub const WIN: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;
pub const SHIFT: u8 = 8;
const HELD: [(u8, &str); 4] = [(WIN, "Win"), (CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];
/// Besides letters, digits and F1 to F12.
const NAMED: [(u16, &str); 5] = [(0x2D, "Insert"), (0x24, "Home"), (0x23, "End"), (0x21, "PageUp"), (0x22, "PageDown")];

/// Why some keys cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Those would get in the way of writing, or the key has no name here.
    Unfit,
    /// Windows, or this program, needs them for something that cannot be moved.
    Taken,
    Used(Shortcut),
}

impl Combo {
    pub const NONE: Combo = Combo { with: 0, key: 0 };
    pub const fn win(letter: char) -> Combo {
        Combo { with: WIN, key: letter as u16 }
    }
    pub fn some(self) -> bool {
        self.key != 0
    }
    /// In one number, 0 for none.
    pub const fn packed(self) -> u32 {
        (self.with as u32) << 16 | self.key as u32
    }
    pub fn unpack(n: u32) -> Combo {
        Combo { with: (n >> 16) as u8, key: n as u16 }
    }
    fn key_name(self) -> Option<String> {
        match self.key {
            k @ (0x30..=0x39 | 0x41..=0x5A) => Some((k as u8 as char).to_string()),
            k @ 0x70..=0x7B => Some(format!("F{}", k - 0x6F)),
            k => NAMED.iter().find(|n| n.0 == k).map(|n| n.1.into()),
        }
    }
    fn join(self, with: &str) -> String {
        let Some(k) = self.key_name() else { return String::new() };
        HELD.iter().filter(|h| self.with & h.0 != 0).map(|h| h.1).chain([k.as_str()]).collect::<Vec<_>>().join(with)
    }
    /// For people.
    pub fn label(self) -> String {
        self.join(" + ")
    }
    fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo::NONE;
        for p in s.split('+').map(str::trim) {
            if c.some() {
                // Something after the key.
                return None;
            }
            match HELD.iter().find(|h| h.1.eq_ignore_ascii_case(p)) {
                Some(h) => c.with |= h.0,
                None => c.key = (0x21..=0x7B).find(|k| Combo { with: 0, key: *k }.key_name().is_some_and(|n| n.eq_ignore_ascii_case(p)))?,
            }
        }
        c.fit().is_none().then_some(c)
    }
    /// What is wrong with it, whatever the others are.
    pub fn fit(self) -> Option<Trouble> {
        // Ctrl+Shift or Alt alone belong to the programs.
        if self.key_name().is_none() || self.with & WIN == 0 && self.with & (CTRL | ALT) != CTRL | ALT {
            return Some(Trouble::Unfit);
        }
        let plain = self.with & !SHIFT == WIN;
        let taken = match self.key {
            // The apps on the bar.
            0x31..=0x39 => plain,
            // Locking cannot be prevented, and screenshots stay with Windows.
            0x4C => self.with == WIN,
            0x53 => self.with == WIN | SHIFT,
            _ => false,
        };
        taken.then_some(Trouble::Taken)
    }
    /// Does Windows do something with these, too?
    pub fn of_windows(self) -> bool {
        self.with == WIN && char::from_u32(self.key as u32).is_some_and(|c| "ABCDEFGHIKMNOPQRSTUVWXZ".contains(c))
    }
}
impl From<String> for Combo {
    fn from(s: String) -> Combo {
        Combo::parse(&s).unwrap_or_default()
    }
}
impl From<Combo> for String {
    fn from(c: Combo) -> String {
        c.join("+")
    }
}

/// What can be reached with keys of one's own choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Search,
    Quick,
    Tray,
    Clips,
    Home,
    Todo,
    Settings,
}
impl Shortcut {
    pub const ALL: [Shortcut; 7] = [Shortcut::Search, Shortcut::Quick, Shortcut::Tray, Shortcut::Clips, Shortcut::Home, Shortcut::Todo, Shortcut::Settings];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub search: Combo,
    pub quick: Combo,
    pub tray: Combo,
    pub clips: Combo,
    pub home: Combo,
    pub todo: Combo,
    pub settings: Combo,
}
impl Default for Keys {
    fn default() -> Self {
        let none = Combo::NONE;
        Self { search: Combo::win('S'), quick: Combo::win('A'), tray: Combo::win('B'), clips: Combo::win('V'), home: none, todo: none, settings: none }
    }
}
impl Keys {
    pub fn get(&self, s: Shortcut) -> Combo {
        match s {
            Shortcut::Search => self.search,
            Shortcut::Quick => self.quick,
            Shortcut::Tray => self.tray,
            Shortcut::Clips => self.clips,
            Shortcut::Home => self.home,
            Shortcut::Todo => self.todo,
            Shortcut::Settings => self.settings,
        }
    }
    pub fn set(&mut self, s: Shortcut, c: Combo) {
        *match s {
            Shortcut::Search => &mut self.search,
            Shortcut::Quick => &mut self.quick,
            Shortcut::Tray => &mut self.tray,
            Shortcut::Clips => &mut self.clips,
            Shortcut::Home => &mut self.home,
            Shortcut::Todo => &mut self.todo,
            Shortcut::Settings => &mut self.settings,
        } = c;
    }
    /// What stands in the way of these keys for `s`.
    pub fn trouble(&self, s: Shortcut, c: Combo) -> Option<Trouble> {
        c.fit().or_else(|| Shortcut::ALL.into_iter().find(|o| *o != s && self.get(*o) == c).map(Trouble::Used))
    }
    /// A file changed by hand may have the same keys twice; the first one has them.
    pub fn repair(&mut self) {
        for (n, s) in Shortcut::ALL.into_iter().enumerate() {
            if self.get(s).some() && Shortcut::ALL[..n].iter().any(|o| self.get(*o) == self.get(s)) {
                self.set(s, Combo::NONE);
            }
        }
    }
    /// Win+Q is the search as well, as in Windows, unless somebody chose something about either.
    pub fn also_search(&self) -> Combo {
        let q = Combo::win('Q');
        if self.search == Keys::default().search && Shortcut::ALL.iter().all(|s| self.get(*s) != q) {
            q
        } else {
            Combo::NONE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn combo(s: &str) -> Combo {
        Combo::from(s.to_string())
    }
    #[test]
    fn written_and_read() {
        for s in ["Win+S", "Win+Shift+F5", "Ctrl+Alt+Q", "Ctrl+Alt+Shift+0", "Win+PageDown"] {
            assert_eq!(String::from(combo(s)), s);
            assert_eq!(Combo::unpack(combo(s).packed()), combo(s));
        }
        assert_eq!(combo(" ctrl + ALT + q "), combo("Ctrl+Alt+Q"));
        assert_eq!(combo("Win+Shift+A").label(), "Win + Shift + A");
        for s in ["", "+", "Win", "A", "Ctrl+A", "Alt+F4", "Shift+Alt+B", "Win+A+B", "Win+Tab", "Win+Esc", "Win+L", "Win+3", "Win+Shift+3", "Win+Shift+S", "Hyper+A"] {
            assert_eq!(combo(s), Combo::NONE, "{s}");
        }
        assert!(combo("Win+D").of_windows() && !combo("Win+J").of_windows() && !combo("Ctrl+Alt+D").of_windows());
    }
    #[test]
    fn no_keys_for_two_things() {
        let mut k = Keys::default();
        assert_eq!(k.trouble(Shortcut::Home, Combo::win('A')), Some(Trouble::Used(Shortcut::Quick)));
        assert_eq!(k.trouble(Shortcut::Quick, Combo::win('A')), None);
        assert_eq!(k.trouble(Shortcut::Home, Combo::win('L')), Some(Trouble::Taken));
        assert_eq!(k.trouble(Shortcut::Home, Combo { with: CTRL, key: 0x41 }), Some(Trouble::Unfit));
        assert_eq!(k.also_search(), Combo::win('Q'));
        k.home = Combo::win('Q');
        assert_eq!(k.also_search(), Combo::NONE);
        k.settings = Combo::win('S');
        k.repair();
        assert_eq!((k.search, k.home, k.settings), (Combo::win('S'), Combo::win('Q'), Combo::NONE));
        // Several without any are fine.
        assert_eq!(k.todo, Combo::NONE);
    }
}
