//! Which files browsers and Steam are fetching. Only looked at while its island is on the bar. Names and sizes come from
//! small files these programs keep about it, never from the history of a browser, and nothing is kept or sent.
use crate::util::{known_dir, local_now, reg_text};
use smooth_core::downloads::{chromium, leaf, unfinished, Begun, Download, Pace, Steam};
use smooth_core::store::read_limited;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::FOLDERID_Downloads;

/// Browsers made from Chromium, below the folder for local data and below the one that roams.
const LOCAL: [(&str, &str); 5] = [
    ("Chrome", r"Google\Chrome\User Data"),
    ("Edge", r"Microsoft\Edge\User Data"),
    ("Brave", r"BraveSoftware\Brave-Browser\User Data"),
    ("Vivaldi", r"Vivaldi\User Data"),
    ("Chromium", r"Chromium\User Data"),
];
const ROAMING: [(&str, &str); 2] = [("Opera", r"Opera Software\Opera Stable"), ("Opera GX", r"Opera Software\Opera GX Stable")];
/// How often to look for new profiles.
const PROFILES: Duration = Duration::from_secs(60);
/// Browsers begin a new journal after 4 MB.
const JOURNAL: u64 = 16 << 20;
/// The end of the log of Steam that is read at first.
const TAIL: u64 = 1 << 20;

/// Where one profile of a browser notes its downloads.
struct Journal {
    browser: &'static str,
    dir: PathBuf,
    /// The file and the size it had when it was read.
    seen: Option<(PathBuf, u64)>,
    begun: Vec<Begun>,
}
impl Journal {
    fn look(&mut self) {
        let logs = files(&self.dir).filter(|p| p.extension().is_some_and(|e| e == "log"));
        // They are numbered, all with the same number of digits.
        let Some(log) = logs.max() else { return };
        let now = Some((log.clone(), size(&log).unwrap_or(0)));
        if self.seen != now {
            if let Ok(b) = read_limited(&log, JOURNAL) {
                (self.begun, self.seen) = (chromium(&b), now);
            }
        }
    }
}

fn files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path())
}
/// Of the file itself: what its folder says about it is old while it is being written.
fn size(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len())
}

pub struct Watcher {
    born: Instant,
    journals: Vec<Journal>,
    looked: Option<Instant>,
    folder: Option<PathBuf>,
    /// By the path in small letters.
    paces: HashMap<String, Pace>,
    steam: Option<PathBuf>,
    /// Up to here the log of Steam is known.
    read: Option<u64>,
    game: Steam,
}
impl Default for Watcher {
    fn default() -> Self {
        let steam = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").map(|p| PathBuf::from(p).join("logs/content_log.txt"));
        Watcher { born: Instant::now(), journals: vec![], looked: None, folder: known_dir(&FOLDERID_Downloads), paces: HashMap::new(), steam, read: None, game: Steam::default() }
    }
}

impl Watcher {
    pub fn sample(&mut self) -> Vec<Download> {
        if self.looked.is_none_or(|t| t.elapsed() > PROFILES) {
            self.looked = Some(Instant::now());
            self.profiles();
        }
        let mut found: HashMap<String, Download> = HashMap::new();
        // Whatever ends like that in the folder for downloads. Firefox is only there.
        for p in self.folder.iter().flat_map(|d| files(d)) {
            let path = p.to_string_lossy();
            if let Some((from, name)) = unfinished(leaf(&path)) {
                found.insert(path.to_lowercase(), Download { what: name.into(), from, file: path.to_string(), ..Default::default() });
            }
        }
        // The browsers know better, and also what goes into other folders.
        for j in &mut self.journals {
            j.look();
            for b in &j.begun {
                let name = if b.to.is_empty() { leaf(&b.file) } else { leaf(&b.to) };
                found.insert(b.file.to_lowercase(), Download { what: name.into(), from: j.browser, file: b.file.clone(), total: b.total, ..Default::default() });
            }
        }
        let now = self.born.elapsed().as_secs_f64();
        let mut out = vec![];
        let mut paces = HashMap::new();
        for (key, mut d) in found {
            let Some(got) = size(Path::new(&d.file)) else { continue };
            let mut pace = self.paces.remove(&key).unwrap_or_else(|| Pace::new(got, now));
            pace.step(got, now);
            if pace.alive(now) {
                (d.got, d.rate, d.total) = (got, pace.rate, d.total.filter(|t| *t >= got));
                if d.from == "Firefox" {
                    d.what = firefox(Path::new(&d.file)).unwrap_or(d.what);
                }
                out.push(d);
            }
            paces.insert(key, pace);
        }
        self.paces = paces;
        out.sort_by(|a, b| a.file.cmp(&b.file));
        self.steam();
        out.extend(self.game.download(local_now()));
        out
    }

