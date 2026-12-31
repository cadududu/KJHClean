//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Painter, Shared};
use smooth_compose::parts::{Look, Word};
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, City, Count, Detail, Detailed, Edge, Gauges, Island, Mark, Part};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::downloads::Download;
use smooth_core::gadgets::{Charge, Gadget};
use smooth_core::heat::Sensor;
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::tasks::{Entry, OWN};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

/// How high the islands are.
pub fn height(st: &State) -> f32 {
    st.bar().thick - 6.0
}
/// How wide the islands are where the bar stands at the side.
pub fn width(st: &State) -> f32 {
    st.bar().thick + 6.0
}
/// The pill across the bar, which is as much as the bar takes itself.
pub fn thick(st: &State) -> f32 {
    st.bar().thick + if st.bar().edge.upright() { 10.0 } else { 0.0 }
}
/// The pictures of the apps, and the place one of them takes.
pub fn icon(st: &State) -> f32 {
    (height(st) * 0.65 * st.bar().picture.factor()).round()
}
/// How far the pictures move up to make room for their mirror image, and how much of it is seen.
fn mirror(st: &State) -> (f32, f32) {
    if !st.bar().reflect || st.bar().edge.upright() {
        return (0.0, 0.0);
    }
    let free = (height(st) - icon(st)) / 2.0;
    let up = (free * 0.45).round();
    (up, (free + up) / icon(st))
}
pub fn slot(st: &State) -> f32 {
    st.bar().between_apps().slot() + icon(st) - 26.0
}
/// Two lines of words in the middle of the pill.
fn lines(r: Rect) -> (Rect, Rect) {
    let y = r.cy() - 23.0;
    (rect(r.x, y + 6.0, r.w, 18.0), rect(r.x, y + 23.0, r.w, 16.0))
}
/// The room for the words of a song, while the pill has nothing else.
const WORDS: f32 = 270.0;
/// And for its name.
const NAME: f32 = 190.0;
/// The line being sung, over the next one. One that is too long takes the place of both.
fn sung(ui: &mut Ui, r: Rect, now: &str, then: Option<&str>) {
    let col = music_color(ui.st);
    if ui.p.measure(now, 13.0, 600) > r.w {
        let row = |y| rect(r.x, y, r.w, 17.0);
        let rows = [row(r.cy() - 17.0), row(r.cy())];
        // Rather a little smaller than without its end.
        let whole = |size: &f32| {
            let wide = |t: &str| ui.p.measure(t, *size, 600);
            broken(now, &rows, wide).last().is_none_or(|(t, r)| wide(t) <= r.w + 0.5)
        };
        let size = [12.5, 11.5, 10.5].into_iter().find(whole).unwrap_or(10.5);
        return verse(ui, now, &rows, size, 600, col);
    }
    // Half of the next one says little.
    let Some(then) = then.filter(|t| ui.p.measure(t, 11.5, 400) <= r.w) else { return verse(ui, now, &[r], 13.0, 600, col) };
    let (above, below) = lines(r);
    verse(ui, now, &[above], 13.0, 600, col);
    let n = ui.out.verse.len();
    verse(ui, then, &[below], 11.5, 400, ui.c.dim);
    ui.out.verse[n..].iter_mut().for_each(|w| w.late = true);
}
/// A line of a song in these rows, each word on its own so that they can come one after the other.
pub fn verse(ui: &mut Ui, text: &str, rows: &[Rect], size: f32, weight: u16, col: Color) {
    let style = Ui::style(size, weight, col, Align::Left);
    let parts = broken(text, rows, |t| ui.p.measure(t, size, weight));
    ui.out.verse.extend(parts.into_iter().map(|(text, r)| Word { text, r, style, late: false }));
}
/// Words in their places. What does not fit in the last row stays together and ends with dots.
fn broken(text: &str, rows: &[Rect], wide: impl Fn(&str) -> f32) -> Vec<(String, Rect)> {
    let Some(first) = rows.first() else { return vec![] };
    // Read from the right, the places would be other ones.
    if text.chars().any(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')) {
        return vec![(text.into(), *first)];
    }
    // Chinese and Japanese do without spaces, so there a word is two signs.
    let mut words: Vec<String> = vec![];
    for w in text.split_whitespace() {
        let signs: Vec<char> = w.chars().collect();
        if signs.iter().any(|c| *c >= '\u{2e80}') {
            words.extend(signs.chunks(2).map(|c| c.iter().collect()));
            if let Some(last) = words.last_mut() {
                last.push(' ');
            }
        } else {
            words.push(format!("{w} "));
        }
    }
    // `line` is what this row has so far, and `at` where its last word begins in it.
    let (mut out, mut row, mut line, mut at): (Vec<(String, Rect)>, usize, String, f32) = (vec![], 0, String::new(), 0.0);
    for (i, w) in words.iter().enumerate() {
        let bare = w.trim_end();
        let mut x = wide(&line);
        if x + wide(bare) > rows[row].w + 0.5 && !line.is_empty() && row + 1 < rows.len() {
            (row, x) = (row + 1, 0.0);
            line.clear();
        }
        let r = rows[row];
        if x + wide(bare) > r.w + 0.5 {
            let mut rest = words[i..].concat().trim_end().to_string();
            // Even the shortest rest needs some room for its dots.
            if r.w - x < 40.0 && !line.is_empty() {
                out.pop();
                (rest, x) = (format!("{}{rest}", words[i - 1]), at);
            }
            out.push((rest, rect(r.x + x, r.y, r.w - x, r.h)));
            return out;
        }
        if !bare.is_empty() {
            out.push((bare.into(), rect(r.x + x, r.y, wide(bare).ceil() + 1.0, r.h)));
            at = x;
        }
        line.push_str(w);
    }
    out
}
/// The sprite of the mark, among those of the apps.
pub const START: &str = "start:";
/// Instead of a path: the button as Windows draws it.
pub const PANES: &str = "windows";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right, or from top to bottom. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    /// The size across.
    h: f32,
    down: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = if self.down { rect(0.0, self.x, self.h, w) } else { rect(self.x, 0.0, w, self.h) };
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        if self.down {
            // Smaller, if that is what it takes; the end of what is still too long is left out.
            let size = (size * ((self.h - 6.0) / w).min(1.0)).max(9.0);
            return self.add((size * 1.4).ceil(), |ui, r| ui.center(s, r.inset(3.0, 0.0), size, weight, col));
        }
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
    /// How loud it is, as a line that fills up; upwards where the bar stands.
    fn level(&mut self, long: f32, thick: f32, v: f32, col: Color) {
        let (track, down) = (self.c.track, self.down);
        self.add(long, |ui, r| {
            let line = if down { r.center(thick, long) } else { r.center(long, thick) };
            ui.p.fill(line, thick / 2.0, track);
            let full = if v > 0.0 { (long * v).max(thick) } else { 0.0 };
            let part = if down { rect(line.x, line.bottom() - full, thick, full) } else { rect(line.x, line.y, full, thick) };
            ui.p.fill(part, thick / 2.0, col);
        });
    }
}

