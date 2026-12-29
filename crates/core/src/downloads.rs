//! What is being downloaded, from what browsers and Steam write down about it themselves. Nothing here asks anybody,
//! and the addresses things come from are never read.
use crate::date::{Date, DAY};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Download {
    /// The name of the file. For a game `steam://rungameid/…`, which has a name and a picture elsewhere.
    pub what: String,
    /// The program that fetches it.
    pub from: &'static str,
    /// The unfinished file, to be shown in its folder. Empty for games.
    pub file: String,
    pub got: u64,
    /// Not everybody tells.
    pub total: Option<u64>,
    /// Bytes per second.
    pub rate: f64,
}
impl Download {
    /// How much of it is here, 0–1.
    pub fn share(&self) -> Option<f32> {
        self.total.filter(|t| *t > 0).map(|t| (self.got as f64 / t as f64).min(1.0) as f32)
    }
}
/// All of them as one, as far as their sizes are known.
pub fn together(all: &[Download]) -> Option<f32> {
    let (got, total) = all.iter().filter_map(|d| Some((d.got, d.total?))).fold((0, 0), |s, d| (s.0 + d.0, s.1 + d.1));
    (total > 0).then(|| (got as f64 / total as f64).min(1.0) as f32)
}

/// Bytes of another program, read from the front. Whatever does not add up ends it.
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn le32(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }
    fn varint(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let b = self.take(1)?[0];
            v |= ((b & 0x7f) as u64) << (7 * i).min(63);
            if b < 0x80 {
                return Some(v);
            }
        }
        None
    }
    /// With its length in front.
    fn piece(&mut self) -> Option<&'a [u8]> {
        let n = usize::try_from(self.varint()?).ok()?;
        self.take(n)
    }
}
enum Field<'a> {
    Number(u64),
    Piece(&'a [u8]),
    Other,
}
/// The fields of a protocol buffer.
fn fields(b: &[u8]) -> impl Iterator<Item = (u64, Field<'_>)> {
    let mut b = Bytes(b);
    std::iter::from_fn(move || {
        let tag = b.varint()?;
        let f = match tag & 7 {
            0 => Field::Number(b.varint()?),
            1 => b.take(8).map(|_| Field::Other)?,
            2 => Field::Piece(b.piece()?),
            5 => b.take(4).map(|_| Field::Other)?,
            _ => return None,
        };
        Some((tag >> 3, f))
    })
}
fn within(b: &[u8], field: u64) -> Option<&[u8]> {
    fields(b).find_map(|f| if let (n, Field::Piece(p)) = f { (n == field).then_some(p) } else { None })
}
/// A path as Chromium packs it: how long the pack is, how many letters, the letters. They have two bytes in Windows.
fn path(b: &[u8]) -> Option<String> {
    let mut b = Bytes(b);
    let (pack, n) = (b.le32()?, b.le32()?);
    if pack >= n.checked_mul(2)?.checked_add(4)? {
        let two = b.take(n * 2)?;
        return Some(String::from_utf16_lossy(&two.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
    }
    Some(String::from_utf8_lossy(b.take(n)?).into_owned())
}

/// A download that a browser has begun.
#[derive(Clone, Debug, PartialEq)]
pub struct Begun {
    /// Where the unfinished file is.
    pub file: String,
    /// What it will be called.
    pub to: String,
    pub total: Option<u64>,
}
/// The downloads in the journal of a browser made from Chromium, `shared_proto_db/*.log`. It is a LevelDB log: blocks of
/// 32 KB with records, each a list of keys that were written or removed.
pub fn chromium(log: &[u8]) -> Vec<Begun> {
    let mut all: HashMap<&[u8], Begun> = HashMap::new();
    let mut records: Vec<Vec<u8>> = vec![];
    let mut whole = vec![];
    for block in log.chunks(32 << 10) {
        let mut b = Bytes(block);
        while let Some(h) = b.take(7) {
            let Some(p) = b.take(u16::from_le_bytes([h[4], h[5]]) as usize) else { break };
            match h[6] {
                1 => records.push(p.to_vec()),
                2 => whole = p.to_vec(),
                3 => whole.extend_from_slice(p),
                4 => {
                    whole.extend_from_slice(p);
                    records.push(std::mem::take(&mut whole));
                }
                _ => break,
            }
        }
    }
    for r in &records {
        let mut b = Bytes(r);
        // Its number and how many there are.
        b.take(12);
        while let Some(kind) = b.take(1) {
            let Some(key) = b.piece() else { break };
            let value = match kind[0] {
                1 => b.piece(),
                _ => None,
            };
            if !key.windows(10).any(|w| w == b"_download,") {
                continue;
            }
            match value.and_then(begun) {
                Some(d) => drop(all.insert(key, d)),
                None => drop(all.remove(key)),
            }
        }
    }
    all.into_values().collect()
}
/// The numbers are those of `DownloadDBEntry` in the sources of Chromium.
fn begun(entry: &[u8]) -> Option<Begun> {
    let progress = within(within(entry, 1)?, 4)?;
    let total = fields(progress).find_map(|f| if let (10, Field::Number(n)) = f { Some(n) } else { None });
    let to = within(progress, 14).and_then(path).unwrap_or_default();
    let file = within(progress, 13).and_then(path).filter(|p| !p.is_empty())?;
    // Unknown is written as a negative number.
    Some(Begun { file, to, total: total.filter(|t| (1..1 << 50).contains(t)) })
}

/// The last part of a path.
pub fn leaf(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}
/// Who is writing a file with such a name, and what it will be called.
pub fn unfinished(name: &str) -> Option<(&'static str, &str)> {
    [(".crdownload", ""), (".opdownload", "Opera"), (".part", "Firefox")].into_iter().find_map(|(end, who)| {
        let at = name.len().checked_sub(end.len())?;
        (at > 0 && name.get(at..)?.eq_ignore_ascii_case(end)).then(|| (who, &name[..at]))
    })
}

/// How fast a file grows, from its size now and then.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    size: u64,
    /// Seconds, by a clock of the caller.
    at: f64,
    /// When it last grew.
    grew: Option<f64>,
    pub rate: f64,
}
impl Pace {
    pub fn new(size: u64, at: f64) -> Pace {
        Pace { size, at, ..Default::default() }
    }
    pub fn step(&mut self, size: u64, at: f64) {
        let gone = at - self.at;
        // Too short a time says little.
        if gone < 0.4 {
            return;
        }
        let now = size.saturating_sub(self.size) as f64 / gone;
        self.rate = if self.rate == 0.0 { now } else { self.rate * 0.6 + now * 0.4 };
        if self.rate < 1.0 {
            self.rate = 0.0;
        }
        if size > self.size {
            self.grew = Some(at);
        }
        (self.size, self.at) = (size, at);
    }
    /// A file left behind long ago looks the same as one that is on its way, except that it does not grow.
    pub fn alive(&self, at: f64) -> bool {
        self.grew.is_some_and(|g| at - g < 30.0)
    }
}

/// What Steam is fetching, from its `logs/content_log.txt`. The files of a game have their full size from the start, and
/// its manifest is brought up to date only now and then. The log says how much there is to fetch and, about
/// every minute, how fast it went since the last time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steam {
    now: Option<Game>,
}
#[derive(Clone, Debug, PartialEq)]
struct Game {
    app: u64,
    got: f64,
    total: u64,
    /// Bytes per second.
    rate: f64,
    /// Of the last line that counted, in local time.
    at: i64,
}
/// After so many seconds without a word nobody is there any more.
const SILENT: i64 = 180;
/// From one line about the speed to the next.
const MINUTE: i64 = 75;

