//! Just enough IMAP (RFC 3501) to hear of new messages and to read one. The box is opened with EXAMINE, for looking
//! only, and messages are fetched with PEEK. The one thing that is ever changed is the mark `\\Seen`, on a message that
//! the user has opened. Nothing is moved, deleted or sent.
use crate::mail::Letter;
use std::time::Duration;

/// Bytes to and from the server, already encrypted.
pub trait Wire {
    fn send(&mut self, b: &[u8]) -> Option<()>;
    /// `Ok(None)`: nothing came in that time. `Err`: the connection is gone.
    #[allow(clippy::result_unit_err)]
    fn receive(&mut self, wait: Duration) -> Result<Option<Vec<u8>>, ()>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Wrong address or password. Trying again would only lock the account.
    Refused,
    /// Try again later.
    Lost,
}
use Trouble::*;

/// How long an answer may take.
const SOON: Duration = Duration::from_secs(30);
/// A line or a message longer than this is no answer to what we ask.
const LINE: usize = 64 << 10;
const PIECE: usize = 2 * crate::mail::WHOLE;
/// Google says so when it is only busy, or when the phone and other programs hold all the connections there may be.
const BUSY: [&str; 5] = ["[UNAVAILABLE]", "[INUSE]", "[LIMIT]", "simultaneous connections", "bandwidth limits"];
/// Messages looked at in one go, the newest ones.
const FEW: u32 = 10;
/// Lines of the inbox that are shown.
pub const SHOWN: u32 = 50;

/// What is known about a new message, and the beginning of it.
pub type Arrived = (Option<Letter>, Vec<u8>);
/// A line, with the longer pieces that belong to it.
#[derive(Default)]
struct Reply {
    line: String,
    pieces: Vec<Vec<u8>>,
}
/// Where in the box we are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Another number here means that the others have a new meaning.
    pub validity: u32,
    /// The next message will have this number or a higher one.
    pub next: u32,
}
pub struct Session<W: Wire> {
    wire: W,
    got: Vec<u8>,
    count: u32,
    idles: bool,
    /// Knows how to search the way Gmail does.
    sorts: bool,
    /// Messages in the box.
    total: u32,
}