/// Is it drawn from top to bottom? What the pill has to say in words lies down and reaches into the screen.
fn down(st: &State, i: Island) -> bool {
    st.bar().edge.upright() && (i != Island::Pill || matches!(st.pill(), Pill::Idle | Pill::Media | Pill::Timer | Pill::Volume))
}
pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    if down(st, i) {
        let h = if i == Island::Pill { thick(st) } else { width(st) };
        let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, down: true };
        island(&mut f, st, ctx, i);
        return (h, f.x.ceil());
    }
    // The pill stands out a little.
    let h = if i == Island::Pill { st.bar().thick } else { height(st) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h, down: false };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, a) = (ui.st, ui.ctx, ui.c, ui.p.area());
    let down = down(st, i);
    let h = if down { a.w } else { a.h };
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        // Its rim is left out, but no more than that: it is also where the island is pulled by.
        let rim = 3.0;
        let s = ui.spot(a.inset(rim, rim), &whole.0, (super::radius(st, &What::Island(i), a) - rim).max(0.0), whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar(Some(i), ctx.other)));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.cfg.ai.detail == Detail::Rings).then(|| s.detail.clone());
        let small = !matches!(i, Island::Pill | Island::Apps) && ctx.small(st, i) > 0;
        // At the side there is no room for much more than numbers.
        if down && i != Island::Pill || small {
            s.tip = Some([&s.label, &s.detail].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(": "));
        }
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, down }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Rings => gauges(st).iter().map(|g| format!("{} {}", g.name, g.both(st))).collect::<Vec<_>>().join(", "),
        Island::Disk => s.disks.first().map_or(String::new(), |d| format!("{}: {} {}", d.letter, bytes(d.free), tr("free"))),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Downloads => st.downloads.iter().map(|d| [download(st, d), progress(d)].join(", ")).collect::<Vec<_>>().join("; "),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", st.plan_name(p), percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Agenda => st.upcoming().map_or(tr("Nothing more today").into(), |(at, what)| format!("{}, {what}", st.clock(minutes(at)))),
        Island::Safe => if st.safe.open.is_some() { tr("Open") } else { tr("Locked") }.into(),
        Island::Mail => plural(st.unread_mail() as u64, "unread message", "unread messages"),
        Island::Todo => plural(st.todos.iter().filter(|t| !t.done).count() as u64, "task", "tasks"),
        Island::Clocks => st.bar().clocks.iter().filter_map(|k| Some(format!("{}: {}", tr(k.zone().0), st.clock(minutes(there(st, *k)?))))).collect::<Vec<_>>().join(", "),
        Island::Battery => st.battery.as_ref().map_or(String::new(), |b| format!("{}%", b.percent)),
        Island::Volume => percent(st.sound.volume),
        Island::Call => st.caller().map_or(String::new(), |a| format!("{}, {}", st.app_name(&a), countdown(st.talked()))),
        Island::Temperature => st.heat.iter().map(|p| format!("{} {}", part_name(p), degrees(st, p.celsius))).collect::<Vec<_>>().join(", "),
        Island::Devices => st.charges().iter().map(|d| format!("{} {}", d.name, charge(d))).collect::<Vec<_>>().join(", "),
        Island::Weather => st.weather.as_ref().map_or(String::new(), |w| {
            let all = [Part::Sky, Part::Feels, Part::Range, Part::Rain, Part::Wind, Part::Humidity];
            format!("{}, {}", degrees(st, w.temp), all.into_iter().filter_map(|p| part(st, w, p)).collect::<Vec<_>>().join(", "))
        }),
        _ => String::new(),
    }
}

