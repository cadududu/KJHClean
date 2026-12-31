//! The mute of TeamSpeak itself, through its "Remote Apps". Only while the user wants it and TeamSpeak is open. It
//! talks to this computer and to nothing else, and hears of nothing it keeps but whether the user is muted.
use crate::{util, vault};
use smooth_core::teamspeak::{auth, frame, hello, press, Inbox, Kind, Me, News};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const CONNECT: Duration = Duration::from_secs(2);
/// When to look again while nobody answers: the Remote Apps may be switched on at any time.
const ABSENT: Duration = Duration::from_secs(10);
/// How long the button is held down, and how long TeamSpeak may take to tell that it has worked.
const HOLD: Duration = Duration::from_millis(60);
const TOLD: Duration = Duration::from_millis(900);

#[derive(Default)]
struct Now {
    over: bool,
    /// While there is a connection.
    socket: Option<Arc<TcpStream>>,
    /// TeamSpeak has let us in.
    ready: bool,
    muted: Option<bool>,
    refused: bool,
}
#[derive(Default)]
struct Shared {
    now: Mutex<Now>,
    bell: Condvar,
}
/// How far we have got with TeamSpeak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nobody answers: its Remote Apps are switched off.
    Silent,
    /// It has our request, and waits for the user.
    Asked,
    Allowed,
    Refused,
}
/// What became of a wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Yes,
    /// The button is bound to nothing, or nobody is there.
    No,
    /// The button was pressed, and TeamSpeak never says who is muted.
    Nothing,
}
/// Dropping it ends the connection.
pub struct Link(Arc<Shared>);
impl Link {
    /// `key`: the file in which TeamSpeak's permission is kept, sealed.
    pub fn new(key: &Path, port: u16) -> Link {
        let shared = Arc::<Shared>::default();
        let (s, key) = (shared.clone(), key.to_path_buf());
        util::thread("teamspeak", move || run(&s, key, port));
        Link(shared)
    }
    pub fn step(&self) -> Step {
        let n = self.0.now.lock().unwrap();
        match (n.refused, n.ready, &n.socket) {
            (true, ..) => Step::Refused,
            (_, true, _) => Step::Allowed,
            (_, _, Some(_)) => Step::Asked,
            _ => Step::Silent,
        }
    }
    /// `None` while that is not known.
    pub fn muted(&self) -> Option<bool> {
        self.0.now.lock().unwrap().muted
    }
    /// See to it that the user is muted there, or no longer. Our button only turns that around.
    pub fn mute(&self, off: bool) -> Told {
        for _ in 0..2 {
            if self.muted() == Some(off) {
                return Told::Yes;
            }
            match self.press() {
                None => return Told::No,
                Some(false) => return if self.muted().is_none() { Told::Nothing } else { Told::No },
                // It may have been the other way before, without our knowing.
                Some(true) => {}
            }
        }
        if self.muted() == Some(off) {
            Told::Yes
        } else {
            Told::No
        }
    }
    /// Press the button. `None`: TeamSpeak was not reached. Otherwise whether it told of a change.
    pub fn press(&self) -> Option<bool> {
        let before = {
            let n = self.0.now.lock().unwrap();
            say(n.socket.as_ref().filter(|_| n.ready)?, &press(true))?;
            n.muted
        };
        std::thread::sleep(HOLD);
        let n = self.0.now.lock().unwrap();
        say(n.socket.as_ref()?, &press(false))?;
        let (n, _) = self.0.bell.wait_timeout_while(n, TOLD, |n| !n.over && n.muted == before).ok()?;
        Some(n.muted.is_some() && n.muted != before)
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        let mut n = self.0.now.lock().unwrap();
        n.over = true;
        if let Some(s) = n.socket.take() {
            // One after the other: for both at once, Windows first wakes up the thread that reads, and when that one is
            // quick to close its end, TeamSpeak is never told and the connection stays.
            let _ = (s.shutdown(Shutdown::Write), s.shutdown(Shutdown::Read));
        }
        self.0.bell.notify_all();
    }
}

fn say(mut s: &TcpStream, text: &str) -> Option<()> {
    s.write_all(&frame(Kind::Text, text.as_bytes())).ok()
}

