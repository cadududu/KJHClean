//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use smooth_core::config::Players;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Media::{MediaPlaybackAutoRepeatMode, MediaPlaybackType};
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

/// What comes after the song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// `None`: this player does not offer it.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    /// How many apps offer something to play.
    pub sources: usize,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.sources, self.shuffle, self.repeat)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.sources, o.shuffle, o.repeat)
            // Words that are sung are shown to the moment, so even little corrections count.
            && (self.now() - o.now()).abs() < 0.05
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover changed.
    Song,
    Toggle,
    Next,
    Prev,
    Seek(f64),
    Shuffle(bool),
    Repeat(Repeat),
    /// Follow the next app that has something to play.
    Other,
    /// Which apps count.
    Only(Players),
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

struct Watch {
    session: Session,
    tokens: [i64; 3],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

/// Where the song is, from what players say now and then.
#[derive(Default)]
struct Clock {
    /// Position and time stamp as last announced.
    said: Option<(i64, i64)>,
    playing: bool,
    /// The song was at `position` at the time `since`, in seconds.
    position: f64,
    since: f64,
}
impl Clock {
    fn at(&mut self, said: (i64, i64), playing: bool, now: f64) -> f64 {
        if self.said != Some(said) {
            // The position is as old as its time stamp says, if it says anything sensible.
            let stamp = said.1 as f64 / TICKS - 11_644_473_600.0;
            self.since = if stamp > 1e9 && now - stamp < 6.0 * 3600.0 { stamp.min(now) } else { now };
            self.position = said.0 as f64 / TICKS;
            self.said = Some(said);
        } else if self.playing != playing {
            // Stopped or going on, and the player has not said where. The pause itself does not count.
            self.position = self.reached(now);
            self.since = now;
        }
        self.playing = playing;
        self.reached(now)
    }
    fn reached(&self, now: f64) -> f64 {
        (self.position + if self.playing { (now - self.since).max(0.0) } else { 0.0 }).max(0.0)
    }
}

fn read(s: &Session, song: &(String, String, Option<Arc<Pixels>>), sources: usize, clock: &mut Clock) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let position = clock.at((t.Position()?.Duration, t.LastUpdatedTime()?.UniversalTime), playing, now);
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.0.clone(),
        artist: song.1.clone(),
        cover: song.2.clone(),
        playing,
        position,
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        // Some players say what it is set to but do not let others change it.
        shuffle: i.IsShuffleActive().and_then(|v| v.Value()).ok().filter(|_| c.IsShuffleEnabled().unwrap_or(false)),
        repeat: i.AutoRepeatMode().and_then(|v| v.Value()).ok().filter(|_| c.IsRepeatEnabled().unwrap_or(false)).map(|m| match m {
            MediaPlaybackAutoRepeatMode::Track => Repeat::One,
            MediaPlaybackAutoRepeatMode::List => Repeat::All,
            _ => Repeat::Off,
        }),
        sources,
    })
}

/// Whether something that plays is music. A browser calls every page music, but only songs come with an album:
/// films, series and videos have none.
fn musical(app: &str, album: &str, video: bool) -> bool {
    const BROWSERS: [&str; 14] = ["chrome", "msedge", "microsoftedge", "firefox", "mozilla", "brave", "opera", "vivaldi", "chromium", "thebrowsercompany", "yandex", "zen", "librewolf", "waterfox"];
    const FILMS: [&str; 9] = ["netflix", "primevideo", "disney", "hbo", "crunchyroll", "globoplay", "twitch", "paramount", "youtube.exe"];
    let app = app.to_lowercase();
    // Firefox goes by a number made from the folder it is in.
    let number = app.len() == 16 && app.chars().all(|c| c.is_ascii_hexdigit());
    let browser = number || BROWSERS.iter().any(|b| app.starts_with(b));
    !video && !FILMS.iter().any(|f| app.contains(f)) && (!browser || !album.trim().is_empty())
}

/// One of the apps that offer something to play.
struct Known {
    watch: Watch,
    app: String,
    music: bool,
}
impl Known {
    fn new(session: Session, tx: &Sender<Cmd>) -> Option<Known> {
        let app = session.SourceAppUserModelId().ok()?.to_string();
        Some(Known { music: musical(&app, "", false), app, watch: Watch::new(session, tx).ok()? })
    }
    fn look(&mut self) {
        let Ok(p) = self.watch.session.TryGetMediaPropertiesAsync().and_then(|a| a.join()) else { return };
        // Between two songs there is nothing for a moment; that does not make it a film.
        if p.Title().is_ok_and(|t| !t.is_empty()) {
            let video = p.PlaybackType().and_then(|t| t.Value()).is_ok_and(|t| t == MediaPlaybackType::Video);
            self.music = musical(&self.app, &p.AlbumTitle().map(|a| a.to_string()).unwrap_or_default(), video);
        }
    }
    fn wanted(&self, players: Players) -> bool {
        match players {
            Players::Music => self.music,
            Players::Spotify => self.app.to_lowercase().contains("spotify"),
            Players::All => true,
        }
    }
    fn playing(&self) -> bool {
        self.watch.session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
    }
}

