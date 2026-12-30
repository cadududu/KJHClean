//! The user's own passwords: what is in the safe, and how its file is laid out. The encryption itself is done by
//! Windows, in `platform/safe.rs`.
use serde::{Deserialize, Serialize};

/// What the file begins with.
const MARK: &[u8; 6] = b"KJHP1\n";
/// How many rounds make a key out of the master password. Each guess costs a thief as many.
pub const ROUNDS: u32 = 1_000_000;
/// A file that asks for fewer was not written here, and one that asks for more would keep the program busy for ever.
const SANE: std::ops::RangeInclusive<u32> = 100_000..=20_000_000;
/// The fewest characters of a master password.
pub const SHORTEST: usize = 10;
/// Far more than anybody has. It keeps the file from growing without end.
pub const MOST: usize = 5000;
/// The mark, the rounds and the salt. They are not secret, but a change to them is noticed.
pub const HEAD: usize = 6 + 4 + 16;
pub const NONCE: usize = 12;
pub const TAG: usize = 16;
/// The file is filled up to a multiple of this, so that its size says little about what is in it.
const STEP: usize = 4096;

/// Overwrite memory that held a secret. Written so that the compiler does not leave it out.
pub fn wipe(b: &mut [u8]) {
    for x in b {
        unsafe { std::ptr::write_volatile(x, 0) };
    }
}

/// Text that is wiped when it is let go of, and that never shows up in a message about an error.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);
impl Secret {
    pub fn new(s: String) -> Secret {
        Secret(s)
    }
    pub fn show(&self) -> &str {
        &self.0
    }
}
impl Drop for Secret {
    fn drop(&mut self) {
        wipe(unsafe { self.0.as_bytes_mut() });
    }
}
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("***")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Login {
    pub id: u64,
    /// The website or program it is for.
    pub name: String,
    pub user: String,
    pub password: Secret,
}

/// What is in the safe, in the order of the names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Safe {
    pub logins: Vec<Login>,
}
impl Safe {
    pub fn get(&self, id: u64) -> Option<&Login> {
        self.logins.iter().find(|l| l.id == id)
    }
    /// `None` if it is full. Otherwise the number of the new one.
    pub fn add(&mut self, name: &str, user: &str, password: Secret) -> Option<u64> {
        if self.logins.len() >= MOST {
            return None;
        }
        let id = self.logins.iter().map(|l| l.id).max().unwrap_or(0).checked_add(1)?;
        self.logins.push(Login { id, name: name.trim().into(), user: user.trim().into(), password });
        self.sort();
        Some(id)
    }
    /// `false` if there is no such login any more.
    pub fn change(&mut self, id: u64, name: &str, user: &str, password: Secret) -> bool {
        let Some(l) = self.logins.iter_mut().find(|l| l.id == id) else { return false };
        *l = Login { id, name: name.trim().into(), user: user.trim().into(), password };
        self.sort();
        true
    }
    fn sort(&mut self) {
        self.logins.sort_by_cached_key(|l| (l.name.to_lowercase(), l.user.to_lowercase()));
    }
    /// Those with every word of the search in their name or user, whatever the accents. Passwords are not looked at.
    pub fn find(&self, query: &str) -> Vec<&Login> {
        let plain = |s: &str| s.chars().map(crate::search::fold).collect::<String>();
        let q = plain(query);
        self.logins
            .iter()
            .filter(|l| {
                let in_it = [plain(&l.name), plain(&l.user)].join(" ");
                q.split_whitespace().all(|w| in_it.contains(w))
            })
            .collect()
    }
    pub fn remove(&mut self, id: u64) {
        self.logins.retain(|l| l.id != id);
    }
    /// As text to be sealed. The caller wipes it.
    pub fn plain(&self) -> Vec<u8> {
        // Room for all of it at once: growing would leave copies behind.
        let room = self.logins.iter().map(|l| 100 + 6 * (l.name.len() + l.user.len() + l.password.0.len())).sum::<usize>();
        let mut b = Vec::with_capacity(room + 2 * STEP);
        serde_json::to_writer(&mut b, self).expect("plain data");
        b.resize(b.len().next_multiple_of(STEP), b' ');
        b
    }
    pub fn read(plain: &[u8]) -> Option<Safe> {
        serde_json::from_slice(plain).ok()
    }
}

/// Letters, digits and signs, without those that are easily taken for another, like l and 1.
const SIGNS: [&[u8]; 4] = [b"abcdefghijkmnpqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!#$%&*+-=?@_"];
/// How long a suggested password is. That is some 120 bits.
const LONG: usize = 20;
/// A strong password with something of each kind, as most websites ask for. `random` gives bytes that nobody can foretell.
pub fn suggest(mut random: impl FnMut() -> Option<u8>) -> Option<Secret> {
    let all = SIGNS.concat();
    loop {
        let mut s = String::with_capacity(LONG);
        while s.len() < LONG {
            // What lies past the last whole round would make some signs more likely than others.
            let b = random()? as usize;
            if b < 256 / all.len() * all.len() {
                s.push(all[b % all.len()] as char);
            }
        }
        let s = Secret(s);
        if SIGNS.iter().all(|kind| s.0.bytes().any(|c| kind.contains(&c))) {
            return Some(s);
        }
    }
}

/// The beginning of a file.
pub fn head(rounds: u32, salt: &[u8; 16]) -> [u8; HEAD] {
    let mut h = [0; HEAD];
    h[..6].copy_from_slice(MARK);
    h[6..10].copy_from_slice(&rounds.to_le_bytes());
    h[10..].copy_from_slice(salt);
    h
}

