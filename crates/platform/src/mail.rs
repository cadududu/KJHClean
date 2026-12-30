//! Hears of new e-mails and passes on the login code in one, the list of the inbox, and the message the user opens.
//!
//! Only for accounts the user has added. Each has a thread that talks to the mail server and to nobody else, encrypted,
//! with a certificate that Windows has checked. The password is in the Credential Manager of Windows, on this computer
//! only. Messages are never written down.
use crate::util::thread;
use crate::Post;
use smooth_core::imap::{Place, Session, Trouble, Wire};
use smooth_core::mail::{self, Letter, Page};
use smooth_core::smtp::{self, Answer, Failed};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, Once};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{Buffer, DataReader, DataWriter, IBuffer, InputStreamOptions};
use windows::Win32::Foundation::{E_INVALIDARG, FILETIME};
use windows::Win32::Security::Credentials::*;
use windows::Win32::System::Com::CoIncrementMTAUsage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Connecting,
    Connected,
    /// The server does not take the password. It is not asked again by itself.
    Refused,
    /// No way through at the moment. It goes on trying.
    Offline,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    State(String, State),
    /// The newest messages in the inbox of an account.
    Letters(String, Vec<Letter>),
    /// The message that was asked for. Without a page there is no such message any more.
    Page(String, u32, Option<Page>),
    /// What became of the answer to a message.
    Sent(String, u32, std::result::Result<(), Failed>),
    /// A message that has just come in. The last part: there is a login code in it.
    New(String, Letter, bool),
    /// Who sent it, and the code. The rest of the message is gone already.
    Code {
        from: String,
        code: String,
    },
}

const PORT: &str = "993";
/// Where answers go. Encrypted from the first byte, too.
const OUT: (&str, &str) = ("smtp.gmail.com", "465");
const CONNECT: Duration = Duration::from_secs(20);
/// Shorter than any server's patience, and a connection that died in the night is noticed.
const IDLE: Duration = Duration::from_secs(9 * 60);
/// For servers that do not tell by themselves.
const ASK: Duration = Duration::from_secs(60);
/// A connection that was gone for longer begins with what is new by then. Old codes are of no use.
const FRESH: Duration = Duration::from_secs(5 * 60);

/// Ends a connection from outside, whatever it waits for.
#[derive(Default)]
struct Stop {
    over: AtomicBool,
    socket: Mutex<Option<StreamSocket>>,
    bell: Condvar,
    /// Is the inbox shown anywhere?
    list: AtomicBool,
    /// Is the user told about new messages?
    news: AtomicBool,
    /// The message the user has opened: its number, and that of its conversation.
    want: Mutex<Option<(u32, u64)>>,
    /// Cuts a long wait short.
    poke: Mutex<Option<Sender<Heard>>>,
}
impl Stop {
    fn list(&self, on: bool) {
        self.list.store(on, SeqCst);
        if on {
            self.wake();
        }
    }
    fn read(&self, what: Option<(u32, u64)>) {
        *self.want.lock().unwrap() = what;
        if what.is_some() {
            self.wake();
        }
    }
    fn wake(&self) {
        if let Some(p) = self.poke.lock().unwrap().as_ref() {
            let _ = p.send(None);
        }
    }
    fn now(&self) {
        let mut s = self.socket.lock().unwrap();
        self.over.store(true, SeqCst);
        if let Some(s) = s.take() {
            let _ = s.Close();
        }
        self.bell.notify_all();
    }
    /// Sleep; `true` when it is over.
    fn after(&self, t: Duration) -> bool {
        let s = self.socket.lock().unwrap();
        let _ = self.bell.wait_timeout_while(s, t, |_| !self.over.load(SeqCst));
        self.over.load(SeqCst)
    }
}

