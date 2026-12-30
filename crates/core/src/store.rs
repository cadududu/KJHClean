//! Things the user keeps: to-dos, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;

/// Nothing the program keeps comes anywhere near this. A bigger file is damaged, or was put there to fill the memory.
pub const LARGEST: u64 = 64 << 20;
/// How long to wait before each try at a file that is busy, in milliseconds.
const PATIENCE: [u64; 5] = [0, 50, 150, 400, 900];

/// All of a file, if it is a real file of at most `limit` bytes. Devices and pipes, which may never end or never
/// answer, are refused, and so is a file that grows while it is read.
pub fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if is_device(path) {
        return Err(Error::new(ErrorKind::InvalidInput, "not a file"));
    }
    let f = std::fs::File::open(path)?;
    let m = f.metadata()?;
    if !m.is_file() {
        return Err(Error::new(ErrorKind::InvalidInput, "not a file"));
    }
    if m.len() > limit {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut b = Vec::with_capacity(m.len() as usize);
    f.take(limit + 1).read_to_end(&mut b)?;
    if b.len() as u64 > limit {
        return Err(ErrorKind::FileTooLarge.into());
    }
    Ok(b)
}
/// The same as text. What is no proper text in it is replaced.
pub fn text_limited(path: &Path, limit: u64) -> Result<String> {
    read_limited(path, limit).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// `\\.\…` and the pipes of this or another computer.
fn is_device(path: &Path) -> bool {
    let p = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let Some(rest) = p.strip_prefix(r"\\") else { return false };
    rest.starts_with(r".\") || rest.starts_with(r"?\globalroot") || rest.starts_with(r"?\pipe\") || rest.split('\\').nth(1) == Some("pipe")
}
/// All of a file. One that is busy is tried again, because the next save would replace it.
pub fn read_patiently(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut last = Error::from(ErrorKind::NotFound);
    for wait in PATIENCE {
        std::thread::sleep(Duration::from_millis(wait));
        match read_limited(path, limit) {
            Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::FileTooLarge | ErrorKind::InvalidInput) => last = e,
            done => return done,
        }
    }
    Err(last)
}

/// Files that could be neither read nor put aside. Writing them would destroy what is in them.
static UNTOUCHABLE: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
fn untouchable(path: &Path) -> bool {
    UNTOUCHABLE.lock().is_ok_and(|v| v.iter().any(|p| p == path))
}

/// Keep what cannot be read under another name: `x.bad`, then `x.2.bad` and so on, so that a copy from an earlier
/// accident is never replaced by a later one. With `take` the file itself is moved.
pub fn put_aside(path: &Path, ext: &str, take: bool) -> Option<PathBuf> {
    let same = |a: &Path| {
        let size = |p: &Path| p.metadata().ok().map(|m| m.len());
        size(a) == size(path) && read_limited(a, LARGEST).ok().is_some_and(|x| read_limited(path, LARGEST).is_ok_and(|y| x == y))
    };
    let names = std::iter::once(path.with_extension(ext)).chain((2..100).map(|n| path.with_extension(format!("{n}.{ext}"))));
    let to = names.into_iter().find(|n| !n.exists() || same(n));
    let done = to.filter(|to| if take { std::fs::rename(path, to).is_ok() } else { std::fs::copy(path, to).is_ok() });
    if take && done.is_none() && path.exists() {
        if let Ok(mut v) = UNTOUCHABLE.lock() {
            v.push(path.into());
        }
    }
    if let Some(to) = &done {
        note(path, to);
    }
    done
}
/// Nothing of the user's is lost without a word: which file it was and where it is now, never what is in it.
fn note(path: &Path, to: &Path) {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let line = format!("{} não pôde ser lido e foi guardado como {}\r\n", name(path), name(to));
    let at = path.with_file_name("avisos.txt");
    let old = text_limited(&at, 64 << 10).unwrap_or_default();
    if !old.ends_with(&line) {
        let _ = std::fs::write(&at, old + &line);
    }
}

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    match read_patiently(path, LARGEST) {
        Ok(b) => {
            if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
                // What Notepad calls Unicode.
                return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
            }
            let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
            if std::str::from_utf8(b).is_err() {
                put_aside(path, "bad", false);
            }
            Some(String::from_utf8_lossy(b).into_owned())
        }
        Err(e) => {
            if e.kind() != ErrorKind::NotFound {
                put_aside(path, "bad", true);
            }
            None
        }
    }
}