/// Is there anything for an island to show?
pub fn present(st: &State, i: Island) -> bool {
    match i {
        Island::Tray => !st.background().is_empty(),
        Island::Battery => st.battery.is_some(),
        Island::Call => st.call.is_some(),
        Island::Downloads => !st.downloads.is_empty(),
        _ => !st.bar().timely.contains(&i) || busy(st, i),
    }
}
/// Has one of those that can wait something to show just now?
fn busy(st: &State, i: Island) -> bool {
    match i {
        Island::Timer => st.timer.is_some(),
        Island::Todo => st.todos.iter().any(|t| !t.done),
        Island::Mail => st.unread_mail() > 0,
        Island::Agenda => st.upcoming().is_some(),
        Island::Devices => !st.gadgets.is_empty(),
        Island::Safe => st.safe.open.is_some(),
        _ => true,
    }
}
/// What an island that is not on the bar for lack of room is called and opens.
pub fn stand_in(st: &State, i: Island) -> (String, Act) {
    let name = super::settings::island_name(i).to_string();
    (name, whole(st, i).map_or(Act::Open(What::Quick(Quick::Main)), |w| w.1))
}
/// How wide the button for those is.
pub const LEFT_OUT: f32 = 26.0;
/// What dances to the music, and how wide it is.
fn dance(st: &State) -> (Look, f32) {
    let look = super::look(st.cfg.home.dance);
    (look, if look == Look::Bars { 26.0 } else { 34.0 })
}
/// The local time in a city.
pub fn there(st: &State, city: City) -> Option<i64> {
    Some(st.now + smooth_platform::util::ahead(city.zone().1, utc(st))?)
}
/// How many icons of background programs the bar shows before the rest goes into Quick settings.
const TRAY: usize = 7;

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Device => {
                let d = st.device.as_ref()?;
                (
                    match d.battery {
                        Some(b) => format!("{}: {b}%", d.name),
                        None => d.name.clone(),
                    },
                    Act::Toggle(What::Quick(Quick::Bluetooth)),
                )
            }
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Music)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Rings => w("PC in rings"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Downloads => w("Downloads"),
        Island::Mail => w("E-mail"),
        Island::Safe => w("Passwords"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Custom => w("Custom widgets"),
        Island::Clocks => w("World clock"),
        Island::Temperature => w("Temperature"),
        Island::Devices => w("Device batteries"),
        Island::Agenda => Some((tr("Next event").into(), Act::Toggle(What::Home))),
        Island::Todo => Some((tr("To do").into(), Act::Todos)),
        Island::Timer => Some(match &st.timer {
            Some(t) if t.paused.is_some() => (tr("Continue").into(), Act::TimerPause),
            Some(_) => (tr("Pause").into(), Act::TimerPause),
            None => (tr("Start focus").into(), Act::Focus),
        }),
        Island::Battery => Some((tr("Battery").into(), Act::Toggle(What::Quick(Quick::Power)))),
        Island::Volume => Some((tr("Volume").into(), Act::Toggle(What::Quick(Quick::Sound)))),
        Island::Call => Some((tr("Go to the call").into(), Act::Caller)),
        // Without a town there is nothing to open but the place to choose one.
        Island::Weather if st.cfg.weather.town.is_none() => Some((tr("Choose your town").into(), Act::Open(What::Settings(Page::Weather)))),
        Island::Weather => Some((tr("Weather").into(), if st.weather.is_some() { Act::Toggle(What::Weather) } else { Act::Open(What::Settings(Page::Weather)) })),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
/// What it is called. The name of a file may be nobody else's business.
pub fn download(st: &State, d: &Download) -> String {
    if st.presenting() {
        tr("Download").into()
    } else if d.file.is_empty() {
        st.app(&d.what).map_or(d.from.into(), |a| a.name.clone())
    } else {
        d.what.clone()
    }
}
/// How much of it is here, in words.
pub fn progress(d: &Download) -> String {
    match d.total {
        Some(t) => tr("{} of {}").replacen("{}", &bytes(d.got), 1).replacen("{}", &bytes(t), 1),
        None => bytes(d.got),
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

/// What a part is called: its own name, or at least what it is.
pub fn part_name(p: &smooth_core::heat::Part) -> String {
    let letters: String = p.letters.iter().map(|l| format!("{l}: ")).collect();
    letters + if p.name.is_empty() { sensor_name(p.kind) } else { &p.name }
}
fn sensor_name(s: Sensor) -> &'static str {
    match s {
        Sensor::Processor => tr("Processor"),
        Sensor::Graphics => tr("Graphics card"),
        Sensor::Disk => tr("Disk"),
        Sensor::Board => tr("Board sensor"),
    }
}
/// So many batteries fit on the bar; a number stands for the rest.
const RINGS: usize = 3;
pub fn charge_color(c: &Palette, d: &Gadget) -> Color {
    match (d.charge.share() * 100.0).round() as u8 {
        _ if d.plugged => c.good,
        0..=10 => c.bad,
        11..=20 => c.warn,
        _ => c.accent,
    }
}
pub fn charge(d: &Gadget) -> String {
    match d.charge {
        Charge::Percent(p) => format!("{p}%"),
        Charge::Step(0) => tr("Empty").into(),
        Charge::Step(1) => tr("Low").into(),
        Charge::Step(2) => tr("Medium").into(),
        Charge::Step(_) => tr("Full").into(),
    }
}
pub fn gadget_glyph(k: smooth_core::gadgets::Kind) -> char {
    use smooth_core::gadgets::Kind::*;
    match k {
        Laptop => g::LAPTOP,
        Headphones => g::HEADPHONES,
        Mouse => g::MOUSE,
        Keyboard => g::KEYBOARD,
        Pad => g::PAD,
        Pen => g::PEN,
        Phone => g::PHONE,
        Other => g::BLUETOOTH,
    }
}
/// The icon font has no thermometer.
pub fn thermometer(p: &Painter, r: Rect, col: Color) {
    let (x, y) = (r.cx(), r.cy());
    p.stroke(rect(x - 3.0, y - 8.0, 6.0, 12.0), 3.0, 1.3, col);
    p.fill(rect(x - 0.9, y - 3.0, 1.8, 7.0), 0.9, col);
    p.circle(x, y + 5.0, 3.8, col);
}

/// One of the rings of the computer.
pub struct Gauge<'a> {
    /// The island that tells more about it; `Rings` for the graphics card, which has none.
    pub island: Island,
    pub name: String,
    /// 0–1. `None`: nobody knows.
    pub load: Option<f32>,
    pub heat: Option<&'a smooth_core::heat::Part>,
}
impl Gauge<'_> {
    /// What the ring shows, and in words: how warm it is where that was chosen and is known, or else how busy.
    pub fn says(&self, st: &State) -> (f32, String) {
        match self.heat.filter(|_| st.bar().rings == Gauges::Heat) {
            Some(p) => (p.load(), degrees(st, p.celsius)),
            None => (self.load.unwrap_or(0.0), self.load.map_or("–".into(), percent)),
        }
    }
    pub fn both(&self, st: &State) -> String {
        let load = self.load.map_or("–".into(), percent);
        self.heat.map_or(load.clone(), |p| format!("{load} · {}", degrees(st, p.celsius)))
    }
}
/// How full a disk is.
pub fn volume<'a>(st: &'a State, d: &smooth_platform::stats::Disk) -> Gauge<'a> {
    Gauge {
        island: Island::Disk,
        name: format!("{} {}:", tr("Disk"), d.letter),
        load: (d.total > 0).then(|| d.total.saturating_sub(d.free) as f32 / d.total as f32),
        heat: st.heat.iter().find(|p| p.letters.contains(&d.letter)),
    }
}
pub fn gauges(st: &State) -> [Gauge<'_>; 4] {
    let s = &st.stats;
    let heat = |k| smooth_core::heat::warmest(&st.heat, k);
    let memory = (s.mem_total > 0).then_some(s.mem_used as f32 / s.mem_total as f32);
    [
        Gauge { island: Island::Cpu, name: tr("Processor").into(), load: Some(s.cpu), heat: heat(Sensor::Processor) },
        Gauge { island: Island::Rings, name: tr("Graphics card").into(), load: s.gpu, heat: heat(Sensor::Graphics) },
        Gauge { island: Island::Memory, name: tr("Memory").into(), load: memory, heat: None },
        s.disks.first().map_or_else(|| Gauge { island: Island::Disk, name: tr("Disk").into(), load: None, heat: None }, |d| volume(st, d)),
    ]
}
/// Windows has no picture for a graphics card: a board with a fan on it.
pub fn gauge_icon(p: &Painter, r: Rect, size: f32, i: Island, col: Color) {
    match i {
        Island::Cpu => p.icon(g::CPU, r, size, col),
        Island::Memory => p.icon(g::MEMORY, r, size, col),
        Island::Disk => p.icon(g::DISK, r, size, col),
        _ => {
            let (q, line) = (r.center(size * 1.1, size * 0.76), size * 0.1);
            p.stroke(q, size * 0.16, line, col);
            p.arc(q.cx() + size * 0.12, q.cy(), size * 0.18, line, 0.0, 1.0, col);
            p.line((q.x + size * 0.2, q.y + size * 0.22), (q.x + size * 0.2, q.bottom() - size * 0.22), line, col);
        }
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

/// The sky as big as text of this size.
fn sky_icon(f: &mut Flow, w: &smooth_core::feeds::Weather, size: f32) {
    let (c, side) = (f.c, (size * 1.4).ceil());
    f.add(side, |ui, r| super::sky::draw(ui.p, &c, r.center(side, side), w.sky, w.day));
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
/// One thing about the weather in a few letters.
fn part(st: &State, w: &smooth_core::feeds::Weather, p: Part) -> Option<String> {
    Some(match p {
        Part::Town => st.cfg.weather.town.as_ref()?.name.clone(),
        Part::Sky => super::widgets::sky_name(w.sky).into(),
        Part::Feels => tr("feels {}").replace("{}", &degrees(st, w.feels)),
        Part::Range => w.days.first().map(|d| format!("{} / {}", degrees(st, d.1), degrees(st, d.2)))?,
        // Of the hours to come, not of a whole day that may be over already.
        Part::Rain => tr("rain {}").replace("{}", &format!("{:.0}%", w.hours.iter().take(6).map(|h| h.3).fold(0.0, f32::max))),
        Part::Wind => format!("{:.0} km/h", w.wind),
        Part::Humidity => tr("humidity {}").replace("{}", &format!("{:.0}%", w.humidity)),
    })
}
fn weather(f: &mut Flow, st: &State, small: bool) {
    let c = f.c;
    let Some(w) = &st.weather else {
        f.add(20.0, |ui, r| super::sky::draw(ui.p, &c, r.center(20.0, 20.0), smooth_core::feeds::Sky::Partly, true));
        if f.down {
            return;
        }
        f.gap(6.0);
        return f.text(if st.cfg.weather.town.is_none() { tr("Choose your town") } else { "…" }, 12.5, 400, c.dim);
    };
    let full = st.cfg.weather.detail == Detailed::Full;
    sky_icon(f, w, if full { 19.0 } else { 15.0 });
    f.gap(if f.down { 2.0 } else { 6.0 });
    f.text(&degrees(st, w.temp), if full { 16.0 } else { 13.0 }, 600, c.text);
    if f.down {
        // Only what is a number; the rest is said when it is pointed at.
        if let (Detailed::Full, Some(d)) = (st.cfg.weather.detail, w.days.first()) {
            f.gap(2.0);
            f.text(&format!("{}/{}", degrees(st, d.1), degrees(st, d.2)), 11.0, 400, c.dim);
        }
        return;
    }
    if small {
        return;
    }
    match st.cfg.weather.detail {
        Detailed::Simple => {}
        Detailed::Full => {
            let join = |v: &[Part]| v.iter().filter_map(|p| part(st, w, *p)).collect::<Vec<_>>().join(" · ");
            let (above, below) = (join(&[Part::Sky, Part::Range]), join(&[Part::Rain, Part::Wind, Part::Humidity]));
            let wide = f.sh.measure(&above, 12.0, 600, None).0.max(f.sh.measure(&below, 11.0, 400, None).0).ceil() + 1.0;
            f.gap(10.0);
            f.add(wide, |ui, r| {
                ui.text(&above, rect(r.x, r.cy() - 16.0, r.w, 17.0), 12.0, 600, c.text);
                ui.text(&below, rect(r.x, r.cy(), r.w, 15.0), 11.0, 400, c.dim);
            });
        }
        Detailed::Own => {
            // Always in the same order, whatever was switched on first.
            for s in Part::ALL.iter().filter(|p| st.cfg.weather.parts.contains(p)).filter_map(|p| part(st, w, *p)) {
                f.gap(9.0);
                f.text(&s, 12.5, 400, c.dim);
            }
        }
    }
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    loud_glyph(st.sound.volume, st.sound.muted)
}
pub fn loud_glyph(volume: f32, muted: bool) -> char {
    match (volume * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    // At the sides there is little enough already.
    let small = if f.down { 0 } else { ctx.small(st, i) };
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Status => {
            let air = if small > 0 { 6.0 } else { 9.0 };
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(air);
                draw(f);
                f.gap(air);
                let r = if f.down { rect(4.0, from, f.h - 8.0, f.x - from) } else { rect(from, 4.0, f.x - from, f.h - 8.0) };
                // A little smaller than its place, so that there is empty bar next to it for the menu with the settings.
                let side = (air * 0.45).round();
                let r = if f.down { r.inset(2.0, side) } else { r.inset(side, 2.0) };
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, st.cfg.look.corners.bar(14.0), act);
                    s.alt = Act::Open(What::Menu(Menu::Bar(Some(Island::Status), ctx.other)));
                    s.detail = detail;
                }
            };
            // Once is enough.
            if let Some(w) = st.weather.as_ref().filter(|_| small < 2 && !st.bar().islands(ctx.other).contains(&Island::Weather)) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    sky_icon(f, w, 14.0);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if let Some(t) = st.typing.as_ref().filter(|_| small < 2) {
                chunk(f, tr("Keyboard language"), t.name.clone(), Act::Typing, &mut |f| f.text(&t.short, 12.5, 600, c.text));
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                // So that nobody forgets that it is on.
                if st.presenting() {
                    f.icon(g::HIDE, 14.0, c.accent);
                    f.gap(7.0);
                }
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    if small < 2 {
                        f.gap(3.0);
                        f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                    }
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            // Nobody else is to see how many there are.
            let n = if st.presenting() { 0 } else { st.unread() };
            let bell = st.cfg.home.notifications;
            let act = if bell && n > 0 { Act::Notes } else { Act::Toggle(What::Home) };
            chunk(f, tr("Home"), now, act, &mut |f| {
                if small == 0 {
                    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                    f.gap(if f.down { 1.0 } else { 7.0 });
                }
                f.sized(&st.time(st.now), &st.time(20 * 3600), 13.5, 600, c.text);
                if bell && small < 2 {
                    f.gap(if f.down { 3.0 } else { 8.0 });
                    // The number lies over the bell, so that the bar stays as it is when something comes.
                    f.add(20.0, |ui, r| {
                        ui.p.icon(g::BELL, rect(r.x, r.y, 16.0, r.h), 14.0, if n > 0 { c.text } else { c.dim });
                        if n > 0 {
                            let b = rect(r.x + 7.0, r.cy() - 11.0, 13.0, 13.0);
                            ui.p.circle(b.cx(), b.cy(), 6.5, c.accent);
                            let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { Color::WHITE };
                            ui.center(&if n > 9 { "9+".into() } else { n.to_string() }, b, 9.0, 700, ink);
                        }
                    });
                }
            });
            f.gap(6.0);
            return;
        }
        Island::Tray => {
            f.gap(8.0);
            let icons = st.background();
            let n = if icons.len() > TRAY { TRAY - 1 } else { icons.len() };
            for i in &icons[..n] {
                f.add(30.0, |ui, r| {
                    let tray = r.center(26.0, 28.0);
                    super::quick::background(ui, *i, tray);
                    ui.picture(&IconRef::File(format!("tray:{i}")), r.center(18.0, 18.0));
                });
            }
            if n < icons.len() {
                f.add(30.0, |ui, r| {
                    ui.p.icon(g::MORE, r, 14.0, c.dim);
                    let s = ui.spot(r.center(26.0, 28.0), tr("More background apps"), 11.0, Act::Toggle(What::Quick(Quick::Main)));
                    s.tip = Some(s.label.clone());
                });
            }
            f.gap(8.0);
            return;
        }
        Island::Call => {
            let (Some(k), Some(app)) = (&st.call, st.caller()) else { return };
            f.gap(9.0);
            f.add(22.0, |ui, r| ui.picture(&IconRef::App(app), r.center(22.0, 22.0)));
            if small == 0 {
                let secs = st.talked();
                f.gap(if f.down { 3.0 } else { 8.0 });
                f.sized(&countdown(secs), if secs < 3600 { "88:88" } else { "8:88:88" }, 13.0, 600, c.good);
            }
            f.gap(if f.down { 3.0 } else { 8.0 });
            let mic = if k.mic_off { (g::MIC_OFF, tr("Turn the microphone on")) } else { (g::MIC, tr("Turn the microphone off")) };
            let sound = if k.sound_off { (g::MUTE, tr("Turn the sound of the call on")) } else { (g::HEADPHONES, tr("Turn the sound of the call off")) };
            for ((glyph, label), off, act) in [(mic, k.mic_off, Act::CallMic(!k.mic_off)), (sound, k.sound_off, Act::CallSound(!k.sound_off))] {
                f.add(30.0, |ui, r| {
                    let r = r.center(28.0, 28.0);
                    ui.p.fill(r, 14.0, if off { c.bad } else { c.track });
                    ui.p.icon(glyph, r, 14.0, if off { Color::WHITE } else { c.text });
                    let s = ui.spot(r, label, 14.0, act);
                    s.role = Role::Toggle(off);
                    s.tip = Some(label.into());
                });
                f.gap(3.0);
            }
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    // A ring sits in the round end like in a socket; anything else needs a little more air.
    let ring = matches!(i, Island::Memory | Island::Disk | Island::Battery | Island::Timer | Island::Devices | Island::Downloads | Island::Rings);
    f.gap(if ring { 9.0 } else { 13.0 });
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            if small > 1 {
                return f.gap(9.0);
            }
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            if small == 0 {
                f.gap(if f.down { 0.0 } else { 6.0 });
                f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
            }
        }
        Island::Rings => {
            for (n, g) in gauges(st).iter().enumerate() {
                let (v, words) = g.says(st);
                f.gap(if n > 0 { 9.0 } else { 0.0 });
                f.add(24.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
                    gauge_icon(ui.p, r, 10.0, g.island, c.dim);
                });
                if small == 0 {
                    f.gap(if f.down { 0.0 } else { 6.0 });
                    f.sized(&words, "88%", 12.5, 600, c.text);
                }
            }
            if small > 0 {
                return f.gap(9.0);
            }
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            if small > 0 {
                return f.gap(13.0);
            }
            f.gap(8.0);
            let down = f.down;
            f.add(if down { 20.0 } else { 52.0 }, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(if down { rect(r.x + 7.0, r.y, r.w - 14.0, r.h) } else { rect(r.x, 11.0, r.w, r.h - 22.0) }, &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, v, g::DISK);
            if small > 1 {
                return f.gap(9.0);
            }
            f.gap(8.0);
            f.text(&bytes(d.free), 13.0, 600, c.text);
            if small == 0 {
                f.gap(if f.down { 0.0 } else { 5.0 });
                f.text(tr("free"), 12.5, 400, c.dim);
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                if f.down || small > 0 {
                    f.gap(if f.down { 0.0 } else { 3.0 });
                    f.sized(&bytes(v as u64), "88.8 MB", 12.5, 400, c.text);
                } else {
                    f.gap(4.0);
                    f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                }
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Downloads => {
            let all = smooth_core::downloads::together(&st.downloads);
            f.add(24.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, all.unwrap_or(0.0), c.accent, c.track);
                ui.p.icon(g::DOWNLOAD, r, 10.0, c.text);
            });
            let rate = st.downloads.iter().map(|d| d.rate).sum();
            let many = st.downloads.len() > 1 && !f.down && small == 0;
            f.gap(if f.down { 2.0 } else { 8.0 });
            match all {
                Some(v) => f.sized(&percent(v), "88%", 13.0, 600, c.text),
                None => f.sized(&bytes(st.downloads.iter().map(|d| d.got).sum()), "88.8 MB", 13.0, 600, c.text),
            }
            if small == 0 {
                f.gap(if f.down { 0.0 } else { 6.0 });
                if f.down {
                    f.sized(&bytes(rate as u64), "88.8 MB", 12.5, 400, c.dim);
                } else {
                    f.sized(&speed(rate), "88.8 MB/s", 12.5, 400, c.dim);
                }
            }
            if many {
                f.gap(6.0);
                f.text(&format!("+{}", st.downloads.len() - 1), 12.0, 400, c.faint);
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if (cfg.detail == Detail::Rings || small > 0) && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(st.plan_name(p), 12.5, 400, c.dim);
                    f.gap(if f.down { 0.0 } else { 5.0 });
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                if !f.down {
                    f.gap(7.0);
                    f.text(tr("AI limits"), 12.5, 400, c.dim);
                }
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            if small > 0 {
                return f.gap(14.0);
            }
            f.gap(if f.down { 0.0 } else { 5.0 });
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, if small > 0 { 1 } else { 3 }) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Custom => {
            f.icon(g::BOLT, 14.0, c.dim);
            f.gap(8.0);
            match st.readings.iter().find(|r| r.ok) {
                Some(r) => {
                    if small == 0 {
                        f.text(&r.name, 12.5, 400, c.dim);
                        f.gap(if f.down { 0.0 } else { 6.0 });
                    }
                    f.text(&format!("{}{}", r.value, if r.unit.is_empty() { String::new() } else { format!(" {}", r.unit) }), 13.0, 600, c.text);
                    let more = st.readings.iter().filter(|r| r.ok).count().saturating_sub(1);
                    if more > 0 && small == 0 {
                        f.gap(6.0);
                        f.text(&format!("+{more}"), 12.0, 400, c.faint);
                    }
                }
                None if f.down => {}
                None => f.text(tr("Custom widgets"), 12.5, 400, c.dim),
            }
        }
        Island::Agenda => {
            f.icon(g::CALENDAR, 15.0, c.dim);
            f.gap(8.0);
            match st.upcoming() {
                Some((at, what)) => {
                    f.text(&st.clock(minutes(at)), 13.0, 600, c.text);
                    if !f.down && small == 0 {
                        f.gap(7.0);
                        let w = f.sh.measure(&what, 13.0, 400, None).0.min(150.0).ceil() + 1.0;
                        f.add(w, |ui, r| ui.text(&what, r, 13.0, 400, c.dim));
                    }
                }
                None if f.down || small > 0 => {}
                None => f.text(tr("Nothing more today"), 12.5, 400, c.dim),
            }
        }
        Island::Safe => f.icon(g::KEY, 15.0, if st.safe.open.is_some() { c.accent } else { c.dim }),
        Island::Mail => {
            let n = st.unread_mail();
            f.icon(g::MAIL, 15.0, if n > 0 { c.accent } else { c.dim });
            if n > 0 {
                f.gap(if f.down { 2.0 } else { 8.0 });
                f.text(&n.to_string(), 13.0, 600, c.text);
            }
        }
        Island::Todo => {
            let n = st.todos.iter().filter(|t| !t.done).count();
            f.icon(g::TODO, 15.0, if n > 0 { c.accent } else { c.dim });
            f.gap(8.0);
            if f.down || small > 0 {
                f.text(&n.to_string(), 13.0, 600, c.text);
            } else if n == 0 {
                f.text(tr("All done"), 12.5, 400, c.dim);
            } else {
                f.text(&n.to_string(), 13.0, 600, c.text);
                f.gap(5.0);
                f.text(smooth_core::i18n::counted(n as u64, "task", "tasks"), 12.5, 400, c.dim);
            }
        }
        Island::Timer => {
            let (v, label, glyph) = match &st.timer {
                Some(t) => (t.left().as_secs_f32() / t.total.max(1) as f32, countdown(t.left().as_secs_f32().ceil() as i64), if t.paused.is_some() { g::PAUSE } else { g::TIMER }),
                None => (0.0, format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes), g::FOCUS),
            };
            f.add(24.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, c.accent, c.track);
                ui.p.icon(glyph, r, 10.0, c.dim);
            });
            // While it runs, the time is what it is there for.
            if small > 0 && st.timer.is_none() {
                return f.gap(9.0);
            }
            f.gap(8.0);
            let like = st.timer.as_ref().map_or(label.clone(), |t| countdown(t.total));
            f.sized(&label, &like, 13.0, 600, c.text);
        }
        Island::Clocks => {
            f.icon(g::GLOBE, 15.0, c.dim);
            if st.bar().clocks.is_empty() && !f.down {
                f.gap(8.0);
                f.text(tr("World clock"), 12.5, 400, c.dim);
            }
            for (k, t) in st.bar().clocks.iter().filter_map(|k| Some((*k, there(st, *k)?))) {
                f.gap(9.0);
                if small == 0 {
                    f.text(tr(k.zone().0), 12.5, 400, c.dim);
                    f.gap(if f.down { 0.0 } else { 5.0 });
                }
                f.sized(&st.clock(minutes(t)), &st.clock(20 * 60), 13.0, 600, c.text);
            }
        }
        Island::Battery => {
            if let Some(b) = &st.battery {
                let col = if b.plugged {
                    c.good
                } else if b.percent <= 10 {
                    c.bad
                } else if b.percent <= 20 {
                    c.warn
                } else {
                    c.accent
                };
                f.add(24.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, b.percent as f32 / 100.0, col, c.track);
                    ui.p.icon(if b.plugged { g::BOLT } else { battery_glyph(b) }, r, 11.0, c.dim);
                });
                if small > 0 {
                    return f.gap(9.0);
                }
                f.gap(8.0);
                f.sized(&format!("{}%", b.percent), "88%", 13.0, 600, c.text);
            }
        }
        Island::Temperature => {
            use smooth_core::heat::{hottest, leading};
            let col = hottest(&st.heat).map(|p| p.load()).filter(|v| *v > 0.8).map_or(c.dim, |v| load_color(&c, v));
            f.add(14.0, |ui, r| thermometer(ui.p, r, col));
            let all = leading(&st.heat);
            if all.is_empty() {
                f.gap(7.0);
                f.sized("–", "88°", 13.0, 600, c.text);
                if small == 0 && !f.down {
                    f.gap(6.0);
                    f.text(tr("Temperature"), 12.5, 400, c.dim);
                }
            }
            for (n, p) in all.iter().enumerate() {
                f.gap(if n > 0 && !f.down { 11.0 } else { 7.0 });
                if small == 0 && !f.down {
                    let what = match p.kind {
                        Sensor::Processor => "CPU",
                        Sensor::Graphics => "GPU",
                        k => sensor_name(k),
                    };
                    f.text(what, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&degrees(st, p.celsius), "88°", 13.0, 600, c.text);
            }
        }
        Island::Devices => {
            let all = st.charges();
            if all.is_empty() {
                f.icon(g::BATTERY[0], 17.0, c.dim);
                if small == 0 && !f.down {
                    f.gap(8.0);
                    f.text(tr("Device batteries"), 12.5, 400, c.dim);
                }
            }
            for (n, d) in all.iter().take(RINGS).enumerate() {
                f.gap(if n > 0 { 9.0 } else { 0.0 });
                f.add(24.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, d.charge.share(), charge_color(&c, d), c.track);
                    ui.p.icon(gadget_glyph(d.kind), r, 11.0, c.dim);
                });
                if small == 0 {
                    f.gap(if f.down { 0.0 } else { 6.0 });
                    f.text(&charge(d), 12.5, 600, c.text);
                }
            }
            if all.len() > RINGS {
                f.gap(8.0);
                f.text(&format!("+{}", all.len() - RINGS), 12.5, 400, c.dim);
            }
        }
        Island::Weather => weather(f, st, small > 0),
        Island::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
            f.gap(8.0);
            if small == 0 {
                f.level(48.0, 5.0, v, if st.sound.muted { c.faint } else { c.accent });
                f.gap(8.0);
            }
            f.sized(&percent(st.sound.volume), "88%", 12.5, 400, c.dim);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            let down = f.down;
            f.add(if down { 60.0 } else { 74.0 }, |ui, r| {
                let r = if down { r.inset(5.0, 0.0) } else { r.inset(0.0, 5.0) };
                let round = st.cfg.look.corners.bar(if down { 19.0 } else { r.h / 2.0 });
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, round, 1.0),
                    None => ui.p.fill(r, round, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// The picture of an app, or its letter until that arrives.
pub fn portrait(st: &State, id: &str) -> Drawn {
    if id == OWN {
        return Drawn::Gear;
    }
    match st.icon(st.bar().icons.get(id).map_or(id, |s| s)) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(st.app_name(id)),
    }
}
/// The picture on the button of Start: ours, the one of Windows or one of the user's own.
fn start(st: &State) -> Drawn {
    match st.bar().icons.get(START).map(|s| s.as_str()) {
        Some(PANES) => Drawn::Panes,
        // Until it is there, or if it is gone, there is still a button to press.
        Some(own) => st.icon(own).map_or(Drawn::Mark, |b| Drawn::Icon(b, 1.0)),
        None => Drawn::Mark,
    }
}
/// The picture of what stands in one place of the bar.
pub fn drawn(st: &State, e: &Entry) -> Drawn {
    match e.folder {
        Some(_) => Drawn::Folder(e.tasks.iter().take(4).map(|t| portrait(st, &t.id)).collect()),
        None => portrait(st, e.id()),
    }
}
/// What it is called, what a click does, and its menu.
pub fn named(st: &State, e: &Entry) -> (String, Act, Act) {
    let id = e.id().to_string();
    match e.folder {
        Some(f) => (f.name.clone(), Act::Folder(id.clone()), Act::Open(What::Menu(Menu::Folder(id)))),
        None if id == OWN => (st.app_name(&id), Act::Own, Act::Open(What::Menu(Menu::App(id)))),
        None => (st.app_name(&id), Act::App(id.clone()), Act::Open(What::Menu(Menu::App(id)))),
    }
}

/// Whether the window in front belongs to it.
fn in_front(st: &State, e: &Entry) -> bool {
    // The one of its apps says so itself.
    if e.folder.is_some() && e.folder == st.open_folder() {
        return false;
    }
    // While they are in front, the keyboard is with us and not with any app.
    match st.gear {
        Some(true) => e.id() == OWN,
        _ => e.tasks.iter().any(|t| t.windows.contains(&st.active)),
    }
}
/// How long the pieces of the mark under an open app are.
fn pieces(mark: Mark, on: bool, windows: usize) -> &'static [f32] {
    match (mark, windows > 1) {
        (Mark::Ground | Mark::Off, _) => &[],
        (Mark::Grow, _) if on => &[16.0],
        (Mark::Grow, true) => &[9.0],
        (Mark::Grow | Mark::Dot, false) => &[4.0],
        (Mark::Dot, true) => &[4.0, 4.0],
        (Mark::Short, false) => &[10.0],
        (Mark::Short, true) => &[7.0, 7.0],
    }
}
/// Before the first and after the last app.
const END: f32 = 5.0;
/// The place of Start in the island of the apps.
pub fn start_place(st: &State, apps: Rect) -> Rect {
    if st.bar().edge.upright() {
        rect(apps.x, apps.y + END, apps.w, slot(st))
    } else {
        rect(apps.x + END, apps.y, slot(st), apps.h)
    }
}
/// How far along its island the app in use is, if it can be seen there.
pub fn front(st: &State, ctx: Ctx) -> Option<f32> {
    let n = st.shown().iter().take(ctx.apps).position(|e| in_front(st, e))?;
    // Start comes before all of them.
    Some(END + slot(st) * (n as f32 + 1.5))
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (slot, icon, high, round) = (slot(st), icon(st), height(st), st.cfg.look.corners.bar(11.0));
    let (edge, down) = (st.bar().edge, f.down);
    let (up, mirror) = mirror(st);
    // As large as a picture and a little more, so that there is empty bar between them.
    let app = icon + 6.0;
    f.gap(END);
    f.add(slot, |ui, r| {
        let a = r.center(app, app);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon).offset(0.0, -up), draw: start(st), magnify: true, mirror });
        let s = ui.spot(a, tr("Start"), round, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let all = st.shown();
    let n = all.len().min(ctx.apps);
    for (i, e) in all[..n].iter().enumerate() {
        let open = e.folder.is_some() && e.folder == st.open_folder();
        f.add(slot, |ui, r| {
            let (name, act, menu) = named(st, e);
            if open {
                // One ground for the folder and what is in it.
                let many = (e.tasks.len() + 1).min(n - i) as f32;
                let all = if down { rect(r.x + 5.0, r.y + 1.0, r.w - 10.0, slot * many - 2.0) } else { rect(r.x + 1.0, r.y + 4.0, slot * many - 2.0, r.h - 8.0) };
                ui.p.fill(all, round + 1.0, c.track);
            }
            let on = in_front(st, e);
            let alert = e.tasks.iter().any(|t| st.alert(t));
            let windows: usize = e.tasks.iter().map(|t| t.windows.len()).sum();
            let count = if windows == 0 { String::new() } else { format!(", {}", plural(windows as u64, "window", "windows")) };
            if st.merge.as_deref() == Some(e.id()) {
                // Let go here and they share a folder.
                ui.p.fill(r.center(slot - 2.0, high - 4.0), round + 1.0, c.accent.alpha(0.4));
            }
            let mark = st.bar().mark;
            if windows > 0 && !open && mark == Mark::Ground {
                let (a, col) = (
                    r.center(app, app),
                    if alert {
                        c.warn.alpha(0.4)
                    } else if on {
                        c.accent.alpha(0.36)
                    } else {
                        c.track
                    },
                );
                ui.p.fill(a, round, col);
                if windows > 1 {
                    ui.p.stroke(a, round, 1.2, c.faint.alpha(0.35));
                }
            }
            let s = ui.spot(r.center(app, app), &format!("{name}{count}"), round, act);
            s.alt = menu;
            s.tip = Some(name);
            s.drag = Some(e.id().into());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0 - up, icon, icon);
            ui.out.sprites.push(Sprite { key: e.id().into(), r: icon, draw: drawn(st, e), magnify: true, mirror });
            if windows > 0 && !open {
                // Switched off, it still tells who calls.
                let all = pieces(if mark == Mark::Off && alert { Mark::Grow } else { mark }, on, windows);
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                // Towards the edge of the screen, like the light under a taskbar button.
                let long = all.iter().sum::<f32>() + 3.0 * all.len().saturating_sub(1) as f32;
                for (k, w) in all.iter().enumerate() {
                    let at = k as f32 * (w + 3.0) - long / 2.0;
                    let r = match edge {
                        Edge::Left if down => rect(2.6, r.cy() + at - 1.0, 3.4, *w),
                        Edge::Right if down => rect(r.w - 6.0, r.cy() + at - 1.0, 3.4, *w),
                        _ => rect(r.cx() + at, r.bottom() - 6.0, *w, 3.4),
                    };
                    let key = if k == 0 { format!("dot:{}", e.id()) } else { format!("dot{k}:{}", e.id()) };
                    ui.out.sprites.push(Sprite { key, r, draw: Drawn::Dot(col), magnify: false, mirror: 0.0 });
                }
            }
        });
    }
    if n < all.len() {
        f.add(slot, |ui, r| {
            let alert = all[n..].iter().flat_map(|e| &e.tasks).any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(app, app), tr("More apps"), round, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    if ctx.left != 0 {
        f.add(LEFT_OUT, |ui, r| {
            let n = ctx.left.count_ones();
            ui.center(&format!("+{n}"), r, 11.5, 600, c.dim);
            let s = ui.spot(r.center(LEFT_OUT, app), tr("Islands that did not fit"), round, Act::Open(What::Menu(Menu::Crowd(ctx.left))));
            s.alt = Act::Open(What::Menu(Menu::Crowd(ctx.left)));
            s.detail = n.to_string();
            s.tip = Some(tr("Islands that did not fit").into());
        });
    }
    f.gap(END);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    // Only a name that was given to us. The account of Windows is nobody's business on the bar.
    let name = &st.cfg.general.name;
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (st.bar().thick - SHOT_H) / 2.0, w, SHOT_H))
}

