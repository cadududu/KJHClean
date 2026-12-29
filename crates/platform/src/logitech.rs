//! Batteries behind a receiver of Logitech, which has to be asked in its own language. Only the channel for such
//! questions is opened: what is typed or clicked goes through another one.
use smooth_core::gadgets::Gadget;
use smooth_core::hidpp::{self, Answer, BATTERIES, LONG, NAME};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// How long an answer may take. A mouse that sleeps gives none.
const WAIT: Duration = Duration::from_millis(300);
/// So long the last answer of one that sleeps is still good.
const SLEEP: Duration = Duration::from_secs(3600);

/// By channel and by number behind it.
type Seen = BTreeMap<(String, u8), (Gadget, Instant)>;

pub fn batteries() -> Vec<Gadget> {
    static SEEN: Mutex<Seen> = Mutex::new(BTreeMap::new());
    let Ok(mut seen) = SEEN.lock() else { return vec![] };
    let channels = crate::hid::channels(0x046d);
    // Unplugged or asleep for too long.
    seen.retain(|k, v| channels.contains(&k.0) && v.1.elapsed() < SLEEP);
    for path in &channels {
        let Some(c) = Channel::open(path) else { continue };
        // Up to six behind a receiver; 255 is the thing on the cable itself.
        for device in [255, 1, 2, 3, 4, 5, 6] {
            if let Some(g) = c.battery(device) {
                seen.insert((path.clone(), device), (g, Instant::now()));
            }
        }
    }
    seen.values().map(|v| v.0.clone()).collect()
}

struct Channel {
    file: Owned<HANDLE>,
    done: Owned<HANDLE>,
}
impl Channel {
    fn open(path: &str) -> Option<Channel> {
        unsafe {
            let file = CreateFileW(&HSTRING::from(path), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            let file = Owned::new(file);
            Some(Channel { file, done: Owned::new(CreateEventW(None, true, false, None).ok()?) })
        }
    }
    /// Write or read one message, and give up at `until`.
    fn pass(&self, m: &mut [u8; LONG], write: bool, until: Instant) -> Option<usize> {
        unsafe {
            let mut o = OVERLAPPED { hEvent: *self.done, ..Default::default() };
            ResetEvent(*self.done).ok()?;
            let r = if write { WriteFile(*self.file, Some(&m[..]), None, Some(&mut o)) } else { ReadFile(*self.file, Some(&mut m[..]), None, Some(&mut o)) };
            if r.is_err_and(|e| e.code() != ERROR_IO_PENDING.to_hresult()) {
                return None;
            }
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            let late = WaitForSingleObject(*self.done, left) != WAIT_OBJECT_0;
            if late {
                let _ = CancelIoEx(*self.file, Some(&o));
            }
            // Windows writes to `m` and `o` until this says that it is over, cancelled or not.
            let mut n = 0u32;
            GetOverlappedResult(*self.file, &o, &mut n, true).ok()?;
            Some(n as usize)
        }
    }
    fn ask(&self, device: u8, place: u8, what: u8, with: &[u8]) -> Option<[u8; LONG - 4]> {
        let q = hidpp::ask(device, place, what, with);
        let until = Instant::now() + WAIT;
        self.pass(&mut q.clone(), true, until)?;
        loop {
            let mut m = [0; LONG];
            let n = self.pass(&mut m, false, until)?;
            match hidpp::answer(&q, &m[..n.min(LONG)]) {
                Answer::Is(p) => return Some(p),
                Answer::Refused => return None,
                Answer::NotOurs if Instant::now() < until => {}
                Answer::NotOurs => return None,
            }
        }
    }
    /// Where the device keeps something it can do; 0 is where this very question is kept.
    fn place(&self, device: u8, what: u16) -> Option<Option<u8>> {
        let p = self.ask(device, 0, 0, &what.to_be_bytes())?;
        Some((p[0] != 0).then_some(p[0]))
    }
    fn battery(&self, device: u8) -> Option<Gadget> {
        // No answer to the first question: nobody there, or asleep.
        let named = self.place(device, NAME)?;
        let (charge, plugged) = BATTERIES.iter().find_map(|b| {
            let at = self.place(device, *b)??;
            hidpp::charge(*b, &self.ask(device, at, hidpp::question(*b), &[])?)
        })?;
        let (mut name, mut kind) = (String::new(), Default::default());
        if let Some(at) = named {
            let long = self.ask(device, at, 0, &[]).map_or(0, |p| p[0] as usize).min(64);
            while name.len() < long {
                let Some(p) = self.ask(device, at, 1, &[name.len() as u8]) else { break };
                let more: String = p.iter().take(long - name.len()).take_while(|c| (32..127).contains(*c)).map(|c| *c as char).collect();
                if more.is_empty() {
                    break;
                }
                name += &more;
            }
            kind = self.ask(device, at, 2, &[]).map_or(kind, |p| hidpp::kind(p[0]));
        }
        let name = name.trim();
        Some(Gadget { name: if name.is_empty() { "Logitech".into() } else { name.into() }, kind, charge, plugged })
    }
}

#[cfg(test)]
mod tests {
    /// Where there is no receiver this says so at once.
    #[test]
    fn asking_is_harmless() {
        for _ in 0..2 {
            assert!(super::batteries().iter().all(|g| !g.name.is_empty()));
        }
    }
}
