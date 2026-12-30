//! What is said to the "Remote Apps" of TeamSpeak, over a WebSocket (RFC 6455) that does not leave this computer. All
//! that is ever sent is who we are and that our one button was pressed.
use serde_json::{json, Value};

pub const PORT: u16 = 5899;
/// The name of our button. The user binds it to the mute of TeamSpeak.
const BUTTON: &str = "kjh.clean.mute";
/// With many channels and people the first answer is long. Longer than this is no answer.
const MOST: usize = 16 << 20;

/// Whether this is the TeamSpeak that can do it. The old one, version 3, cannot.
pub fn is(exe: &str) -> bool {
    exe.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("teamspeak.exe"))
}

/// The key is no secret: it only shows that the other side speaks this language, and any sixteen bytes will do.
pub fn hello() -> String {
    format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nSec-WebSocket-Version: 13\r\n\r\n")
}
/// Without a key TeamSpeak asks the user, and answers when they have said yes.
pub fn auth(key: &str) -> String {
    json!({"type": "auth", "payload": {
        "identifier": "kjh.clean", "version": env!("CARGO_PKG_VERSION"), "name": "KJH Clean",
        "description": "Mute button on the bar", "content": {"apiKey": key},
    }})
    .to_string()
}
pub fn press(down: bool) -> String {
    json!({"type": "buttonPress", "payload": {"button": BUTTON, "state": down}}).to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text = 1,
    Close = 8,
    Ping = 9,
    Pong = 10,
}
/// One message to the server. Those have to be masked, but on the way to ourselves nothing depends on with what.
pub fn frame(kind: Kind, b: &[u8]) -> Vec<u8> {
    const MASK: [u8; 4] = [0x4b, 0x4a, 0x48, 0x43];
    let mut out = vec![0x80 | kind as u8];
    match b.len() {
        n @ 0..126 => out.push(0x80 | n as u8),
        n @ 126..=0xffff => {
            out.push(0x80 | 126);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(0x80 | 127);
            out.extend((n as u64).to_be_bytes());
        }
    }
    out.extend(MASK);
    out.extend(b.iter().zip(MASK.iter().cycle()).map(|(b, m)| b ^ m));
    out
}

