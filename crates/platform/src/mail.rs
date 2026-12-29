//! Hears of new e-mails and passes on nothing but the login code in one.
//!
//! Only for accounts the user has added. Each has a thread that talks to the mail server and to nobody else, encrypted,
//! with a certificate that Windows has checked. The password is in the Credential Manager of Windows, on this computer
//! only. Messages are never written down.
use crate::util::thread;
use crate::Post;
use smooth_core::imap::{Place, Session, Trouble, Wire};
use smooth_core::mail;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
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
    /// Who sent it, and the code. The rest of the message is gone already.
    Code {
        from: String,
        code: String,
    },
}

const PORT: &str = "993";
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
}
impl Stop {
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
    open: Vec<(String, Arc<Stop>)>,
}
impl Boxes {
    pub fn new(post: Post<Event>, keep: bool) -> Boxes {
        let mut b = Boxes { post, keep, open: vec![] };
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
        let mut s = Session::open(Line::open(host, stop).map_err(|_| Trouble::Lost)?)?;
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
            for raw in s.fresh(&mut place)? {
                let m = mail::read(&raw);
                if let Some(code) = mail::code(&m).filter(|_| !stop.over.load(SeqCst)) {
                    post(Event::Code { from: m.from, code });
                }
            }
            *last = Some((place, Instant::now()));
            s.wait(IDLE, ASK)?;
        }
    };
    let r = go().err().unwrap_or(Trouble::Lost);
    // The connection is closed. Nothing is left to be stopped.
    stop.socket.lock().unwrap().take();
    r
}

/// An encrypted connection. Windows checks the certificate and that it belongs to `host`.
struct Line {
    socket: StreamSocket,
    /// A read that is still waiting. Cancelling one could lose what arrives in that moment, so the next call takes it over.
    reading: Option<Receiver<Result<Vec<u8>>>>,
}
impl Line {
    fn open(host: &str, stop: &Stop) -> Result<Line> {
        // Sockets are used by more than one thread. Without this, Windows takes them down together with the last thread
        // that had prepared itself for them, and whoever still holds one crashes.
        static STAY: Once = Once::new();
        STAY.call_once(|| {
            let _ = unsafe { CoIncrementMTAUsage() };
        });
        let socket = StreamSocket::new()?;
        {
            let mut s = stop.socket.lock().unwrap();
            if stop.over.load(SeqCst) {
                return Err(E_INVALIDARG.into());
            }
            *s = Some(socket.clone());
        }
        let line = Line { socket, reading: None };
        let a = line.socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(&HSTRING::from(host))?, &HSTRING::from(PORT), SocketProtectionLevel::Tls12)?;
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
        let rx = match self.reading.take() {
            Some(rx) => rx,
            None => {
                let read = || -> Result<_> {
                    let b = Buffer::Create(READ)?;
                    let (tx, rx) = channel();
                    let a = self.socket.InputStream()?.ReadAsync(&b, READ, InputStreamOptions::Partial)?;
                    // Copied on the way, because what Windows hands over belongs to its own thread.
                    a.when(move |r| _ = tx.send(r.and_then(|b| bytes(&b))))?;
                    Ok(rx)
                };
                read().map_err(|_| ())?
            }
        };
        let got = match rx.recv_timeout(wait) {
            Ok(r) => r.map_err(|_| ())?,
            Err(RecvTimeoutError::Timeout) => {
                self.reading = Some(rx);
                return Ok(None);
            }
            Err(_) => return Err(()),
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
    /// PROVISORIO: a socket whose apartment goes away.
    #[test]
    #[ignore = "provisorio"]
    fn provisorio() {
        use windows::Win32::System::Com::*;
        if std::env::var_os("KJH_COM").is_some() {
            let _ = unsafe { CoIncrementMTAUsage() };
        }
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
        assert!(Line::open("imap.gmail.com", &s).is_err());
    }
    /// Asks the real server, with a password that is none: `cargo test -p smooth-platform -- --ignored gmail`.
    #[test]
    #[ignore = "needs the internet"]
    fn gmail_refuses_a_wrong_password() {
        let mut s = Session::open(Line::open("imap.gmail.com", &Stop::default()).unwrap()).ok().unwrap();
        assert_eq!(s.login("kjh.clean.test@gmail.com", &"no".repeat(8)), Err(Trouble::Refused));
        // A certificate for another name is not taken.
        assert!(Line::open("wrong.host.badssl.com", &Stop::default()).is_err());
    }
}
