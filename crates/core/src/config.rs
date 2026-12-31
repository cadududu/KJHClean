//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use crate::keys::Keys;
use crate::themes::Skin;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(
    /// `Auto`: the one of Windows.
    Language { Auto, Portuguese, English, Spanish, French, Japanese, Simplified, Traditional, Russian }
);
choice!(Edge { Bottom, Top, Left, Right });
impl Edge {
    /// Down one side of the screen, with the islands on top of each other.
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// The part of a place that runs along the bar.
    pub fn along(self, x: f32, y: f32) -> f32 {
        if self.upright() {
            y
        } else {
            x
        }
    }
}
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Where a notification comes up: by the clock, wherever that is, or always in the same part of the screen.
    Perch { Clock, TopLeft, Top, TopRight, BottomLeft, Bottom, BottomRight }
);
impl Perch {
    /// Its column, from 0 to 2, and whether it is in the upper row.
    pub fn cell(self) -> Option<(u8, bool)> {
        Some(match self {
            Perch::Clock => return None,
            Perch::TopLeft => (0, true),
            Perch::Top => (1, true),
            Perch::TopRight => (2, true),
            Perch::BottomLeft => (0, false),
            Perch::Bottom => (1, false),
            Perch::BottomRight => (2, false),
        })
    }
}
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// What the rings of the computer say.
    Gauges { Load, Heat }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What is behind the words. `Flat` is live too, without edge or shadow, and `Clear` lets everything through
    /// as it is. `Liquid` is clear with an edge that bends the wallpaper. These are for the bar: panels keep the blur, or nobody could read them.
    Glass { Live, Wallpaper, Solid, Flat, Clear, Liquid }
);
choice!(
    /// How much shadow the glass throws.
    Shadow { Soft, Off, Strong }
);
choice!(
    /// How much air there is between islands and between apps.
    Spacing { Normal, Compact, Wide }
);
choice!(
    /// How an app on the bar shows that it is open, in front, or has several windows. `Grow`: a line that is longer
    /// for the one in front. `Off`: only when it asks for attention.
    Mark { Grow, Dot, Short, Ground, Off }
);
choice!(
    /// What the islands lie on: each on its own glass, all on one piece of it, nothing at all,
    /// one from one end of the screen to the other, like the taskbar of Windows, or a shade with a
    /// glowing line along the edge that fills up while a timer runs.
    Style { Islands, Strip, Bare, Classic, Line }
);
choice!(
    /// How the first page of Quick settings is drawn: in thin lines, with the tiles it had up to 0.5.38,
    /// with wide blocks that fill up, or with big round shapes.
    QuickLook { Lines, Before, Blocks, Shapes }
);
choice!(
    /// What dances to the music in the pill.
    Dance { Bars, Thin, Curve, Dots }
);
choice!(
    /// What counts as playing. `Music`: no films or videos of the browser.
    Players { Music, Spotify, All }
);
choice!(
    /// The corners of all glass.
    Corners { Round, Soft, Sharp }
);
choice!(
    /// Where along the edge of the screen the islands gather. `Dock`: the apps stay in the middle, however much there is
    /// on either side of them.
    Along { Middle, Left, Right, Dock }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(
    /// How much the icons grow under the pointer.
    Growth { Normal, Soft, Strong }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Growth {
    pub fn factor(self) -> f32 {
        match self {
            Growth::Soft => 1.2,
            Growth::Normal => 1.4,
            Growth::Strong => 1.6,
        }
    }
}

impl Corners {
    /// The radius of what would be this round, on the bar.
    pub fn bar(self, q: f32) -> f32 {
        match self {
            Corners::Round => q,
            Corners::Soft => q.min(12.0),
            Corners::Sharp => q.min(3.0),
        }
    }
    /// The same for panels, which are larger.
    pub fn panel(self, q: f32) -> f32 {
        match self {
            Corners::Round => q,
            Corners::Soft => (q * 0.6).round(),
            Corners::Sharp => q.min(4.0),
        }
    }
}

impl Spacing {
    /// This many steps wider, or narrower.
    pub fn step(self, by: i32) -> Spacing {
        const ALL: [Spacing; 3] = [Spacing::Compact, Spacing::Normal, Spacing::Wide];
        let at = ALL.iter().position(|s| *s == self).unwrap_or(1) as i32;
        ALL[(at + by).clamp(0, 2) as usize]
    }
    /// Between two islands.
    pub fn gap(self) -> f32 {
        match self {
            Spacing::Compact => 6.0,
            Spacing::Normal => 10.0,
            Spacing::Wide => 16.0,
        }
    }
    /// The place one app takes.
    pub fn slot(self) -> f32 {
        match self {
            Spacing::Compact => 38.0,
            Spacing::Normal => 42.0,
            Spacing::Wide => 48.0,
        }
    }
}
choice!(
    /// Places whose time can be shown.
    City { Lisbon, London, Paris, NewYork, LosAngeles, BuenosAires, SaoPaulo, Dubai, Delhi, Beijing, Tokyo, Sydney }
);
impl City {
    /// The name, to be translated, and what Windows calls the time there.
    pub fn zone(self) -> (&'static str, &'static str) {
        match self {
            City::Lisbon => ("Lisbon", "GMT Standard Time"),
            City::London => ("London", "GMT Standard Time"),
            City::Paris => ("Paris", "Romance Standard Time"),
            City::NewYork => ("New York", "Eastern Standard Time"),
            City::LosAngeles => ("Los Angeles", "Pacific Standard Time"),
            City::BuenosAires => ("Buenos Aires", "Argentina Standard Time"),
            City::SaoPaulo => ("São Paulo", "E. South America Standard Time"),
            City::Dubai => ("Dubai", "Arabian Standard Time"),
            City::Delhi => ("New Delhi", "India Standard Time"),
            City::Beijing => ("Beijing", "China Standard Time"),
            City::Tokyo => ("Tokyo", "Tokyo Standard Time"),
            City::Sydney => ("Sydney", "AUS Eastern Standard Time"),
        }
    }
}
impl Along {
    /// The share of the free room that is left of the islands.
    pub fn share(self) -> f32 {
        match self {
            Along::Left => 0.0,
            Along::Middle | Along::Dock => 0.5,
            Along::Right => 1.0,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

/// How long an island stays when there is not enough room for all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rank {
    Essential,
    #[default]
    Normal,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Custom,
    /// Icons of programs in the background, with their own menus.
    Tray,
    Agenda,
    Todo,
    Timer,
    Clocks,
    Battery,
    Volume,
    Weather,
    /// The call in Discord and the like, while there is one.
    Call,
    /// Only there while something is coming down.
    Downloads,
    /// How warm the graphics card and the disks are.
    Temperature,
    /// The batteries of headphones, mice and keyboards.
    Devices,
    /// Processor, graphics card, memory and disk, side by side as rings.
    Rings,
    /// The newest messages of the inbox.
    Mail,
    /// The safe for passwords.
    Safe,
}

impl Island {
    /// Is there a time when it has nothing to show, that is known without looking for it?
    pub fn timely(self) -> bool {
        matches!(self, Island::Timer | Island::Todo | Island::Mail | Island::Agenda | Island::Devices | Island::Safe)
    }
    /// How many times it can be pulled smaller by its edge. The pill and the apps have a width of their own.
    pub fn steps(self) -> u8 {
        match self {
            Island::Pill | Island::Apps | Island::Tray | Island::Wallpaper | Island::Safe => 0,
            Island::Status | Island::Memory | Island::Disk => 2,
            _ => 1,
        }
    }
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Tray,
        Island::Agenda,
        Island::Todo,
        Island::Timer,
        Island::Clocks,
        Island::Call,
        Island::Volume,
        Island::Weather,
        Island::Battery,
        Island::Devices,
        Island::Temperature,
        Island::Rings,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Downloads,
        Island::Mail,
        Island::Safe,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Ai,
        Island::Github,
        Island::Custom,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
    /// Whether it can leave the row of the others and stand somewhere else on the screen.
    pub fn floats(self) -> bool {
        !matches!(self, Island::Pill | Island::Apps)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub hub: HubCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub keys: Keys,
    pub feeds: Feeds,
    pub ai: Ai,
    /// User-defined JSON metric widgets; empty means no fetching at all.
    pub widgets: Vec<WidgetCfg>,
    /// Themes the user saved or got from somebody.
    pub themes: Vec<Skin>,
}

/// What happens when there is a newer version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Updates {
    #[default]
    Install,
    Tell,
    /// Nobody even asks.
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Language,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    /// The clock on the bar and in Home counts them.
    pub seconds: bool,
    pub week_starts_monday: bool,
    pub updates: Updates,
    /// Windows starts with this bar, without showing its own first.
    pub clean_start: bool,
    pub welcomed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// As little work as possible: no motion, blur or shadows, whatever else is chosen here.
    pub light: bool,
    pub theme: Theme,
    pub glass: Glass,
    /// A light in the glass that follows the pointer. Only for those who ask for it.
    pub shine: bool,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    /// The colour of the glass, `#rrggbb`; empty takes a hint of the accent.
    pub ground: String,
    pub shadow: Shadow,
    pub corners: Corners,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub album_colour: bool,
}

/// Apps that share one place on the bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    /// `folder:` and a number, so that it cannot be mistaken for an app.
    pub id: String,
    pub name: String,
    pub apps: Vec<String>,
}

/// Where an island is that was taken off the row.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Afloat {
    /// Its middle, as shares of the screen, so that it is still there on a larger or smaller one.
    pub x: f32,
    pub y: f32,
    /// How large it is; 1 is as on the bar.
    pub zoom: f32,
    /// It stands in line with others at the edge across from the bar, and only `x` counts.
    pub across: bool,
}
impl Default for Afloat {
    fn default() -> Self {
        Self { x: 0.5, y: 0.5, zoom: 1.0, across: false }
    }
}

/// An island that has a place of its own along the bar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// How much of the free room of the bar is before it, so that it stays at an end and in the middle on any screen.
    pub at: f32,
    /// How large it is; 1 is as the others.
    pub zoom: f32,
}
impl Default for Spot {
    fn default() -> Self {
        Self { at: 0.5, zoom: 1.0 }
    }
}
/// On the bar there is less room to grow than on the screen.
pub const SPOT_ZOOM: (f32, f32) = (0.7, 1.6);

/// When the quick settings offer the brightness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Light {
    /// Only for the panel of a laptop, where it always works.
    #[default]
    Laptop,
    Always,
    Never,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub along: Along,
    pub style: Style,
    /// How high the pill is, and with it the whole bar.
    pub thick: f32,
    /// Between the bar and the edge of the screen. The styles that belong to the edge have their own.
    pub air: f32,
    pub spacing: Spacing,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// The islands on the screens that are not the main one. `None`: the same as there.
    pub others: Option<Vec<Island>>,
    /// Stay on top of videos and whatever else is full screen.
    pub over_full: bool,
    /// The end of the bar shows the desktop.
    pub corner: bool,
    /// The language of the keyboard, where there is more than one.
    pub typing: bool,
    pub brightness: Light,
    /// How wide the pill is with a song or a greeting on it; 0 follows what it says.
    pub pill_width: f32,
    /// Seconds the pointer rests on the song until the pill offers to pause and skip it; 0: never.
    pub music_keys: u64,
    pub rings: Gauges,
    /// How many steps the other islands were pulled smaller.
    pub small: BTreeMap<Island, u8>,
    /// Who makes room first when the bar is full. Those that are not in it are as important as any other.
    pub ranks: BTreeMap<Island, Rank>,
    /// Those that are only there while they have something to show.
    pub timely: Vec<Island>,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub magnify: bool,
    pub growth: Growth,
    /// How soon they have grown.
    pub magnify_speed: MotionSpeed,
    /// How large the pictures of the apps are.
    pub picture: Size,
    /// Between two apps; `None`: as between the islands.
    pub app_spacing: Option<Spacing>,
    pub mark: Mark,
    /// A folder shows its apps next to itself, and not in a panel.
    pub unfold: bool,
    /// The icons are mirrored under themselves, on a bar that lies.
    pub reflect: bool,
    /// The microphone on the island of the call mutes TeamSpeak itself, and not only for Windows.
    pub teamspeak: bool,
    /// Nothing on the bar is moved, made larger or put together by dragging.
    pub locked: bool,
    /// Islands can be left anywhere on the screen, and be made larger there.
    pub free: bool,
    /// Those that were. They count only while `free` is on.
    pub afloat: BTreeMap<Island, Afloat>,
    /// Every island can be left at any point along the bar, away from the others.
    pub apart: bool,
    /// Those that were. They count only while `apart` is on.
    pub spots: BTreeMap<Island, Spot>,
    /// Islands on one piece of glass, two by two. They count only while the two are next to each other.
    pub joins: Vec<(Island, Island)>,
    /// The wheel over an app changes how loud that app is.
    pub wheel: bool,
    pub labels: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Programs whose icons in the background stay out of sight, by the name of their file: `name.exe`.
    pub hidden_tray: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    pub folders: Vec<Folder>,
    /// Those among the pins in Start.
    pub start_folders: Vec<Folder>,
    /// The world clock.
    pub clocks: Vec<City>,
    /// What single screens do in their own way, also while they are unplugged.
    pub screens: BTreeMap<String, Own>,
}
/// `None`: like all the others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub hide: Option<Hide>,
    pub reserve_space: Option<bool>,
    pub edge: Option<Edge>,
    pub along: Option<Along>,
    pub thick: Option<f32>,
    pub size: Option<Size>,
    pub row: Option<Row>,
}
/// The islands of a single screen, and where they are.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub islands: Vec<Island>,
    pub joins: Vec<(Island, Island)>,
    pub afloat: BTreeMap<Island, Afloat>,
    pub spots: BTreeMap<Island, Spot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    /// The timer stands next to Quick settings even while none is running.
    pub joined_timer: bool,
    pub quick: QuickLook,
    /// The cover fills that whole card, behind the words and the buttons.
    pub backdrop: bool,
    /// And moves there, slowly.
    pub drift: bool,
    pub dance: Dance,
    pub playing: Players,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    /// Fetch synced lyrics from LRCLIB for the playing song. Off by default:
    /// it is the one media feature that sends a song title off the PC.
    pub lyrics: bool,
    /// The pill has two lines of them, and not the name of the song.
    pub words: bool,
    pub focus_minutes: i64,
}