fn run(shared: &Shared, key: PathBuf, port: u16) {
    let mut tries = 0u32;
    loop {
        let refused = one(shared, &key, port, &mut tries).is_none();
        let mut n = shared.now.lock().unwrap();
        (n.socket, n.ready, n.muted, n.refused) = (None, false, None, refused);
        shared.bell.notify_all();
        if refused {
            // Asked again when the option is switched on the next time.
            let _ = std::fs::remove_file(&key);
            return;
        }
        // TeamSpeak shuts out whoever fails too often: longer and longer, up to five minutes.
        let wait = if tries == 0 { ABSENT } else { Duration::from_secs((10u64 << (tries - 1).min(5)).min(300)) };
        if n.over || shared.bell.wait_timeout_while(n, wait, |n| !n.over).is_ok_and(|n| n.0.over) {
            return;
        }
    }
}
/// One connection, from the beginning to its end. `None`: the user does not want it.
fn one(shared: &Shared, key: &Path, port: u16, tries: &mut u32) -> Option<()> {
    let Ok(s) = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), CONNECT) else { return Some(()) };
    *tries += 1;
    let _ = (s.set_nodelay(true), s.set_write_timeout(Some(CONNECT)));
    // Shared, and not a copy of it: Windows sometimes takes a copy for not connected and does not end it.
    let s = Arc::new(s);
    {
        let mut n = shared.now.lock().unwrap();
        if n.over {
            return Some(());
        }
        n.socket = Some(s.clone());
    }
    let known = vault::read(key).and_then(|k| String::from_utf8(k).ok()).unwrap_or_default();
    if (&*s).write_all(hello().as_bytes()).is_err() {
        return Some(());
    }
    let (mut inbox, mut me, mut asked, mut b) = (Inbox::default(), Me::default(), false, vec![0; 16384]);
    loop {
        // Ended by the other side, or by `Link::drop`.
        let Some(n) = (&*s).read(&mut b).ok().filter(|n| *n > 0) else { return Some(()) };
        let Ok(all) = inbox.add(&b[..n]) else { return Some(()) };
        if inbox.open() && !asked {
            asked = true;
            if say(&s, &auth(&known)).is_none() {
                return Some(());
            }
        }
        for (kind, body) in all {
            match kind {
                Kind::Close => return Some(()),
                Kind::Ping => {
                    let _now = shared.now.lock().unwrap();
                    if (&*s).write_all(&frame(Kind::Pong, &body)).is_err() {
                        return Some(());
                    }
                }
                Kind::Pong => {}
                Kind::Text => {
                    let news = me.hear(&body);
                    if news == Some(News::Refused) {
                        return None;
                    }
                    if let Some(News::Welcome(k)) = &news {
                        *tries = 1;
                        if *k != known {
                            let _ = vault::write(key, k.as_bytes());
                        }
                    }
                    let mut n = shared.now.lock().unwrap();
                    n.ready |= news.is_some();
                    if n.muted != me.muted {
                        n.muted = me.muted;
                        shared.bell.notify_all();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    fn send(s: &mut TcpStream, text: &str) {
        let mut b = vec![0x81, 126];
        b.extend((text.len() as u16).to_be_bytes());
        b.extend(text.as_bytes());
        s.write_all(&b).unwrap();
    }
    fn hear(s: &mut TcpStream) -> Option<serde_json::Value> {
        let mut h = [0; 2];
        if let Err(e) = s.read_exact(&mut h) {
            // Rather a test that fails than one that never ends.
            assert!(!matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock), "the connection was never ended");
            return None;
        }
        let mut n = (h[1] & 0x7f) as usize;
        if n == 126 {
            let mut l = [0; 2];
            s.read_exact(&mut l).ok()?;
            n = u16::from_be_bytes(l) as usize;
        }
        let (mut mask, mut b) = ([0; 4], vec![0; n]);
        s.read_exact(&mut mask).ok()?;
        s.read_exact(&mut b).ok()?;
        b.iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
        serde_json::from_slice(&b).ok()
    }
    /// Lets one in, and turns its mute around with every press. `bound`: the button does something.
    fn server(l: TcpListener, bound: bool) -> Vec<String> {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        let mut b = vec![];
        while !b.ends_with(b"\r\n\r\n") {
            let mut one = [0];
            s.read_exact(&mut one).unwrap();
            b.push(one[0]);
        }
        s.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").unwrap();
        let (mut muted, mut keys) = (false, vec![]);
        while let Some(v) = hear(&mut s) {
            if v["type"] == "auth" {
                keys.push(v["payload"]["content"]["apiKey"].as_str().unwrap().to_string());
                send(
                    &mut s,
                    r#"{"type":"auth","payload":{"apiKey":"secret","currentConnectionId":1,"connections":[{"id":1,"clientId":2,"clientInfos":[{"id":2,"properties":{"inputMuted":false}}]}]},"status":{"code":0}}"#,
                );
            } else if bound && v["type"] == "buttonPress" && v["payload"]["state"] == true {
                muted = !muted;
                send(&mut s, &format!(r#"{{"type":"clientSelfPropertyUpdated","payload":{{"connectionId":1,"flag":"inputMuted","newValue":{muted}}}}}"#));
            }
        }
        keys
    }
    #[test]
    fn mutes_there_and_keeps_the_key_sealed() {
        let key = std::env::temp_dir().join(format!("kjh-teamspeak-{}.key", std::process::id()));
        let _ = std::fs::remove_file(&key);
        for (bound, asked) in [(true, ""), (false, "secret")] {
            let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = l.local_addr().unwrap().port();
            let other = std::thread::spawn(move || server(l, bound));
            let link = Link::new(&key, port);
            let begun = Instant::now();
            while link.muted().is_none() {
                assert!(begun.elapsed() < Duration::from_secs(20), "never let in");
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(link.step(), Step::Allowed);
            let want = if bound { Told::Yes } else { Told::No };
            assert_eq!((link.mute(true), link.muted()), (want, Some(bound)));
            assert_eq!((link.mute(false), link.muted()), (Told::Yes, Some(false)));
            drop(link);
            assert_eq!(other.join().unwrap(), [asked]);
            let raw = std::fs::read(&key).unwrap();
            assert!(!raw.windows(6).any(|w| w == b"secret"));
        }
        std::fs::remove_file(&key).unwrap();
    }
    #[test]
    fn tells_how_far_it_has_got() {
        let key = std::env::temp_dir().join(format!("kjh-teamspeak-step-{}.key", std::process::id()));
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let link = Link::new(&key, l.local_addr().unwrap().port());
        let wait = |step| {
            let begun = Instant::now();
            while link.step() != step {
                assert!(begun.elapsed() < Duration::from_secs(20), "{step:?} never came, but {:?}", link.step());
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").unwrap();
        wait(Step::Asked);
        send(&mut s, r#"{"type":"auth","payload":{},"status":{"code":1,"message":"no"}}"#);
        wait(Step::Refused);
    }
}
