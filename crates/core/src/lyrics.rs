//! Synced lyrics, parsed once when a song changes and then only looked up.
//!
//! The network answer is capped before it reaches this module's caller, and
//! this parser caps it again: a hostile or broken answer must not turn into a
//! large resident data structure in a shell whose whole point is staying tiny.

use serde::Deserialize;
use serde_json::Value;

const MAX_LINES: usize = 1_000;
const MAX_LINE_CHARS: usize = 240;
/// The first words are up this many seconds before they are sung.
const INTRO: f64 = 8.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// `(seconds from the start, words)`, oldest first.
    pub lines: Vec<(f64, String)>,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The line being sung at `position`, or the next line during a short
    /// intro so the pill is not blank while the first words approach.
    pub fn at(&self, position: f64) -> Option<&str> {
        if self.lines.is_empty() {
            return None;
        }
        let position = position.max(0.0);
        match self.lines.binary_search_by(|(at, _)| at.total_cmp(&position)) {
            Ok(i) => Some(&self.lines[i].1),
            Err(0) => (self.lines[0].0 - position <= INTRO).then_some(&self.lines[0].1),
            Err(i) => Some(&self.lines[i - 1].1),
        }
    }

    /// The line after the one that `at` answers with.
    pub fn after(&self, position: f64) -> Option<&str> {
        // During the intro the first one is up already.
        let sung = self.lines.partition_point(|(at, _)| *at <= position).max(1);
        self.at(position)?;
        self.lines.get(sung).map(|l| l.1.as_str())
    }

    /// When `at` will answer something else than it does at `position`.
    pub fn next(&self, position: f64) -> Option<f64> {
        let first = self.lines.first()?.0 - INTRO;
        if first > position {
            return Some(first);
        }
        self.lines.get(self.lines.partition_point(|(at, _)| *at <= position)).map(|l| l.0)
    }
}

/// LRCLIB's exact-match endpoint. Title and artist leave the PC only when the
/// user has switched lyrics on; duration helps choose the right recording.
pub fn query_url(title: &str, artist: &str, duration: f64) -> Option<String> {
    let title = title.trim();
    let artist = artist.trim();
    if title.is_empty() || artist.is_empty() || !duration.is_finite() || duration < 20.0 {
        return None;
    }
    Some(format!("https://lrclib.net/api/get?track_name={}&artist_name={}&duration={}", crate::search::encode(title), crate::search::encode(artist), duration.round() as i64))
}

