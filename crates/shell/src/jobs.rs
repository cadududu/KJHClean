//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::config::WidgetCfg;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::lyrics::{self, Lyrics};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::store::text_limited;
use smooth_core::themes::{self, Skin};
use smooth_core::usage::{self, Plan};
use smooth_core::widgets::{self, Reading};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    /// What Spotify's own slider says.
    Inner(Option<smooth_platform::inner::Level>),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    /// The call that is going on, if any.
    Call(Option<os::voice::Call>),
    TeamSpeak(Option<os::teamspeak::Step>),
    Notes(os::notify::Event),
    Mail(os::mail::Event),
    Safe(crate::safe::Opened),
    /// A copy of the safe was made, or brought back.
    SafeCopied(crate::safe::Copied),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Downloads(Vec<smooth_core::downloads::Download>),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Heat(Vec<smooth_core::heat::Part>),
    Gadgets(Vec<smooth_core::gadgets::Gadget>),
    /// What is connected, in words, to be copied.
    Connected(String),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the taskbar: the id and the program.
    Pins(Vec<(String, String)>),
    /// The same for the Start menu of Windows.
    StartPins(Vec<(String, String)>),
    Name(String, String),
    Recent(Vec<os::apps::Recent>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    /// What came of looking for a newer version, and whether the user had asked for it.
    Update(crate::update::Update, bool),
    /// An error when LRCLIB did not answer, which says nothing about the song.
    Lyrics(String, Result<Option<Lyrics>, ()>),
    Readings(Vec<Reading>),
    Limits(Vec<Plan>, Found),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// The window for choosing a file is gone, whether one was chosen or not.
    Chosen,
    /// Out of a file; `None` if that was no theme.
    Theme(Option<Skin>),
    /// The name of the file it was written to, or what went wrong.
    ThemeKept(Result<String, String>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read(0).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// What to measure besides what is always there.
pub struct Measure {
    /// `Some(true)` also lists what takes the most memory, `Some(false)` processor.
    pub top: Option<bool>,
    pub gpu: bool,
}
/// Measures the computer when asked.
pub fn stats(link: &Link) -> Sender<Measure> {
    let (tx, rx) = channel::<Measure>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(m) = rx.try_recv() {
                ask = m;
            }
            let now = s.sample(ask.gpu);
            link.send(Msg::Stats(now, ask.top.map(|m| s.top(6, m))));
        }
    });
    tx
}

/// Looks for downloads each time it is asked. Ends when nobody can ask any more.
pub fn downloads(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("downloads", move || {
        let mut w = os::downloads::Watcher::default();
        while rx.recv().is_ok() {
            // Once is enough, however often it was asked for.
            while rx.try_recv().is_ok() {}
            link.send(Msg::Downloads(w.sample()));
        }
    });
    tx
}
/// Ask the hardware something, unless it has not yet answered the last time.
fn ask(link: &Link, name: &str, busy: &'static AtomicBool, f: impl FnOnce() -> Msg + Send + 'static) {
    if busy.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    thread(name, move || {
        let m = f();
        busy.store(false, SeqCst);
        link.send(m);
    });
}
pub fn heat(link: &Link) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    ask(link, "heat", &BUSY, || Msg::Heat(os::heat::read()));
}
pub fn gadgets(link: &Link) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    ask(link, "gadgets", &BUSY, || Msg::Gadgets(os::gadgets::read()));
}
pub fn connected(link: &Link) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    ask(link, "connected", &BUSY, || Msg::Connected(os::dongles::describe()));
}