const MUSIC_KEY: f32 = 30.0;
/// The cover and what is around it.
const MUSIC_HEAD: f32 = 48.0;
/// With the bars, which are the narrowest of the waves.
const MUSIC_REST: f32 = 104.0;
/// How much of the pill the words of a song and what is behind them get: together always the same, whatever is behind
/// them. Also how many buttons there is room for.
fn music_room(all: f32, wave: f32, keys: Option<usize>) -> (f32, usize) {
    let Some(keys) = keys else { return (all - MUSIC_HEAD - 30.0 - wave, 0) };
    let words = |n: usize| all - MUSIC_HEAD - 22.0 - n as f32 * MUSIC_KEY;
    // In a very narrow pill only the one in the middle stays, rather than making it wider.
    let n = if words(keys) < 40.0 { keys.min(1) } else { keys };
    (words(n), n)
}
/// What can be done with the song from the pill.
fn music_keys(t: &smooth_platform::media::Track) -> Vec<(char, &'static str, Cmd)> {
    let play = if t.playing { (g::PAUSE, tr("Pause"), Cmd::Toggle) } else { (g::PLAY, tr("Play"), Cmd::Toggle) };
    [t.can_prev.then(|| (g::PREV, tr("Previous"), Cmd::Prev)), Some(play), t.can_next.then(|| (g::NEXT, tr("Next"), Cmd::Next))].into_iter().flatten().collect()
}