/// The accounts that are being watched. Without one there is no thread and no connection.
pub struct Boxes {
    post: Post<Event>,
    /// Remember accounts for the next time.
    keep: bool,
    list: bool,
    news: bool,
    open: Vec<(String, Arc<Stop>)>,
}
impl Boxes {
    pub fn new(post: Post<Event>, keep: bool) -> Boxes {
        let mut b = Boxes { post, keep, list: false, news: false, open: vec![] };
        if keep {
            for address in vault::all() {
                b.watch(address, None);
            }
        }
        b
    }
    /// The password is kept once the server has taken it.
    pub fn add(&mut self, address: &str, password: String) {
        self.end(address);
        self.watch(address.to_string(), Some(password));
    }
    pub fn remove(&mut self, address: &str) {
        self.end(address);
        if self.keep {
            vault::remove(address);
        }
    }
    /// Whether anybody looks at the inbox. If not, only new messages are read, for the codes in them.
    pub fn list(&mut self, on: bool) {
        if self.list != on {
            self.list = on;
            self.open.iter().for_each(|b| b.1.list(on));
        }
    }
    /// Whether the user wants to be told about new messages.
    pub fn news(&mut self, on: bool) {
        self.news = on;
        self.open.iter().for_each(|b| b.1.news.store(on, SeqCst));
    }
    /// The user opens a message, which marks it as read.
    pub fn read(&self, address: &str, l: &Letter) {
        self.open.iter().filter(|b| b.0 == address).for_each(|b| b.1.read(Some((l.id, l.thread))));
    }
    /// Send the user's answer to a message. The connection is there only for this one.
    pub fn answer(&self, address: &str, id: u32, a: Answer) {
        let (address, post) = (address.to_string(), self.post.clone());
        thread("mail out", move || {
            let go = || {
                mail::server(&address).ok_or(Failed::Unsent)?;
                let secret = vault::password(&address).ok_or(Failed::Unsent)?;
                let line = Line::open(OUT.0, OUT.1, &Stop::default()).map_err(|_| Failed::Unsent)?;
                smtp::send(line, &address, &secret, &a)
            };
            let r = go();
            post(Event::Sent(address, id, r));
        });
    }
    /// Nobody waits for a message any more.
    pub fn leave(&self) {
        self.open.iter().for_each(|b| b.1.read(None));
    }
    pub fn listing(&self) -> bool {
        self.list
    }
    pub fn has(&self, address: &str) -> bool {
        self.open.iter().any(|b| b.0 == address)
    }
    fn end(&mut self, address: &str) {
        self.open.retain(|(a, s)| {
            let gone = a.eq_ignore_ascii_case(address);
            if gone {
                s.now();
            }
            !gone
        });
    }
    fn watch(&mut self, address: String, password: Option<String>) {
        let stop = Arc::new(Stop::default());
        stop.list(self.list);
        stop.news.store(self.news, SeqCst);
        self.open.push((address.clone(), stop.clone()));
        let (post, keep) = (self.post.clone(), self.keep);
        thread("mail", move || watch(&address, password, keep, &stop, &post));
    }
}
impl Drop for Boxes {
    fn drop(&mut self) {
        self.open.iter().for_each(|b| b.1.now());
    }
}

fn watch(address: &str, mut password: Option<String>, keep: bool, stop: &Stop, post: &Post<Event>) {
    let tell = |s| {
        if !stop.over.load(SeqCst) {
            post(Event::State(address.into(), s));
        }
    };
    tell(State::Connecting);
    let mut last: Option<(Place, Instant)> = None;
    let mut tries = 0;
    loop {
        let r = one(address, &mut password, keep, stop, &mut last, &mut tries, post, &tell);
        if stop.over.load(SeqCst) {
            return;
        }
        if r == Trouble::Refused {
            return tell(State::Refused);
        }
        tell(State::Offline);
        // 10 seconds, then longer and longer, up to five minutes.
        let wait = Duration::from_secs((10u64 << tries.min(5)).min(300));
        tries += 1;
        if stop.after(wait) {
            return;
        }
    }
}
/// One connection, from the beginning to its end.
#[allow(clippy::too_many_arguments)]
fn one(address: &str, password: &mut Option<String>, keep: bool, stop: &Stop, last: &mut Option<(Place, Instant)>, tries: &mut u32, post: &Post<Event>, tell: &dyn Fn(State)) -> Trouble {
    let mut go = || -> std::result::Result<(), Trouble> {
        let host = mail::server(address).ok_or(Trouble::Refused)?;
        let secret = match &*password {
            Some(p) => p.clone(),
            None => vault::password(address).ok_or(Trouble::Refused)?,
        };
        let mut s = Session::open(Line::open(host, PORT, stop).map_err(|_| Trouble::Lost)?)?;
        s.login(address, &secret)?;
        drop(secret);
        if keep && password.is_some() && !stop.over.load(SeqCst) && vault::save(address, password.as_deref().unwrap_or_default()).is_ok() {
            // Taken away while it was being written.
            if stop.over.load(SeqCst) {
                vault::remove(address);
            }
            *password = None;
        }
        let mut place = s.look()?;
        if let Some((was, when)) = *last {
            if was.validity == place.validity && when.elapsed() < FRESH {
                place.next = place.next.min(was.next);
            }
        }
        tell(State::Connected);
        *tries = 0;
        loop {
            let from = place.next;
            let new = s.fresh(&mut place)?;
            let news = stop.news.load(SeqCst) && !new.is_empty();
            let noise = if news { s.noise(from)? } else { vec![] };
            for (letter, raw) in new {
                if stop.over.load(SeqCst) {
                    break;
                }
                let m = mail::read(&raw);
                let code = mail::code(&m);
                // What was read elsewhere in the meantime is no news.
                if let Some(l) = letter.filter(|l| news && !l.seen && !noise.contains(&l.id)) {
                    post(Event::New(address.into(), l, code.is_some()));
                }
                if let Some(code) = code {
                    post(Event::Code { from: m.from, code });
                }
            }
            *last = Some((place, Instant::now()));
            // Forgotten only when it is there: a connection may break on the way.
            let want = *stop.want.lock().unwrap();
            if let Some((id, thread)) = want {
                let got = s.open_one(id, thread)?;
                let unread = got.as_ref().is_some_and(|g| !g.1);
                if stop.over.load(SeqCst) {
                    return Err(Trouble::Lost);
                }
                {
                    let mut now = stop.want.lock().unwrap();
                    // Another one has been opened, or none.
                    if *now != want {
                        continue;
                    }
                    *now = None;
                }
                post(Event::Page(address.into(), id, got.map(|g| Page::new(&g.0))));
                if unread {
                    s.mark_read(id, &place)?;
                }
            }
            let list = stop.list.load(SeqCst);
            if list {
                let all = s.list()?;
                if !stop.over.load(SeqCst) {
                    post(Event::Letters(address.into(), all));
                }
            }
            s.wait(IDLE, ASK, list)?;
        }
    };
    let r = go().err().unwrap_or(Trouble::Lost);
    // The connection is closed. Nothing is left to be stopped.
    stop.socket.lock().unwrap().take();
    r
}