/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Some(text) = read(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        put_aside(path, "bad", true);
        T::default()
    })
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static TURN: AtomicU32 = AtomicU32::new(0);
    if untouchable(path) {
        return Err(Error::new(ErrorKind::PermissionDenied, "it holds something that could not be read"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // A name of its own, and only if it is free: two writers cannot mix, and nobody can have put a link there.
    let tmp = path.with_extension(format!("{}-{}.tmp", std::process::id(), TURN.fetch_add(1, Relaxed)));
    let write = || {
        let mut f = match std::fs::File::create_new(&tmp) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                // Left behind by a process of the same number that was ended while writing.
                std::fs::remove_file(&tmp)?;
                std::fs::File::create_new(&tmp)?
            }
            f => f?,
        };
        f.write_all(bytes)?;
        // Or a power cut could leave the new name with nothing behind it.
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { (utc - self.at).max(0) * 1000 };
        Some(self.left - gone).filter(|l| self.total > 0 && *l > 0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    pub start: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo { text: "x".into(), done: true, day: Date::new(2026, 1, 2) }]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    /// A folder of its own that is gone afterwards.
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kjh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn huge_files_and_devices_are_not_read() {
        let d = folder("limits");
        let p = d.join("a.json");
        std::fs::write(&p, [b'x'; 100]).unwrap();
        assert_eq!(read_limited(&p, 100).unwrap().len(), 100);
        assert_eq!(read_limited(&p, 99).unwrap_err().kind(), ErrorKind::FileTooLarge);
        // Takes no room on the disk, but says it is enormous.
        let big = d.join("big.json");
        std::fs::File::create(&big).unwrap().set_len(LARGEST + 1).unwrap();
        assert_eq!(read(&big), None);
        assert!(!big.exists() && d.join("big.bad").exists(), "kept, not thrown away");
        assert!(read_limited(&d, 100).is_err(), "a folder");
        for bad in [r"\\.\pipe\x", "//./PhysicalDrive0", r"\\?\GLOBALROOT\Device\Null", r"\\server\pipe\x", r"\\.\NUL"] {
            assert_eq!(read_limited(Path::new(bad), 100).unwrap_err().kind(), ErrorKind::InvalidInput, "{bad}");
        }
        assert!(!is_device(Path::new(r"\\server\share\pipe\a.json")) && !is_device(Path::new(r"\\?\C:\a.json")));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn one_accident_does_not_replace_the_other() {
        let d = folder("aside");
        let p = d.join("todos.json");
        for text in ["{first", "{second", "{second"] {
            std::fs::write(&p, text).unwrap();
            assert!(load::<Vec<Todo>>(&p).is_empty() && !p.exists());
        }
        let has = |n: &str| std::fs::read_to_string(d.join(n)).ok();
        assert_eq!((has("todos.bad").as_deref(), has("todos.2.bad").as_deref(), has("todos.3.bad")), (Some("{first"), Some("{second"), None));
        let said = has("avisos.txt").unwrap();
        assert!(said.contains("todos.json") && said.contains("todos.2.bad") && !said.contains("first"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn what_cannot_be_saved_from_harm_is_not_written() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = folder("held");
        let p = d.join("a.json");
        std::fs::write(&p, "{precious").unwrap();
        // Another program lets us read, but neither move nor replace it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
        assert!(load::<Vec<Todo>>(&p).is_empty());
        drop(held);
        assert!(save(&p, &Vec::<Todo>::new()).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{precious");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn writers_do_not_mix_and_leave_nothing_behind() {
        let d = folder("atomic");
        let p = d.join("a.json");
        std::thread::scope(|s| {
            for n in 0..8u8 {
                let p = &p;
                // Replacing a file at the same moment as somebody else may be refused, but never half done.
                s.spawn(move || (0..10).for_each(|_| drop(write_atomic(p, &vec![n; 10_000]))));
            }
        });
        let b = std::fs::read(&p).unwrap();
        assert!(b.len() == 10_000 && b.iter().all(|x| *x == b[0]));
        // Not possible: a folder has that name.
        std::fs::create_dir(d.join("b")).unwrap();
        assert!(write_atomic(&d.join("b"), b"x").is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "no temporary files");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.days.len(), 1);
    }
}