impl<W: Wire> Session<W> {
    pub fn open(wire: W) -> Result<Self, Trouble> {
        let mut s = Session { wire, got: vec![], count: 0, idles: false, sorts: false, total: 0 };
        let hello = s.reply(SOON)?.ok_or(Lost)?;
        if hello.line.starts_with("* OK") {
            Ok(s)
        } else {
            Err(Lost)
        }
    }
    pub fn login(&mut self, user: &str, password: &str) -> Result<(), Trouble> {
        // Neither can end the line and begin a command of its own.
        let fine = |s: &str| !s.is_empty() && s.bytes().all(|b| (b' '..=b'~').contains(&b));
        if !fine(user) || !fine(password) {
            return Err(Refused);
        }
        let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        self.ask(&format!("LOGIN \"{}\" \"{}\"", q(user), q(password)), Refused, |_| ())?;
        let (mut idles, mut sorts) = (false, false);
        self.ask("CAPABILITY", Lost, |r| {
            let can = |what: &str| r.line.starts_with("* CAPABILITY") && r.line.split(' ').any(|w| w == what);
            idles |= can("IDLE");
            sorts |= can("X-GM-EXT-1");
        })?;
        (self.idles, self.sorts) = (idles, sorts);
        Ok(())
    }
    /// Open the box, for looking only.
    pub fn look(&mut self) -> Result<Place, Trouble> {
        let mut p = Place { validity: 0, next: 0 };
        let number = |l: &str, name: &str| l.split_once(name)?.1.split(']').next()?.trim().parse::<u32>().ok();
        self.ask("EXAMINE INBOX", Lost, |r| {
            p.validity = number(&r.line, "[UIDVALIDITY ").unwrap_or(p.validity);
            p.next = number(&r.line, "[UIDNEXT ").unwrap_or(p.next);
        })?;
        if p.next == 0 {
            return Err(Lost);
        }
        Ok(p)
    }
    fn search(&mut self, what: &str, no: Trouble) -> Result<Vec<u32>, Trouble> {
        let mut ids: Vec<u32> = vec![];
        self.ask(&format!("UID SEARCH {what}"), no, |r| {
            if let Some(l) = r.line.strip_prefix("* SEARCH") {
                ids.extend(l.split_whitespace().filter_map(|n| n.parse::<u32>().ok()));
            }
        })?;
        Ok(ids)
    }
    /// Which of the messages from that number on are advertising or come from social networks, as far as Gmail knows.
    pub fn noise(&mut self, from: u32) -> Result<Vec<u32>, Trouble> {
        if !self.sorts {
            return Ok(vec![]);
        }
        match self.search(&format!("UID {from}:* X-GM-RAW \"category:promotions OR category:social\""), Refused) {
            Err(Refused) => Ok(vec![]),
            r => r,
        }
    }
    /// The messages from that number on, at most a few. `place` moves behind them.
    pub fn fresh(&mut self, place: &mut Place) -> Result<Vec<Arrived>, Trouble> {
        let mut ids = self.search(&format!("UID {}:*", place.next), Lost)?;
        // `*` is the last message, even when that one is older.
        ids.retain(|i| *i >= place.next);
        ids.sort_unstable();
        ids.dedup();
        let Some(last) = ids.last().copied() else { return Ok(vec![]) };
        let mut out = vec![];
        for id in &ids[ids.len().saturating_sub(FEW as usize)..] {
            self.ask(&format!("UID FETCH {id} (UID FLAGS INTERNALDATE X-GM-THRID BODY.PEEK[]<0.{}>)", crate::mail::MOST), Lost, |r| {
                if r.line.contains(" FETCH ") {
                    out.extend(r.pieces.pop().map(|p| (Letter::new(&r.line, &p), p)));
                }
            })?;
        }
        place.next = last.saturating_add(1);
        Ok(out)
    }
    /// The newest messages, only who wrote, about what, when, and whether it was read. The newest one first.
    pub fn list(&mut self) -> Result<Vec<Letter>, Trouble> {
        let mut out = vec![];
        if self.total == 0 {
            return Ok(out);
        }
        let from = self.total.saturating_sub(SHOWN - 1).max(1);
        self.ask(&format!("FETCH {from}:* (UID FLAGS INTERNALDATE X-GM-THRID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)]<0.4096>)"), Lost, |r| {
            if let Some(l) = r.pieces.first().and_then(|p| Letter::new(&r.line, p)).filter(|_| out.len() < 2 * SHOWN as usize) {
                out.push(l);
            }
        })?;
        out.sort_by_key(|l| std::cmp::Reverse((l.at, l.id)));
        out.truncate(SHOWN as usize);
        Ok(out)
    }
    /// One message, to be read by the user, and whether it was read before. `None`: it is gone, or the number now means
    /// another one.
    pub fn open_one(&mut self, id: u32, thread: u64) -> Result<Option<(Vec<u8>, bool)>, Trouble> {
        let mut out = None;
        self.ask(&format!("UID FETCH {id} (UID X-GM-THRID FLAGS BODY.PEEK[]<0.{}>)", crate::mail::WHOLE), Lost, |r| {
            let has = |name: &str, n: u64| r.line.split_once(name).is_some_and(|x| x.1.split([' ', ')']).next() == Some(&n.to_string()));
            if r.line.contains(" FETCH ") && has("UID ", id.into()) && has("X-GM-THRID ", thread) {
                let seen = r.line.split_once("FLAGS (").and_then(|x| x.1.split(')').next()).is_some_and(|f| f.contains("\\Seen"));
                out = r.pieces.pop().map(|p| (p, seen));
            }
        })?;
        Ok(out)
    }
    /// Mark one message as read. The box is open for changes only for this long.
    pub fn mark_read(&mut self, id: u32, place: &Place) -> Result<(), Trouble> {
        let same = format!("[UIDVALIDITY {}]", place.validity);
        let mut fits = false;
        self.ask("SELECT INBOX", Lost, |r| fits |= r.line.contains(&same))?;
        if fits {
            match self.ask(&format!("UID STORE {id} +FLAGS.SILENT (\\Seen)"), Refused, |_| ()) {
                // It was read all the same.
                Err(Refused) | Ok(()) => {}
                e => return e,
            }
        }
        self.look().map(|_| ())
    }
    /// Until something happens in the box, or that long. Servers that cannot tell are asked again after `else_after`.
    /// With `all`, messages that are read or deleted elsewhere count as well.
    pub fn wait(&mut self, most: Duration, else_after: Duration, all: bool) -> Result<(), Trouble> {
        if !self.idles {
            // Nothing may come now but a goodbye.
            return match self.reply(else_after)? {
                Some(r) if r.line.starts_with("* BYE") => Err(Lost),
                _ => self.ask("NOOP", Lost, |_| ()),
            };
        }
        let tag = self.command("IDLE")?;
        loop {
            match self.reply(SOON)? {
                Some(r) if r.line.starts_with('+') => break,
                Some(r) if r.line.starts_with("* ") && !r.line.starts_with("* BYE") => {}
                _ => return Err(Lost),
            }
        }
        while let Some(r) = self.reply(most)? {
            if r.line.starts_with("* BYE") || !r.line.starts_with("* ") {
                return Err(Lost);
            }
            if r.line.ends_with(" EXISTS") || all && (r.line.contains(" FETCH ") || r.line.ends_with(" EXPUNGE")) {
                break;
            }
        }
        self.wire.send(b"DONE\r\n").ok_or(Lost)?;
        self.finish(&tag, Lost, |_| ())
    }

