//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Hide, Island};
use smooth_core::date::Date;
use smooth_core::downloads::Download;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::gadgets::{Charge, Gadget, Kind};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::lyrics::Lyrics;
use smooth_core::mail::{Letter, Page as MailPage};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_core::widgets::Reading;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Words of a song appear these many seconds early: drawing and reading them takes a moment.
const AHEAD: f64 = 0.25;

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The notification that has come up by the clock.
    Note,
    /// How many there are from the same program, next to it.
    Count,
    Island(Island),
    Home,
    /// The song, with its cover.
    Music,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// The apps in a folder of the bar.
    Folder(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    StartFolder(String),
    Folder(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    /// Of one island, or of the bar as a whole.
    /// And whether it was not on the main screen.
    Bar(Option<smooth_core::config::Island>, bool),
    Power,
    Language,
    /// What the bar looks like.
    Style,
    Glass,
    /// How open apps are marked.
    Mark,
    /// Open programs, to say which of them are games.
    Games,
    /// The islands there was no room for, one bit for each.
    Crowd(u32),
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(TrayKey),
}

/// The window and the number of an icon in the background. Its place in the list changes.
pub type TrayKey = (isize, u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Islands,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Weather,
    Feeds,
    Mail,
    Privacy,
    About,
}
/// The parts of the appearance page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facet {
    #[default]
    Themes,
    Colours,
    Shape,
    Motion,
}
impl Facet {
    pub const ALL: [Facet; 4] = [Facet::Themes, Facet::Colours, Facet::Shape, Facet::Motion];
}
impl Page {
    /// What the user connected. They share one place in the list, with a tab for each.
    pub const SERVICES: [Page; 4] = [Page::Weather, Page::Feeds, Page::Mail, Page::Ai];
    /// The list on the left.
    pub const NAV: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Islands, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Weather, Page::Privacy, Page::About];
    pub fn service(self) -> bool {
        Page::SERVICES.contains(&self)
    }
    pub const ALL: [Page; 14] =
        [Page::General, Page::Look, Page::Bar, Page::Islands, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Weather, Page::Feeds, Page::Mail, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    MailAddress,
    MailPassword,
    /// The answer to the message that is open.
    Reply,
    /// The master password of the safe, and once more for a new one.
    SafeKey,
    /// The one until now, when it is changed.
    SafeOld,
    SafeAgain,
    /// What is being put into the safe.
    SafeName,
    SafeUser,
    SafePassword,
    /// The search in the safe.
    SafeFind,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    /// The name of the folder that is open.
    Folder,
    Font,
    /// What the look of now is to be called.
    Theme,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in the settings.
    Find,
}

