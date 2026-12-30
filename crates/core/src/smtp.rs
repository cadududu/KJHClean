//! Just enough SMTP (RFC 5321) to send one short answer, over a connection that is encrypted from its first byte.
use crate::imap::Wire;
use std::time::Duration;

/// How long the server may take to answer.
const SOON: Duration = Duration::from_secs(30);
/// No answer is longer.
const MOST: usize = 64 << 10;

/// An answer to a message, only words.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub to: String,
    pub subject: String,
    pub text: String,
    /// The `Message-ID` it belongs to, so that it stands in the same conversation.
    pub about: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// It has not been sent.
    Unsent,
    /// The connection broke after everything was said. It may have been sent.
    Unsure,
}
use Failed::*;

/// An address that can stand in a command without ending it.
pub fn plain(address: &str) -> bool {
    let fine = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.@".contains(&b);
    let halves = address.split_once('@');
    address.len() < 255 && address.bytes().all(fine) && halves.is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@') && !b.starts_with('.') && !b.ends_with('.'))
}
/// The same for the name of a message.
pub fn name(id: &str) -> bool {
    id.len() < 500 && id.len() > 2 && id.starts_with('<') && id.ends_with('>') && id[1..id.len() - 1].bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'<' | b'>'))
}

pub fn send(mut wire: impl Wire, from: &str, password: &str, a: &Answer) -> Result<(), Failed> {
    if !plain(from) || !plain(&a.to) || a.text.trim().is_empty() {
        return Err(Unsent);
    }
    let mut got = vec![];
    let mut ask = |c: &str, want: u16| {
        if !c.is_empty() {
            wire.send(c.as_bytes()).ok_or(None)?;
        }
        match answer(&mut wire, &mut got) {
            Some(n) if n == want => Ok(()),
            n => Err(n),
        }
    };
    let mut before = || -> Result<(), Option<u16>> {
        ask("", 220)?;
        // Not the name of this computer: it is nobody's business.
        ask("EHLO [127.0.0.1]\r\n", 250)?;
        ask(&format!("AUTH PLAIN {}\r\n", base64(format!("\0{from}\0{password}").as_bytes())), 235)?;
        ask(&format!("MAIL FROM:<{from}>\r\n"), 250)?;
        ask(&format!("RCPT TO:<{}>\r\n", a.to), 250)?;
        ask("DATA\r\n", 354)
    };
    before().map_err(|_| Unsent)?;
    // Only a clear no means no.
    ask(&format!("{}\r\n.\r\n", message(from, a)), 250).map_err(|n| if n.is_some_and(|n| n >= 400) { Unsent } else { Unsure })?;
    let _ = wire.send(b"QUIT\r\n");
    Ok(())
}
/// The number of the next answer. It may have several lines: `250-first`, `250 last`.
fn answer(wire: &mut impl Wire, got: &mut Vec<u8>) -> Option<u16> {
    loop {
        while let Some(i) = got.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = got.drain(..=i).collect();
            let n = std::str::from_utf8(line.get(..3)?).ok()?.parse().ok()?;
            if line.get(3) != Some(&b'-') {
                return Some(n);
            }
        }
        if got.len() > MOST {
            return None;
        }
        got.extend(wire.receive(SOON).ok()??);
    }
}
/// The date and the number of the message are for Gmail to add. The words are in base64, so no line of theirs can end
/// the message or begin with anything.
fn message(from: &str, a: &Answer) -> String {
    let again = a.subject.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("re:"));
    let subject = if again { a.subject.clone() } else { format!("Re: {}", a.subject) };
    let mut m = format!("From: <{from}>\r\nTo: <{}>\r\nSubject: {}\r\n", a.to, coded(&subject));
    if let Some(id) = a.about.as_ref().filter(|i| name(i)) {
        m += &format!("In-Reply-To: {id}\r\nReferences: {id}\r\n");
    }
    m += "MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n";
    for l in base64(a.text.trim().as_bytes()).as_bytes().chunks(76) {
        m.extend(l.iter().map(|b| *b as char));
        m += "\r\n";
    }
    m.truncate(m.len() - 2);
    m
}
/// Words for the head of a message, in pieces that are short enough and never split a letter.
fn coded(s: &str) -> String {
    let (mut out, mut piece) = (vec![], String::new());
    for c in s.chars().filter(|c| !c.is_control()) {
        if piece.len() + c.len_utf8() > 42 {
            out.push(std::mem::take(&mut piece));
        }
        piece.push(c);
    }
    out.push(piece);
    out.iter().map(|p| format!("=?UTF-8?B?{}?=", base64(p.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}
fn base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { SIGNS[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct Fake<'a>(VecDeque<&'a str>, &'a mut String);
    impl Wire for Fake<'_> {
        fn send(&mut self, b: &[u8]) -> Option<()> {
            self.1.push_str(std::str::from_utf8(b).unwrap());
            Some(())
        }
        fn receive(&mut self, _: Duration) -> Result<Option<Vec<u8>>, ()> {
            self.0.pop_front().map(|s| Some(s.as_bytes().to_vec())).ok_or(())
        }
    }
    fn letter() -> Answer {
        Answer { to: "leo@example.com".into(), subject: "Fotos da viagem de domingo, as da trilha também".into(), text: "Que ótimo!\r\n.\r\nQUIT".into(), about: Some("<a.1@example.com>".into()) }
    }
    const YES: [&str; 7] = ["220 hi\r\n", "250-one\r\n250-t", "wo\r\n250 three\r\n", "235 in\r\n", "250 ok\r\n250 ok\r\n", "354 go\r\n", "250 sent\r\n"];
    #[test]
    fn sends_one_answer() {
        let mut said = String::new();
        let secret = "x".repeat(16);
        assert_eq!(send(Fake(YES.into(), &mut said), "ana@gmail.com", &secret, &letter()), Ok(()));
        assert!(said.starts_with(&format!(
            "EHLO [127.0.0.1]\r\nAUTH PLAIN {}\r\nMAIL FROM:<ana@gmail.com>\r\nRCPT TO:<leo@example.com>\r\nDATA\r\nFrom: ",
            base64(format!("\0ana@gmail.com\0{secret}").as_bytes())
        )));
        assert!(said.contains("\r\nIn-Reply-To: <a.1@example.com>\r\n") && said.ends_with("\r\n.\r\nQUIT\r\n"));
        // What the user wrote cannot end the message.
        assert_eq!((said.matches("\r\n.\r\n").count(), said.matches("QUIT").count()), (1, 1));
        let raw = said.split_once("DATA\r\n").unwrap().1.split_once("\r\n.\r\n").unwrap().0;
        assert!(raw.lines().all(|l| l.len() <= 78));
        let back = crate::mail::read(raw.as_bytes());
        assert_eq!((back.subject.as_str(), back.text.trim_end()), ("Re: Fotos da viagem de domingo, as da trilha também", "Que ótimo!\r\n.\r\nQUIT"));
    }
    #[test]
    fn knows_whether_it_went_out() {
        let go = |n: usize, last: &str| {
            let mut v: VecDeque<_> = YES[..n].iter().copied().collect();
            v.extend((!last.is_empty()).then_some(last));
            send(Fake(v, &mut String::new()), "ana@gmail.com", &"no".repeat(8), &letter())
        };
        assert_eq!(go(3, "535 no\r\n"), Err(Unsent));
        assert_eq!(go(4, "550 nobody\r\n"), Err(Unsent));
        assert_eq!(go(6, "552 too much\r\n"), Err(Unsent));
        assert_eq!(go(6, ""), Err(Unsure));
        for n in 0..6 {
            assert_eq!(go(n, ""), Err(Unsent), "{n}");
        }
    }
    #[test]
    fn nothing_gets_into_a_command() {
        for bad in ["", "a", "a@b", "a@b.c>", "a b@c.d", "a@b.c\r\nDATA", "@b.c", "a@b@c.d", "a@.c", "é@b.c"] {
            assert!(!plain(bad), "{bad}");
            let mut said = String::new();
            assert_eq!(send(Fake(YES.into(), &mut said), "ana@gmail.com", &"no".repeat(8), &Answer { to: bad.into(), ..letter() }), Err(Unsent));
            assert!(said.is_empty());
        }
        assert!(plain("o'neil+x@mail.example.com") && name("<a@b>"));
        assert!(!name("<a@b>\r\nBcc: x@y.z") && !name("<a> <b>") && !name("<>"));
    }
}
