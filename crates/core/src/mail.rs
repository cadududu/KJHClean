//! Finds the login code in an e-mail. Whatever else the message says is let go of right away.
use crate::codes;

/// More of a message than this is not asked for. Codes stand near the top.
pub const MOST: usize = 128 << 10;
/// Parts inside of parts: nobody honest nests them deeper.
const DEPTH: usize = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mail {
    pub from: String,
    pub subject: String,
    /// The words, one line for each line that can be seen.
    pub text: String,
}

/// One line of the inbox: enough to know whether to open it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub id: u32,
    /// The number of the conversation at Gmail, for its page there.
    pub thread: u64,
    pub from: String,
    pub subject: String,
    /// When it came, in seconds since 1970, UTC.
    pub at: i64,
    pub seen: bool,
}
impl Letter {
    /// From what the server says about a message, and the lines of its head.
    pub fn new(line: &str, head: &[u8]) -> Option<Letter> {
        let after = |name: &str| line.split_once(name).map(|x| x.1);
        let number = |name: &str| after(name)?.split([' ', ')']).next()?.parse::<u64>().ok();
        let flags = after("FLAGS (")?.split(')').next()?;
        Some(Letter {
            id: number(" UID ").or_else(|| number("(UID "))?.try_into().ok()?,
            thread: number("X-GM-THRID ").unwrap_or(0),
            from: sender(&words(&header(head, "from").unwrap_or_default())),
            subject: words(&header(head, "subject").unwrap_or_default()).chars().filter(|c| !c.is_control()).take(200).collect(),
            at: moment(after("INTERNALDATE \"")?.split('"').next()?)?,
            seen: flags.split(' ').any(|f| f.eq_ignore_ascii_case("\\Seen")),
        })
    }
    /// Its page at Gmail. The address says which of the accounts in the browser is meant.
    pub fn page(&self, address: &str) -> String {
        format!("{}#all/{:x}", inbox(address), self.thread)
    }
}
/// The page of an account at Gmail.
pub fn inbox(address: &str) -> String {
    let safe: String = address.bytes().map(|b| if b.is_ascii_alphanumeric() || b".-_@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("https://mail.google.com/mail/u/?authuser={safe}")
}
/// `17-Jul-2026 02:44:25 -0700`
fn moment(s: &str) -> Option<i64> {
    let mut p = s.split_whitespace();
    let (day, time, zone) = (p.next()?, p.next()?, p.next()?);
    let mut d = day.split('-');
    let (d, m, y) = (d.next()?.parse::<u8>().ok()?, d.next()?, d.next()?.parse::<i32>().ok()?);
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|n| n.eq_ignore_ascii_case(m))? as u8 + 1;
    if !(1..=31).contains(&d) || !(1970..=9999).contains(&y) {
        return None;
    }
    let t: Vec<i64> = time.split(':').map_while(|n| n.parse::<u8>().ok()).map(i64::from).collect();
    let &[h, min, sec] = &t[..] else { return None };
    let (minus, z) = (zone.starts_with('-'), zone.trim_start_matches(['+', '-']).parse::<u16>().ok()? as i64);
    let ahead = (z / 100 * 60 + z % 100) * 60;
    Some(crate::date::Date::new(y, m, d).days() * 86400 + h * 3600 + min * 60 + sec - if minus { -ahead } else { ahead })
}

/// The server for an address, for those that are known to work.
pub fn server(address: &str) -> Option<&'static str> {
    let (name, place) = address.rsplit_once('@')?;
    let plain = !name.is_empty() && address.len() < 255 && address.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\' | b'(' | b')' | b'<' | b'>' | b',' | b'*'));
    (plain && matches!(place.to_ascii_lowercase().as_str(), "gmail.com" | "googlemail.com")).then_some("imap.gmail.com")
}
/// Google's passwords for one app are sixteen letters, shown in groups of four. Anything else is most likely the
/// password of the whole account, and that one is not taken.
pub fn app_password(s: &str) -> Option<String> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    (s.len() == 16 && s.bytes().all(|b| b.is_ascii_lowercase())).then_some(s)
}