    fn command(&mut self, c: &str) -> Result<String, Trouble> {
        self.count += 1;
        let tag = format!("k{}", self.count);
        self.wire.send(format!("{tag} {c}\r\n").as_bytes()).ok_or(Lost)?;
        Ok(tag)
    }
    /// `no` is what a refusal means.
    fn ask(&mut self, c: &str, no: Trouble, each: impl FnMut(&mut Reply)) -> Result<(), Trouble> {
        let tag = self.command(c)?;
        self.finish(&tag, no, each)
    }
    fn finish(&mut self, tag: &str, no: Trouble, mut each: impl FnMut(&mut Reply)) -> Result<(), Trouble> {
        // One that talks for ever does not keep us for ever.
        for _ in 0..10_000 {
            let mut r = self.reply(SOON)?.ok_or(Lost)?;
            match r.line.strip_prefix(tag).and_then(|l| l.strip_prefix(' ')) {
                Some(l) if l.starts_with("OK") => return Ok(()),
                Some(l) if l.starts_with("NO") && !BUSY.iter().any(|b| l.contains(b)) => return Err(no),
                Some(_) => return Err(Lost),
                None if r.line.starts_with("* BYE") => return Err(Lost),
                None => each(&mut r),
            }
        }
        Err(Lost)
    }
    /// The server says by itself how many messages there are.
    fn count_box(&mut self, line: &str) {
        let mut w = line.split(' ');
        if let (Some("*"), Some(Ok(n)), Some(what), None) = (w.next(), w.next().map(str::parse::<u32>), w.next(), w.next()) {
            match what {
                "EXISTS" => self.total = n,
                "EXPUNGE" => self.total = self.total.saturating_sub(1),
                _ => {}
            }
        }
    }
    fn more(&mut self, wait: Duration) -> Result<bool, Trouble> {
        let b = self.wire.receive(wait).map_err(|_| Lost)?;
        Ok(b.map(|b| self.got.extend(b)).is_some())
    }
    /// `None` when nothing came. Half a reply is waited for.
    fn reply(&mut self, wait: Duration) -> Result<Option<Reply>, Trouble> {
        let (mut r, mut wait) = (Reply::default(), wait);
        loop {
            let end = loop {
                match self.got.iter().position(|b| *b == b'\n') {
                    Some(i) => break i,
                    None if self.got.len() > LINE => return Err(Lost),
                    None => {
                        let begun = !self.got.is_empty() || !r.line.is_empty();
                        if !self.more(if begun { SOON } else { wait })? {
                            return if begun { Err(Lost) } else { Ok(None) };
                        }
                    }
                }
            };
            let line: Vec<u8> = self.got.drain(..=end).collect();
            r.line.push_str(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']));
            if r.line.len() > LINE {
                return Err(Lost);
            }
            // `{123}` at the end: so many bytes follow, and then the line goes on.
            let Some(n) = r.line.strip_suffix('}').and_then(|l| l.rsplit_once('{')).and_then(|l| l.1.parse::<usize>().ok()) else {
                self.count_box(&r.line);
                return Ok(Some(r));
            };
            if n > PIECE || r.pieces.len() > 8 {
                return Err(Lost);
            }
            while self.got.len() < n {
                if !self.more(SOON)? {
                    return Err(Lost);
                }
            }
            r.pieces.push(self.got.drain(..n).collect());
            wait = SOON;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    /// Answers in turn, and remembers what it was asked.
    struct Fake(VecDeque<Option<Vec<u8>>>, Rc<RefCell<String>>);
    impl Wire for Fake {
        fn send(&mut self, b: &[u8]) -> Option<()> {
            self.1.borrow_mut().push_str(std::str::from_utf8(b).unwrap());
            Some(())
        }
        fn receive(&mut self, _: Duration) -> Result<Option<Vec<u8>>, ()> {
            self.0.pop_front().ok_or(())
        }
    }
    fn fake(answers: &[&str]) -> (Fake, Rc<RefCell<String>>) {
        let said = Rc::new(RefCell::new(String::new()));
        (Fake(answers.iter().map(|a| (!a.is_empty()).then(|| a.replace('\n', "\r\n").into_bytes())).collect(), said.clone()), said)
    }
    const HI: &str = "* OK hello\n";

    #[test]
    fn hears_of_a_new_message() {
        let (w, said) = fake(&[
            HI,
            "k1 OK in\n* CAPABILITY IMAP4rev1 IDLE X-GM-EXT-1\nk2 OK\n",
            "* 3 EXISTS\n* OK [UIDVALIDITY 7] x\n* OK [UIDN",
            "EXT 42] next\nk3 OK [READ-ONLY]\n",
            "+ idling\n",
            "",
            "k4 OK\n",
            "+ idling\n* 4 EXISTS\n",
            "k5 OK\n",
            "* SEARCH 41 42\nk6 OK\n",
            "* 4 FETCH (X-GM-THRID 9 UID 42 FLAGS () INTERNALDATE \"17-Jul-2026 02:44:25 -0700\" BODY[]<0> {14}\nSubject:",
            " a\n\n)\nk7 OK\n",
            "* SEARCH 42\nk8 OK\n",
            "k9 NO cannot\n",
        ]);
        let mut s = Session::open(w).ok().unwrap();
        s.login("a@b", &["p", "w"].join("\"")).unwrap();
        let mut p = s.look().unwrap();
        assert_eq!(p, Place { validity: 7, next: 42 });
        s.wait(SOON, SOON, false).unwrap();
        s.wait(SOON, SOON, false).unwrap();
        let new = s.fresh(&mut p).unwrap();
        assert_eq!(new[0].1, b"Subject: a\r\n\r\n");
        assert_eq!(new[0].0.as_ref().map(|l| (l.id, l.subject.as_str(), l.seen)), Some((42, "a", false)));
        assert_eq!((s.noise(42), s.noise(42)), (Ok(vec![42]), Ok(vec![])));
        assert_eq!(p.next, 43);
        let said = said.borrow();
        assert!(
            said.starts_with("k1 LOGIN \"a@b\" \"p\\\"w\"\r\n")
                && said.contains("k3 EXAMINE INBOX\r\n")
                && said.contains("k6 UID SEARCH UID 42:*\r\nk7 UID FETCH 42 (UID FLAGS INTERNALDATE X-GM-THRID BODY.PEEK[]<0.")
        );
        // Nothing that could change the box.
        for bad in ["SELECT", "STORE", "EXPUNGE", "COPY", "MOVE", "APPEND", "DELETE"] {
            assert!(!said.contains(bad), "{bad}");
        }
    }
    #[test]
    fn lists_the_newest() {
        let line = |n: u32, flags: &str, day: u8| {
            format!("* {n} FETCH (X-GM-THRID 9 UID {} FLAGS ({flags}) INTERNALDATE \" {day}-Dec-2026 10:00:00 +0000\" BODY[HEADER.FIELDS (FROM SUBJECT)]<0> {{20}}\nFrom: a\nSubject:b\n)\n", n + 100)
        };
        let (w, said) = fake(&[
            HI,
            "* 80 EXISTS\n* OK [UIDNEXT 181] next\nk1 OK\n",
            "+ idling\n* 80 EXPUNGE\n",
            "k2 OK\n",
            &format!("{}{}* 3 FETCH (FLAGS (\\Seen))\nk3 OK\n", line(78, "\\Seen", 8), line(79, "", 9)),
        ]);
        let mut s = Session::open(w).ok().unwrap();
        s.idles = true;
        s.look().unwrap();
        s.wait(SOON, SOON, true).unwrap();
        let l = s.list().unwrap();
        assert_eq!(l.iter().map(|l| (l.id, l.seen, l.subject.as_str())).collect::<Vec<_>>(), [(179, false, "b"), (178, true, "b")]);
        assert!(said.borrow().contains("k3 FETCH 30:* (UID FLAGS "));
    }
    #[test]
    fn opens_one_and_marks_only_that() {
        let mark = "* OK [UIDVALIDITY 7] x\n* OK [UIDNEXT 50] x\n";
        let (w, said) = fake(&[
            HI,
            &format!("{mark}k1 OK\n"),
            "* 2 FETCH (FLAGS (\\Seen))\n* 3 FETCH (X-GM-THRID 9 UID 42 FLAGS (\\Flagged) BODY[]<0> {6}\na\n\nb)\nk2 OK\n",
            &format!("{mark}k3 OK\n"),
            "k4 NO not now\n",
            &format!("{mark}k5 OK\n"),
            // The number belongs to another conversation.
            "* 3 FETCH (X-GM-THRID 91 UID 42 FLAGS () BODY[]<0> {1}\na)\nk6 OK\n",
            "k7 OK\n",
            "* OK [UIDVALIDITY 8] x\nk8 OK\n",
            &format!("{mark}k9 OK\n"),
        ]);
        let mut s = Session::open(w).ok().unwrap();
        let p = s.look().unwrap();
        assert_eq!(s.open_one(42, 9).unwrap(), Some((b"a\r\n\r\nb".to_vec(), false)));
        s.mark_read(42, &p).unwrap();
        assert_eq!(s.open_one(42, 9), Ok(None));
        assert_eq!(s.open_one(42, 9), Ok(None));
        // Another box by now: nothing is marked in it.
        s.mark_read(42, &p).unwrap();
        let said = said.borrow();
        assert_eq!(said.matches("STORE").count(), 1);
        assert!(said.contains("k3 SELECT INBOX\r\nk4 UID STORE 42 +FLAGS.SILENT (\\Seen)\r\nk5 EXAMINE INBOX\r\n") && said.ends_with("k9 EXAMINE INBOX\r\n"));
    }
    #[test]
    fn a_refusal_is_not_a_lost_connection() {
        let login = |a: &str| {
            let (w, _) = fake(&[HI, a]);
            Session::open(w).ok().unwrap().login("a", &"no".repeat(8))
        };
        assert_eq!(login("k1 NO [AUTHENTICATIONFAILED] Invalid credentials\n"), Err(Refused));
        for a in ["k1 NO [UNAVAILABLE] later\n", "k1 NO [ALERT] Too many simultaneous connections. (Failure)\n", "k1 BAD what\n", "* BYE\n", "", "k1 O"] {
            assert_eq!(login(a), Err(Lost), "{a}");
        }
        let (w, said) = fake(&[HI]);
        assert_eq!(Session::open(w).ok().unwrap().login("a\r\nx DELETE INBOX", &"no".repeat(8)), Err(Refused));
        assert!(said.borrow().is_empty());
        assert!(Session::open(fake(&["* BYE\n"]).0).is_err());
    }
    #[test]
    fn nothing_endless_is_taken() {
        for a in [format!("* {}", "x".repeat(LINE + 1)), format!("* 1 FETCH (BODY[] {{{}}}\n", PIECE + 1), "* 1 FETCH {99999999999999999999999}\n".into()] {
            let (w, _) = fake(&[HI, &a]);
            assert_eq!(Session::open(w).ok().unwrap().look(), Err(Lost));
        }
    }
}