pub fn start(mut players: Players, post: Post<Option<Track>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = crate::util::patiently(|| Manager::RequestAsync().and_then(|a| a.join())) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        // Everything that offers something to play, and whether it counts.
        let mut known: Vec<Known> = vec![];
        let mut current: Option<Session> = None;
        let mut picked: Option<String> = None;
        let mut song = (String::new(), String::new(), None);
        let mut last: Option<Track> = None;
        let mut clock = Clock::default();
        let mut cmd = Cmd::Sessions;
        loop {
            if let Cmd::Only(p) = cmd {
                players = p;
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Other) || known.is_empty() {
                let all: Vec<Session> = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                known.retain(|k| all.contains(&k.watch.session));
                for s in all {
                    if !known.iter().any(|k| k.watch.session == s) {
                        known.extend(Known::new(s, &own));
                    }
                }
            }
            // A page in the browser can go from a film to a song.
            if matches!(cmd, Cmd::Song | Cmd::Sessions) {
                known.iter_mut().for_each(Known::look);
            }
            let all: Vec<&Known> = known.iter().filter(|k| k.wanted(players)).collect();
            if cmd == Cmd::Other && all.len() > 1 {
                let at = all.iter().position(|k| Some(&k.watch.session) == current.as_ref()).unwrap_or(0);
                picked = Some(all[(at + 1) % all.len()].app.clone());
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Song | Cmd::Other | Cmd::Only(_)) {
                let front = m.GetCurrentSession().ok();
                let chosen = (picked.as_ref().and_then(|p| all.iter().find(|k| k.app == *p)))
                    .or_else(|| all.iter().find(|k| Some(&k.watch.session) == front.as_ref()))
                    // Windows follows something that does not count.
                    .or_else(|| all.iter().find(|k| k.playing()))
                    .or_else(|| all.iter().find(|k| Some(&k.watch.session) == current.as_ref()))
                    .or_else(|| all.first())
                    .map(|k| k.watch.session.clone());
                if chosen != current {
                    clock = Clock::default();
                    current = chosen;
                    // What was asked for was meant for the one before.
                    cmd = Cmd::Song;
                }
            }
            if let Some(s) = &current {
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    Cmd::Shuffle(on) => s.TryChangeShuffleActiveAsync(on).map(|_| ()),
                    Cmd::Repeat(r) => {
                        let mode = match r {
                            Repeat::Off => MediaPlaybackAutoRepeatMode::None,
                            Repeat::All => MediaPlaybackAutoRepeatMode::List,
                            Repeat::One => MediaPlaybackAutoRepeatMode::Track,
                        };
                        s.TryChangeAutoRepeatModeAsync(mode).map(|_| ())
                    }
                    _ => Ok(()),
                };
                if cmd == Cmd::Song {
                    if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                        let title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                        let artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
                        // Keep the same picture object when nothing changed, so nothing is redrawn.
                        let keep = song.0 == title && song.1 == artist && song.2.as_deref() == new.as_ref();
                        if !keep {
                            song = (title, artist, new.map(Arc::new));
                        }
                    }
                }
            } else {
                song = Default::default();
            }
            let now = current.as_ref().and_then(|s| read(s, &song, all.len(), &mut clock).ok()).filter(|t| !t.title.is_empty());
            if now != last {
                last = now.clone();
                post(now);
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_in_the_browser_is_no_music() {
        for (app, album, music) in [
            ("Spotify.exe", "", true),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Album", true),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "", true),
            ("Chrome", "", false),
            ("Chrome", " ", false),
            ("Chrome", "Album", true),
            ("Chrome._crx_cinhimbnkkaeohfgghhklpk", "Album", true),
            ("MSEdge", "", false),
            ("308046B0AF4A39CB", "", false),
            ("308046B0AF4A39CB", "Album", true),
            ("4DF9E0F8.Netflix_mcm4njqhnhss8!Netflix.App", "", false),
        ] {
            assert_eq!(musical(app, album, false), music, "{app} {album:?}");
        }
        assert!(!musical("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "Album", true));
    }
    #[test]
    fn the_clock_follows_the_player() {
        let stamp = |unix: f64| ((unix + 11_644_473_600.0) * TICKS) as i64;
        let secs = |s: f64| (s * TICKS) as i64;
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.001, "{a} is not {b}");
        let t = 1_800_000_000.0;
        let mut c = Clock::default();
        // Announced four seconds ago.
        near(c.at((secs(10.0), stamp(t)), true, t + 4.0), 14.0);
        // Paused without a word about where, and a minute later it goes on: that minute was not played.
        near(c.at((secs(10.0), stamp(t)), false, t + 5.0), 15.0);
        near(c.at((secs(10.0), stamp(t)), false, t + 60.0), 15.0);
        near(c.at((secs(10.0), stamp(t)), true, t + 65.0), 15.0);
        near(c.at((secs(10.0), stamp(t)), true, t + 67.0), 17.0);
        // What the player says counts more.
        near(c.at((secs(90.0), stamp(t + 70.0)), true, t + 70.5), 90.5);
        // Players without a usable time stamp: from the moment we heard of it.
        near(c.at((secs(5.0), 0), true, t + 80.0), 5.0);
        near(c.at((secs(5.0), 0), true, t + 82.0), 7.0);
        // Found while it is paused.
        near(Clock::default().at((secs(30.0), stamp(t)), false, t + 500.0), 30.0);
    }
}