/// LRCLIB's search, for songs that the exact match does not know: players add things to the name of a song, name
/// everybody who sings in it, and round its length. Nothing leaves the PC that did not before.
pub fn search_url(title: &str, artist: &str) -> Option<String> {
    let (title, artist) = (plain(title), artists(artist).next()?);
    (!title.is_empty()).then(|| format!("https://lrclib.net/api/search?track_name={}&artist_name={}", crate::search::encode(title), crate::search::encode(artist)))
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Found {
    track_name: Option<String>,
    artist_name: Option<String>,
    duration: Option<f64>,
    synced_lyrics: Option<String>,
}

/// The same recording among the answers of the search, or nothing: the words of another one come at the wrong time.
pub fn from_search(json: &str, title: &str, artist: &str, duration: f64) -> Option<Lyrics> {
    /// Seconds between two recordings that count as the same.
    const APART: f64 = 3.0;
    /// Spotify leaves out what fades into the next song, up to twelve seconds. The beginning stays, and with it the words.
    const FADE: f64 = 12.0;
    let (name, kind) = (letters(plain(title)), version(title));
    let ours: Vec<String> = artists(artist).map(letters).filter(|a| !a.is_empty()).collect();
    let all: Vec<Found> = serde_json::from_str(json).ok()?;
    let fits: Vec<(f64, String)> = all
        .into_iter()
        .filter_map(|f| {
            let (t, a, longer) = (f.track_name?, f.artist_name?, f.duration? - duration);
            let same = letters(plain(&t)) == name && version(&t) == kind && artists(&a).any(|a| ours.contains(&letters(a)));
            (same && (-APART..=FADE + APART).contains(&longer)).then_some((longer, f.synced_lyrics?))
        })
        .collect();
    // As long as the player says; or else as long as most people say it is, and then the nearest.
    let like = |at: f64| fits.iter().filter(|f| (f.0 - at).abs() <= 1.0).count();
    let order = |at: f64| (at > APART, if at > APART { usize::MAX - like(at) } else { 0 });
    let mut best: Vec<&(f64, String)> = fits.iter().collect();
    best.sort_by(|a, b| order(a.0).cmp(&order(b.0)).then(a.0.abs().total_cmp(&b.0.abs())));
    // Some only have the last words.
    best.iter().map(|f| Lyrics { lines: parse_lrc(&f.1) }).find(|l| l.lines.first().is_some_and(|l| l.0 < duration / 2.0))
}

/// The name of a song without what players add to it: `(feat. Someone)`, `[Explicit]`, ` - Remastered 2011`.
fn plain(title: &str) -> &str {
    let title = title.trim();
    let end = [" (", " [", " - "].iter().filter_map(|s| title.find(s)).min().unwrap_or(title.len());
    title[..end].trim_end()
}
/// What makes a recording one of its own, sung at other times.
fn version(title: &str) -> Vec<String> {
    const KINDS: [&str; 13] = ["live", "vivo", "acoustic", "acustico", "acústico", "acústica", "remix", "mix", "sped", "slowed", "instrumental", "karaoke", "demo"];
    let more = title.trim()[plain(title).len()..].to_lowercase();
    let mut v: Vec<String> = more.split(|c: char| !c.is_alphanumeric()).filter(|w| KINDS.contains(w)).map(String::from).collect();
    v.sort();
    v.dedup();
    v
}
fn artists(all: &str) -> impl Iterator<Item = &str> {
    all.split([',', ';', '&']).flat_map(|a| a.split(" feat. ")).flat_map(|a| a.split(" ft. ")).map(str::trim).filter(|a| !a.is_empty())
}
fn letters(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// An LRCLIB answer. Without times there is no telling which line is being sung, so words alone are `None`.
pub fn from_lrclib(json: &str) -> Option<Lyrics> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v.get("instrumental").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let lines = v.get("syncedLyrics").and_then(Value::as_str).map(parse_lrc).unwrap_or_default();
    let lyrics = Lyrics { lines };
    (!lyrics.is_empty()).then_some(lyrics)
}

/// LRC timestamps: `[01:23.45] words`, including several stamps on one line.
/// Metadata tags such as `[ar:Someone]` are ignored.
pub fn parse_lrc(text: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for raw in text.lines().take(MAX_LINES * 2) {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let Some(at) = stamp(&rest[1..end]) else { break };
            stamps.push(at);
            rest = rest[end + 1..].trim_start();
        }
        if stamps.is_empty() {
            continue;
        }
        let words: String = rest.trim().chars().take(MAX_LINE_CHARS).collect();
        if words.is_empty() {
            continue;
        }
        for at in stamps {
            out.push((at, words.clone()));
            if out.len() >= MAX_LINES {
                out.sort_by(|a, b| a.0.total_cmp(&b.0));
                return out;
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.dedup_by(|a, b| (a.0 - b.0).abs() < 0.001 && a.1 == b.1);
    out
}

fn stamp(s: &str) -> Option<f64> {
    let (minutes, rest) = s.split_once(':')?;
    let minutes: f64 = minutes.trim().parse().ok()?;
    let seconds: f64 = rest.trim().replace(',', ".").parse().ok()?;
    (minutes >= 0.0 && (0.0..60.0).contains(&seconds)).then_some(minutes * 60.0 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_synced_lyrics_and_finds_the_line() {
        let l = from_lrclib(r#"{"syncedLyrics":"[ar:Someone]\n[00:05.50]First line\n[00:10.00][00:20.00]Again\n[00:15.25]Middle","plainLyrics":"First line"}"#).unwrap();
        assert_eq!(l.at(0.0), Some("First line"));
        assert_eq!(l.at(6.0), Some("First line"));
        assert_eq!(l.at(16.0), Some("Middle"));
        assert_eq!(l.at(21.0), Some("Again"));
    }

    #[test]
    fn knows_the_line_that_comes_after() {
        let l = Lyrics { lines: vec![(20.0, "a".into()), (25.5, "b".into()), (30.0, "c".into())] };
        for (at, now, then) in [(0.0, None, None), (13.0, Some("a"), Some("b")), (20.0, Some("a"), Some("b")), (26.0, Some("b"), Some("c")), (90.0, Some("c"), None)] {
            assert_eq!((l.at(at), l.after(at)), (now, then), "at {at}");
        }
        assert_eq!(Lyrics::default().after(5.0), None);
    }

    #[test]
    fn knows_when_the_line_changes() {
        let l = Lyrics { lines: vec![(20.0, "a".into()), (25.5, "b".into()), (25.5, "c".into()), (30.0, "d".into())] };
        // Following the answers visits every change, and nothing changes in between.
        let (mut at, mut seen) = (0.0, vec![]);
        while let Some(n) = l.next(at) {
            assert!(n > at);
            assert_eq!(l.at(at), l.at(n - 0.001));
            seen.push(n);
            at = n;
        }
        assert_eq!(seen, [12.0, 20.0, 25.5, 30.0]);
        assert_eq!(l.at(at), Some("d"));
        assert_eq!(Lyrics::default().next(0.0), None);
    }

    #[test]
    fn plain_and_instrumental_answers_are_handled() {
        assert!(from_lrclib(r#"{"plainLyrics":"\nHello there\nnext"}"#).is_none());
        assert!(from_lrclib(r#"{"instrumental":true,"plainLyrics":"x"}"#).is_none());
        assert!(from_lrclib("{}").is_none());
        assert!(from_lrclib("not json").is_none());
    }

    #[test]
    fn query_is_exact_and_encoded() {
        assert_eq!(query_url("A Song & Dance", "The Band", 201.6).as_deref(), Some("https://lrclib.net/api/get?track_name=A%20Song%20%26%20Dance&artist_name=The%20Band&duration=202"));
        assert!(query_url("Song", "", 200.0).is_none());
        assert!(query_url("Song", "Band", 5.0).is_none());
    }

    #[test]
    fn the_search_finds_the_same_recording() {
        assert_eq!(search_url("Bohemian Rhapsody - Remastered 2011", "Queen").as_deref(), Some("https://lrclib.net/api/search?track_name=Bohemian%20Rhapsody&artist_name=Queen"));
        assert_eq!(search_url("Um (feat. B)", "A, B").as_deref(), Some("https://lrclib.net/api/search?track_name=Um&artist_name=A"));
        assert!(search_url("Song", " , ").is_none() && search_url("", "A").is_none());
        // A name that is nothing but an addition stays as it is.
        assert_eq!((plain("(Intro)"), plain("- x"), plain("Não - y (z)")), ("(Intro)", "- x", "Não"));
        let song = |t: &str, a: &str, d: f64, words: &str| format!(r#"{{"id":1,"trackName":"{t}","artistName":"{a}","duration":{d},"syncedLyrics":{words}}}"#);
        let json = [
            song("2 Much", "Justin Bieber", 155.0, "null"),
            song("2 Much (Live)", "Justin Bieber", 155.0, r#""[00:01.00]live""#),
            song("2 Much", "Someone Else", 155.0, r#""[00:01.00]other""#),
            song("2 Much", "Justin Bieber", 190.0, r#""[00:01.00]long""#),
            song("2 Much", "Justin Bieber", 152.0, r#""[00:01.00]far""#),
            song("2 MUCH", "Justin Bieber & B", 154.0, r#""[00:01.00]right""#),
        ];
        let json = format!("[{}]", json.join(","));
        let words = |t: &str, a: &str, d: f64| from_search(&json, t, a, d).map(|l| l.lines[0].1.clone());
        assert_eq!(words("2 Much (feat. Someone)", "Justin Bieber, Skrillex", 155.0).as_deref(), Some("right"));
        assert_eq!(words("2 Much - Live", "Justin Bieber", 155.0).as_deref(), Some("live"));
        // Spotify fades into the next song and calls this one shorter. The length that most have is the right one.
        let many = [
            song("Um", "A", 156.0, r#""[00:01.00]one""#),
            song("Um (feat. B)", "A", 158.0, r#""[00:01.00]two""#),
            song("Um", "A", 158.4, r#""[00:01.00]two""#),
            song("Um", "A", 170.0, r#""[00:01.00]no""#),
        ];
        let faded = |d: f64| from_search(&format!("[{}]", many.join(",")), "Um (feat. B)", "A", d).map(|l| l.lines[0].1.clone());
        assert_eq!([150.3, 154.0, 145.0, 142.0, 162.0].map(faded), [Some("two".into()), Some("one".into()), Some("two".into()), None, None]);
        for (t, a, d) in [("2 Much", "Justin Bieber", 170.0), ("2 Much", "Skrillex", 155.0), ("Much", "Justin Bieber", 155.0), ("2 Much (Remix)", "Justin Bieber", 155.0)] {
            assert_eq!(words(t, a, d), None, "{t} {a} {d}");
        }
        assert!(from_search("{}", "a", "b", 100.0).is_none() && from_search("[]", "a", "b", 100.0).is_none());
    }

    #[test]
    fn garbage_is_bounded() {
        let text = (0..5_000).map(|i| format!("[00:{:02}.00]{}", i % 60, "x".repeat(500))).collect::<Vec<_>>().join("\n");
        let lines = parse_lrc(&text);
        assert!(lines.len() <= MAX_LINES);
        assert!(lines.iter().all(|(_, s)| s.chars().count() <= MAX_LINE_CHARS));
    }
}