/// The pill at the side of the screen, for what needs no words.
fn standing(f: &mut Flow, st: &State) {
    let c = f.c;
    match (st.pill(), &st.track, &st.timer) {
        (Pill::Media, Some(t), _) => {
            f.gap(9.0);
            f.add(38.0, |ui, r| {
                let r = r.center(38.0, 38.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, st.cfg.look.corners.bar(13.0), 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r.center(30.0, 30.0)),
                }
            });
            f.gap(8.0);
            if st.controls {
                for (gl, name, cmd) in music_keys(t) {
                    f.add(MUSIC_KEY, |ui, r| {
                        ui.icon_button(r.center(MUSIC_KEY, MUSIC_KEY), gl, name, Act::Media(cmd));
                    });
                }
                f.gap(9.0);
            } else {
                let (look, w) = dance(st);
                f.add(w - 6.0, |ui, r| ui.out.wave = Some((r.center(w, 20.0), music_color(st), look)));
                f.gap(15.0);
            }
        }
        (Pill::Timer, _, Some(t)) => {
            let left = t.left().as_secs_f32();
            f.gap(12.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(4.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 14.0, 600, c.text);
            f.gap(2.0);
            f.add(30.0, |ui, r| {
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r.center(30.0, 30.0), gl, l, Act::TimerPause);
            });
            f.gap(9.0);
        }
        (Pill::Volume, _, _) => {
            let v = st.loudness();
            f.gap(14.0);
            f.sized(&percent(v), "100%", 12.5, 600, c.text);
            f.gap(8.0);
            f.level(110.0, 6.0, v, c.accent);
            f.gap(10.0);
            volume_of(f, st);
            f.gap(15.0);
        }
        _ => {
            f.gap(18.0);
            f.add(20.0, |ui, r| ui.p.icon(g::HOME, r, 18.0, c.accent));
            f.gap(18.0);
        }
    }
}