impl Field {
    /// Shown as dots, never copied out, never read aloud, and gone when the panel closes. Only what is being put into
    /// the safe stays until that is locked.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::MailPassword | Field::SafeKey | Field::SafeOld | Field::SafeAgain | Field::SafePassword)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    /// The one inside Spotify, whose file this is.
    Inner(String),
    Seek,
    Tint,
    /// Of the bar.
    Thick,
    /// Between the bar and the edge of the screen.
    Air,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    /// Open the settings where they were left, or at the beginning.
    Settings,
    /// Put the settings away for a while.
    Tuck,
    /// The settings as an app on the bar: open them, or minimise them.
    Own,
    /// Close them, also when they are minimised.
    OwnClose,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    /// Take an app out of its folder.
    Unfold(String),
    /// Show what is in a folder, on the bar or in a panel.
    Folder(String),
    /// Choose what is in a folder, or in a new one that begins with this app.
    Pick(String),
    Picked(String),
    PickDone,
    /// Make single apps of a folder again.
    Dissolve(String),
    RenameFolder(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Off the bar with an island, on that screen.
    TakeOff(smooth_core::config::Island),
    /// Show more about an island in the editor, or put it on the bar.
    Piece(smooth_core::config::Island),
    /// Put it before the one with that number, or take it off.
    Arrange(smooth_core::config::Island, Option<usize>),
    ArrangeUndo,
    /// Change the locked layout for a moment, or be done with it.
    Adjust(bool),
    /// That part of the appearance page.
    Facet(Facet),
    /// Take back a change of the look, or do it again.
    Restyle(bool),
    /// Arrange the bar of the other screens.
    /// With the name of the screen that has its own, or without one.
    ArrangeOther(bool, String),
    /// Choose the screen whose own settings are shown.
    Display(usize),
    /// Look for a newer version, or install the one that was found.
    Update,
    /// Bring the program that plays to the front.
    Player,
    Timer(i64),
    Focus,
    FocusFor(i64),
    TimerPause,
    /// Bring the program with the call to the front.
    Caller,
    /// Its microphone, or what it plays, off or on again.
    CallMic(bool),
    /// Press our button in TeamSpeak, a little later.
    CallBind,
    CallSound(bool),
    TimerStop,
    Tab(Tab),
    /// Open the to-do list.
    Todos,
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    /// Press that button of the notification that has come up, or go where it can be answered.
    NotePress(u32, usize),
    NoteReply(u32),
    /// Open the list of notifications.
    Notes,
    NotesClear,
    /// The next language of the keyboard.
    Typing,
    CopyCode,
    /// The words of the song in the place of its cover, or back. While they are off: to the switch for them.
    Lyrics,
    /// Copy what is connected, for whoever misses a battery.
    CopyConnected,
    Day(Date),
    Month,
    /// Open or close the list of all apps in Start.
    AllApps,
    /// Move the blocks of Start around, or be done with it.
    ArrangeBlocks,
    /// Add one, or take it away.
    Block(smooth_core::config::Block),
    BlocksUndo,
    /// Show what is in a folder of Start, or all pins again.
    StartFolder(Option<String>),
    RenameStartFolder(String),
    /// Show or hide what few people need on a page of settings.
    More,
    /// Show or hide the password that is being typed.
    Peek,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    /// Read a message of this account, or go back to the list.
    MailOpen(String, Letter),
    MailBack,
    /// Forget an e-mail account and its password.
    MailRemove(String),
    Safe(SafeAct),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayOpen(TrayKey),
    /// The menu of the program itself.
    TrayMore(TrayKey),
    /// Out of the list, or back in it: the name of the program's file.
    TrayHide(String, bool),
    /// Show those that are out of the list, or not.
    TrayHidden,
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    /// Put on this theme.
    Wear(smooth_core::themes::Skin),
    OpenTheme,
    /// Write one's own theme with this number to a file.
    KeepTheme(usize),
    DropTheme(usize),
    /// Choose new keys for this.
    Record(smooth_core::keys::Shortcut),
    Autostart(bool),
    /// Off this computer, after a question.
    Leave,
    /// Start again without saving anything.
    Try,
    /// Back from that, with or without the settings made there.
    TryEnd(bool),
    /// Start with Windows, and without the old taskbar in between.
    CleanStart(bool),
    ClaudeSetup,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
    /// How much of it is over, 0–1.
    pub fn share(&self) -> f32 {
        (1.0 - self.left().as_secs_f32() / self.total.max(1) as f32).clamp(0.0, 1.0)
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    /// A message of this e-mail account.
    Mail(String, Letter),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A Bluetooth device that has just connected, with its battery if known.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceToast {
    pub name: String,
    pub battery: Option<u8>,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Shot,
    Code,
    Device,
    Timer,
    Media,
    Next(usize),
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answering {
    No,
    OnItsWay,
    Sent,
    Failed(smooth_core::smtp::Failed),
}
/// What can be done in the safe. Passwords go by their number and are never part of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeAct {
    Lock,
    New,
    Back,
    Show(u64),
    CopyUser(u64),
    CopyPassword(u64),
    Edit(u64),
    /// Think of a strong password for the form.
    Suggest,
    /// The page for the master password and copies.
    Care,
    /// Write a copy to a place of one's choice, or make one the safe of this PC.
    Copy,
    Bring,
    /// Is it really to go?
    Ask(u64),
    Remove(u64),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SafePage {
    #[default]
    List,
    New,
    Care,
    One(u64),
    Edit(u64),
    /// The same, asking whether to delete it.
    Sure(u64),
}
/// What the panel of the safe shows. The key is not here.
#[derive(Default)]
pub struct SafeView {
    pub exists: bool,
    /// What is in it, while it is open.
    pub open: Option<smooth_core::safe::Safe>,
    pub busy: bool,
    /// Counts the tries, so that a late answer is known as one.
    pub turn: u32,
    pub trouble: Option<&'static str>,
    pub page: SafePage,
}
impl SafeView {
    /// A few are found faster by looking than by typing.
    pub fn many(&self) -> bool {
        self.open.as_ref().is_some_and(|s| s.logins.len() >= 5)
    }
}
/// An e-mail in its panel.
pub struct OpenMail {
    pub address: String,
    pub letter: Letter,
    /// `None` while it is on its way, and `Some(None)` when there is no such message any more.
    pub page: Option<Option<MailPage>>,
    pub answer: Answering,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Windows without a picture: their icon stands for them.
    pub flat: HashSet<isize>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    /// Whether the settings are among them, and if so whether they can be seen.
    pub gear: Option<bool>,
    /// What a dragged app would go into if it were let go now.
    pub merge: Option<String>,
    /// The island whose glass a dragged one would share if it were let go now.
    pub fuse: Option<Island>,
    /// The folder that was opened last.
    pub folder: String,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them: the id and the program.
    pub shortcuts: Vec<(String, String)>,
    /// What is pinned in the Start menu of Windows, as it is there, and those of them that are apps here.
    pub start_shortcuts: Vec<(String, String)>,
    pub windows_pins: Vec<String>,
    pub icons: RefCell<crate::icons::Pictures>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub lyrics: Option<Lyrics>,
    /// Title/artist/duration the lyrics belong to; stale answers are dropped.
    pub lyrics_for: String,
    pub readings: Vec<Reading>,
    pub downloads: Vec<Download>,
    pub device: Option<DeviceToast>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    /// What Spotify's own slider says, while that is known.
    pub inner: Option<os::inner::Level>,
    /// What has just been asked of it.
    pub wish: Option<Wish>,
    /// It is being looked for.
    pub inner_sought: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    /// Those with a bar, and which of them the settings are about.
    pub displays: Vec<os::util::Monitor>,
    pub display: usize,
    /// The bar on the screens that have their own settings, and the screen things are measured for just now.
    pub bars: Vec<(isize, smooth_core::config::Bar)>,
    pub at: std::cell::Cell<isize>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub call: Option<os::voice::Call>,
    /// How far we have got with its Remote Apps, while it is open and that is wanted.
    pub teamspeak: Option<os::teamspeak::Step>,
    pub typing: Option<os::typing::Typing>,
    /// How far the settings were moved from the middle of the screen.
    pub moved: (f32, f32),

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,
    pub heat: Vec<smooth_core::heat::Part>,
    /// Connected devices that tell their battery.
    pub gadgets: Vec<Gadget>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    /// The e-mail accounts whose codes are offered.
    pub mail: Vec<(String, os::mail::State)>,
    /// The newest messages in the inbox of each, while the bar or a panel shows them.
    pub letters: Vec<(String, Vec<Letter>)>,
    /// The message that is being read. It is let go of with the panel.
    pub reading: Option<OpenMail>,
    pub safe: SafeView,
    /// The message that the unfinished answer belongs to.
    pub reply_to: Option<(String, u32)>,
    /// The message whose answer is on its way. One at a time, and never twice.
    pub sending: Option<(String, u32)>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// The app whose volume the pill shows; `None`: that of everything.
    pub volume_app: Option<String>,
    /// The pill offers to pause and skip the song.
    pub controls: bool,
    /// Nothing is saved and nothing about Windows changes.
    pub trial: bool,
    /// The row of the settings somebody was sent to, by its title.
    pub sought: Option<&'static str>,
    /// The folder that shows its apps next to itself on the bar.
    pub unfolded: Option<String>,
    /// The apps that are chosen for the folder in the panel, while somebody chooses.
    pub picks: Option<Vec<String>>,
    /// The island on the pointer.
    pub held: Option<Island>,
    /// The card of the song shows its words (or its cover), because somebody said so. Until then a song with words shows them.
    pub singing: Option<bool>,
    pub tray: Vec<os::tray::Icon>,
    /// The program behind each of them, as far as Windows tells.
    pub tray_exes: Vec<String>,
    /// The ones out of the list are being shown.
    pub tray_open: bool,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: crate::update::Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<os::apps::Recent>,
    pub places: Vec<(os::util::Known, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    /// All apps are listed in Start, for as long as it is open.
    pub all_apps: bool,
    /// The folder of Start that is open.
    pub start_folder: Option<String>,
    /// The pin that is being dragged, and where the pointer is on the page.
    pub carry: Option<(String, f32, f32)>,
    /// The blocks of Start are being arranged, and how they were before each step.
    pub arranging: bool,
    /// The layout is locked, but may be changed for a moment.
    pub adjusting: bool,
    pub blocks: Vec<Vec<smooth_core::config::Tile>>,
    /// The options of a page of settings that few people need are on show.
    pub more: bool,
    /// The password that is being typed can be read.
    pub peek: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub facet: Facet,
    /// How it looked before each change since the start.
    pub looks: smooth_core::dress::Dresses,
    pub pieces: Pieces,
    /// New keys are being chosen for this, and what was wrong with the last ones.
    pub recording: Option<(smooth_core::keys::Shortcut, Option<smooth_core::keys::Trouble>)>,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            apps: vec![],
            wins: vec![],
            flat: Default::default(),
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            gear: None,
            merge: None,
            fuse: None,
            folder: String::new(),
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            start_shortcuts: vec![],
            windows_pins: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            lyrics: None,
            lyrics_for: String::new(),
            readings: vec![],
            downloads: vec![],
            device: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            inner: None,
            wish: None,
            inner_sought: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            displays: vec![],
            display: 0,
            bars: vec![],
            at: Default::default(),
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            call: None,
            teamspeak: None,
            typing: None,
            moved: (0.0, 0.0),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            heat: vec![],
            gadgets: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            mail: vec![],
            letters: vec![],
            reading: None,
            reply_to: None,
            safe: Default::default(),
            sending: None,
            shot: None,
            volume_until: None,
            volume_app: None,
            controls: false,
            trial: false,
            sought: None,
            unfolded: None,
            picks: None,
            held: None,
            singing: None,
            tray: vec![],
            tray_exes: vec![],
            tray_open: false,
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Default::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            places: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            all_apps: false,
            start_folder: None,
            carry: None,
            arranging: false,
            adjusting: false,
            blocks: vec![],
            more: false,
            peek: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            facet: Facet::default(),
            looks: Default::default(),
            pieces: Pieces::default(),
            recording: None,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// The time at `secs`, with seconds for those who want them.
    pub fn time(&self, secs: i64) -> String {
        if self.cfg.general.seconds {
            smooth_core::date::clock_to_the_second(secs, self.h24())
        } else {
            self.clock(smooth_core::date::minutes(secs))
        }
    }
    /// Is the layout to stay as it is?
    pub fn locked(&self) -> bool {
        self.cfg.bar.locked && !self.adjusting
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i,
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// The notification that is up by the clock.
    pub fn card(&self) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| t.until > Instant::now())
    }
    /// How many there are from the same program.
    pub fn stacked(&self) -> usize {
        let Some(t) = self.card().filter(|t| !t.note.aumid.is_empty()) else { return 0 };
        // A balloon carries another id than the notification Windows makes of it.
        let from = self.sender(&t.note);
        self.notes.iter().filter(|n| self.sender(n) == from).count().max(1)
    }
    /// The app the song comes from. Some programs only give the name of their file.
    pub fn player(&self) -> Option<String> {
        let from = &self.track.as_ref()?.app;
        let same = |a: &str| a.eq_ignore_ascii_case(from) || a.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case(from));
        if let Some(a) = self.apps.iter().find(|a| a.id == *from).or_else(|| self.apps.iter().find(|a| same(&a.id) || same(&a.target))) {
            return Some(a.id.clone());
        }
        self.wins.iter().find(|w| w.aumid == *from || same(&w.exe)).and_then(|w| self.owner.get(&w.hwnd).cloned())
    }
    /// How loud the player itself is, as in the mixer of Windows. None while it has made no sound.
    pub fn player_sound(&self) -> Option<&os::audio::Session> {
        let from = &self.track.as_ref()?.app;
        let programs = self.player().map(|id| self.programs(&id)).unwrap_or_default();
        // The one that is playing comes first.
        self.sound.sessions.iter().filter(|s| !s.exe.is_empty()).find(|s| {
            let is = |e: &str| e.eq_ignore_ascii_case(&s.exe);
            s.exe.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case(from))
                || is(from)
                || programs.iter().any(|p| is(p))
                || self.wins.iter().any(|w| w.aumid == *from && is(&w.exe))
                || packaged(from, &s.exe)
        })
    }
    pub fn on_spotify(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.app.to_lowercase().contains("spotify"))
    }
    /// What follows is about that screen.
    pub fn on(&self, monitor: isize) {
        self.at.set(monitor);
    }
    /// The bar as it is on the screen this is about.
    pub fn bar(&self) -> &smooth_core::config::Bar {
        self.bars.iter().find(|b| b.0 == self.at.get()).map_or(&self.cfg.bar, |b| &b.1)
    }
    /// After the settings or the screens have changed.
    pub fn each_bar(&mut self) {
        let bar = &self.cfg.bar;
        self.bars = self.displays.iter().filter(|m| bar.screens.contains_key(&m.key)).map(|m| (m.id, bar.on(&m.key))).collect();
    }
    /// Why windows cannot be kept off the bar now, whatever was chosen. Still to be translated.
    pub fn unreserved(&self, hide: Hide) -> Option<&'static str> {
        if self.trial {
            Some("Not while you are only trying KJH Clean out")
        } else if !self.cfg.general.replace_taskbar {
            Some("The Windows taskbar is on and keeps its own space")
        } else if hide != Hide::Never {
            Some("Not while the bar hides by itself")
        } else {
            None
        }
    }
    /// The volume the player shows in its own window, while that is known.
    pub fn player_inner(&self) -> Option<os::inner::Level> {
        self.inner.filter(|_| self.on_spotify())
    }
    /// The app the call is in, or its file while the app is not known.
    pub fn caller(&self) -> Option<String> {
        let exe = &self.call.as_ref()?.exe;
        if let Some(id) = self.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(exe)).and_then(|w| self.owner.get(&w.hwnd)) {
            return Some(id.clone());
        }
        // One that is only in the background has no window.
        Some(self.app_of(exe))
    }
    /// The app a program belongs to, or its file while the app is not known.
    fn app_of(&self, exe: &str) -> String {
        let apps: Vec<(&str, &str)> = self.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        smooth_core::tasks::match_app("", exe, &apps).map_or_else(|| exe.into(), |i| self.apps[i].id.clone())
    }
    /// How long the call has lasted, in seconds.
    pub fn talked(&self) -> i64 {
        self.call.as_ref().map_or(0, |c| (os::util::now() - c.since).max(0))
    }
    pub fn app_name(&self, id: &str) -> String {
        if id == smooth_core::tasks::OWN {
            return format!("{}: {}", smooth_core::APP, smooth_core::i18n::tr("Settings"));
        }
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// The places on the bar: apps and folders.
    pub fn entries(&self) -> Vec<smooth_core::tasks::Entry<'_>> {
        smooth_core::tasks::entries(&self.tasks, &self.cfg.bar.folders)
    }
    /// The same with the apps of the open folder behind it.
    pub fn shown(&self) -> Vec<smooth_core::tasks::Entry<'_>> {
        let mut v = self.entries();
        let open = self.open_folder().and_then(|f| v.iter().position(|e| e.folder == Some(f)));
        if let Some(i) = open {
            let apps: Vec<_> = v[i].tasks.iter().map(|t| smooth_core::tasks::Entry { folder: None, tasks: vec![*t] }).collect();
            v.splice(i + 1..i + 1, apps);
        }
        v
    }
    pub fn open_folder(&self) -> Option<&smooth_core::config::Folder> {
        self.folder(self.unfolded.as_deref().filter(|_| self.cfg.bar.unfold)?)
    }
    pub fn folder(&self, id: &str) -> Option<&smooth_core::config::Folder> {
        self.cfg.bar.folders.iter().find(|f| f.id == id)
    }
    /// The folder an app is in.
    pub fn folder_of(&self, app: &str) -> Option<&smooth_core::config::Folder> {
        self.cfg.bar.folders.iter().find(|f| f.apps.iter().any(|a| a == app))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Others see the screen. Whatever is shown of the user's own things goes through the four below.
    /// The inboxes of all accounts together, the newest message first.
    pub fn inbox(&self) -> Vec<(&str, &Letter)> {
        let mut v: Vec<_> = self.letters.iter().flat_map(|(a, l)| l.iter().map(move |l| (a.as_str(), l))).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1.at));
        v.truncate(smooth_core::imap::SHOWN as usize);
        v
    }
    /// How many of them are not read yet.
    pub fn unread_mail(&self) -> usize {
        self.inbox().iter().filter(|x| !x.1.seen).count()
    }
    pub fn presenting(&self) -> bool {
        self.cfg.alerts.presenting
    }
    /// What a window is called. Its title may name a document or a person.
    pub fn called(&self, w: &os::wins::Win) -> String {
        if self.presenting() {
            self.owner.get(&w.hwnd).map_or_else(|| os::util::file_stem(&w.exe), |id| self.app_name(id))
        } else {
            w.title.clone()
        }
    }
    /// The programs behind an app on the bar, by their files. A folder has none of its own.
    pub fn programs(&self, id: &str) -> Vec<String> {
        let entries = self.shown();
        let Some(e) = entries.iter().find(|e| e.folder.is_none() && e.id() == id) else { return vec![] };
        let open = e.tasks.iter().flat_map(|t| &t.windows).filter_map(|h| self.wins.iter().find(|w| w.hwnd == *h)).map(|w| w.exe.clone());
        // One that plays on without a window is known by its shortcut.
        let mut out: Vec<String> = open.chain(self.app(id).map(|a| a.target.clone())).filter(|e| !e.is_empty()).collect();
        out.sort();
        out.dedup();
        out
    }
    /// How loud what the pill talks about is.
    pub fn loudness(&self) -> f32 {
        match (&self.volume_app, &self.sound.stepped) {
            (Some(_), Some(s)) => s.volume,
            _ if self.sound.muted => 0.0,
            _ => self.sound.volume,
        }
    }
    /// Is there no live picture of this window to show?
    pub fn faceless(&self, hwnd: isize) -> bool {
        self.presenting() || self.flat.contains(&hwnd)
    }
    /// An account of an AI service, which may carry the name of its owner.
    pub fn plan_name<'s>(&self, p: &'s smooth_core::usage::Plan) -> &'s str {
        if self.presenting() {
            &p.maker
        } else {
            &p.name
        }
    }
    /// What the clipboard list shows.
    pub fn clips_found(&self) -> Vec<u64> {
        if self.presenting() {
            return vec![];
        }
        self.stash.find(self.draft(Field::Clips), self.sort)
    }
    /// Whether dots stand for what is in the field.
    pub fn hides(&self, f: Field) -> bool {
        f.secret() && !(self.peek && !self.presenting())
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.shot.is_some_and(|s| s.until > now) && !self.presenting() {
            Pill::Shot
        } else if self.code.as_ref().is_some_and(|c| c.until > now && !self.presenting()) {
            Pill::Code
        } else if self.device.as_ref().is_some_and(|d| d.until > now) {
            Pill::Device
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        if self.presenting() {
            for e in &mut v {
                (e.2, e.3) = (smooth_core::i18n::tr("Event").into(), String::new());
            }
        }
        v
    }
    /// What comes next today: when and what.
    pub fn upcoming(&self) -> Option<(i64, String)> {
        self.agenda(self.today()).into_iter().find(|e| e.0 >= self.now - 300 && e.0 > self.today().at(0)).map(|e| (e.0, e.2))
    }
    /// Icons in the background that are worth showing.
    pub fn background(&self) -> Vec<usize> {
        self.trayed(false)
    }
    /// The ones the user took out of the list. Their programs go on running.
    pub fn tucked(&self) -> Vec<usize> {
        self.trayed(true)
    }
    fn trayed(&self, tucked: bool) -> Vec<usize> {
        let shown = |(n, i): &(usize, &os::tray::Icon)| !i.hidden && !i.of_windows() && i.image.is_some() && self.tray_hidden(*n) == tucked;
        self.tray.iter().enumerate().filter(shown).map(|(n, _)| n).collect()
    }
    pub fn tray_exe(&self, i: usize) -> &str {
        self.tray_exes.get(i).map_or("", |e| e)
    }
    /// What an icon is remembered by. The folder of a program may change with every update of it.
    pub fn tray_file(&self, i: usize) -> String {
        self.tray_exe(i).rsplit('\\').next().unwrap_or("").to_lowercase()
    }
    pub fn tray_hidden(&self, i: usize) -> bool {
        // Mostly nothing is hidden, and then there is nothing to look for.
        !self.cfg.bar.hidden_tray.is_empty() && self.cfg.bar.hidden_tray.contains(&self.tray_file(i))
    }
    pub fn tray_at(&self, k: TrayKey) -> Option<usize> {
        self.tray.iter().position(|i| (i.hwnd, i.uid) == k)
    }
    pub fn tray_name(&self, i: usize) -> String {
        match self.tray_exe(i) {
            "" => smooth_core::i18n::tr("App in the background").into(),
            e => self.app_name(&self.app_of(e)),
        }
    }
    /// The lyric line for the current position, if lyrics are on and loaded.
    pub fn lyric(&self) -> Option<&str> {
        if !self.cfg.home.lyrics {
            return None;
        }
        self.lyrics.as_ref()?.at(self.track.as_ref()?.now() + AHEAD)
    }
    /// The line being sung and the one after it, where they stand in for the name of the song.
    pub fn words(&self) -> Option<(&str, Option<&str>)> {
        let now = self.lyric().filter(|_| self.cfg.home.words)?;
        Some((now, self.lyrics.as_ref()?.after(self.track.as_ref()?.now() + AHEAD)))
    }
    /// Which of the lines is being sung, with the one before the first as the first.
    pub fn sung(&self) -> usize {
        let now = self.track.as_ref().map_or(0.0, |t| t.now() + AHEAD);
        self.lyrics.as_ref().map_or(0, |l| l.lines.partition_point(|(at, _)| *at <= now).saturating_sub(1))
    }
    /// How long until another line is sung.
    pub fn next_lyric(&self) -> Option<Duration> {
        let t = self.track.as_ref().filter(|t| t.playing && self.cfg.home.lyrics)?;
        let now = t.now() + AHEAD;
        let next = self.lyrics.as_ref()?.next(now)?;
        // The position ends with the song, so what comes after that is never reached.
        (t.duration <= 0.0 || next < t.duration).then(|| Duration::from_secs_f64(next - now))
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

/// The editor of the islands.
#[derive(Clone, Default)]
pub struct Pieces {
    /// It is about the other screens.
    pub other: bool,
    /// Or about this one alone.
    pub screen: String,
    pub chosen: Option<smooth_core::config::Island>,
    /// What is being dragged, and where the pointer is on the page.
    pub held: Option<(smooth_core::config::Island, f32, f32)>,
    /// How the islands stood before and after each change.
    pub undo: Vec<[Vec<smooth_core::config::Island>; 2]>,
}
impl State {
    /// Everything with a battery, this computer included.
    pub fn charges(&self) -> Vec<Gadget> {
        let own = self.battery.map(|b| Gadget { name: tr("This PC").into(), kind: Kind::Laptop, charge: Charge::Percent(b.percent), plugged: b.plugged });
        let mut all: Vec<_> = own.into_iter().chain(self.gadgets.iter().cloned()).collect();
        smooth_core::gadgets::sort(&mut all);
        all
    }
    /// The bar whose islands are being arranged, whether it is not that of the main screen, and the name of its screen if
    /// it is about that one alone.
    pub fn arranged(&self) -> (&smooth_core::config::Bar, bool, &str) {
        let rows = self.rows();
        let p = &self.pieces;
        match rows.iter().find(|r| r.1 == p.other && r.2 == p.screen).or(rows.first()) {
            Some((m, other, _)) => match m {
                Some(m) => (self.bar_of(m), *other, &m.key),
                None => (&self.cfg.bar, *other, ""),
            },
            None => (&self.cfg.bar, false, ""),
        }
    }
    /// All that can be arranged: the main screen, the others together, and those that have their own islands.
    pub fn rows(&self) -> Vec<(Option<&os::util::Monitor>, bool, &str)> {
        let own = |m: &&os::util::Monitor| self.cfg.bar.screens.get(&m.key).is_some_and(|s| s.row.is_some());
        let main = self.displays.iter().find(|m| m.primary).filter(own);
        let mut v = vec![(main, false, main.map_or("", |m| m.key.as_str()))];
        let rest = || self.displays.iter().filter(|m| !m.primary);
        let same = self.displays.is_empty() || rest().any(|m| !own(&m));
        if self.cfg.bar.all_screens && same && (self.cfg.bar.others.is_some() || main.is_some()) {
            v.push((None, true, ""));
        }
        v.extend(rest().filter(own).map(|m| (Some(m), true, m.key.as_str())));
        v
    }
    fn bar_of(&self, m: &os::util::Monitor) -> &smooth_core::config::Bar {
        self.bars.iter().find(|b| b.0 == m.id).map_or(&self.cfg.bar, |b| &b.1)
    }
    /// Whether an island is on any screen that is there.
    pub fn has(&self, i: smooth_core::config::Island) -> bool {
        if self.displays.is_empty() {
            self.cfg.bar.has(i)
        } else {
            self.displays.iter().any(|m| self.bar_of(m).islands(!m.primary).contains(&i))
        }
    }
    /// The lasting name of the screen this is about, and of the main one.
    pub fn screen(&self) -> String {
        self.displays.iter().find(|m| m.id == self.at.get()).map_or(String::new(), |m| m.key.clone())
    }
    pub fn main_screen(&self) -> String {
        self.displays.iter().find(|m| m.primary).map_or(String::new(), |m| m.key.clone())
    }
    pub fn on_main(&self, i: smooth_core::config::Island) -> bool {
        self.displays.iter().find(|m| m.primary).map_or(&self.cfg.bar, |m| self.bar_of(m)).order.contains(&i)
    }
}

/// Whether a file belongs to an app of the store: `Name_key!App` lives in `…\Name_version_cpu__key\…`.
fn packaged(app: &str, exe: &str) -> bool {
    let Some((name, key)) = app.split_once('!').and_then(|(family, _)| family.rsplit_once('_')) else { return false };
    let (name, key) = (format!("{name}_").to_lowercase(), format!("__{key}").to_lowercase());
    exe.to_lowercase().split('\\').any(|part| part.starts_with(&name) && part.ends_with(&key))
}

/// A change of Spotify's own slider that Windows' mixer is waiting for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    pub value: f32,
    pub at: Instant,
    /// It was muted, and whoever pulls the slider wants to hear something.
    pub unmute: bool,
}
impl Wish {
    const LASTS: Duration = Duration::from_secs(3);
    /// What the mixer has to do now that the player has told this: end the mute, and go up to 100 %. The second only
    /// when all of it was asked for and the player shows it itself: nothing else may make it louder than it was.
    pub fn granted(&self, told: Option<os::inner::Level>, now: Instant) -> (bool, bool) {
        let Some(l) = told.filter(|l| l.is(self.value) && now.duration_since(self.at) < Self::LASTS) else { return (false, false) };
        (self.unmute && self.value > 0.0, l.sure && self.value >= 0.995)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_program_out_of_the_list_stays_out_of_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let icon = || os::tray::Icon::sample("", os::image::Pixels { w: 1, h: 1, bgra: vec![0; 4] });
        st.tray = vec![icon(), icon(), icon()];
        // Windows does not tell whose the last one is.
        st.tray_exes = vec![r"C:\Apps\app-1.0\Chat.exe".into(), r"C:\Apps\Music.exe".into(), String::new()];
        assert_eq!((st.background(), st.tucked()), (vec![0, 1, 2], vec![]));
        st.cfg.bar.hidden_tray = vec![st.tray_file(0)];
        assert_eq!((st.background(), st.tucked()), (vec![1, 2], vec![0]));
        // After an update it is in another folder, and in another place of the list.
        st.tray_exes = vec![r"C:\Apps\Music.exe".into(), r"C:\Apps\app-1.1\chat.exe".into(), String::new()];
        assert_eq!((st.background(), st.tucked()), (vec![0, 2], vec![1]));
        assert_eq!((st.tray_name(0).as_str(), st.tray_name(2).is_empty()), ("Music", false));
    }
    #[test]
    fn a_presentation_shows_nothing_personal() {
        use smooth_core::stash::StashKind;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let secret = "Secret salary";
        let d = Date::new(2026, 12, 25);
        st.now = d.at(600);
        st.wins = vec![os::wins::Win { hwnd: 7, exe: r"C:\Apps\writer.exe".into(), title: secret.into(), aumid: String::new(), pid: 1, minimized: false, monitor: 0 }];
        st.events = vec![Event { title: secret.into(), place: secret.into(), start: d.at(620), end: d.at(660), all_day: false }];
        st.own = vec![OwnEvent { title: secret.into(), start: d.at(700) }];
        st.stash.push(StashKind::Text(secret.into()), 0, None);
        let soon = Instant::now() + Duration::from_secs(60);
        st.code = Some(Code { digits: "123456".into(), from: secret.into(), copied: false, until: soon });
        st.shot = Some(Shot { id: 1, until: soon, away: false });
        assert!(matches!(st.pill(), Pill::Shot));
        let told = |st: &State| {
            let hits: Vec<_> = crate::search::results(st, "secret").into_iter().filter(|h| matches!(h.act, Act::Window(_))).map(|h| h.title).collect();
            format!("{} {:?} {:?} {hits:?}", st.called(&st.wins[0]), st.agenda(d), st.upcoming())
        };
        assert!(told(&st).matches(secret).count() >= 5);
        assert!(!st.faceless(7) && st.clips_found().len() == 1);
        st.cfg.alerts.presenting = true;
        assert!(!told(&st).contains(secret), "{}", told(&st));
        assert!(st.faceless(7) && st.clips_found().is_empty());
        assert_eq!(st.called(&st.wins[0]), "writer");
        assert!(matches!(st.pill(), Pill::Next(0)));
        // Events can still be told apart and deleted.
        assert_eq!(st.agenda(d).iter().map(|e| (e.0, e.4)).collect::<Vec<_>>(), [(d.at(620), None), (d.at(700), Some(0))]);
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }

    #[test]
    fn the_card_finds_the_sound_of_its_own_player() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let store = r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0\Spotify.exe";
        let desk = r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe";
        let ses = |exe: &str| os::audio::Session { exe: exe.into(), volume: 0.5, muted: false, playing: true };
        let found = |st: &State| st.player_sound().map(|s| s.exe.clone());
        st.sound.sessions = vec![ses(r"C:\Games\game.exe"), ses(store), ses("")];
        assert_eq!(found(&st), None);
        st.track = Some(os::media::Track {
            app: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(),
            title: "A song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        });
        assert_eq!(found(&st).as_deref(), Some(store));
        st.sound.sessions[1] = ses(desk);
        assert_eq!(found(&st), None);
        st.track.as_mut().unwrap().app = "spotify.exe".into();
        assert_eq!(found(&st).as_deref(), Some(desk));
        // Only Spotify goes by its own slider.
        assert_eq!(st.player_inner(), None);
        let level = os::inner::Level { value: 0.3, sure: true };
        st.inner = Some(level);
        assert_eq!(st.player_inner(), Some(level));
        // A browser goes by a name of its own, and its window tells the file.
        st.sound.sessions.push(ses(r"C:\Apps\chrome.exe"));
        st.track.as_mut().unwrap().app = "Chrome".into();
        assert_eq!(st.player_inner(), None);
        assert_eq!(found(&st), None);
        st.wins = vec![os::wins::Win { hwnd: 7, exe: r"C:\Apps\chrome.exe".into(), title: String::new(), aumid: "Chrome".into(), pid: 1, minimized: false, monitor: 0 }];
        assert_eq!(found(&st).as_deref(), Some(r"C:\Apps\chrome.exe"));
    }
    #[test]
    fn the_islands_of_each_screen_can_be_arranged() {
        use smooth_core::config::Island;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let m = |id, key: &str| os::util::Monitor { id, name: String::new(), key: key.into(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: id == 1 };
        st.displays = vec![m(1, "one"), m(2, "two"), m(3, "three")];
        let names = |st: &State| st.rows().iter().map(|r| (r.1, r.2.to_string())).collect::<Vec<_>>();
        assert_eq!(names(&st), [(false, String::new())]);
        st.cfg.bar.own_row("two", true, true);
        st.cfg.bar.change("two", |b| b.order.push(Island::Github));
        st.each_bar();
        assert_eq!(names(&st), [(false, String::new()), (true, "two".into())]);
        assert!(st.has(Island::Github) && !st.on_main(Island::Github) && !st.arranged().0.order.contains(&Island::Github));
        (st.pieces.other, st.pieces.screen) = (true, "two".into());
        assert!(st.arranged().0.order.contains(&Island::Github));
        // With one of its own on the main screen, the others are still there to be arranged.
        st.cfg.bar.own_row("one", false, true);
        st.each_bar();
        assert_eq!(names(&st), [(false, "one".into()), (true, String::new()), (true, "two".into())]);
        // Unplugged, nothing is measured for it, and the editor goes back to the main screen.
        st.displays.remove(1);
        st.each_bar();
        assert!(!st.has(Island::Github) && st.arranged().2 == "one");
    }
    #[test]
    fn it_says_why_no_space_is_kept() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        assert_eq!(st.unreserved(Hide::Never), None);
        for hide in [Hide::Covered, Hide::Always] {
            assert_eq!(st.unreserved(hide), Some("Not while the bar hides by itself"));
        }
        st.cfg.general.replace_taskbar = false;
        assert_eq!(st.unreserved(Hide::Never), Some("The Windows taskbar is on and keeps its own space"));
        st.trial = true;
        assert!(st.unreserved(Hide::Never).is_some());
    }
    #[test]
    fn the_mixer_waits_for_the_player() {
        let at = Instant::now();
        let told = |value, sure| Some(os::inner::Level { value, sure });
        let all = Wish { value: 1.0, at, unmute: false };
        assert_eq!(all.granted(told(1.0, true), at), (false, true));
        // Not confirmed, not there, still the old one, or much later: it stays as loud as it was.
        assert_eq!(all.granted(told(1.0, false), at), (false, false));
        assert_eq!(all.granted(None, at), (false, false));
        assert_eq!(all.granted(told(0.3, true), at), (false, false));
        assert_eq!(all.granted(told(1.0, true), at + Duration::from_secs(4)), (false, false));
        // Less than everything never makes the mixer louder.
        assert_eq!(Wish { value: 0.9, ..all }.granted(told(0.9, true), at), (false, false));
        // A mute ends when the player has taken the new volume, and not for silence.
        let muted = Wish { value: 0.2, at, unmute: true };
        assert_eq!(muted.granted(told(0.8, true), at), (false, false));
        assert_eq!(muted.granted(told(0.2, false), at), (true, false));
        assert_eq!(Wish { value: 0.0, ..muted }.granted(told(0.0, true), at), (false, false));
    }
}