static APPS: AtomicU64 = AtomicU64::new(0);
/// `start`: also what is pinned in the Start menu of Windows.
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        let pins = os::apps::taskbar_pins();
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Pins(pins));
            link.send(Msg::Apps(v));
            // The first time this takes a while, so it comes last.
            link.send(Msg::StartPins(os::apps::start_pins()));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        let hits = os::files::search(&query, 8).unwrap_or_default();
        // Something else was typed in the meantime.
        if QUERY.load(SeqCst) == turn {
            link.send(Msg::Files(query, hits));
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let (link, lat, lon) = (link.clone(), t.lat, t.lon);
    thread("weather", move || {
        let mut w = os::web::get(&url).ok().and_then(|j| feeds::weather(&j));
        if let Some(w) = &mut w {
            // What is seen outside is worth more than what was foretold. Without an airport nearby the forecast stands.
            let [south, west, north, east] = feeds::around(lat, lon);
            let url = format!("https://aviationweather.gov/api/data/metar?format=json&bbox={south:.1},{west:.1},{north:.1},{east:.1}");
            if let Some(sky) = os::web::get_limited(&url, 1 << 20).ok().and_then(|j| feeds::observed(&j, lat, lon, os::util::now())) {
                w.sky = sky;
            }
        }
        link.send(Msg::Weather(w));
    });
}
pub fn towns(link: &Link, name: &str) {
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language=pt&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// More addresses or files than this are not looked at.
const FEEDS: usize = 64;
/// What another program on this computer has written.
const FILE: u64 = 8 << 20;
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in urls.iter().take(FEEDS) {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::calendar(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = os::vault::write(&copy, t.as_bytes());
                    t
                }
                _ => os::vault::read(&copy).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
/// Look for a newer version, with `fetch` bring it here. `asked`: the user is waiting for the answer.
pub fn update(link: &Link, fetch: bool, asked: bool) {
    let link = link.clone();
    thread("update", move || link.send(Msg::Update(crate::update::look(fetch), asked)));
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let mut all: Vec<Plan> = text_limited(&f, FILE).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        if cfg.codex {
            all.extend(codex());
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&text_limited(f, FILE).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { t3: files.map(|_| t3.len()), own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in cfg.sources.iter().take(FEEDS) {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => text_limited(s.as_ref(), FILE).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
fn codex() -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.iter().take(5).find_map(|(at, f)| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        // It may be written to at this moment.
        f.take(1 << 20).read_to_end(&mut b).ok()?;
        usage::codex(&String::from_utf8_lossy(&b), *at)
    })
}

pub type Screen = ((isize, i32, i32, i32, i32), Option<(u32, u32, u32, u32)>);
/// `screens`: the ones that need a picture for their glass, as id, x, y, width, height. It is blurred, or only the
/// given part of it as it is.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<Screen>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|((id, x, y, w, h), part)| {
                let now = os::wallpaper::current(x + w / 2, y + h / 2);
                if let Some(part) = part {
                    return (id, os::wallpaper::part(&now, w as u32, h as u32, part));
                }
                let mut p = os::wallpaper::pixels(&now, (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            // The picture of Start is kept, whatever becomes of the file.
            let p = if id == crate::views::bar::START { keep_start(&p).unwrap_or(p) } else { p };
            link.send(Msg::ChosenIcon(id, p));
        }
        link.send(Msg::Chosen);
    });
}

/// Let the user open a theme.
pub fn open_theme(link: &Link) {
    let link = link.clone();
    thread("theme", move || {
        if let Some(p) = crate::pick::theme(None) {
            let p = std::path::Path::new(&p);
            let name = p.file_stem().unwrap_or_default().to_string_lossy();
            link.send(Msg::Theme(smooth_core::store::text_limited(p, themes::LARGEST).ok().and_then(|t| Skin::parse(&t, &name))));
        }
        link.send(Msg::Chosen);
    });
}
/// Let the user say where this one goes.
pub fn keep_theme(link: &Link, s: Skin) {
    let link = link.clone();
    thread("theme", move || {
        if let Some(p) = crate::pick::theme(Some(&s.file())) {
            let p = std::path::Path::new(&p);
            let done = smooth_core::store::write_atomic(p, s.text().as_bytes());
            link.send(Msg::ThemeKept(done.map(|_| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).map_err(|e| e.to_string())));
        }
        link.send(Msg::Chosen);
    });
}

fn keep_start(from: &str) -> Option<String> {
    let from = std::path::Path::new(from);
    let ext = from.extension()?.to_str()?.to_lowercase();
    let picture = smooth_core::store::read_limited(from, 32 << 20).ok()?;
    for old in std::fs::read_dir(data_dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("start-button-")) {
        let _ = std::fs::remove_file(old.path());
    }
    // A new name every time: pictures are remembered by their path.
    let to = data_dir().join(format!("start-button-{}.{ext}", os::util::now()));
    smooth_core::store::write_atomic(&to, &picture).ok()?;
    Some(to.to_string_lossy().into_owned())
}

/// Synced lyrics for one song. Only when the user switched lyrics on, and only until
/// there is an answer; that one is size-capped before parsing.
pub fn lyrics(link: &Link, key: String, title: String, artist: String, duration: f64) {
    let link = link.clone();
    thread("lyrics", move || {
        let ask = |url: Option<String>, limit: usize| match url.map(|u| os::web::get_limited(&u, limit)) {
            Some(Ok(j)) => Ok(Some(j)),
            Some(Err(e)) if !os::web::missing(&e) => Err(()),
            _ => Ok(None),
        };
        let found = ask(lyrics::query_url(&title, &artist, duration), 512 << 10).and_then(|j| match j.and_then(|j| lyrics::from_lrclib(&j)) {
            Some(l) => Ok(Some(l)),
            None => Ok(ask(lyrics::search_url(&title, &artist), 2 << 20)?.and_then(|j| lyrics::from_search(&j, &title, &artist, duration))),
        });
        link.send(Msg::Lyrics(key, found));
    });
}

/// Custom metric widgets. At most twelve small JSON documents, each capped
/// at a megabyte, read only while their island is on the bar or open.
pub fn widgets(link: &Link, cfgs: Vec<WidgetCfg>) {
    let link = link.clone();
    thread("widgets", move || {
        let at = os::util::now();
        let readings = cfgs
            .iter()
            .map(|c| {
                let text = if c.source.starts_with("https://") { os::web::get_limited(&c.source, 1 << 20).unwrap_or_default() } else { text_limited(c.source.as_ref(), 1 << 20).unwrap_or_default() };
                let value = widgets::extract(&text, &c.path);
                Reading { name: c.name.clone(), value: value.clone().unwrap_or_default(), unit: c.unit.clone(), link: c.link.clone(), at, ok: value.is_some() }
            })
            .collect();
        link.send(Msg::Readings(readings));
    });
}