    fn profiles(&mut self) {
        let base = |var: &str| std::env::var_os(var).map(PathBuf::from);
        let all = LOCAL.iter().filter_map(|b| Some((b.0, base("LOCALAPPDATA")?.join(b.1)))).chain(ROAMING.iter().filter_map(|b| Some((b.0, base("APPDATA")?.join(b.1)))));
        let mut old = std::mem::take(&mut self.journals);
        for (browser, base) in all.filter(|b| b.1.is_dir()) {
            for dir in files(&base).chain([base.clone()]).map(|p| p.join("shared_proto_db")).filter(|d| d.is_dir()) {
                let known = old.iter().position(|j| j.dir == dir).map(|i| old.swap_remove(i));
                self.journals.push(known.unwrap_or(Journal { browser, dir, seen: None, begun: vec![] }));
            }
        }
    }

    /// Read on where the log of Steam ended the last time.
    fn steam(&mut self) -> Option<()> {
        let path = self.steam.as_ref()?;
        let long = size(path)?;
        if self.read.is_some_and(|r| r > long) {
            // It has begun a new one.
            (self.read, self.game) = (Some(0), Steam::default());
        }
        let from = self.read.unwrap_or(long.saturating_sub(TAIL));
        if from == long {
            return None;
        }
        let mut f = File::open(path).ok()?;
        f.seek(SeekFrom::Start(from)).ok()?;
        let mut b = vec![];
        f.take(TAIL).read_to_end(&mut b).ok()?;
        // The last line may not be whole yet.
        let end = b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
        self.game.read(&String::from_utf8_lossy(&b[..end]));
        // A line that never ends is left out.
        self.read = Some(from + if end == 0 && b.len() as u64 == TAIL { TAIL } else { end as u64 });
        Some(())
    }
}

/// Firefox gives the unfinished file a made-up name and keeps the place for the real one with an empty file.
fn firefox(part: &Path) -> Option<String> {
    let kind = Path::new(part.file_stem()?).extension()?.to_owned();
    let mut empty = files(part.parent()?).filter(|p| p.extension() == Some(&kind) && size(p) == Some(0));
    let one = empty.next()?;
    empty.next().is_none().then(|| one.file_name().map(|n| n.to_string_lossy().into_owned()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn watcher(dir: &Path) -> Watcher {
        Watcher {
            born: Instant::now(),
            journals: vec![],
            looked: Some(Instant::now()),
            folder: Some(dir.into()),
            paces: HashMap::new(),
            steam: Some(dir.join("content_log.txt")),
            read: None,
            game: Steam::default(),
        }
    }
    #[test]
    fn a_growing_file_is_a_download_until_it_is_gone() {
        let dir = std::env::temp_dir().join(format!("kjh-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("x8Kd2.zip.part");
        std::fs::write(dir.join("fotos.zip"), "").unwrap();
        std::fs::write(dir.join("old.iso.crdownload"), "left behind").unwrap();
        // It stays open, as it does in a browser.
        let mut f = File::create(&part).unwrap();
        let mut w = watcher(&dir);
        assert!(w.sample().is_empty());
        f.write_all(&[1; 100_000]).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        let v = w.sample();
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].what.as_str(), v[0].from, v[0].got, v[0].total), ("fotos.zip", "Firefox", 100_000, None));
        assert!(v[0].rate > 1000.0);
        drop(f);
        std::fs::remove_file(&part).unwrap();
        assert!(w.sample().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn the_log_of_steam_is_read_on_where_it_ended() {
        let dir = std::env::temp_dir().join(format!("kjh-steam-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let day = smooth_core::date::Date::of(local_now());
        let s = local_now().rem_euclid(86_400);
        let at = format!("[{:04}-{:02}-{:02} {:02}:{:02}:{:02}]", day.y, day.m, day.d, s / 3600, s / 60 % 60, s % 60);
        let mut f = File::create(dir.join("content_log.txt")).unwrap();
        write!(f, "{at} AppID 730 update started : download 500/1000, store 0/0\r\n{at} AppID 730 finished").unwrap();
        let mut w = watcher(&dir);
        let v = w.sample();
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].from, v[0].got, v[0].total), ("Steam", 500, Some(1000)));
        write!(f, " update, mounted depots\r\n").unwrap();
        assert!(w.sample().is_empty());
        drop(f);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
