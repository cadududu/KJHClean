//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::install;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::{Moment, Update};
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Edge, Gauges, Glass, Hide, Island, MotionSpeed, MotionStyle, Seat, Theme, Updates};
use smooth_core::dress::Dress;
use smooth_core::edit::TextBox;
use smooth_core::i18n::{self, tr};
use smooth_core::keys::{Combo, Shortcut, WIN};
use smooth_core::stash::StashKind;
use smooth_core::store::KeptTimer;
use smooth_core::themes::{self, Skin};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::{audio, inner, keys, mail, media, net, notify, power, taskbar, tray, util, vault, voice, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
/// Milliseconds without a change until the layout is locked again.
pub const ADJUST: u64 = 120_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    /// The clock counts seconds.
    Clock,
    Second,
    /// The call has lasted another second.
    Talk,
    /// The next line of the song is being sung.
    Line,
    Stats,
    /// How warm is it?
    Heat,
    /// How full are the batteries of what is connected?
    Gadgets,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    /// Which language does the keyboard write in?
    Typing,
    Cover,
    Tip,
    /// The pointer has rested on the song, or left it.
    Controls,
    /// The pointer left a preview.
    Unhover,
    /// Nobody has moved anything for a while: the layout is locked again.
    Adjust,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    /// Spotify has taken over the volume; its place in the mixer of Windows no longer holds it down.
    Reveal,
    /// No new keys were pressed.
    Record,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    /// A dragged app has been held over another one long enough to go into a folder with it.
    Merge,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    /// LRCLIB did not answer the last time.
    Lyrics,
    /// Is there a newer version?
    Update,
    /// It is here; is this a good moment?
    Quiet,
    Limits,
    Widgets,
    Downloads,
    Agents,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// The safe was not used for a while.
    SafeLock,
    /// A copied password leaves the clipboard.
    SafeClip,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// Seconds until LRCLIB is asked again when it does not answer. A song does not last much longer.
const ASK_AGAIN: [u64; 4] = [3, 10, 30, 60];
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub inner: Sender<inner::Cmd>,
    pub voice: Sender<voice::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub mail: mail::Boxes,
    pub light: Sender<power::Cmd>,
    pub stats: Sender<jobs::Measure>,
    pub clips: Sender<()>,
    /// Only while its island is on the bar.
    pub downloads: Option<Sender<()>>,
    pub loader: Loader,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    /// Opens the safe. Only here while that is open.
    pub safe_key: Option<smooth_platform::safe::Key>,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// How often LRCLIB did not answer for the song that is playing.
    unheard: usize,
    /// Where the pointer was when the switcher last looked. Until it moves, it chooses nothing.
    pub rest: (i32, i32),
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The last code that was offered, and when.
    offered: Option<(String, Instant)>,
    /// The app the wheel was turned over last.
    pub wheeled: Option<String>,
    /// Whether calls are being looked for.
    calls: bool,
    teamspeak: bool,
    /// When the light in the glass last moved.
    pub shone: Instant,
    /// The app or folder in the bar that a dragged app is over right now.
    pub over: Option<String>,
    /// The same for a dragged island.
    pub beside: Option<Island>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    before: isize,
    /// The settings, while another panel is open in their place.
    waiting: Option<Panel>,
    /// The page of the settings that were minimised.
    tucked: Option<Page>,
    /// They made room for choosing a file, and come back after it.
    choosing: bool,
    active: bool,
    passing: Option<Passing>,
    /// The screen whose end of the bar is pointed at.
    pub corner: Option<usize>,
    /// The window that tells other programs that pictures of them are on show.
    herald: isize,
    heralded: bool,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The room the rows had when it was last kept free, on each screen.
    kept: Vec<(f32, Option<f32>)>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// Shown over something full screen because the Start menu of Windows is open there, and when it last was.
    called: Option<(isize, Instant)>,
    pub game: bool,
    visible: bool,
    listening: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    /// When the last screenshot was offered.
    pub shot_at: Option<Instant>,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    born: Instant,
    /// This time it was only the music.
    beat: bool,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        i18n::speak(cfg.general.language, &util::language());
        gfx.shared.set_locale(i18n::locale());
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.trial = run.trial;
        st.todos = vault::load(&file("todos.json"));
        st.own = vault::load(&file("events.json"));
        st.stash = vault::load(&file("stash.json"));
        st.screen = vault::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            inner: inner::start(inner::SPOTIFY, link.post(Msg::Inner)),
            voice: voice::start(file("silenced.txt"), link.post(Msg::Call), link.post(Msg::TeamSpeak)),
            media: media::start(st.cfg.home.playing, link.post(Msg::Track)),
            net: net::start(link.post(Msg::Net)),
            notes: notify::start(link.post(Msg::Notes)),
            mail: mail::Boxes::new(link.post(Msg::Mail), !run.trial && !run.hands_off),
            light: power::brightness(link.post(Msg::Screens)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            downloads: None,
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            safe_key: None,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            unheard: 0,
            rest: (0, 0),
            turned: 0,
            offered: None,
            wheeled: None,
            calls: false,
            teamspeak: false,
            shone: Instant::now(),
            over: None,
            beside: None,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            soft: false,
            before: 0,
            waiting: None,
            tucked: None,
            choosing: false,
            passing: None,
            corner: None,
            herald: win::herald().unwrap_or(0),
            heralded: false,
            active: false,
            covered: vec![],
            reached: vec![],
            kept: Default::default(),
            revealed: None,
            called: None,
            game: false,
            visible: true,
            listening: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shot_at: None,
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            born: Instant::now(),
            beat: false,
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Widgets, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.after(Tick::Update, 60_000);
        if !run.hands_off && !run.trial && crate::update::arrived() {
            a.say(&tr("KJH Clean is now version {}").replace("{}", env!("CARGO_PKG_VERSION")), "");
        }
        a.arrived();
        if run.trial {
            a.say(tr("Only trying"), tr("Nothing is saved. Stop or keep it in Settings, General"));
        }
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            let (mut beat, mut more) = (false, false);
            while let Some(e) = win::next() {
                more = true;
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                *if matches!(m, Msg::Levels(_)) { &mut beat } else { &mut more } = true;
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                more = true;
                self.cancel(t);
                self.tick(t);
            }
            self.beat = beat && !more;
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    /// Programs made of web pages stop drawing while they are covered, unless pictures of windows are on show.
    fn announce(&mut self) {
        let on = keys::SWITCHING.load(Relaxed) || self.shown.cargo.is_some() || matches!(self.panel(), Some(What::Switcher | What::Windows(_)));
        if on != self.heralded && self.herald != 0 {
            self.heralded = on;
            win::visible(self.herald, on);
        }
    }

    /// The next second of a clock that somebody can see.
    fn count(&mut self) {
        let seen = self.visible && self.screens.iter().any(|s| s.side.shows(Island::Status) && !self.covered.contains(&s.m.id));
        if self.st.cfg.general.seconds && seen && !self.waiting(Tick::Clock) {
            let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
            self.after(Tick::Clock, 1000 - into + 5);
        }
    }

    fn settle(&mut self) -> Option<Instant> {
        // The bars that dance to the music come here thirty times a second, and nothing else has changed then.
        let stirred = !std::mem::take(&mut self.beat) || self.dirty != 0;
        if stirred {
            self.announce();
        }
        self.count();
        if self.dirty != 0 {
            self.own_app();
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        if stirred {
            // What was painted just now is what can be read out.
            crate::uia::publish(self);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, mut dirty: u32) {
        let mut failed = false;
        if self.shown.panel.is_none() && self.st.icons.borrow().full() {
            // What was open had many pictures. One look at which of them are still needed.
            dirty |= topic::ICONS;
        }
        let pictures = dirty & topic::ICONS != 0;
        if pictures {
            self.st.icons.borrow_mut().begin();
        }
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        if pictures && !failed {
            self.st.icons.borrow_mut().end();
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if !self.st.icons.borrow_mut().insert(k.clone(), None) {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
    }

    /// What comes down is news every second; whether anything does can wait a little.
    fn watch_downloads(&mut self) {
        let open = matches!(self.panel(), Some(What::Widget(Island::Downloads)));
        if !open && !self.st.has(Island::Downloads) {
            // Nobody asked for it, so it costs nothing.
            self.cancel(Tick::Downloads);
            self.to.downloads = None;
            self.st.downloads.clear();
        } else if !open && !self.seen(Island::Downloads) {
            self.cancel(Tick::Downloads);
        } else if !self.waiting(Tick::Downloads) {
            let ms = match (self.to.downloads.is_some(), self.st.downloads.is_empty()) {
                (false, _) => 0,
                (_, false) => 1000,
                _ if self.st.cfg.look.light => 6000,
                _ => 3000,
            };
            self.after(Tick::Downloads, ms);
        }
    }

    /// Whether an island is on a bar that somebody can see.
    fn seen(&self, i: Island) -> bool {
        // During a game the bar is only on the screens where it stays.
        self.visible && self.screens.iter().any(|s| s.side.shows(i) && self.bar_on(s).islands(s.ctx.other).contains(&i))
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::Rings);
        let stats = widget.is_some_and(|i| measured(&i)) || Island::ALL.iter().any(|i| measured(i) && self.seen(*i) && !self.screens.iter().all(|s| s.left_out(&self.st, *i)));
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else if self.st.cfg.look.light {
                    5000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        self.watch_downloads();
        // Without it on show, only new messages are looked at, for their codes.
        let mail = widget == Some(Island::Mail) || self.st.has(Island::Mail);
        self.to.mail.list(mail);
        self.to.mail.news(self.st.cfg.alerts.mail);
        if !mail {
            self.st.letters.clear();
        }
        if widget != Some(Island::Mail) {
            self.stop_reading();
        }
        // The rings only need to know how warm it is when they say so, or when they are looked at.
        let warm = widget == Some(Island::Rings) || self.seen(Island::Rings) && self.st.cfg.bar.rings == Gauges::Heat;
        for (i, t, also) in [(Island::Temperature, Tick::Heat, warm), (Island::Devices, Tick::Gadgets, false)] {
            if !also && widget != Some(i) && !self.seen(i) {
                self.cancel(t);
            } else if !self.waiting(t) {
                self.after(t, 0);
            }
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.at_home();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            // Whoever cannot see it only wants to know when it is over.
            let seen = self.visible && self.screens.iter().any(|s| s.side.shows(Island::Pill)) || self.shown.panel.is_some();
            self.after(Tick::Second, next_second(left, seen));
        } else if playing && home {
            self.after(Tick::Second, 1000);
        }
        let calls = self.st.has(Island::Call);
        if calls != self.calls {
            self.calls = calls;
            let _ = self.to.voice.send(voice::Cmd::On(calls));
        }
        if self.st.cfg.bar.teamspeak != self.teamspeak {
            self.teamspeak = self.st.cfg.bar.teamspeak;
            let _ = self.to.voice.send(voice::Cmd::Inside(self.teamspeak));
        }
        if self.st.call.is_some() && self.seen(Island::Call) {
            if !self.waiting(Tick::Talk) {
                let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
                self.after(Tick::Talk, 1000 - into + 5);
            }
        } else {
            self.cancel(Tick::Talk);
        }
        // Its words change exactly when they are sung, and cost nothing in between.
        // One that is due by now has yet to be painted, so that one stays.
        let now = Instant::now();
        self.timers.retain(|x| x.0 != Tick::Line || x.1 <= now);
        if let Some(wait) = self.st.next_lyric() {
            self.at(Tick::Line, now + wait);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until), self.st.device.as_ref().map(|d| d.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        // Small, and telling something: that music plays. So it also moves where Windows has its animations switched off.
        let lite = self.st.cfg.look.light;
        let dance = self.visible && !self.game && playing && !lite && self.screens.iter().any(|s| s.has_wave());
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
            }
        }
        // In lite mode it still looks like what was chosen, and not like a flat line.
        let rest = if playing && lite { smooth_compose::parts::STILL } else { [0.0; 5] };
        if !dance && self.st.levels != rest {
            self.st.levels = rest;
            for s in &self.screens {
                s.levels(&rest, Duration::from_millis(250));
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                let was = self.st.stash.items.len();
                let gone = self.st.stash.expire(util::now(), self.st.cfg.feeds.clipboard_days);
                if self.st.stash.items.len() != was {
                    self.forget_pictures(gone);
                }
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECONDS;
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER;
                if self.at_home() {
                    self.dirty |= topic::MEDIA;
                }
            }
            Tick::Talk => self.dirty |= topic::CALL,
            Tick::Line => self.dirty |= topic::MEDIA,
            Tick::Lyrics => self.ask_lyrics(),
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let gpu = self.st.has(Island::Rings) || self.panel() == Some(&What::Widget(Island::Rings));
                let _ = self.to.stats.send(jobs::Measure { top, gpu });
            }
            // Both go on by themselves until `demand` says that nobody looks any more.
            Tick::Heat => {
                jobs::heat(&self.link);
                let looked_at = matches!(self.panel(), Some(What::Widget(Island::Temperature | Island::Rings)));
                self.after(
                    t,
                    if looked_at {
                        2000
                    } else if self.st.cfg.look.light {
                        15_000
                    } else {
                        5000
                    },
                );
            }
            Tick::Gadgets => {
                jobs::gadgets(&self.link);
                self.after(t, 60_000);
            }
            Tick::Pill => {
                let now = Instant::now();
                // One with buttons does not go away under the pointer.
                let read = matches!(self.hover, Some((_, Slot::Note | Slot::Count, _)));
                if let Some(t) = self.st.toast.as_mut().filter(|t| t.until <= now) {
                    if read {
                        t.until = now + crate::clips::LINGER;
                    } else {
                        self.st.toast = None;
                    }
                }
                if self.st.device.as_ref().is_some_and(|d| d.until <= now) {
                    self.st.device = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Adjust => {
                if matches!(self.grab, crate::input::Grab::None) {
                    self.act(Act::Adjust(false), self.keyboard());
                } else {
                    self.after(Tick::Adjust, ADJUST);
                }
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.typing();
                self.after(Tick::Look, 2000);
            }
            Tick::Typing => self.typing(),
            Tick::Record => self.record(None),
            Tick::Cover => taskbar::cover(),
            Tick::Tip => self.show_tip(),
            Tick::Controls => self.controls(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Merge => {
                (self.st.merge, self.st.fuse) = (self.over.clone(), self.beside);
                // Any island may be the one that lights up.
                self.dirty |= if self.beside.is_some() { topic::ALL } else { topic::APPS };
            }
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Update => {
                self.after(Tick::Update, 6 * 60 * 60_000);
                let mode = self.st.cfg.general.updates;
                let busy = matches!(self.st.update, Update::Looking | Update::Ready(..));
                if mode != Updates::Off && !busy && !self.run.hands_off && !self.run.trial {
                    jobs::update(&self.link, mode == Updates::Install && install::installed(), false);
                }
            }
            Tick::Quiet => {
                let Update::Ready(v, file) = self.st.update.clone() else { return };
                // The bar is gone for a second or two, so not while somebody is looking.
                let busy = self.game || !self.covered.is_empty() || self.shown.panel.is_some();
                match crate::update::moment(self.st.cfg.general.updates, util::idle_seconds(), self.born.elapsed().as_secs(), busy) {
                    Moment::Now => self.install_update(&v, &file),
                    Moment::Later => self.after(Tick::Quiet, 30_000),
                    Moment::Never => {}
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.has(Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Downloads => {
                let link = &self.link;
                let _ = self.to.downloads.get_or_insert_with(|| jobs::downloads(link)).send(());
            }
            Tick::Widgets => {
                let wanted = self.st.has(Island::Custom) || matches!(self.panel(), Some(What::Widget(Island::Custom)));
                if wanted && !self.st.cfg.widgets.is_empty() {
                    jobs::widgets(&self.link, self.st.cfg.widgets.clone());
                    let mins = self.st.cfg.widgets.iter().map(|w| w.refresh_minutes).min().unwrap_or(15).max(5);
                    self.after(Tick::Widgets, mins as u64 * 60_000);
                }
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::SafeLock => self.lock_safe(),
            Tick::SafeClip => self.unclip(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if !on && !self.soft && self.stays() {
                    // Only the keyboard goes: they stay in sight.
                    self.record(None);
                    self.show_focus(None);
                    self.close_menu();
                    self.set_field(None);
                    return;
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                if self.unheard > 0 {
                    self.unheard = 0;
                    self.later(Tick::Lyrics, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
                if !on {
                    self.lock_safe();
                }
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.settings(None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                s.raise();
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        let id = &self.st.folder_of(id).map_or(id.to_string(), |f| f.id.clone());
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front, or other keys were pressed: is the keyboard still the same?
    fn typing(&mut self) {
        let now = if self.st.cfg.bar.typing { os::typing::now() } else { None };
        keys::TYPING.store(now.is_some(), Relaxed);
        if now != self.st.typing {
            self.st.typing = now;
            self.dirty |= topic::KEYS;
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        self.after(Tick::Typing, 60);
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    /// Look for the words of the song that is playing.
    fn ask_lyrics(&mut self) {
        self.cancel(Tick::Lyrics);
        let st = &self.st;
        let Some(t) = st.track.as_ref().filter(|t| st.cfg.home.lyrics && smooth_core::lyrics::query_url(&t.title, &t.artist, t.duration).is_some()) else { return };
        jobs::lyrics(&self.link, st.lyrics_for.clone(), t.title.clone(), t.artist.clone(), t.duration);
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                let key = t.as_ref().map(|t| format!("{}\0{}\0{}", t.title, t.artist, t.duration.round() as i64)).unwrap_or_default();
                let changed = key != st.lyrics_for;
                if changed {
                    st.lyrics = None;
                    st.lyrics_for = key;
                }
                st.track = t;
                if changed {
                    self.unheard = 0;
                    self.ask_lyrics();
                }
                self.dirty |= topic::MEDIA;
                // The player is gone, and with it all there was to show.
                if self.st.track.is_none() && self.panel() == Some(&What::Music) {
                    self.close(false);
                }
            }
            // One may still be on its way when nobody listens any more.
            Msg::Levels(_) if !self.listening => {}
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if s.stepped != st.sound.stepped {
                    st.sound.stepped = s.stepped.clone();
                    (st.volume_app, st.volume_until) = (self.wheeled.clone(), Some(Instant::now() + Duration::from_millis(1500)));
                    self.dirty |= topic::PILL;
                }
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Inner(v) => {
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Inner(_), ..));
                let (unmute, full) = st.wish.map_or((false, false), |w| w.granted(v, Instant::now()));
                if let Some(s) = st.player_sound().filter(|_| (unmute || full) && st.on_spotify()) {
                    let exe = s.exe.clone();
                    if full && s.volume < 1.0 && (unmute || !s.muted) {
                        let _ = self.to.audio.send(audio::Cmd::Session(exe.clone(), 1.0));
                    }
                    if unmute {
                        let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, false));
                    }
                }
                if let Some(w) = &mut st.wish {
                    w.unmute &= !unmute;
                }
                if full {
                    st.wish = None;
                }
                if std::mem::take(&mut st.inner_sought) {
                    self.dirty |= topic::SOUND;
                }
                if !mine && st.inner != v {
                    st.inner = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    // A device that has just connected says its battery in the
                    // pill. What was connected before this program started is no news.
                    let fresh = n.devices.iter().find(|d| d.connected && st.net.devices.iter().any(|o| o.name == d.name && !o.connected)).cloned();
                    st.net = n;
                    if let Some(d) = fresh {
                        st.device = Some(DeviceToast { name: d.name, battery: d.battery, until: Instant::now() + Duration::from_secs(6) });
                        self.dirty |= topic::PILL;
                    }
                    self.dirty |= topic::NET;
                }
            }
            Msg::Lyrics(key, found) => {
                if key == st.lyrics_for {
                    match found {
                        Ok(l) => {
                            st.lyrics = l;
                            self.unheard = 0;
                            self.dirty |= topic::MEDIA;
                        }
                        // No answer is not the same as no words.
                        Err(()) => {
                            self.unheard += 1;
                            if let Some(s) = ASK_AGAIN.get(self.unheard - 1) {
                                self.later(Tick::Lyrics, s * 1000);
                            }
                        }
                    }
                }
            }
            Msg::Readings(v) => {
                st.readings = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::TeamSpeak(s) => {
                st.teamspeak = s;
                self.dirty |= topic::VIEW;
            }
            Msg::Call(c) => {
                st.call = c;
                self.dirty |= topic::CALL;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Front) => {
                // The Start menu over a game, or the game again.
                if !self.covered.is_empty() {
                    self.look_around();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Downloads(v) => {
                // One that was asked for before the island left the bar.
                if self.to.downloads.is_some() && st.downloads != v {
                    st.downloads = v;
                    self.dirty |= topic::DOWNLOADS;
                }
                self.watch_downloads();
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Heat(h) => {
                if st.heat != h {
                    st.heat = h;
                    self.dirty |= topic::STATS;
                }
            }
            Msg::Gadgets(g) => {
                if st.gadgets != g {
                    st.gadgets = g;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Connected(all) => {
                if self.copy(&format!("{} {}\r\n{all}", smooth_core::APP, env!("CARGO_PKG_VERSION"))) {
                    self.say(tr("Copied"), tr("Paste it in a message to whoever helps you"));
                }
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_at = None;
                self.later(Tick::Apps, 1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.set(|c| {
                    c.bar.ungroup(&id);
                    c.bar.start_ungroup(&id);
                });
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_at = None;
                self.later(Tick::Apps, 2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.0.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::StartPins(v) => {
                st.start_shortcuts = v;
                self.mend_pins();
                crate::search::pins_changed(&mut self.st);
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q && !st.presenting() {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Mail(e) => self.mail(e),
            Msg::Safe(e) => self.safe_opened(e),
            Msg::SafeCopied(e) => self.safe_copied(e),
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Update(u, asked) => {
                let news = st.update != u;
                st.update = u.clone();
                self.dirty |= topic::VIEW;
                match u {
                    Update::Ready(v, file) if asked => self.install_update(&v, &file),
                    // It was started once and did not take over. The user can still do it by hand.
                    Update::Ready(v, _) if crate::update::tried(&v) => self.st.update = Update::Found(v),
                    Update::Ready(..) if self.st.cfg.general.updates == Updates::Install => self.after(Tick::Quiet, 0),
                    Update::Found(v) if news && !asked => self.say(&tr("Version {} is out").replace("{}", &v), tr("Install it in Settings, About")),
                    _ => {}
                }
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Chosen => {
                if std::mem::take(&mut self.choosing) && self.shown.panel.is_none() {
                    self.settings(None);
                }
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Theme(Some(s)) => {
                if self.add_theme(s.clone()) {
                    self.set(|c| s.wear(&mut c.look));
                }
                self.st.facet = Facet::Themes;
                self.open(What::Settings(Page::Look), None, None);
            }
            Msg::Theme(None) => self.say(tr("This is not a KJH Clean theme"), tr("Nothing was changed")),
            Msg::ThemeKept(Ok(file)) => self.say(tr("The theme was saved"), &file),
            Msg::ThemeKept(Err(e)) => self.say(tr("That did not work"), &e),
        }
    }

    // The desktop around.

    /// Everything about how it looks: colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = Color::parse(&cfg.look.accent).unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations || cfg.look.light,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint).over(Color::parse(&cfg.look.ground));
    }
    /// Take back the last change of the look, or do it again.
    pub fn look_back(&mut self, back: bool) {
        let Some(d) = self.st.looks.step(back, Dress::of(&self.st.cfg)) else { return };
        // This is not a change of its own.
        let looks = std::mem::take(&mut self.st.looks);
        self.set(|c| d.wear(c));
        self.st.looks = looks;
        self.dirty |= topic::VIEW;
    }
    /// Among one's own, unless it is there already. `false` when there is no room.
    pub fn add_theme(&mut self, mut s: Skin) -> bool {
        let own = &self.st.cfg.themes;
        if own.iter().any(|t| t.alike(&s) && t.name == s.name) {
            return true;
        }
        if own.len() >= themes::MOST {
            self.say(tr("There is no room for more themes"), tr("Delete one first"));
            return false;
        }
        s.name = themes::free_name(own, &s.name);
        self.set(|c| c.themes.push(s));
        true
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.light || self.st.cfg.look.glass == Glass::Solid
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| matches!(self.st.cfg.look.glass, Glass::Wallpaper | Glass::Liquid) && !solid);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let glass = self.st.cfg.look.glass;
        let v = match glass {
            Glass::Wallpaper | Glass::Liquid => self.screens.iter().map(|s| ((s.m.id, s.m.x, s.m.y, s.m.w, s.m.h), (glass == Glass::Liquid).then(|| s.behind(&self.st)))).collect(),
            _ => vec![],
        };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        self.st.displays = self.monitors();
        self.st.each_bar();
        for m in self.st.displays.clone() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k| k.starts_with("tray:"));
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            return;
        }
        let open = self.shown.panel.clone().filter(|_| self.stays());
        self.start_over();
        if let Some(p) = open {
            self.again(p);
        }
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus) = (Shown::default(), None, None, None);
        self.waiting = None;
        self.grab = crate::input::Grab::None;
        self.cancel(Tick::Merge);
        (self.over, self.st.merge) = (None, None);
        (self.beside, self.st.fuse) = (None, None);
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.hold_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        win::CLEAN_START.store(on && g.replace_taskbar && g.clean_start, std::sync::atomic::Ordering::SeqCst);
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            self.st.tray_exes.clear();
        }
        self.reserve();
    }
    /// Answer the keys that are ours. During a game that is the Windows key at most.
    fn hold_keys(&self) {
        let (g, on) = (&self.st.cfg.general, !self.run.trial);
        let all = on && !self.game;
        let win = on && g.win_key && (!self.game || self.st.cfg.games.win_key);
        let mine = self.st.cfg.keys;
        // Those with Win go with the Windows key. The list of Windows does the job when ours has nothing to show.
        let bound = |s: Shortcut| match s {
            Shortcut::Clips => all && g.clips_key && self.st.cfg.feeds.clipboard,
            _ if mine.get(s).with & WIN != 0 => win,
            _ => all,
        };
        let mut some = false;
        for (n, to) in keys::BOUND.iter().enumerate() {
            let c = match Shortcut::ALL.get(n) {
                Some(s) if bound(*s) => mine.get(*s),
                None if win => mine.also_search(),
                _ => Combo::NONE,
            };
            some |= c.some();
            to.store(c.packed(), Relaxed);
        }
        let choosing = self.st.recording.is_some();
        keys::CHOOSING.store(choosing, Relaxed);
        keys::WIN.store(win, Relaxed);
        keys::ALT_TAB.store(all && g.alt_tab, Relaxed);
        keys::VOLUME.store(all && g.media_keys, Relaxed);
        if win || all && (g.alt_tab || g.media_keys) || some || choosing {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Wait for new keys for this, or stop waiting.
    pub fn record(&mut self, s: Option<Shortcut>) {
        if s.is_none() && self.st.recording.is_none() {
            return;
        }
        self.st.recording = s.map(|s| (s, None));
        self.cancel(Tick::Record);
        if s.is_some() {
            // Nobody should find the keyboard taken after having gone away.
            self.after(Tick::Record, 10_000);
        }
        self.hold_keys();
        self.dirty |= topic::VIEW;
    }
    /// These were pressed while waiting for new keys.
    pub fn recorded(&mut self, c: Combo) {
        let Some((s, _)) = self.st.recording else { return };
        const ESCAPE: Combo = Combo { with: 0, key: 0x1B };
        const BACK: Combo = Combo { with: 0, key: 0x08 };
        const DELETE: Combo = Combo { with: 0, key: 0x2E };
        let c = match c {
            ESCAPE => return self.record(None),
            BACK | DELETE => Combo::NONE,
            _ => c,
        };
        let trouble = self.st.cfg.keys.trouble(s, c).filter(|_| c.some());
        if trouble.is_some() {
            self.record(Some(s));
            self.st.recording = Some((s, trouble));
        } else {
            self.set(|cfg| cfg.keys.set(s, c));
            self.record(None);
        }
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    pub fn reserve(&mut self) {
        let c = &self.st.cfg;
        let covered = self.screens.iter().any(|s| c.bar.hide_on(&s.m.key) == Hide::Covered);
        wins::FOLLOW.store(covered || !c.bar.over_full, Relaxed);
        for s in &mut self.screens {
            let on = self.st.cfg.bar.reserve_on(&s.m.key) && self.st.unreserved(self.st.cfg.bar.hide_on(&s.m.key)).is_none();
            s.reserve(&self.st, on);
        }
        self.kept = self.rows();
    }
    fn rows(&self) -> Vec<(f32, Option<f32>)> {
        let of = |s: &Overlay| {
            self.st.on(s.m.id);
            crate::layout::rows(&self.st, s.ctx.other)
        };
        self.screens.iter().map(of).collect()
    }
    /// The same, if a row needs more or less than it did.
    pub fn reserve_again(&mut self) {
        if self.kept != self.rows() {
            self.reserve();
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        // Windows also pins what is only offered and not installed.
        let theirs = smooth_core::tasks::mend(&st.start_shortcuts.iter().map(|s| s.0.clone()).collect::<Vec<_>>(), &st.start_shortcuts, &apps);
        st.windows_pins = theirs.iter().filter_map(|p| apps.iter().find(|a| a.0.eq_ignore_ascii_case(p)).map(|a| a.0.to_string())).collect();
        let mut folders = st.cfg.bar.folders.clone();
        let mut inner = st.cfg.bar.start_folders.clone();
        folders.iter_mut().chain(&mut inner).for_each(|f| f.apps = mend(&f.apps));
        self.set(|c| (c.bar.pins, c.bar.start_pins, c.bar.folders, c.bar.start_folders) = (bar, start, folders, inner));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let id = smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone()).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let own = st.gear.map(|_| (smooth_core::tasks::OWN_WINDOW, smooth_core::tasks::OWN.to_string()));
        let pairs: Vec<(isize, String)> = own.into_iter().chain(list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone()))).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && s.areas(&self.st).any(|a| wins::reaches(w.hwnd, s.m.id, a));
            if self.st.cfg.bar.hide_on(&s.m.key) == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let game = self.st.cfg.games.step_aside && !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            match self.st.cfg.games.says(&exe) {
                // It is like a video then.
                Some(false) => false,
                said => wins::fullscreen(front).is_some() && (said.is_some() || exe.contains("\\steamapps\\common\\")) || wins::game_running(),
            }
        };
        let called = if covered.is_empty() { None } else { self.wanted_over() };
        // The game goes on behind the Start menu.
        let game = game || self.game && called.is_some();
        let (was, now) = (self.called.map(|c| c.0), called.map(|c| c.0));
        self.called = called;
        let held = self.game;
        if game != self.game {
            self.game = game;
            if game {
                self.make_room(false);
                self.hold_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        if game && !self.st.cfg.games.elsewhere {
            covered = self.screens.iter().map(|s| s.m.id).collect();
        }
        if was != now || game != held || game && covered != self.covered {
            for s in &self.screens {
                s.vanish(game && covered.contains(&s.m.id) && now != Some(s.m.id));
            }
        }
        if now.is_some() {
            self.after(Tick::Look, 400);
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() && !self.stays() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = if self.st.cfg.bar.over_full && !game { vec![] } else { covered };
        self.aside();
        if let Some(s) = self.screens.iter().find(|s| was != now && Some(s.m.id) == now) {
            s.raise();
        }
    }
    /// The screen on which a menu brings the bar along over something full screen: one of ours, or the Start menu of
    /// Windows. That one closes as soon as the bar is clicked, so the bar waits for the click to do something.
    fn wanted_over(&self) -> Option<(isize, Instant)> {
        if let Some(p) = self.shown.panel.as_ref().filter(|p| !in_the_middle(&p.what)) {
            return Some((p.monitor, Instant::now()));
        }
        if let Some(m) = wins::taskbar_wanted() {
            return Some((m, Instant::now()));
        }
        let (m, at) = self.called?;
        let busy = self.shown.panel.is_some() && !self.stays() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
        let near = at.elapsed() < Duration::from_millis(600) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
        (busy || near).then_some((m, at))
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let called = self.called.is_some_and(|c| c.0 == id);
            let full = self.covered.contains(&id) && !called;
            self.screens[n].keep_off(&self.st, full);
            // The Start menu of Windows takes care of the pointer itself, and the settings stay open next to others.
            let own = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && !in_the_middle(&p.what)) || self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            let catch = called && own && !self.stays();
            self.screens[n].catch(&self.st, catch);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide_on(&s.m.key) == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // The card of a screenshot is the pill still, and the rest of the bar stays away.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: called || self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || !full && self.st.card().is_some() || cargo,
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                // Nobody counted the seconds while it was away.
                self.st.now = util::local_now();
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    pub fn bar_on(&self, s: &Overlay) -> &smooth_core::config::Bar {
        self.st.on(s.m.id);
        self.st.bar()
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(match self.bar_on(s).edge {
            Edge::Bottom => s.m.y + s.m.h - y,
            Edge::Top => y - s.m.y,
            Edge::Left => x - s.m.x,
            Edge::Right => s.m.x + s.m.w - x,
        })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, y - s.m.y)).map(|(x, y)| self.bar_on(s).edge.along(x, y))
    }
    /// Whether the pointer is that close to the bar, or to an island of the row across from it.
    fn by_a_row(&self, s: &Overlay, far: impl Fn(f32) -> f32) -> bool {
        let Some(d) = self.depth(s) else { return false };
        let (bar, second) = crate::layout::rows(&self.st, s.ctx.other);
        let x = s.point(self.pointer().0 - s.m.x, 0).0;
        (d as f32) < far(bar) || second.is_some_and(|deep| ((s.m.h - 1 - d) as f32) < far(deep)) && s.over_there(&self.st).any(|r| x > r.x - 12.0 && x < r.right() + 12.0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.by_a_row(s, |_| (6.0 * s.scale).max(4.0) + 1.0)
    }
    fn near(&self, s: &Overlay) -> bool {
        self.by_a_row(s, |deep| (deep + 22.0).max(80.0) * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// The settings are open, and stay that way until somebody minimises or closes them.
    pub fn stays(&self) -> bool {
        matches!(self.panel(), Some(What::Settings(_)))
    }
    /// Close what is open because something else was clicked.
    pub fn give_way(&mut self) {
        if !self.stays() {
            self.close(false);
        }
    }
    /// Something comes up that must not lie behind the settings. `back`: they return when a file was chosen.
    pub fn make_room(&mut self, back: bool) {
        self.choosing = back && (self.stays() || self.waiting.is_some());
        if let Some(What::Settings(p)) = self.waiting.take().map(|p| p.what) {
            self.tucked = Some(p);
        }
        if self.stays() {
            self.tuck();
        } else {
            self.close(false);
        }
    }
    /// Put the settings away; `settings` brings them back as they were.
    pub fn tuck(&mut self) {
        let Some(What::Settings(p)) = self.panel() else { return };
        let p = *p;
        self.close(true);
        self.tucked = Some(p);
    }
    /// They are not minimised any more, and do not wait behind another panel either.
    pub fn forget_settings(&mut self) {
        (self.tucked, self.waiting) = (None, None);
        self.dirty |= topic::VIEW;
    }
    /// The settings are an app on the bar while they are open or minimised.
    fn own_app(&mut self) {
        let there = self.stays() || self.waiting.is_some() || self.tucked.is_some();
        let own = there.then(|| self.stays());
        let was = std::mem::replace(&mut self.st.gear, own);
        if was.is_some() != own.is_some() {
            self.windows();
        }
        if was != own {
            self.dirty |= topic::APPS;
        }
    }
    /// Open the settings where they were left, or at the beginning.
    pub fn settings(&mut self, monitor: Option<isize>) {
        if matches!(self.panel(), Some(What::Settings(_))) {
            return;
        }
        let page = match self.waiting.take().map(|p| p.what) {
            Some(What::Settings(p)) => Some(p),
            _ => self.tucked,
        };
        // Opening a page begins a new search.
        let find = self.st.drafts.remove(&Field::Find).filter(|_| page.is_some());
        self.open(What::Settings(page.unwrap_or(Page::General)), monitor, None);
        self.st.drafts.extend(find.map(|t| (Field::Find, t)));
    }
    /// The same panel once more, after everything was built anew.
    fn again(&mut self, p: Panel) {
        if let What::Settings(page) = p.what {
            self.tucked = Some(page);
            self.settings(Some(p.monitor));
        } else {
            self.open(p.what, Some(p.monitor), None);
        }
    }
    /// The keyboard is about to come from that window.
    pub fn come_back(&mut self, from: isize) {
        if !self.screens.iter().any(|s| s.input == from) {
            self.before = from;
        }
    }

    /// Whether the panel that is open shows what Home shows, or the song by itself.
    fn at_home(&self) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Music) || p.what == What::Start && self.st.cfg.hub.on)
    }
    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather if self.screen(monitor).is_some_and(|s| s.island(Island::Weather).is_some()) => Island::Weather,
            What::Weather | What::Quick(_) | What::Home => Island::Status,
            What::Windows(_) | What::Folder(_) => Island::Apps,
            _ => Island::Pill,
        };
        let place = match &what {
            What::Folder(id) => self.place_of(monitor, id),
            _ => None,
        };
        let from = place.or(from).or_else(|| {
            let s = self.screen(monitor)?;
            s.island(island).or_else(|| s.island(Island::Pill))
        });
        let fresh = self.panel() != Some(&what);
        if matches!(what, What::Settings(_)) {
            (self.waiting, self.tucked) = (None, None);
            self.st.drafts.remove(&Field::Find);
            self.st.sought = None;
        } else if self.stays() {
            self.waiting = self.shown.panel.clone();
        }
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            (self.st.more, self.st.peek) = (false, false);
            self.st.flat = self.st.wins.iter().map(|w| w.hwnd).filter(|h| !smooth_compose::has_picture(self.host, *h)).collect();
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
        if !self.covered.is_empty() || self.st.cfg.bar.over_full {
            // Over a game or a video: the bar comes along at once.
            self.look_around();
        }
    }
    /// Where an app or a folder stands on the bar of a screen.
    fn place_of(&self, monitor: isize, id: &str) -> Option<Rect> {
        let s = self.screen(monitor)?.surface(Slot::Bar(Island::Apps))?;
        s.page.out.spots.iter().find(|p| p.drag.as_deref() == Some(id)).map(|p| p.r.offset(s.rect.x, s.rect.y))
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        if self.stays() {
            self.waiting = self.shown.panel.clone();
        }
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what the blocks of Start need, and nothing for those that are not there.
    pub fn fill_blocks(&mut self) {
        let hub = &self.st.cfg.hub;
        let has = |b| hub.on && hub.tiles.iter().any(|t| t.block == b);
        let _ = self.to.audio.send(audio::Cmd::Watch(has(smooth_core::config::Block::Mixer)));
        if has(smooth_core::config::Block::Places) {
            self.st.places = util::known_places();
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        let watch = matches!(w, What::Quick(Quick::Sound) | What::Music);
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        let inner = *w == What::Music && self.st.on_spotify();
        self.st.inner_sought = inner && self.st.inner.is_none();
        let _ = self.to.inner.send(inner::Cmd::Watch(inner));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                self.st.all_apps = false;
                self.st.start_folder = None;
                self.st.arranging = false;
                self.st.blocks.clear();
                self.fill_blocks();
                // Its calendar begins with today.
                self.st.day = self.st.today();
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            // It opens on this week; the whole month is one click away.
            What::Home => (self.st.day, self.st.now, self.st.month) = (self.st.today(), util::local_now(), false),
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        self.st.tray_open = false;
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::Custom) => self.after(Tick::Widgets, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::Rings) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Widget(Island::Safe) => self.prepare_safe(),
            What::Widget(Island::Temperature) => self.later(Tick::Heat, 0),
            What::Widget(Island::Devices) => self.later(Tick::Gadgets, 0),
            What::Folder(id) => {
                let name = self.st.folder(id).map_or(String::new(), |f| f.name.clone());
                self.st.drafts.insert(Field::Folder, TextBox::new(&name));
                self.st.folder.clone_from(id);
                self.st.picks = None;
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.record(None);
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        // The game has its pointer back at once.
        for s in &mut self.screens {
            s.catch(&self.st, false);
        }
        self.commit_field();
        self.set_field(None);
        self.st.picks = None;
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        let _ = self.to.inner.send(inner::Cmd::Watch(false));
        self.st.wish = None;
        self.focus = None;
        self.soft = false;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
        // The settings were only waiting for this one to go. The keyboard stays where it is.
        self.shown.panel = self.waiting.take();
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
        self.st.drafts.remove(&Field::MailPassword);
        self.forget_master();
        self.st.peek = false;
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                return self.offer_code(d, from);
            }
        }
        if !self.st.presenting() && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A code to log in with. It may come twice: from the mail server and in a notification of the browser.
    fn offer_code(&mut self, digits: String, from: String) {
        if self.offered.as_ref().is_some_and(|(d, at)| *d == digits && at.elapsed() < CODE) {
            return;
        }
        self.offered = Some((digits.clone(), Instant::now()));
        self.keep(StashKind::Code { code: digits.clone(), from: from.clone() });
        if !self.st.presenting() {
            self.st.code = Some(Code { digits, from, copied: false, until: Instant::now() + CODE });
            self.dirty |= topic::PILL;
        }
    }
    /// Let go of the message that was open.
    pub fn stop_reading(&mut self) {
        if self.st.reading.take().is_some() {
            self.to.mail.leave();
            self.dirty |= topic::MAIL;
        }
    }
    fn mail(&mut self, e: mail::Event) {
        match e {
            // Sent just before the account was taken away.
            mail::Event::State(who, _) if !self.to.mail.has(&who) => {}
            mail::Event::State(who, now) => match self.st.mail.iter_mut().find(|m| m.0 == who) {
                Some(m) => m.1 = now,
                None => self.st.mail.push((who, now)),
            },
            mail::Event::Letters(who, all) => {
                if self.to.mail.has(&who) && self.to.mail.listing() {
                    self.dirty |= topic::MAIL;
                    match self.st.letters.iter_mut().find(|l| l.0 == who) {
                        Some(l) => l.1 = all,
                        None => self.st.letters.push((who, all)),
                    }
                }
                return;
            }
            mail::Event::Page(who, id, page) => {
                if let Some(r) = self.st.reading.as_mut().filter(|r| r.address == who && r.letter.id == id) {
                    r.page = Some(page);
                    self.dirty |= topic::MAIL;
                }
                return;
            }
            mail::Event::Sent(who, id, how) => {
                self.st.sending = None;
                let open = self.st.reading.as_mut().filter(|r| r.address == who && r.letter.id == id);
                let seen = open.is_some();
                if let Some(r) = open {
                    r.answer = how.map_or_else(Answering::Failed, |_| Answering::Sent);
                    self.dirty |= topic::MAIL;
                }
                if how.is_ok() && self.st.reply_to == Some((who, id)) {
                    self.st.drafts.remove(&Field::Reply);
                }
                // The panel is gone, but it matters.
                if !seen {
                    self.say(crate::views::widgets::outcome(how), "");
                }
                return;
            }
            mail::Event::New(who, letter, code) => {
                // The code says enough.
                if self.to.mail.has(&who) && !(code && self.st.cfg.alerts.codes) && !self.st.presenting() && !self.quiet() {
                    let subject = if letter.subject.is_empty() { tr("No subject").into() } else { letter.subject.clone() };
                    self.say(&letter.from, &subject);
                    if let Some(t) = &mut self.st.toast {
                        (t.note.app, t.to) = (tr("E-mail").into(), To::Mail(who, letter));
                    }
                }
                return;
            }
            mail::Event::Code { from, code } if self.st.cfg.alerts.codes => self.offer_code(code, from),
            mail::Event::Code { .. } => {}
        }
        self.dirty |= topic::VIEW | topic::MAIL;
    }
    /// A message of our own.
    fn install_update(&mut self, v: &str, file: &std::path::PathBuf) {
        // The installer asks this copy to quit, which saves everything first.
        if !crate::update::start(v, file) {
            self.st.update = Update::Failed;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn update_now(&mut self) {
        match self.st.update.clone() {
            Update::Looking => {}
            Update::Ready(v, file) => self.install_update(&v, &file),
            Update::Found(_) if !install::installed() => {
                util::open(crate::update::PAGE);
            }
            found => {
                self.st.update = Update::Looking;
                self.dirty |= topic::VIEW;
                jobs::update(&self.link, matches!(found, Update::Found(_)), true);
            }
        }
    }
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, offers: Default::default(), told: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                // Mostly it is one that has changed. The others keep the picture they have.
                let had: Vec<_> = (0..self.st.tray.len()).map(|i| icons.get(&format!("tray:{i}")).flatten()).collect();
                let same = |p: &Arc<Pixels>| self.st.tray.iter().position(|o| o.image.as_ref().is_some_and(|o| Arc::ptr_eq(o, p)));
                icons.retain(|k| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| same(p).and_then(|o| had[o].clone()).unwrap_or_else(|| Bitmap::new(p.w, p.h, p.bgra.clone())));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                // Only new ones are looked up: some programs change their icon many times a second.
                let exes = v.iter().map(|t| match self.st.tray.iter().position(|o| o.hwnd == t.hwnd) {
                    Some(o) if !self.st.tray_exe(o).is_empty() => self.st.tray_exe(o).to_string(),
                    _ => util::process_path(tray::owner_pid(t)).unwrap_or_default(),
                });
                self.st.tray_exes = exes.collect();
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, offers: Default::default(), told: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((self.st.plan_name(p).to_string(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.st.presenting() || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    /// The first moments of this copy.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = vault::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        if !self.run.trial {
            crate::install::refresh();
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = vault::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        let custom = self.st.has(Island::Custom);
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        if was.bar.locked != now.bar.locked {
            self.st.adjusting = false;
            self.cancel(Tick::Adjust);
        }
        self.st.each_bar();
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        let before = Dress::of(&was);
        if before != Dress::of(&now) {
            self.st.looks.record(before, Instant::now());
        }
        if was.look != now.look {
            if was.look.font != now.look.font {
                self.st.drafts.insert(Field::Font, TextBox::new(&now.look.font));
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                // The next kind needs another picture, or none.
                self.walls.clear();
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.language != now.general.language {
            i18n::speak(now.general.language, &util::language());
            self.gfx.shared.set_locale(i18n::locale());
        }
        let moved = was.bar.edge != now.bar.edge || self.st.displays.iter().any(|m| (was.bar.edge_on(&m.key), was.size_on(&m.key)) != (now.bar.edge_on(&m.key), now.size_on(&m.key)));
        if was.general.language != now.general.language || was.general.size != now.general.size || moved || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.again(p);
            }
        }
        if (was.bar.style, was.bar.thick, was.bar.air, &was.bar.screens) != (now.bar.style, now.bar.thick, now.bar.air, &now.bar.screens) {
            self.dirty = topic::ALL;
        }
        // While something is being pulled, other windows wait for the end.
        use crate::input::Grab;
        if !matches!(self.grab, Grab::Slide(Slide::Thick | Slide::Air, ..) | Grab::Island(..) | Grab::Width(..)) {
            self.reserve_again();
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide, c.bar.over_full, c.games.win_key)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if self.st.displays.iter().any(|m| (was.bar.hide_on(&m.key), was.bar.reserve_on(&m.key)) != (now.bar.hide_on(&m.key), now.bar.reserve_on(&m.key))) {
            self.reserve();
            self.look_around();
        }
        if was.keys != now.keys {
            self.hold_keys();
        }
        if was.bar.typing != now.bar.typing {
            self.after(Tick::Typing, 0);
        }
        if was.general.updates != now.general.updates {
            self.cancel(Tick::Quiet);
            // What was already fetched need not be fetched again.
            if now.general.updates == Updates::Install && matches!(self.st.update, Update::Ready(..)) {
                self.after(Tick::Quiet, 30_000);
            }
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.alerts.presenting != now.alerts.presenting {
            // What is already on the screen goes as well.
            if now.alerts.presenting {
                (self.st.toast, self.st.code) = (None, None);
                self.drop_shot();
                if self.soft && self.panel() == Some(&What::Code) {
                    self.close(false);
                }
            }
            self.list_clips();
            self.refresh_search();
            self.dirty |= topic::ALL;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.widgets != now.widgets || custom != self.st.has(Island::Custom) {
            self.st.readings.clear();
            self.later(Tick::Widgets, 0);
        }
        if was.home.playing != now.home.playing {
            let _ = self.to.media.send(media::Cmd::Only(now.home.playing));
        }
        if now.home.lyrics && !was.home.lyrics {
            // Ask again for the song that is already playing.
            self.st.lyrics_for.clear();
            if let Some(t) = self.st.track.clone() {
                self.message(Msg::Track(Some(t)));
            }
        }
        if was.home.lyrics && !now.home.lyrics {
            self.st.lyrics = None;
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.reflect != now.bar.reflect || was.bar.picture != now.bar.picture || was.bar.growth != now.bar.growth {
            self.after(Tick::Restyle, 0);
        }
        if matches!(self.panel(), Some(What::Folder(id)) if self.st.folder(id).is_none() && self.st.picks.is_none()) {
            // Its last apps have been taken out.
            self.close(false);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= vault::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= vault::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= vault::save(&file("stash.json"), &st.stash.lasting()).is_ok();
        }
        if u.screen {
            ok &= vault::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.keep_timer();
        self.screen_time();
        self.save();
        if self.waiting(Tick::SafeClip) {
            self.unclip();
        }
        // Nobody should stay silent because this program is gone.
        let (tell, told) = std::sync::mpsc::channel();
        if self.calls && self.to.voice.send(voice::Cmd::End(tell)).is_ok() {
            let _ = told.recv_timeout(Duration::from_secs(1));
        }
        inner::stop();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

/// How long until a running timer has to be looked at again.
fn next_second(left: Duration, seen: bool) -> u64 {
    let ms = if seen { left.subsec_millis() as u64 } else { left.as_millis() as u64 } + 2;
    if left.is_zero() || seen && ms > 990 {
        1
    } else {
        ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_timer_nobody_sees_only_ends() {
        let ms = Duration::from_millis;
        assert_eq!([ms(61_400), ms(61_995), ms(0)].map(|t| next_second(t, true)), [402, 1, 1]);
        assert_eq!([ms(61_400), ms(300), ms(0)].map(|t| next_second(t, false)), [61_402, 302, 1]);
    }
}