/// Sockets are used by more than one thread. Without this, Windows takes them down together with the last thread that
/// had prepared itself for them, and whoever still holds one crashes.
fn stay() {
    static STAY: Once = Once::new();
    STAY.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

/// An encrypted connection. Windows checks the certificate and that it belongs to `host`.
struct Line {
    socket: StreamSocket,
    /// A read is still waiting. Cancelling one could lose what arrives in that moment, so the next call takes it over.
    reading: bool,
    heard: (Sender<Heard>, Receiver<Heard>),
    /// Somebody wants something, and nobody was free to hear it.
    poked: bool,
}
/// What a read brought, or nothing at all when it is only to wake up.
type Heard = Option<Result<Vec<u8>>>;
impl Line {
    fn open(host: &str, port: &str, stop: &Stop) -> Result<Line> {
        stay();
        let socket = StreamSocket::new()?;
        {
            let mut s = stop.socket.lock().unwrap();
            if stop.over.load(SeqCst) {
                return Err(E_INVALIDARG.into());
            }
            *s = Some(socket.clone());
        }
        let line = Line { socket, reading: false, heard: channel(), poked: false };
        *stop.poke.lock().unwrap() = Some(line.heard.0.clone());
        let a = line.socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(&HSTRING::from(host))?, &HSTRING::from(port), SocketProtectionLevel::Tls12)?;
        let (tx, rx) = channel();
        a.when(move |r| drop(tx.send(r)))?;
        // Dropping the line closes it, and with it the attempt.
        rx.recv_timeout(CONNECT).unwrap_or_else(|_| Err(E_INVALIDARG.into()))?;
        Ok(line)
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        let _ = self.socket.Close();
    }
}
impl Wire for Line {
    fn send(&mut self, b: &[u8]) -> Option<()> {
        let w = DataWriter::new().ok()?;
        w.WriteBytes(b).ok()?;
        let a = self.socket.OutputStream().ok()?.WriteAsync(&w.DetachBuffer().ok()?).ok()?;
        let (tx, rx) = channel();
        a.when(move |r| _ = tx.send(r.is_ok())).ok()?;
        rx.recv_timeout(CONNECT).ok()?.then_some(())
    }
    fn receive(&mut self, wait: Duration) -> std::result::Result<Option<Vec<u8>>, ()> {
        let got = loop {
            // Only the long waits are for nothing in particular. An answer that is on its way is waited for.
            if wait >= ASK && std::mem::take(&mut self.poked) {
                return Ok(None);
            }
            if !self.reading {
                let read = || -> Result<_> {
                    let b = Buffer::Create(READ)?;
                    let tx = self.heard.0.clone();
                    let a = self.socket.InputStream()?.ReadAsync(&b, READ, InputStreamOptions::Partial)?;
                    // Copied on the way, because what Windows hands over belongs to its own thread.
                    a.when(move |r| _ = tx.send(Some(r.and_then(|b| bytes(&b)))))
                };
                read().map_err(|_| ())?;
                self.reading = true;
            }
            match self.heard.1.recv_timeout(wait) {
                Ok(None) => self.poked = true,
                Ok(Some(r)) => {
                    self.reading = false;
                    break r.map_err(|_| ())?;
                }
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(_) => return Err(()),
            }
        };
        // Nothing at all: the other side has hung up.
        if got.is_empty() {
            Err(())
        } else {
            Ok(Some(got))
        }
    }
}