/// Whose volume it is: the app's own icon, or a loudspeaker for everything.
fn volume_of(f: &mut Flow, st: &State) {
    match &st.volume_app {
        Some(app) => f.add(20.0, |ui, r| ui.picture(&IconRef::App(app.clone()), r.center(20.0, 20.0))),
        None => f.icon(volume_glyph(st), 16.0, f.c.text),
    }
}
fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    if f.down {
        return standing(f, st);
    }
    match st.pill() {
        Pill::Idle => {
            let words = greeting(st);
            // Made wider by hand, it stays in the middle.
            let own = 55.0 + f.sh.measure(&words, 13.5, 600, None).0;
            let more = ((st.bar().pill_width - own) / 2.0).max(0.0).floor();
            f.gap(18.0 + more);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&words, 13.5, 600, c.text);
            f.gap(20.0 + more);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 if !st.presenting() => a.title.clone(),
                _ if waits => plural(n, "agent is waiting for you", "agents are waiting for you"),
                _ => plural(n, "agent working", "agents working"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 || st.presenting() {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                let (above, below) = lines(r);
                ui.text(&title, above, 13.0, 600, c.text);
                ui.text(doing(a.phase), below, 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, st.cfg.look.corners.bar(9.0), 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            // Always the same, whatever is sung or played, so that the bar does not jump about: also while the words
            // of a song are on their way, and when it has none.
            let own = if st.cfg.home.words && st.cfg.home.lyrics { WORDS } else { NAME };
            let all = if st.bar().pill_width > 0.0 { st.bar().pill_width } else { own + MUSIC_REST };
            let mut keys = music_keys(t);
            let (look, wave) = dance(st);
            // The buttons take their room from the words, so that the pill stays as it is under the pointer.
            let (shown, fit) = music_room(all, wave, st.controls.then_some(keys.len()));
            if fit < keys.len() {
                keys.retain(|k| k.2 == Cmd::Toggle);
            }
            f.add(shown, |ui, r| {
                if let Some((now, then)) = st.words() {
                    return sung(ui, r, now, then);
                }
                let full = ui.p.measure(&t.title, 13.0, 600);
                let second = st.lyric().unwrap_or(&t.artist);
                let (title, artist) = if second.is_empty() { (r, None) } else { (lines(r).0, Some(lines(r).1)) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.look.animations && !st.cfg.look.light {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    match st.lyric() {
                        Some(line) => verse(ui, line, &[a], 11.5, 400, music_color(st)),
                        None => ui.text(second, a, 11.5, 400, c.dim),
                    }
                }
            });
            if st.controls {
                f.gap(10.0);
                for (gl, name, cmd) in keys {
                    f.add(MUSIC_KEY, |ui, r| {
                        ui.icon_button(r.center(MUSIC_KEY, MUSIC_KEY), gl, name, Act::Media(cmd));
                    });
                }
                f.gap(12.0);
            } else {
                f.gap(14.0);
                f.add(wave, |ui, r| ui.out.wave = Some((r.center(wave, 20.0), music_color(st), look)));
                f.gap(16.0);
            }
        }
        Pill::Device => {
            let Some(d) = &st.device else { return };
            f.gap(14.0);
            f.icon(g::HEADPHONES, 16.0, c.accent);
            f.gap(9.0);
            let w = f.sh.measure(&d.name, 13.0, 600, None).0.clamp(50.0, 210.0).ceil() + 2.0;
            f.add(w, |ui, r| ui.text(&d.name, r, 13.0, 600, c.text));
            if let Some(b) = d.battery {
                f.gap(8.0);
                f.text(&format!("{b}%"), 13.0, 600, if b <= 15 { c.bad } else { c.dim });
            }
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                let (above, below) = lines(r);
                ui.text(title, above, 13.0, 600, c.text);
                ui.text(sub, below, 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = st.loudness();
            f.gap(16.0);
            volume_of(f, st);
            f.gap(12.0);
            f.level(130.0, 6.0, v, c.accent);
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let what = if st.presenting() { tr("Event") } else { &e.title };
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(what, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(what, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// The picture of whoever a notification is from.
pub fn whose(ui: &mut Ui, n: &smooth_platform::notify::Note, r: Rect) {
    let k = r.h / 34.0;
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r),
        Some(picked) => ui.p.fill(r.center(30.0 * k, 30.0 * k), 9.0 * k, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0 * k, 26.0 * k)),
        None => ui.p.icon(g::BELL, r, 20.0 * k, ui.c.dim),
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::PILL;
    #[test]
    fn the_pill_is_as_wide_whatever_is_behind_the_words() {
        for all in [PILL.0, 200.0, 240.0, NAME + MUSIC_REST, WORDS + MUSIC_REST, PILL.1] {
            for wave in [26.0, 34.0] {
                let (words, none) = music_room(all, wave, None);
                assert_eq!((MUSIC_HEAD + words + 30.0 + wave, none), (all, 0));
                assert!(words >= 40.0);
                for keys in 1..=3 {
                    let (words, n) = music_room(all, wave, Some(keys));
                    assert_eq!(MUSIC_HEAD + words + 22.0 + n as f32 * MUSIC_KEY, all);
                    assert!(words >= 40.0 && (n == keys || n == 1), "{all} {keys}: {words} {n}");
                }
            }
        }
    }
    #[test]
    fn a_line_is_broken_into_words_in_their_places() {
        // Every sign is ten wide.
        let put = |text: &str, rows: &[Rect]| broken(text, rows, |t| t.chars().count() as f32 * 10.0);
        let (one, two) = (rect(0.0, 0.0, 200.0, 17.0), rect(0.0, 17.0, 200.0, 17.0));
        let seen = |v: &[(String, Rect)]| v.iter().map(|(t, r)| (t.clone(), r.x, r.y)).collect::<Vec<_>>();
        let is = |t: &str, x: f32, y: f32| (t.to_string(), x, y);
        assert_eq!(seen(&put("in the  way", &[one])), [is("in", 0.0, 0.0), is("the", 30.0, 0.0), is("way", 70.0, 0.0)]);
        // Exactly full, then on with the next row.
        assert_eq!(seen(&put("0123456789 012345678 on", &[one, two])).last(), Some(&is("on", 0.0, 17.0)));
        // What is left over stays in one piece, with enough room for its dots.
        let v = put("0123456789 0123456 and more", &[one]);
        assert_eq!(seen(&v), [is("0123456789", 0.0, 0.0), is("0123456 and more", 110.0, 0.0)]);
        assert_eq!(v[1].1.right(), 200.0);
        assert_eq!(seen(&put("0123456789012345678901234 x", &[one, two])), [is("0123456789012345678901234 x", 0.0, 0.0)]);
        assert_eq!(seen(&put("夜に駆ける", &[one])), [is("夜に", 0.0, 0.0), is("駆け", 20.0, 0.0), is("る", 40.0, 0.0)]);
        assert_eq!(put("שלום עולם", &[one]).len(), 1);
        for text in ["", "  ", "one", "one two three four five six seven eight nine ten eleven twelve"] {
            for rows in [&[one][..], &[one, two]] {
                let v = put(text, rows);
                assert!(v.iter().all(|(_, r)| r.right() <= 201.5), "{text}: {v:?}");
                assert_eq!(v.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" "), text.trim(), "nothing is lost");
            }
        }
    }
    #[test]
    fn the_mirror_stays_on_its_island() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
        let mut st = State::new(Default::default(), look);
        assert_eq!(mirror(&st), (0.0, 0.0));
        st.cfg.bar.reflect = true;
        for thick in [40.0, 46.0, 64.0] {
            st.cfg.bar.thick = thick;
            let ((up, share), free) = (mirror(&st), (height(&st) - icon(&st)) / 2.0);
            assert!(up > 0.0 && up < free - 1.0, "{up} of {free}");
            assert!(share > 0.3 && share < 0.6 && (share * icon(&st) - free - up).abs() < 0.01, "{share}");
        }
        st.cfg.bar.edge = Edge::Left;
        assert_eq!(mirror(&st), (0.0, 0.0));
    }
    #[test]
    fn pictures_and_marks_have_room() {
        use smooth_core::config::{Size, Spacing};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
        let mut st = State::new(Default::default(), look);
        // As it was before there was a choice.
        assert_eq!((icon(&st), slot(&st)), (26.0, 42.0));
        for thick in [40.0, 46.0, 64.0] {
            st.cfg.bar.thick = thick;
            for size in [Size::Small, Size::Normal, Size::Large] {
                st.cfg.bar.picture = size;
                for space in [Spacing::Compact, Spacing::Normal, Spacing::Wide] {
                    st.cfg.bar.app_spacing = Some(space);
                    assert!(icon(&st) + 6.0 <= height(&st).min(slot(&st)), "{thick} {size:?} {space:?}");
                    for m in Mark::ALL {
                        for (on, windows) in [(false, 1), (true, 1), (false, 5), (true, 5)] {
                            let p = pieces(*m, on, windows);
                            assert!(p.iter().sum::<f32>() + 3.0 * p.len().saturating_sub(1) as f32 <= icon(&st), "{m:?}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn a_click_on_the_song_opens_what_was_chosen() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let opens = |st: &State| match whole(st, Island::Pill) {
            Some((_, Act::Toggle(w))) => w,
            _ => panic!("the pill opens nothing"),
        };
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "A song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            shuffle: None,
            repeat: None,
            sources: 1,
        });
        assert_eq!(opens(&st), What::Music);
        // Without a song there is no cover to show.
        st.track = None;
        assert_eq!(opens(&st), What::Home);
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(spaced("482913"), "482 913");
        assert_eq!(spaced("1234"), "1234");
        assert_eq!(spaced("AB-12-CD"), "AB-12-CD");
    }
}