/// The parts of a file.
#[derive(Debug, PartialEq)]
pub struct Parts<'a> {
    pub head: [u8; HEAD],
    pub rounds: u32,
    pub nonce: [u8; NONCE],
    pub tag: [u8; TAG],
    pub sealed: &'a [u8],
}
impl Parts<'_> {
    pub fn salt(&self) -> &[u8] {
        &self.head[10..]
    }
}
/// `None` if this is no safe, or not all of one.
pub fn parts(b: &[u8]) -> Option<Parts<'_>> {
    let (head, b) = b.split_first_chunk::<HEAD>()?;
    let (nonce, b) = b.split_first_chunk::<NONCE>()?;
    let (tag, sealed) = b.split_first_chunk::<TAG>()?;
    let rounds = u32::from_le_bytes(head[6..10].try_into().ok()?);
    (head.starts_with(MARK) && SANE.contains(&rounds) && !sealed.is_empty()).then_some(Parts { head: *head, rounds, nonce: *nonce, tag: *tag, sealed })
}

/// What is wrong with a master password that somebody wants to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weak {
    Short,
    Different,
}
pub fn check(a: &str, b: &str) -> Result<(), Weak> {
    if a.chars().count() < SHORTEST {
        Err(Weak::Short)
    } else if a != b {
        Err(Weak::Different)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn some() -> Safe {
        let mut s = Safe::default();
        s.add(" Loja ", "ana", Secret::new("çã\"\\ 1".into()));
        s.add("banco", "ana@example.com", Secret::new(" com espaço ".into()));
        s
    }
    #[test]
    fn keeps_what_is_put_in() {
        let mut s = some();
        // By name, whatever the case, and the password exactly as it was typed.
        assert_eq!(s.logins.iter().map(|l| (l.id, l.name.as_str(), l.password.show())).collect::<Vec<_>>(), [(2, "banco", " com espaço "), (1, "Loja", "çã\"\\ 1")]);
        let b = s.plain();
        assert_eq!(b.len(), STEP);
        assert_eq!(Safe::read(&b).as_ref(), Some(&s));
        s.remove(1);
        assert_eq!((s.logins.len(), s.get(1)), (1, None));
        assert_eq!(s.add("a", "", Secret::default()), Some(3));
        assert_eq!(Safe::read(b"[1"), None);
        s.logins.resize(MOST, Login::default());
        assert_eq!(s.add("a", "", Secret::default()), None);
    }
    #[test]
    fn finds_and_changes() {
        let mut s = some();
        s.add("Café São João", "ze", Secret::new("banco".into()));
        let names = |s: &Safe, q: &str| s.find(q).iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s, "sao CAFE"), ["Café São João"]);
        assert_eq!(names(&s, "ana"), ["banco", "Loja"]);
        // By what it is called, never by the password.
        assert_eq!(names(&s, "banco"), ["banco"]);
        assert_eq!((names(&s, " ").len(), names(&s, "nada").len()), (3, 0));
        assert!(s.change(2, " Zebra ", "eu", Secret::new("nova".into())) && !s.change(9, "a", "", Secret::default()));
        assert_eq!(s.logins.iter().map(|l| (l.id, l.name.as_str())).collect::<Vec<_>>(), [(3, "Café São João"), (1, "Loja"), (2, "Zebra")]);
        assert_eq!(s.get(2).unwrap().password.show(), "nova");
    }
    #[test]
    fn suggested_passwords_are_strong() {
        let mut n = 1u32;
        let mut random = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Some((n >> 24) as u8)
        };
        let mut seen = std::collections::HashSet::new();
        for _ in 0..500 {
            let s = suggest(&mut random).unwrap();
            assert_eq!(s.show().len(), LONG);
            assert!(SIGNS.iter().all(|k| s.show().bytes().any(|c| k.contains(&c))));
            seen.extend(s.show().bytes());
        }
        assert_eq!(seen.len(), SIGNS.concat().len(), "all of them turn up");
        assert_eq!(suggest(|| None), None);
    }
    #[test]
    fn passwords_do_not_slip_into_messages() {
        let text = format!("{:?}", some());
        assert!(text.contains("banco") && !text.contains("espaço"), "{text}");
    }
    #[test]
    fn only_whole_files_are_taken_apart() {
        let file = |rounds| [&head(rounds, &[7; 16])[..], &[1; NONCE], &[2; TAG], b"x"].concat();
        let f = file(ROUNDS);
        let p = parts(&f).unwrap();
        assert_eq!((p.rounds, p.salt(), p.nonce, p.tag, p.sealed), (ROUNDS, &[7; 16][..], [1; NONCE], [2; TAG], &b"x"[..]));
        for n in 0..f.len() {
            assert_eq!(parts(&f[..n]), None, "{n}");
        }
        for rounds in [0, 1, 99_999, 20_000_001, u32::MAX] {
            assert_eq!(parts(&file(rounds)), None, "{rounds}");
        }
        assert_eq!(parts(&[b"x", &f[1..]].concat()), None);
    }
    #[test]
    fn master_passwords() {
        assert_eq!(check("curta", "curta"), Err(Weak::Short));
        assert_eq!(check("çççççççççç", "çççççççççç"), Ok(()));
        assert_eq!(check("uma frase longa", "uma frase longa "), Err(Weak::Different));
    }
}