const READ: u32 = 16384;
fn bytes(b: &IBuffer) -> Result<Vec<u8>> {
    let mut v = vec![0; b.Length()? as usize];
    if !v.is_empty() {
        DataReader::FromBuffer(b)?.ReadBytes(&mut v)?;
    }
    Ok(v)
}

/// Passwords in the Credential Manager of Windows. It seals them for this user, and they do not travel to other computers.
pub mod vault {
    use super::*;
    const PLACE: &str = "KJH Clean/mail/";

    fn target(address: &str) -> HSTRING {
        HSTRING::from(format!("{PLACE}{}", address.to_ascii_lowercase()))
    }
    pub fn save(address: &str, password: &str) -> Result<()> {
        let (mut target, mut user) = (target(address).to_vec(), HSTRING::from(address).to_vec());
        target.push(0);
        user.push(0);
        let c = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            LastWritten: FILETIME::default(),
            CredentialBlobSize: password.len() as u32,
            CredentialBlob: password.as_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_mut_ptr()),
            ..Default::default()
        };
        unsafe { CredWriteW(&c, 0) }
    }
    pub fn password(address: &str) -> Option<String> {
        unsafe {
            let mut p = std::ptr::null_mut();
            CredReadW(&target(address), CRED_TYPE_GENERIC, None, &mut p).ok()?;
            // Windows promises one. Better safe than sorry.
            let c = p.as_ref()?;
            let s = (!c.CredentialBlob.is_null()).then(|| std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)).and_then(|b| String::from_utf8(b.to_vec()).ok());
            CredFree(p as _);
            s
        }
    }
    pub fn remove(address: &str) {
        unsafe {
            let _ = CredDeleteW(&target(address), CRED_TYPE_GENERIC, None);
        }
    }
    /// The addresses there is a password for.
    pub fn all() -> Vec<String> {
        unsafe {
            let (mut n, mut p) = (0, std::ptr::null_mut());
            if CredEnumerateW(&HSTRING::from(format!("{PLACE}*")), None, &mut n, &mut p).is_err() {
                return vec![];
            }
            let v = std::slice::from_raw_parts(p, n as usize).iter().filter_map(|c| (**c).UserName.to_string().ok()).filter(|a| mail::server(a).is_some()).collect();
            CredFree(p as _);
            v
        }
    }
    /// For when the program is removed.
    pub fn clear() {
        all().iter().for_each(|a| remove(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Crashed every time without `stay`.
    #[test]
    fn a_socket_outlives_the_thread_that_prepared_windows() {
        use windows::Win32::System::Com::*;
        stay();
        for _ in 0..20 {
            let (ready, is_ready) = channel();
            let (leave, may_leave) = channel::<()>();
            let h = std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                ready.send(()).unwrap();
                let _ = may_leave.recv();
            });
            is_ready.recv().unwrap();
            let s = StreamSocket::new().unwrap();
            drop(leave);
            h.join().unwrap();
            let _ = s.Close();
        }
    }
    #[test]
    fn passwords_come_back_and_go() {
        let a = format!("kjh.test.{}@gmail.com", std::process::id());
        let secret = a.replace('.', "x");
        assert_eq!(vault::password(&a), None);
        vault::save(&a, &secret).unwrap();
        assert!(vault::all().contains(&a));
        assert_eq!(vault::password(&a.to_uppercase()).as_ref(), Some(&secret));
        vault::remove(&a);
        assert!(vault::password(&a).is_none() && !vault::all().contains(&a));
    }
    #[test]
    fn stopping_wakes_who_sleeps() {
        let s = Arc::new(Stop::default());
        let (t, other) = (Instant::now(), s.clone());
        let h = std::thread::spawn(move || other.after(Duration::from_secs(60)));
        s.now();
        assert!(h.join().unwrap() && t.elapsed() < Duration::from_secs(10));
        assert!(Line::open("imap.gmail.com", PORT, &s).is_err());
    }
    /// Asks the real server, with a password that is none: `cargo test -p smooth-platform -- --ignored gmail`.
    #[test]
    #[ignore = "needs the internet"]
    fn gmail_refuses_a_wrong_password() {
        let mut s = Session::open(Line::open("imap.gmail.com", PORT, &Stop::default()).unwrap()).ok().unwrap();
        assert_eq!(s.login("kjh.clean.test@gmail.com", &"no".repeat(8)), Err(Trouble::Refused));
        let a = Answer { to: "kjh.clean.test@gmail.com".into(), subject: String::new(), text: "x".into(), about: None };
        assert_eq!(smtp::send(Line::open(OUT.0, OUT.1, &Stop::default()).unwrap(), "kjh.clean.test@gmail.com", &"no".repeat(8), &a), Err(Failed::Unsent));
        // A certificate for another name is not taken.
        assert!(Line::open("wrong.host.badssl.com", "443", &Stop::default()).is_err());
    }
}