/// Take a message apart as it came from the server, whole or cut off at the end.
pub fn read(raw: &[u8]) -> Mail {
    let raw = &raw[..raw.len().min(MOST)];
    let (head, _) = halves(raw);
    let (mut plain, mut html) = (String::new(), String::new());
    walk(raw, 0, &mut plain, &mut html);
    let text = if plain.trim().is_empty() { visible(&html) } else { plain };
    Mail { from: sender(&words(&header(head, "from").unwrap_or_default())), subject: words(&header(head, "subject").unwrap_or_default()), text }
}

/// The head and what comes after the first empty line.
fn halves(raw: &[u8]) -> (&[u8], &[u8]) {
    let mut at = 0;
    while at < raw.len() {
        let end = raw[at..].iter().position(|b| *b == b'\n').map_or(raw.len(), |i| at + i + 1);
        if raw[at..end].iter().all(|b| matches!(b, b'\r' | b'\n')) {
            return (&raw[..at], &raw[end..]);
        }
        at = end;
    }
    (raw, &[])
}
/// A long line of the head goes on in the next one, which then begins with a space.
fn header(head: &[u8], name: &str) -> Option<String> {
    let head = String::from_utf8_lossy(head);
    let mut found: Option<String> = None;
    for l in head.lines() {
        if l.starts_with([' ', '\t']) {
            if let Some(f) = &mut found {
                f.push(' ');
                f.push_str(l.trim());
            }
        } else if found.is_some() {
            break;
        } else if let Some((n, v)) = l.split_once(':') {
            if n.trim().eq_ignore_ascii_case(name) {
                found = Some(v.trim().to_string());
            }
        }
    }
    found
}
/// `name=value` or `name="value"` after the first `;`.
fn param(value: &str, name: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|p| {
        let (n, v) = p.split_once('=')?;
        n.trim().eq_ignore_ascii_case(name).then(|| v.trim().trim_matches('"').to_string())
    })
}
fn walk(raw: &[u8], depth: usize, plain: &mut String, html: &mut String) {
    let (head, body) = halves(raw);
    let kind = header(head, "content-type").unwrap_or_else(|| "text/plain".into());
    let what = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if what.starts_with("multipart/") {
        let Some(edge) = param(&kind, "boundary").filter(|b| !b.is_empty() && depth < DEPTH) else { return };
        for p in pieces(body, &edge) {
            walk(p, depth + 1, plain, html);
        }
        return;
    }
    let to = match what.as_str() {
        "text/plain" => plain,
        "text/html" => html,
        _ => return,
    };
    if header(head, "content-disposition").is_some_and(|d| d.trim_start().to_ascii_lowercase().starts_with("attachment")) {
        return;
    }
    let bytes = match header(head, "content-transfer-encoding").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "base64" => base64(body),
        "quoted-printable" => quoted(body, false),
        _ => body.to_vec(),
    };
    to.push_str(&letters(&bytes, &param(&kind, "charset").unwrap_or_default()));
    to.push('\n');
}
/// What stands between the lines `--edge`.
fn pieces<'a>(body: &'a [u8], edge: &str) -> Vec<&'a [u8]> {
    let mark = format!("--{edge}");
    let (mut out, mut from, mut at) = (vec![], None, 0);
    while at < body.len() {
        let end = body[at..].iter().position(|b| *b == b'\n').map_or(body.len(), |i| at + i + 1);
        if body[at..end].starts_with(mark.as_bytes()) {
            if let Some(f) = from {
                out.push(&body[f..at]);
            }
            if body[at + mark.len()..end].starts_with(b"--") {
                return out;
            }
            from = Some(end);
        }
        at = end;
    }
    // Cut off before the last edge.
    out.extend(from.map(|f| &body[f..]));
    out
}