/// Puts together what comes in, in pieces of any size.
#[derive(Default)]
pub struct Inbox {
    got: Vec<u8>,
    /// The beginning of a message that comes in parts.
    part: Vec<u8>,
    open: bool,
}
impl Inbox {
    /// `Err`: this is no TeamSpeak.
    #[allow(clippy::result_unit_err)]
    pub fn add(&mut self, b: &[u8]) -> Result<Vec<(Kind, Vec<u8>)>, ()> {
        self.got.extend(b);
        if !self.open {
            let Some(end) = self.got.windows(4).position(|w| w == b"\r\n\r\n") else { return if self.got.len() > 8192 { Err(()) } else { Ok(vec![]) } };
            if !self.got.starts_with(b"HTTP/1.1 101") {
                return Err(());
            }
            self.got.drain(..end + 4);
            self.open = true;
        }
        let (mut out, mut at) = (vec![], 0);
        while let Some((last, op, from, to)) = Self::next(&self.got[at..])? {
            let body = &self.got[at + from..at + to];
            match op {
                0..=2 => {
                    if self.part.len() + body.len() > MOST {
                        return Err(());
                    }
                    self.part.extend(body);
                    if last {
                        out.push((Kind::Text, std::mem::take(&mut self.part)));
                    }
                }
                8 => out.push((Kind::Close, vec![])),
                9 => out.push((Kind::Ping, body.to_vec())),
                10 => {}
                _ => return Err(()),
            }
            at += to;
        }
        self.got.drain(..at);
        Ok(out)
    }
    pub fn open(&self) -> bool {
        self.open
    }
    /// Whether it is the last part, of which kind, and where its words are. `None` while it is not all there.
    fn next(b: &[u8]) -> Result<Option<(bool, u8, usize, usize)>, ()> {
        let [one, two, ..] = *b else { return Ok(None) };
        if two & 0x80 != 0 {
            return Err(());
        }
        let long = match two {
            126 => 2,
            127 => 8,
            _ => 0,
        };
        let Some(n) = b.get(2..2 + long) else { return Ok(None) };
        let n = if long == 0 { two as u64 } else { n.iter().fold(0, |n, b| n << 8 | *b as u64) };
        if n > MOST as u64 {
            return Err(());
        }
        let (from, to) = (2 + long, 2 + long + n as usize);
        Ok((b.len() >= to).then_some((one & 0x80 != 0, one & 15, from, to)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// We may. The key is for the next time.
    Welcome(String),
    /// The user said no, or took the key back.
    Refused,
}
/// Whether the user is muted in TeamSpeak, as far as it has told.
#[derive(Default)]
pub struct Me {
    pub muted: Option<bool>,
    /// The connection to a server that is in front, and who we are there.
    place: Option<(i64, i64)>,
}
impl Me {
    pub fn hear(&mut self, text: &[u8]) -> Option<News> {
        let v: Value = serde_json::from_slice(text).ok()?;
        let p = &v["payload"];
        let yes = |v: &Value| v.as_bool().or_else(|| v.as_i64().map(|n| n != 0));
        match v["type"].as_str()? {
            "auth" => {
                if v["status"]["code"].as_i64().unwrap_or(0) != 0 {
                    return Some(News::Refused);
                }
                let key = p["apiKey"].as_str()?.to_string();
                let all = p["connections"].as_array().map_or(&[][..], |a| a);
                let front = all.iter().find(|c| c["id"] == p["currentConnectionId"]).or(all.first());
                if let Some(c) = front {
                    self.place = c["id"].as_i64().zip(c["clientId"].as_i64());
                    let me = c["clientInfos"].as_array().and_then(|a| a.iter().find(|i| i["id"].is_i64() && i["id"] == c["clientId"]));
                    self.muted = me.and_then(|m| yes(&m["properties"]["inputMuted"]));
                }
                return Some(News::Welcome(key));
            }
            "clientSelfPropertyUpdated" if p["flag"] == "inputMuted" => self.muted = yes(&p["newValue"]).or(self.muted),
            "clientPropertiesUpdated" if self.place.is_some() && p["connectionId"].as_i64().zip(p["clientId"].as_i64()) == self.place => {
                self.muted = yes(&p["properties"]["inputMuted"]).or(self.muted);
            }
            // Another server, where things may be different.
            "connectStatusChanged" => {
                self.muted = None;
                self.place = p["connectionId"].as_i64().zip(p["info"]["clientId"].as_i64());
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OK: &[u8] = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n";

    #[test]
    fn messages_come_in_pieces_of_any_size() {
        let long = "x".repeat(70_000);
        let mut all = OK.to_vec();
        all.extend([0x81, 2, b'h', b'i', 0x89, 1, b'p', 0x01, 1, b'a', 0x8a, 0, 0x80, 1, b'b', 0x81, 126, 0, 200]);
        all.extend(&long.as_bytes()[..200]);
        all.extend([0x81, 127]);
        all.extend(70_000u64.to_be_bytes());
        all.extend(long.as_bytes());
        all.extend([0x88, 0]);
        for size in [1, 7, 4096, all.len()] {
            let mut i = Inbox::default();
            let got: Vec<_> = all.chunks(size).flat_map(|c| i.add(c).unwrap()).collect();
            let want = [(Kind::Text, "hi"), (Kind::Ping, "p"), (Kind::Text, "ab"), (Kind::Text, &long[..200]), (Kind::Text, &long), (Kind::Close, "")];
            assert!(got.iter().map(|(k, b)| (*k, std::str::from_utf8(b).unwrap())).eq(want), "{size}");
        }
    }
    #[test]
    fn what_is_no_teamspeak_is_left_alone() {
        assert!(Inbox::default().add(b"HTTP/1.1 404 Not Found\r\n\r\n").is_err());
        assert!(Inbox::default().add(&[b'x'; 9000]).is_err());
        let after = |b: &[u8]| Inbox::default().add(&[OK, b].concat()).is_err();
        assert!(after(&[0x81, 127, 255, 255, 255, 255, 255, 255, 255, 255]) && after(&[0x81, 0x80]) && after(&[0x83, 0]));
    }
    #[test]
    fn a_frame_can_be_read_again() {
        for n in [0, 5, 125, 126, 65535, 65536] {
            let b = vec![b'a'; n];
            let mut f = frame(Kind::Text, &b);
            assert_eq!(f[0], 0x81);
            // As if it had not been masked.
            f[1] &= 0x7f;
            let at = f.len() - n - 4;
            let mask: Vec<u8> = f.drain(at..at + 4).collect();
            f[at..].iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
            let mut i = Inbox::default();
            i.add(OK).unwrap();
            assert_eq!(i.add(&f).unwrap(), [(Kind::Text, b)], "{n}");
        }
    }
    #[test]
    fn hears_who_is_muted() {
        let mut m = Me::default();
        let auth = r#"{"type":"auth","payload":{"apiKey":"k","currentConnectionId":2,"connections":[
            {"id":1,"clientId":5,"clientInfos":[{"id":5,"properties":{"inputMuted":false}}]},
            {"id":2,"clientId":7,"clientInfos":[{"id":5,"properties":{"inputMuted":false}},{"id":7,"properties":{"inputMuted":true}}]}]},"status":{"code":0,"message":"ok"}}"#;
        assert_eq!(m.hear(auth.as_bytes()), Some(News::Welcome("k".into())));
        assert_eq!(m.muted, Some(true));
        let mut say = |s: &str| {
            assert_eq!(m.hear(s.as_bytes()), None);
            m.muted
        };
        assert_eq!(say(r#"{"type":"clientSelfPropertyUpdated","payload":{"connectionId":2,"flag":"inputMuted","oldValue":true,"newValue":false}}"#), Some(false));
        assert_eq!(say(r#"{"type":"clientSelfPropertyUpdated","payload":{"connectionId":2,"flag":"away","newValue":true}}"#), Some(false));
        // Somebody else.
        assert_eq!(say(r#"{"type":"clientPropertiesUpdated","payload":{"connectionId":2,"clientId":5,"properties":{"inputMuted":true}}}"#), Some(false));
        assert_eq!(say(r#"{"type":"clientPropertiesUpdated","payload":{"connectionId":2,"clientId":7,"properties":{"inputMuted":1}}}"#), Some(true));
        assert_eq!(say(r#"{"type":"clientPropertiesUpdated","payload":{"connectionId":2,"clientId":7,"properties":{"nickname":"a"}}}"#), Some(true));
        assert_eq!(say(r#"{"type":"connectStatusChanged","payload":{"connectionId":2,"status":0}}"#), None);
        assert_eq!(say("what"), None);
        assert_eq!(Me::default().hear(br#"{"type":"auth","payload":{},"status":{"code":1,"message":"no"}}"#), Some(News::Refused));
        // Nothing to go by, but we may.
        let mut m = Me::default();
        assert_eq!(m.hear(br#"{"type":"auth","payload":{"apiKey":"k"}}"#), Some(News::Welcome("k".into())));
        assert_eq!(m.muted, None);
    }
    #[test]
    fn nothing_but_the_button_is_sent() {
        assert_eq!(press(true), r#"{"type":"buttonPress","payload":{"button":"kjh.clean.mute","state":true}}"#);
        assert!(auth("k").contains(r#""content":{"apiKey":"k"}"#) && hello().ends_with("\r\n\r\n"));
        assert!(is(r"C:\L\TeamSpeak\TeamSpeak.exe") && !is(r"C:\T\ts3client_win64.exe") && !is(""));
    }
}