choice!(
    /// How much of the weather its island tells.
    Detailed { Simple, Full, Own }
);
choice!(
    /// What can stand next to the temperature.
    Part { Town, Sky, Feels, Range, Rain, Wind, Humidity }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub detail: Detailed,
    /// With `Detailed::Own`.
    pub parts: Vec<Part>,
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
}

choice!(
    /// What Start can show side by side.
    Block { Pinned, Calendar, Music, Todo, Recent, Mixer, Notes, Places }
);
/// A block and how many columns and rows it takes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub block: Block,
    pub w: usize,
    pub h: usize,
}
/// Start in blocks. Off by default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HubCfg {
    pub on: bool,
    pub tiles: Vec<Tile>,
}
impl Default for HubCfg {
    fn default() -> Self {
        HubCfg { on: false, tiles: crate::hub::Model::Usual.tiles() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// Others see the screen: nothing personal is shown.
    pub presenting: bool,
    pub codes: bool,
    pub seconds: u32,
    pub perch: Perch,
    /// Light behind one that has just come.
    pub glow: bool,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// Say who wrote when an e-mail comes in.
    pub mail: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    /// The Windows key opens our Start menu during a game too. Otherwise the keyboard is let go of entirely.
    pub win_key: bool,
    /// Programs that are games, whatever they look like, and those that never are.
    pub exes: Vec<String>,
    pub not: Vec<String>,
    /// The bar stays on the screens the game is not on.
    pub elsewhere: bool,
}
impl Games {
    /// What the user said about a program; `None`: nothing.
    pub fn says(&self, exe: &str) -> Option<bool> {
        let exe = exe.to_lowercase();
        let has = |v: &[String]| v.iter().any(|e| !e.is_empty() && exe.ends_with(&e.to_lowercase()));
        if has(&self.not) {
            Some(false)
        } else {
            has(&self.exes).then_some(true)
        }
    }
    /// The same for a program by its path or its name.
    pub fn say(&mut self, exe: &str, game: Option<bool>) {
        let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
        // What was written by hand may be a longer path.
        let other = |e: &String| !e.is_empty() && !e.to_lowercase().ends_with(&name) && !name.ends_with(&e.to_lowercase());
        self.exes.retain(other);
        self.not.retain(other);
        match game {
            _ if name.is_empty() => {}
            Some(true) => self.exes.push(name),
            Some(false) => self.not.push(name),
            None => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Days until something copied is forgotten; 0 is never. Pinned things stay.
    pub clipboard_days: u32,
}

/// One custom metric widget: a JSON file or HTTPS address plus a dotted
/// path into it, e.g. `sales.today`. No headers are supported on purpose, so
/// no other service's key is ever stored in this file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetCfg {
    pub name: String,
    /// Local JSON file path or an `https://` address.
    pub source: String,
    /// Dotted path, with numbers for arrays: `data.0.value`.
    pub path: String,
    pub unit: String,
    /// Optional `https://` page a click opens.
    pub link: String,
    /// Never below five minutes; see `Config::repair`.
    pub refresh_minutes: u32,
}
impl Default for WidgetCfg {
    fn default() -> Self {
        Self { name: String::new(), source: String::new(), path: String::new(), unit: String::new(), link: String::new(), refresh_minutes: 15 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            seconds: false,
            week_starts_monday: true,
            updates: Updates::Install,
            clean_start: false,
            welcomed: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            light: false,
            theme: Theme::Auto,
            glass: Glass::Live,
            shine: false,
            tint: 0.62,
            accent: String::new(),
            ground: String::new(),
            shadow: Shadow::Soft,
            corners: Corners::Round,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            along: Along::Middle,
            style: Style::Islands,
            thick: THICK.1,
            air: AIR.1,
            spacing: Spacing::Normal,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Tray],
            all_screens: true,
            others: None,
            over_full: false,
            corner: true,
            typing: true,
            brightness: Light::Laptop,
            pill_width: 0.0,
            music_keys: 2,
            rings: Gauges::Load,
            small: BTreeMap::new(),
            ranks: BTreeMap::new(),
            timely: vec![],
            hide: Hide::Never,
            reserve_space: true,
            magnify: true,
            growth: Growth::Normal,
            magnify_speed: MotionSpeed::Normal,
            picture: Size::Normal,
            app_spacing: None,
            mark: Mark::Grow,
            unfold: false,
            reflect: false,
            teamspeak: false,
            locked: false,
            free: false,
            afloat: BTreeMap::new(),
            apart: false,
            spots: BTreeMap::new(),
            joins: vec![],
            wheel: false,
            labels: true,
            pins: None,
            hidden_apps: vec![],
            hidden_tray: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            folders: vec![],
            start_folders: vec![],
            clocks: vec![City::Lisbon, City::NewYork],
            screens: BTreeMap::new(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            joined_timer: false,
            quick: QuickLook::Lines,
            backdrop: false,
            drift: false,
            dance: Dance::Bars,
            playing: Players::Music,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            lyrics: false,
            words: false,
            focus_minutes: 25,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { detail: Detailed::Simple, parts: vec![Part::Range, Part::Rain], town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, presenting: false, codes: true, seconds: 6, perch: Perch::Clock, glow: false, agents: Agents::Off, shots: true, mail: false, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, win_key: true, exes: vec![], not: vec![], elsewhere: false }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, clipboard_days: 7 }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: false, codex: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
/// The narrowest and the widest the pill can be made.
pub const PILL: (f32, f32) = (170.0, 640.0);
/// The thinnest the bar can be, how it comes, and the thickest.
/// How far the bar can be from the edge of the screen: from, usually, to.
pub const AIR: (f32, f32, f32) = (0.0, 8.0, 32.0);
pub const THICK: (f32, f32, f32) = (40.0, 46.0, 64.0);
/// How small and how large an island can be made away from the bar.
pub const ZOOM: (f32, f32) = (0.7, 3.0);
/// What the ids of folders start with.
pub const FOLDER: &str = "folder:";
/// And the same for those in Start, which are other ones.
pub const START_FOLDER: &str = "start-folder:";

/// Put an app into the folder `onto`, or the one `onto` is in, or into a new one together with it.
fn group(all: &mut Vec<Folder>, prefix: &str, app: &str, onto: &str, name: &str) {
    if app == onto || app.starts_with(prefix) {
        return;
    }
    ungroup(all, app);
    if let Some(f) = all.iter_mut().find(|f| f.id == onto || f.apps.iter().any(|a| a == onto)) {
        f.apps.push(app.into());
    } else if !onto.starts_with(prefix) {
        let n = (1..).find(|n| !all.iter().any(|f| f.id == format!("{prefix}{n}"))).unwrap_or(1);
        all.push(Folder { id: format!("{prefix}{n}"), name: name.into(), apps: vec![onto.into(), app.into()] });
    }
}
fn ungroup(all: &mut [Folder], app: &str) {
    all.iter_mut().for_each(|f| f.apps.retain(|a| a != app));
}
/// An app is in one folder at most, and a folder with a single app is just that app.
fn tidy(all: &mut Vec<Folder>, prefix: &str) {
    let (mut apps, mut ids) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    all.retain_mut(|f| {
        f.name = f.name.trim().chars().take(40).collect();
        f.apps.retain(|a| !a.starts_with(prefix) && !apps.contains(a));
        let good = f.id.starts_with(prefix) && f.apps.len() > 1 && ids.insert(f.id.clone());
        if good {
            f.apps.retain(|a| apps.insert(a.clone()));
        }
        good && f.apps.len() > 1
    });
}

impl Bar {
    pub fn hide_on(&self, screen: &str) -> Hide {
        self.screens.get(screen).and_then(|s| s.hide).unwrap_or(self.hide)
    }
    pub fn reserve_on(&self, screen: &str) -> bool {
        self.screens.get(screen).and_then(|s| s.reserve_space).unwrap_or(self.reserve_space)
    }
    /// How far apart the apps are.
    pub fn between_apps(&self) -> Spacing {
        self.app_spacing.unwrap_or(self.spacing)
    }
    /// Let a screen have settings of its own, which are the same at first, or take them away.
    pub fn own(&mut self, screen: &str, on: bool) {
        if on {
            let b = self.on(screen);
            let own = Own { hide: Some(b.hide), reserve_space: Some(b.reserve_space), edge: Some(b.edge), along: Some(b.along), thick: Some(b.thick), ..Default::default() };
            self.screens.insert(screen.into(), own);
        } else {
            self.screens.remove(screen);
        }
    }
    /// Do on every screen what is done on this one.
    pub fn spread(&mut self, screen: &str) {
        *self = self.on(screen);
        self.screens.clear();
    }
    /// The bar as it is on that screen.
    pub fn on(&self, screen: &str) -> Bar {
        let mut b = self.clone();
        if let Some(o) = self.screens.get(screen) {
            b.hide = o.hide.unwrap_or(b.hide);
            b.reserve_space = o.reserve_space.unwrap_or(b.reserve_space);
            b.edge = o.edge.unwrap_or(b.edge);
            b.along = o.along.unwrap_or(b.along);
            b.thick = o.thick.unwrap_or(b.thick);
            if let Some(r) = o.row.clone() {
                b.stand(r);
            }
        }
        b
    }
    fn stand(&mut self, r: Row) {
        (self.order, self.others, self.joins, self.afloat, self.spots) = (r.islands, None, r.joins, r.afloat, r.spots);
    }
    /// Let a screen that has its own settings have its own islands too, which are the same at first, or take them away.
    pub fn own_row(&mut self, screen: &str, other: bool, on: bool) {
        let b = self.on(screen);
        let row = on.then(|| Row { islands: b.islands(other).to_vec(), joins: b.joins, afloat: b.afloat, spots: b.spots });
        self.screens.entry(screen.into()).or_default().row = row;
    }
    /// Change the islands as they are on that screen: only there if it has its own, and otherwise wherever they are the same.
    pub fn change(&mut self, screen: &str, f: impl FnOnce(&mut Bar)) {
        let Some(row) = self.screens.get(screen).and_then(|s| s.row.clone()) else { return f(self) };
        let mut b = self.clone();
        b.stand(row);
        f(&mut b);
        let row = Row { islands: b.order, joins: b.joins, afloat: b.afloat, spots: b.spots };
        (b.order, b.others, b.joins, b.afloat, b.spots) = (self.order.clone(), self.others.clone(), self.joins.clone(), self.afloat.clone(), self.spots.clone());
        b.screens.entry(screen.into()).or_default().row = Some(row);
        *self = b;
    }
    pub fn edge_on(&self, screen: &str) -> Edge {
        self.screens.get(screen).and_then(|s| s.edge).unwrap_or(self.edge)
    }
    /// Move the bar to another side of the screen: of this one alone if it has settings of its own.
    pub fn move_to(&mut self, screen: &str, edge: Edge) {
        match self.screens.get_mut(screen) {
            Some(own) => own.edge = Some(edge),
            None => self.edge = edge,
        }
    }
    /// Whether an island can be taken off the bar, of the main screen or of the others.
    pub fn loose(&self, i: Island, other: bool) -> bool {
        !i.fixed() || other && i == Island::Apps
    }
    /// Where it is, if it is not in the row with the others.
    pub fn afloat(&self, i: Island) -> Option<Afloat> {
        self.afloat.get(&i).copied().filter(|_| self.free && i.floats())
    }
    /// Whether it stands in the second row, at the edge across from the bar. A bar at the side has none.
    pub fn across(&self, i: Island) -> bool {
        !self.edge.upright() && self.afloat(i).is_some_and(|a| a.across)
    }
    /// Its own place along the bar, if it has one.
    pub fn spot(&self, i: Island) -> Option<Spot> {
        self.spots.get(&i).copied().filter(|_| self.apart)
    }
    pub fn joined(&self, a: Island, b: Island) -> bool {
        !self.apart && self.joins.iter().any(|j| *j == (a, b) || *j == (b, a))
    }
    /// Put an island on the glass of another one, on the side of it where it is.
    pub fn join(&mut self, i: Island, onto: Island, other: bool) {
        if i == onto {
            return;
        }
        self.part(i);
        let v = self.islands_mut(other);
        let (Some(from), Some(to)) = (v.iter().position(|x| *x == i), v.iter().position(|x| *x == onto)) else { return };
        v.remove(from);
        // Next to it, whatever is not to be seen just now between them.
        let at = if from < to { to - 1 } else { to + 1 };
        v.insert(at, i);
        // Between two that are joined it is joined with both.
        let beyond = if from < to { at.checked_sub(1) } else { Some(at + 1) }.and_then(|k| v.get(k).copied());
        if let Some(b) = beyond.filter(|b| self.joined(*b, onto)) {
            self.joins.retain(|j| *j != (b, onto) && *j != (onto, b));
            self.joins.push((i, b));
        }
        self.joins.push((i, onto));
    }
    /// Join two that are next to each other, and leave everything else as it is.
    pub fn beside(&mut self, a: Island, b: Island) {
        if a != b && !self.joined(a, b) {
            self.joins.push((a, b));
        }
    }
    /// Take an island off the glass it shares. Those on both sides of it stay together.
    pub fn part(&mut self, i: Island) {
        let with: Vec<Island> = self.joins.iter().filter_map(|j| if j.0 == i { Some(j.1) } else { (j.1 == i).then_some(j.0) }).collect();
        self.joins.retain(|j| j.0 != i && j.1 != i);
        if let [a, b] = with[..] {
            self.joins.push((a, b));
        }
    }
    pub fn rank(&self, i: Island) -> Rank {
        self.ranks.get(&i).copied().unwrap_or_default()
    }
    pub fn small(&self, i: Island) -> u8 {
        self.small.get(&i).copied().unwrap_or(0).min(i.steps())
    }
    /// Put an app where another one is: into its folder, or into a new one with it. `onto` may be a folder itself.
    pub fn group(&mut self, app: &str, onto: &str, name: &str) {
        group(&mut self.folders, FOLDER, app, onto, name);
    }
    pub fn ungroup(&mut self, app: &str) {
        ungroup(&mut self.folders, app);
    }
    pub fn start_group(&mut self, app: &str, onto: &str, name: &str) {
        group(&mut self.start_folders, START_FOLDER, app, onto, name);
    }
    pub fn start_ungroup(&mut self, app: &str) {
        ungroup(&mut self.start_folders, app);
    }
    /// The islands of the main screen, or of the `other` ones.
    pub fn islands(&self, other: bool) -> &[Island] {
        self.others.as_deref().filter(|_| other).unwrap_or(&self.order)
    }
    pub fn islands_mut(&mut self, other: bool) -> &mut Vec<Island> {
        match &mut self.others {
            Some(v) if other => v,
            _ => &mut self.order,
        }
    }
    /// Whether an island is on any screen.
    pub fn has(&self, i: Island) -> bool {
        self.order.contains(&i) || self.all_screens && self.islands(true).contains(&i)
    }
}
/// Drop the keys that do not parse, keep the rest.
pub(crate) fn lenient<T: for<'a> Deserialize<'a> + Default>(v: &toml::Value) -> T {
    if let Ok(x) = v.clone().try_into() {
        return x;
    }
    let mut good = toml::Table::new();
    for (key, val) in v.as_table().into_iter().flatten() {
        let mut one = toml::Table::new();
        one.insert(key.clone(), val.clone());
        if toml::Value::Table(one).try_into::<T>().is_ok() {
            good.insert(key.clone(), val.clone());
        }
    }
    toml::Value::Table(good).try_into().unwrap_or_default()
}

/// The islands of a screen that is not the main one. It may do without the apps, but panels grow out of the other two.
fn complete(v: &mut Vec<Island>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|i| seen.insert(*i));
    for (must, at) in [(Island::Pill, v.len() / 2), (Island::Status, 0)] {
        if !v.contains(&must) {
            v.insert(at.min(v.len()), must);
        }
    }
}
fn placed(afloat: &mut BTreeMap<Island, Afloat>, spots: &mut BTreeMap<Island, Spot>, joins: &mut Vec<(Island, Island)>) {
    afloat.retain(|i, a| i.floats() && [a.x, a.y, a.zoom].iter().all(|v| v.is_finite()));
    for a in afloat.values_mut() {
        *a = Afloat { x: a.x.clamp(0.0, 1.0), y: a.y.clamp(0.0, 1.0), zoom: a.zoom.clamp(ZOOM.0, ZOOM.1), ..*a };
    }
    spots.retain(|_, s| s.at.is_finite() && s.zoom.is_finite());
    for (i, s) in spots {
        *s = Spot { at: s.at.clamp(0.0, 1.0), zoom: if i.fixed() { 1.0 } else { s.zoom.clamp(SPOT_ZOOM.0, SPOT_ZOOM.1) } };
    }
    let mut pairs = std::collections::HashSet::new();
    joins.retain(|(a, b)| a != b && pairs.insert((*a.min(b), *a.max(b))));
}

impl Config {
    /// How large everything is on that screen.
    pub fn size_on(&self, screen: &str) -> Size {
        self.bar.screens.get(screen).and_then(|s| s.size).unwrap_or(self.general.size)
    }
    /// Do on every screen what is done on this one.
    pub fn spread(&mut self, screen: &str) {
        self.general.size = self.size_on(screen);
        self.bar.spread(screen);
    }
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default>(t: &toml::Table, k: &str) -> T {
            t.get(k).map(lenient).unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            hub: section(&t, "hub"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            keys: section(&t, "keys"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            // One bad entry must not take the others with it.
            widgets: t.get("widgets").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|w| w.clone().try_into().ok()).collect(),
            themes: t.get("themes").and_then(|v| v.as_array()).into_iter().flatten().filter(|v| v.is_table()).map(lenient).collect(),
        };
        // Until 0.5.46 new notifications could also be left out one by one.
        if t.get("alerts").and_then(|a| a.get("in_pill")).and_then(|v| v.as_bool()) == Some(false) {
            c.alerts.do_not_disturb = true;
        }
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        self.keys.repair();
        self.themes.truncate(crate::themes::MOST);
        self.themes.iter_mut().for_each(Skin::repair);
        self.themes.retain(|t| !t.name.is_empty());
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        if let Some(v) = &mut self.bar.others {
            complete(v);
        }
        for s in self.bar.screens.values_mut() {
            s.thick = s.thick.filter(|t| t.is_finite()).map(|t| t.round().clamp(THICK.0, THICK.2));
            if let Some(r) = &mut s.row {
                complete(&mut r.islands);
                placed(&mut r.afloat, &mut r.spots, &mut r.joins);
            }
        }
        self.bar.screens.retain(|k, s| !k.is_empty() && *s != Own::default());
        let w = self.bar.pill_width;
        self.bar.pill_width = if w.is_finite() && w > 0.0 { w.clamp(PILL.0, PILL.1) } else { 0.0 };
        placed(&mut self.bar.afloat, &mut self.bar.spots, &mut self.bar.joins);
        let t = self.bar.thick;
        self.bar.thick = if t.is_finite() { t.round().clamp(THICK.0, THICK.2) } else { THICK.1 };
        let a = self.bar.air;
        self.bar.air = if a.is_finite() { a.round().clamp(AIR.0, AIR.2) } else { AIR.1 };
        tidy(&mut self.bar.folders, FOLDER);
        tidy(&mut self.bar.start_folders, START_FOLDER);
        crate::hub::tidy(&mut self.hub.tiles);
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        if !self.look.accent.is_empty() && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        if !self.look.ground.is_empty() && Color::parse(&self.look.ground).is_none() {
            self.look.ground.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        // Bounded on purpose: at most a dozen tiny readings, refreshed rarely.
        self.widgets.truncate(12);
        for w in &mut self.widgets {
            w.name = w.name.trim().chars().take(40).collect();
            w.source = w.source.trim().chars().take(500).collect();
            w.path = w.path.trim().chars().take(200).collect();
            w.unit = w.unit.trim().chars().take(12).collect();
            w.link = if w.link.trim().starts_with("https://") { w.link.trim().chars().take(500).collect() } else { String::new() };
            w.refresh_minutes = w.refresh_minutes.clamp(5, 1440);
        }
        self.widgets.retain(|w| !w.name.is_empty() && !w.source.is_empty());
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            crate::store::put_aside(path, "broken.toml", false);
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_said_about_a_program_goes_before_everything() {
        let mut g = Games::default();
        let exe = r"D:\Jogos\Foo\Foo.exe";
        assert_eq!(g.says(exe), None);
        g.say(exe, Some(true));
        assert_eq!((g.says(exe), g.exes.len()), (Some(true), 1));
        g.say("foo.exe", Some(false));
        assert_eq!((g.says(exe), g.exes.len(), g.not.len()), (Some(false), 0, 1));
        g.say(exe, None);
        assert_eq!(g.says(exe), None);
        g.say("", Some(true));
        assert!(g.exes.is_empty() && g.says("").is_none());
    }
    #[test]
    fn a_screen_can_have_its_own_islands() {
        let mut c = Config::default();
        c.bar.free = true;
        c.bar.others = Some(vec![Island::Status, Island::Pill, Island::Clocks]);
        let base = c.bar.clone();
        c.bar.own("two", true);
        c.bar.own_row("two", true, true);
        assert_eq!(c.bar.on("two").islands(true), base.islands(true));
        // What is changed there stays there, and what all of them share goes to all.
        c.bar.change("two", |b| {
            b.islands_mut(true).push(Island::Memory);
            b.afloat.insert(Island::Memory, Afloat { zoom: 99.0, across: true, ..Default::default() });
            b.beside(Island::Status, Island::Pill);
            b.pill_width = 300.0;
        });
        c.repair();
        let two = c.bar.on("two");
        assert!(two.has(Island::Memory) && two.across(Island::Memory) && two.joined(Island::Status, Island::Pill));
        assert_eq!(two.afloat(Island::Memory).unwrap().zoom, ZOOM.1);
        assert_eq!((&c.bar.order, &c.bar.others, &c.bar.afloat, &c.bar.joins), (&base.order, &base.others, &base.afloat, &base.joins));
        assert_eq!(c.bar.pill_width, 300.0);
        let back = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!(back.bar, c.bar);
        // One without its own changes the islands of all.
        c.bar.change("one", |b| b.order.push(Island::Cpu));
        assert!(c.bar.on("one").order.contains(&Island::Cpu) && !c.bar.on("two").order.contains(&Island::Cpu));
        c.bar.screens.get_mut("two").unwrap().size = Some(Size::Large);
        assert_eq!((c.size_on("two"), c.size_on("one")), (Size::Large, Size::Normal));
        let mut all = c.clone();
        all.spread("two");
        all.repair();
        assert!(all.general.size == Size::Large && all.bar.screens.is_empty() && all.bar.across(Island::Memory));
        // The apps are always on the main one.
        assert!(all.bar.order.contains(&Island::Apps));
        c.bar.own_row("two", true, false);
        assert_eq!(c.bar.on("two").islands(true), base.islands(true));
    }
    #[test]
    fn a_screen_can_do_it_its_own_way() {
        let (one, two) = ("GSM5B09#5&1a2b&0&UID4353", r"\\.\DISPLAY2");
        let mut c = Config::default();
        c.bar.own(one, true);
        // The same as before, until something else is chosen for it.
        assert_eq!((c.bar.hide_on(one), c.bar.reserve_on(one)), (Hide::Never, true));
        c.bar.own(two, true);
        c.bar.screens.get_mut(two).unwrap().hide = Some(Hide::Always);
        c.bar.hide = Hide::Covered;
        assert_eq!([one, two, "new"].map(|k| c.bar.hide_on(k)), [Hide::Never, Hide::Always, Hide::Covered]);
        let back = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!(back.bar, c.bar);
        // Files from before know nothing about it, and what is broken in one does no harm.
        assert!(Config::parse("[bar]\nhide = \"covered\"\n").bar.screens.is_empty());
        assert!(Config::parse("[bar]\nthick = 50.0\n[bar.screens.a]\n").bar.screens.is_empty());
        // Dragging the bar away moves it on that screen alone, if it has its own settings.
        let mut d = c.clone();
        d.bar.move_to(one, Edge::Left);
        d.bar.screens.get_mut(two).unwrap().thick = Some(900.0);
        d.repair();
        assert_eq!([one, two, "new"].map(|k| d.bar.on(k).edge), [Edge::Left, Edge::Bottom, Edge::Bottom]);
        assert_eq!([one, two, "new"].map(|k| d.bar.on(k).thick), [THICK.1, THICK.2, THICK.1]);
        d.bar.move_to("new", Edge::Top);
        assert_eq!([one, "new"].map(|k| d.bar.edge_on(k)), [Edge::Left, Edge::Top]);
        c.bar.own(one, false);
        assert_eq!(c.bar.hide_on(one), Hide::Covered);
        c.bar.spread(two);
        assert_eq!((c.bar.hide, c.bar.screens.len()), (Hide::Always, 0));
    }
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        (c.bar.app_spacing, c.bar.mark, c.bar.air) = (Some(Spacing::Wide), Mark::Ground, 0.0);
        c.themes = crate::themes::ready();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    /// Whoever used an option that is gone keeps everything else.
    #[test]
    fn options_that_are_gone_do_no_harm() {
        let old = "[look]\nmarquee = false\ntint = 0.4\n[home]\njoined = false\nplayer = false\nmedia = false\ntimer = false\nstash = false\n[search]\nall_apps = false\nrecent = false\n[alerts]\ncards = false\nin_pill = false\nseconds = 10\n";
        let c = Config::parse(old);
        assert!(c.look.tint == 0.4 && !c.home.stash && c.home.todo && !c.search.recent && c.alerts.seconds == 10);
        // Nobody who wanted quiet is disturbed from now on.
        assert!(c.alerts.do_not_disturb && !Config::parse("[alerts]\nin_pill = true\ncards = false\n").alerts.do_not_disturb);
        // Until 0.5.54 the islands could go to both ends of the screen.
        let ends = Config::parse("[bar]\nalong = \"ends\"\nmagnify = false\norder = [\"status\", \"pill\", \"memory\", \"apps\"]\n").bar;
        assert!(ends.along == Along::Middle && !ends.magnify && ends.order == [Island::Status, Island::Pill, Island::Memory, Island::Apps]);
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(!["marquee", "joined =", "player", "all_apps", "cards", "in_pill"].iter().any(|k| text.contains(k)), "{text}");
        assert_eq!(Config::parse(&text), c);
    }
    /// They ask the hardware again and again, so nobody gets them unasked.
    #[test]
    fn sensors_are_off_until_asked_for() {
        for i in [Island::Temperature, Island::Devices, Island::Rings] {
            assert!(!Config::default().bar.has(i) && Island::ALL.contains(&i));
            let c = Config::parse(&format!("[bar]\norder = [{}]", serde_json::to_string(&i).unwrap()));
            assert!(c.bar.has(i), "{i:?}");
        }
    }
    #[test]
    fn islands_float_only_when_they_may() {
        let mut c = Config::parse("[bar]\norder = [\"disk\", \"memory\", \"cpu\", \"status\", \"pill\", \"apps\"]\njoins = [[\"disk\", \"memory\"], [\"memory\", \"disk\"], [\"cpu\", \"cpu\"]]\n");
        assert_eq!(c.bar.joins, [(Island::Disk, Island::Memory)]);
        // One that is let go between the two is joined with both, and when it leaves they are as before.
        c.bar.order = vec![Island::Disk, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps];
        c.bar.join(Island::Cpu, Island::Memory, false);
        assert!(c.bar.joined(Island::Disk, Island::Cpu) && c.bar.joined(Island::Cpu, Island::Memory) && c.bar.joins.len() == 2);
        c.bar.part(Island::Cpu);
        assert!(c.bar.joined(Island::Disk, Island::Memory) && c.bar.joins.len() == 1);
        // From afar it comes next to the other one.
        c.bar.join(Island::Apps, Island::Status, false);
        assert_eq!(c.bar.order, [Island::Disk, Island::Cpu, Island::Memory, Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).bar.joins, c.bar.joins);
        let mut c = Config::parse("[bar]\n[bar.afloat.memory]\nx = 2.0\ny = 0.25\nzoom = 99.0\n[bar.afloat.pill]\nx = 0.1\n");
        assert!(!c.bar.free, "as it comes");
        assert_eq!(c.bar.afloat(Island::Memory), None);
        c.bar.free = true;
        assert_eq!(c.bar.afloat(Island::Memory), Some(Afloat { x: 1.0, y: 0.25, zoom: ZOOM.1, across: false }));
        assert_eq!((c.bar.afloat(Island::Pill), c.bar.afloat(Island::Cpu)), (None, None));
        // The clock may go as well, and a second row is across from a bar that lies.
        c.bar.afloat.insert(Island::Status, Afloat { across: true, ..Default::default() });
        assert!(c.bar.across(Island::Status) && !c.bar.across(Island::Memory));
        c.bar.edge = Edge::Left;
        assert!(!c.bar.across(Island::Status) && c.bar.afloat(Island::Status).is_some());
        // Along the bar every island may have a place of its own, but only the widgets change their size there.
        let mut c = Config::parse("[bar]\n[bar.spots.memory]\nat = -2.0\nzoom = 9.0\n[bar.spots.pill]\nat = 0.1\nzoom = 1.5\n");
        assert!(!c.bar.apart && c.bar.spot(Island::Memory).is_none(), "as it comes");
        c.bar.apart = true;
        assert_eq!(c.bar.spot(Island::Memory), Some(Spot { at: 0.0, zoom: SPOT_ZOOM.1 }));
        assert_eq!(c.bar.spot(Island::Pill), Some(Spot { at: 0.1, zoom: 1.0 }));
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).bar, c.bar);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn apps_gather_in_folders() {
        let mut c = Config::default();
        c.bar.group("b", "a", "X");
        c.bar.group("c", "folder:1", "");
        c.bar.group("d", "b", "");
        c.repair();
        assert_eq!(c.bar.folders, [Folder { id: "folder:1".into(), name: "X".into(), apps: ["a", "b", "c", "d"].map(String::from).to_vec() }]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        // From one folder to a new one; what is left with a single app is no folder any more.
        c.bar.group("a", "e", "Y");
        assert_eq!((c.bar.folders.len(), c.bar.folders[1].id.as_str()), (2, "folder:2"));
        for a in ["b", "c"] {
            c.bar.ungroup(a);
        }
        c.repair();
        assert_eq!(c.bar.folders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Y"]);
        // By hand anything may be in the file.
        c.bar.folders.push(Folder { id: "folder:2".into(), name: "twice".into(), apps: vec!["x".into(), "y".into()] });
        c.bar.folders.push(Folder { id: "folder:3".into(), name: "taken".into(), apps: vec!["a".into(), "y".into(), "y".into()] });
        c.repair();
        assert_eq!(c.bar.folders.len(), 1);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        for (is, to) in [("99.0", 64.0), ("-1.0", 40.0), ("nan", 46.0), ("\"much\"", 46.0), ("50.4", 50.0)] {
            assert_eq!(Config::parse(&format!("[bar]\nthick = {is}\n")).bar.thick, to, "{is}");
        }
        let c = Config::parse("[bar]\nstyle = \"classic\"\n[look]\ncorners = \"round-ish\"\n");
        assert_eq!((c.bar.style, c.look.corners), (Style::Classic, Corners::Round));
    }
}