impl Steam {
    pub fn read(&mut self, log: &str) {
        for l in log.lines() {
            self.line(l);
        }
    }
    fn line(&mut self, l: &str) -> Option<()> {
        let (at, l) = l.strip_prefix('[')?.split_once("] ")?;
        let at = moment(at)?;
        if let Some(r) = l.strip_prefix("Current download rate: ") {
            let g = self.now.as_mut()?;
            let bits: f64 = r.strip_suffix(" Mbps").or(r.trim_end().strip_suffix(" Mbps"))?.parse().ok().filter(|r| (0.0..1e6).contains(r))?;
            g.rate = bits * 1e6 / 8.0;
            g.got = (g.got + g.rate * (at - g.at).clamp(0, MINUTE) as f64).min(g.total as f64);
            g.at = at;
            return Some(());
        }
        let (app, l) = l.strip_prefix("AppID ")?.split_once(' ')?;
        let app = app.parse().ok()?;
        let same = self.now.as_ref().is_some_and(|g| g.app == app);
        if let Some(l) = l.strip_prefix("update started : download ") {
            let (got, total) = l.split([',', ' ']).next()?.split_once('/')?;
            let (got, total) = (got.parse::<u64>().ok()?, total.parse::<u64>().ok()?);
            if total > got {
                let rate = self.now.as_ref().filter(|_| same).map_or(0.0, |g| g.rate);
                self.now = Some(Game { app, got: got as f64, total, rate, at });
            } else if same {
                self.now = None;
            }
        } else if same && (l.starts_with("finished update") || l.starts_with("update canceled") || l.starts_with("state changed") && !l.contains("Update Running")) {
            self.now = None;
        }
        Some(())
    }
    /// The game that is coming down at this moment.
    pub fn download(&self, now: i64) -> Option<Download> {
        let g = self.now.as_ref()?;
        let gone = now - g.at;
        if !(-5..SILENT).contains(&gone) {
            return None;
        }
        // Where it should be by now. That it is done only Steam can say.
        let got = (g.got + g.rate * gone.clamp(0, MINUTE) as f64).min(g.total as f64 * 0.99);
        Some(Download { what: format!("steam://rungameid/{}", g.app), from: "Steam", file: String::new(), got: got as u64, total: Some(g.total), rate: g.rate })
    }
}
/// `2026-12-29 14:05:09` in seconds.
fn moment(s: &str) -> Option<i64> {
    let mut n = s.split(['-', ' ', ':']).map(|x| x.parse::<u32>().ok());
    let mut next = |from: u32, to: u32| n.next().flatten().filter(|x| (from..=to).contains(x));
    let (y, m, d) = (next(2000, 2200)?, next(1, 12)?, next(1, 31)?);
    let (h, min, sec) = (next(0, 23)?, next(0, 59)?, next(0, 60)?);
    Some(Date::new(y as i32, m as u8, d as u8).days() * DAY + (h * 3600 + min * 60 + sec) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(mut n: u64) -> Vec<u8> {
        let mut out = vec![];
        while n >= 0x80 {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
        out
    }
    fn piece(field: u64, b: &[u8]) -> Vec<u8> {
        [number(field << 3 | 2), number(b.len() as u64), b.to_vec()].concat()
    }
    fn packed(s: &str) -> Vec<u8> {
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut b = u.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>();
        b.resize(b.len().next_multiple_of(4), 0);
        [((b.len() + 4) as u32).to_le_bytes().to_vec(), (u.len() as u32).to_le_bytes().to_vec(), b].concat()
    }
    fn entry(file: &str, to: &str, total: i64) -> Vec<u8> {
        let progress = [piece(1, b"https://example.com/?secret"), number(10 << 3), number(total as u64), piece(13, &packed(file)), piece(14, &packed(to))].concat();
        piece(1, &[piece(1, b"some-id"), number(2 << 3), number(2), piece(4, &progress)].concat())
    }
    fn put(key: &str, value: Option<&[u8]>) -> Vec<u8> {
        let mut b = vec![0; 12];
        b.push(value.is_some() as u8);
        b.extend([number(key.len() as u64), key.into()].concat());
        if let Some(v) = value {
            b.extend([number(v.len() as u64), v.to_vec()].concat());
        }
        b
    }
    /// As LevelDB writes them: a record that does not fit goes on in the next block.
    fn journal(records: &[Vec<u8>]) -> Vec<u8> {
        const BLOCK: usize = 32 << 10;
        let mut out: Vec<u8> = vec![];
        for r in records {
            let (mut rest, mut first) = (&r[..], true);
            loop {
                let room = BLOCK - out.len() % BLOCK;
                if room < 7 {
                    out.resize(out.len() + room, 0);
                    continue;
                }
                let (now, later) = rest.split_at(rest.len().min(room - 7));
                let kind = match (first, later.is_empty()) {
                    (true, true) => 1,
                    (true, false) => 2,
                    (false, false) => 3,
                    (false, true) => 4,
                };
                out.extend([0; 4]);
                out.extend((now.len() as u16).to_le_bytes());
                out.push(kind);
                out.extend(now);
                (rest, first) = (later, false);
                if rest.is_empty() {
                    break;
                }
            }
        }
        out
    }

    #[test]
    fn a_browser_tells_name_and_size() {
        let (file, to) = (r"C:\Baixados\Não confirmado 4397.crdownload", r"C:\Baixados\gravação 日本.zip");
        let log = journal(&[
            put("21_download,a", Some(&entry("", "", 1000))),
            put("21_other,x", Some(&vec![7; 70_000])),
            put("21_download,b", Some(&entry(r"C:\b.crdownload", r"C:\b", 5))),
            put("21_download,a", Some(&entry(file, to, 1_288_490_188))),
            put("21_download,c", Some(&entry(r"C:\c.crdownload", r"C:\c", -1))),
            put("21_download,b", None),
        ]);
        let mut v = chromium(&log);
        v.sort_by_key(|d| std::cmp::Reverse(d.total));
        assert_eq!(v[0], Begun { file: file.into(), to: to.into(), total: Some(1_288_490_188) });
        assert_eq!(v[1], Begun { file: r"C:\c.crdownload".into(), to: r"C:\c".into(), total: None });
        assert_eq!(v.len(), 2);
        assert_eq!(leaf(&v[0].to), "gravação 日本.zip");
    }
    #[test]
    fn a_damaged_journal_breaks_nothing() {
        let whole = journal(&[put("21_download,a", Some(&entry(r"C:\a.crdownload", r"C:\a", 77)))]);
        for i in 0..whole.len() {
            chromium(&whole[..i]);
            for x in [0, 1, 0x7f, 0x80, 0xff] {
                let mut b = whole.clone();
                b[i] = x;
                chromium(&b);
            }
        }
    }
    #[test]
    fn unfinished_files_are_known_by_their_names() {
        assert_eq!(unfinished("a.zip.crdownload"), Some(("", "a.zip")));
        assert_eq!(unfinished("x8Kd2.iso.PART"), Some(("Firefox", "x8Kd2.iso")));
        assert_eq!(unfinished("a.opdownload"), Some(("Opera", "a")));
        assert!(unfinished("part").is_none() && unfinished(".part").is_none() && unfinished("é.zip").is_none());
    }
    #[test]
    fn only_what_grows_is_a_download() {
        let mut p = Pace::new(1000, 0.0);
        p.step(1000, 1.0);
        assert!(!p.alive(1.0), "left behind");
        p.step(3000, 2.0);
        assert!(p.alive(2.0) && p.rate == 2000.0);
        p.step(3000, 2.1);
        assert_eq!(p.rate, 2000.0);
        for i in 3..60 {
            p.step(3000, i as f64);
        }
        assert!(p.rate == 0.0 && !p.alive(60.0));
    }
    const LOG: &str = "[2026-12-29 14:00:00] AppID 730 state changed : Update Required,Update Queued,Update Running,\n\
        [2026-12-29 14:00:00] AppID 730 update started : download 0/3000000000, store 0/0, reuse 0/0, delta 0/0, stage 0/5000000000\n\
        [2026-12-29 14:00:03] Downloading 59 chunks from depot 731\n\
        [2026-12-29 14:01:00] Current download rate: 80.000 Mbps\n";
    #[test]
    fn steam_tells_how_far_a_game_is() {
        let at = |s| moment(&format!("2026-12-29 {s}")).unwrap();
        let mut s = Steam::default();
        s.read(LOG);
        let d = s.download(at("14:01:10")).unwrap();
        assert_eq!((d.what.as_str(), d.got, d.total, d.rate), ("steam://rungameid/730", 700_000_000, Some(3_000_000_000), 1e7));
        // Nobody says anything any more.
        assert!(s.download(at("14:09:00")).is_none());
        // Another game does not end this one.
        s.read("[2026-12-29 14:01:20] AppID 10 state changed : Fully Installed,\n");
        assert!(s.download(at("14:01:20")).is_some());
        let mut paused = s.clone();
        paused.read("[2026-12-29 14:01:20] AppID 730 state changed : Update Required,Update Started,(Suspended)");
        assert!(paused.download(at("14:01:20")).is_none());
        s.read("[2026-12-29 14:02:00] AppID 730 finished update, mounted depots (BuildID 1) : 731 (2),");
        assert!(s.download(at("14:02:00")).is_none());
    }
    #[test]
    fn it_is_not_done_before_steam_says_so() {
        let mut s = Steam::default();
        s.read(LOG);
        s.read("[2026-12-29 14:02:00] Current download rate: 9000.000 Mbps");
        let d = s.download(moment("2026-12-29 14:02:30").unwrap()).unwrap();
        assert!(d.share().unwrap() < 1.0);
    }
    #[test]
    fn many_make_one_ring() {
        let d = |got, total| Download { got, total, ..Default::default() };
        assert_eq!(together(&[d(10, Some(100)), d(5, None), d(290, Some(300))]), Some(0.75));
        assert_eq!(together(&[d(5, None)]), None);
    }
}