fn letters(b: &[u8], charset: &str) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) if charset.is_empty() || charset.eq_ignore_ascii_case("utf-8") => String::from_utf8_lossy(b).into_owned(),
        // Digits and Latin letters are the same in nearly every other one, and that is all a code needs.
        Err(_) => b.iter().map(|b| *b as char).collect(),
    }
}
fn base64(b: &[u8]) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(b.len() / 4 * 3), 0u32, 0);
    for c in b {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        (bits, n) = (bits << 6 | v as u32, n + 6);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
/// `=C3=A9`. In a head a `_` is a space.
fn quoted(b: &[u8], head: bool) -> Vec<u8> {
    let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16)).map(|d| d as u8);
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let rest = &b[i + 1..];
        i += match b[i] {
            b'=' if rest.starts_with(b"\r\n") => 3,
            b'=' if rest.starts_with(b"\n") => 2,
            b'=' => match (hex(rest.first()), hex(rest.get(1))) {
                (Some(h), Some(l)) => {
                    out.push(h << 4 | l);
                    3
                }
                _ => {
                    out.push(b'=');
                    1
                }
            },
            b'_' if head => {
                out.push(b' ');
                1
            }
            c => {
                out.push(c);
                1
            }
        };
    }
    out
}
/// `=?UTF-8?B?…?=` in a head, as often as it comes. Between two of them a space means nothing.
fn words(s: &str) -> String {
    let (mut out, mut rest, mut coded) = (String::new(), s, false);
    while let Some(i) = rest.find("=?") {
        let one = || {
            let mut p = rest[i + 2..].splitn(4, '?');
            let (set, how, text) = (p.next()?, p.next()?, p.next()?);
            p.next()?.starts_with('=').then_some(())?;
            let b = match how {
                "B" | "b" => base64(text.as_bytes()),
                "Q" | "q" => quoted(text.as_bytes(), true),
                _ => return None,
            };
            Some((letters(&b, set), i + 2 + set.len() + 1 + how.len() + 1 + text.len() + 2))
        };
        match one() {
            Some((w, end)) => {
                if !(coded && rest[..i].trim().is_empty()) {
                    out.push_str(&rest[..i]);
                }
                out.push_str(&w);
                (rest, coded) = (&rest[end..], true);
            }
            None => {
                out.push_str(&rest[..i + 2]);
                (rest, coded) = (&rest[i + 2..], false);
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The name in front of the address, or the address.
fn sender(s: &str) -> String {
    let (name, address) = s.split_once('<').map_or((s, ""), |(n, a)| (n, a.trim_end_matches('>')));
    let name = name.trim().trim_matches('"').trim();
    let all = if name.is_empty() { address.trim() } else { name };
    all.chars().filter(|c| !c.is_control()).take(60).collect()
}

/// What a page shows, without its tags. Good enough to read a code, not to show the page.
fn visible(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 4);
    let low = html.to_ascii_lowercase();
    let mut i = 0;
    while let Some(n) = html[i..].find('<') {
        out.push_str(&html[i..i + n].replace(['\r', '\n'], " "));
        i += n;
        let tag: String = low[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '!' | '-')).collect();
        // Not for the eyes. Without an end the rest is not for them either.
        let hidden = ["style", "script", "title", "head"].into_iter().find(|h| tag == *h).map(|h| format!("</{h}")).or(tag.starts_with("!--").then(|| "-->".into()));
        if let Some(end) = hidden {
            match low[i..].find(&end) {
                Some(n) => i += n,
                None => return entities(&out),
            }
            if tag.starts_with("!--") {
                i += 3;
                continue;
            }
        }
        out.push_str(match tag.trim_matches('/') {
            "p" | "div" | "br" | "tr" | "table" | "h1" | "h2" | "h3" | "h4" | "li" | "ul" | "center" | "hr" => "\n",
            "td" | "th" => " ",
            _ => "",
        });
        match html[i..].find('>') {
            Some(n) => i += n + 1,
            None => return entities(&out),
        }
    }
    out.push_str(&html[i..].replace(['\r', '\n'], " "));
    entities(&out)
}
fn entities(s: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // No name is longer. A far away `;` belongs to something else.
        let end = rest.bytes().take(10).position(|b| b == b';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "nbsp" => Some(' '),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}

/// Words that a message with a code has near it. Stricter than for notifications: e-mails are long, and full of
/// other numbers.
const NEAR: &[&str] = &["code", "código", "codigo", "otp", "passcode", "one-time", "verif", "confirm", "2fa", "senha", "autentica", "authentic", "steam guard"];
/// Numbers of something else.
const OTHER: &[&str] = &["order", "pedido", "invoice", "fatura", "boleto", "protocolo", "tracking", "rastre", "ticket", "cupom", "coupon", "cep", "promo"];
/// How many lines are looked at.
const LINES: usize = 200;

/// The code to log in with, if that is what the message is about.
pub fn code(m: &Mail) -> Option<String> {
    let has = |s: &str, list: &[&str]| {
        let s = s.to_lowercase();
        list.iter().any(|w| s.contains(w))
    };
    if has(&m.subject, OTHER) {
        return None;
    }
    if let Some(c) = codes::find(&m.subject) {
        return Some(c);
    }
    // Some hide marks of no width between the digits.
    let text: String = m.text.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{ad}' | '\u{34f}')).collect();
    let lines: Vec<String> = text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).take(LINES).collect();
    let subject = has(&m.subject, NEAR);
    // First one that stands alone, as most of them do.
    for (i, l) in lines.iter().enumerate() {
        let before = lines[i.saturating_sub(3)..i].join("\n");
        let near = subject || has(&before, NEAR) || lines.get(i + 1).is_some_and(|n| has(n, NEAR));
        if let Some(c) = alone(l).filter(|_| near && !has(&before, OTHER)) {
            return Some(c);
        }
    }
    // Then one in a sentence that says what it is.
    lines.iter().filter(|l| l.chars().count() <= 300 && has(l, NEAR) && !has(l, OTHER)).find_map(|l| codes::find(l))
}
/// A line that is nothing but a code: `482913`, `482 913`, `4 8 2 9 1 3`, `G-482913`.
fn alone(l: &str) -> Option<String> {
    if l.len() > 20 {
        return None;
    }
    let parts: Vec<&str> = l.split(' ').collect();
    let digits = |p: &&str| p.len() == 1 && p.bytes().all(|b| b.is_ascii_digit());
    if (4..=8).contains(&parts.len()) && parts.iter().all(digits) {
        return Some(parts.concat());
    }
    let three = |p: &str| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit());
    match parts[..] {
        [_] => {}
        [a, b] if three(a) && three(b) => {}
        _ => return None,
    }
    codes::find(&format!("code {l}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_of_the_inbox() {
        let l = r#"* 12 FETCH (X-GM-THRID 1278455344230334865 UID 42 FLAGS (\Flagged \Seen) INTERNALDATE "17-Jul-2026 02:44:25 -0730" BODY[HEADER.FIELDS (FROM SUBJECT)]<0> {9})"#;
        let head = b"From: =?UTF-8?Q?L=C3=A9o?= <leo@example.com>\r\nSubject: Fotos\r\n da viagem\r\n\r\n";
        let m = Letter::new(l, head).unwrap();
        assert_eq!((m.id, m.from.as_str(), m.subject.as_str(), m.seen, m.at), (42, "Léo", "Fotos da viagem", true, 1784283265));
        assert_eq!(m.page("a+b@gmail.com"), format!("https://mail.google.com/mail/u/?authuser=a%2Bb@gmail.com#all/{:x}", 1278455344230334865u64));
        assert!(!Letter::new(&l.replace("\\Seen", ""), head).unwrap().seen);
        for bad in ["* 12 FETCH (FLAGS (\\Seen))", "* 1 FETCH (UID x FLAGS () INTERNALDATE \"17-Jul-2026 02:44:25 -0730\")", "* 1 FETCH (UID 1 FLAGS () INTERNALDATE \"17-Foo-2026 02:44 é\")", ""] {
            assert_eq!(Letter::new(bad, head), None, "{bad}");
        }
    }
    fn found(raw: &str) -> Option<String> {
        code(&read(raw.replace('\n', "\r\n").as_bytes()))
    }
    #[test]
    fn reads_plain_and_html() {
        let raw = "From: =?UTF-8?Q?Jos=C3=A9_da_Loja?= <a@b.c>\nSubject: =?UTF-8?B?U2V1IGPDs2RpZ28=?=\n =?UTF-8?Q?_chegou?=\nContent-Type: multipart/alternative; boundary=\"x y\"\n\nold\n--x y\nContent-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\nUse o c=C3=B3digo=\n 482913 agora\n--x y\nContent-Type: text/html\n\n<p>no</p>\n--x y--\n";
        let m = read(raw.replace('\n', "\r\n").as_bytes());
        assert_eq!((m.from.as_str(), m.subject.as_str()), ("José da Loja", "Seu código chegou"));
        assert_eq!(m.text.trim(), "Use o código 482913 agora");
        assert_eq!(code(&m).as_deref(), Some("482913"));
        // The end is missing.
        assert_eq!(
            found("Subject: Your code\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/html\nContent-Transfer-Encoding: base64\n\nPGI+NDgyIDkxMzwvYj4=").as_deref(),
            Some("482913")
        );
        assert_eq!(read(b"From: \"Loja, SA\" <x@y.z>\r\n\r\n").from, "Loja, SA");
        assert_eq!(read(b"From: <x@y.z>\r\n\r\n").from, "x@y.z");
    }
    #[test]
    fn finds_codes() {
        let html = "Subject: Confirm your address\nContent-Type: text/html\n\n<html><head><title>999999 code</title><style>.a{color:#123456}</style></head><body><!-- code 111111 --><table><tr><td>Enter this code:</td></tr><tr><td><b>48</b><b>29</b>13</td></tr></table><p>&copy; 2026, 90210</body>";
        assert_eq!(found(html).as_deref(), Some("482913"));
        for (raw, want) in [
            ("Subject: 482913 is your code\n\nHello", "482913"),
            ("Subject: Sign in to Shop\n\nYour verification code\n\n4 8 2 9 1 3\n\nIt expires soon.", "482913"),
            ("Subject: Google\n\nG-482913\nis your verification code", "482913"),
            ("Subject: Your Steam account\n\nSteam Guard code\nHere it is: 7KQ2X, steam guard", "7KQ2X"),
            ("Subject: Acesso\n\nSeu código de verificação é 0042.", "0042"),
            ("Subject: Acesso\n\nSeu código: 48\u{200b}2913", "482913"),
        ] {
            assert_eq!(found(raw).as_deref(), Some(want), "{raw}");
        }
    }
    #[test]
    fn leaves_other_numbers_alone() {
        for raw in [
            "Subject: Your order 482913\n\nVerify your address\n482913",
            "Subject: Pedido enviado\n\nCódigo de rastreio\n48291300",
            "Subject: News\n\nRead more\n482913\nBye",
            "Subject: Receipt\n\nThanks for the purchase.\nOrder number\n482913\nConfirm it on the site",
            "Subject: Black Friday\n\nUse o código BEMVINDO na loja",
            "Subject: Meeting\n\nCall 555-0142, room 204512",
            "",
        ] {
            assert_eq!(found(raw), None, "{raw}");
        }
    }
    #[test]
    fn only_known_places_and_app_passwords() {
        assert_eq!(server("Ana.b+c@GMail.com"), Some("imap.gmail.com"));
        for bad in ["", "gmail.com", "@gmail.com", "a@gmail.com.evil.com", "a@evil.com", "a\"b@gmail.com", "a b@gmail.com", "é@gmail.com", "a\r\n@gmail.com", "*@gmail.com"] {
            assert_eq!(server(bad), None, "{bad}");
        }
        assert_eq!(app_password(" abcd efgh ijkl mnop ").as_deref(), Some("abcdefghijklmnop"));
        for bad in ["", "abcdefghijklmno", "Minha Senha 1234!", "abcdefghijklmnopq", "abcdefghijklmno1", "abcd\"efghijklmno"] {
            assert_eq!(app_password(bad), None, "{bad}");
        }
    }
}
