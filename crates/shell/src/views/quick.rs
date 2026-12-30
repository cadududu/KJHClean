//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::config::{Light, QuickLook};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

pub const W: f32 = 384.0;
/// With Home next to it.
pub const BOTH: f32 = W + SIDE + PAD * 2.0;
const SIDE: f32 = 400.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 5;
/// How tall the parts of the first page are.
const ROW: f32 = 40.0;
pub const LEVEL: f32 = 40.0;
const TOOL: f32 = 64.0;
const TRAY_ROW: f32 = 56.0;
/// The line that opens the ones out of the list.
const TRAY_MORE: f32 = 32.0;
const FOOT: f32 = 34.0;
/// A hairline between two groups, with the air around it.
const RULE: f32 = 17.0;

/// The icon of a program in the background. Clicks go to the program; the right ones open a menu of ours.
pub fn background(ui: &mut Ui, i: usize, q: Rect) {
    let t = &ui.st.tray[i];
    // Some tell which account or file they are busy with.
    let tip = if t.tip.is_empty() || ui.st.presenting() { ui.st.tray_name(i) } else { t.tip.replace(['\r', '\n'], " ") };
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::Open(What::Menu(Menu::Tray((t.hwnd, t.uid))));
    s.tip = Some(tip);
}
pub fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    let shown = |s: &&smooth_platform::power::Screen| match st.cfg.bar.brightness {
        Light::Laptop => s.own,
        Light::Always => true,
        Light::Never => false,
    };
    st.screens.iter().filter(shown).find(|s| s.monitor == ctx.monitor).or(st.screens.iter().find(shown))
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let joined = q == Quick::Main && st.joined(ctx.w);
    let h = match q {
        Quick::Main => PAD * 2.0 + height(st, ctx, st.cfg.home.quick),
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + st.sound.sessions.len().max(1) as f32 * 56.0).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    let h = if joined { h.max(super::home::column(st) + PAD * 2.0) } else { h };
    (if joined { BOTH } else { W }, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main if ui.st.joined(ui.ctx.w) => {
            let mut left = a;
            let right = left.cut_right(SIDE);
            let line = left.cut_right(PAD * 2.0);
            ui.p.fill(rect(line.cx(), a.y, 1.0, a.h), 0.0, ui.c.line);
            super::home::beside(ui, right);
            main(ui, left);
        }
        Quick::Main => main(ui, a),
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + st.sound.sessions.len().max(1) as f32 * 56.0));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A line of a list, as in the panels of the other islands: what it is on the left, how it is on the right.
fn row(ui: &mut Ui, mut r: Rect, l: Link) {
    let c = ui.c;
    ui.spot(r, &format!("{}: {}", l.title, l.sub), 12.0, l.open);
    r = r.inset(8.0, 0.0);
    ui.p.icon(l.glyph, r.cut_left(20.0), 16.0, if l.on { c.accent } else { c.dim });
    r.cut_left(12.0);
    // The arrows and the switches stand below each other.
    let end = r.cut_right(42.0);
    match l.flip {
        Some(act) => ui.toggle(end, l.on, l.title, act),
        None => ui.p.icon(g::RIGHT, rect(end.right() - 16.0, end.y, 16.0, end.h), 11.0, c.faint),
    }
    r.cut_right(10.0);
    let w = ui.p.measure(l.title, 13.0, 600) + 12.0;
    ui.text(l.title, r.cut_left(w), 13.0, 600, c.text);
    ui.right(l.sub, r, 12.5, 400, c.dim);
}

/// The icon, a line to drag and the number. The icon of the volume also mutes it.
pub fn level(ui: &mut Ui, r: Rect, value: f32, glyph: char, label: &str, slide: Slide, mute: Option<bool>) {
    let c = ui.c;
    let v = value.clamp(0.0, 1.0);
    let mut a = r.inset(2.0, 0.0);
    let i = a.cut_left(32.0).center(32.0, 32.0);
    ui.p.icon(glyph, i, 16.0, if mute == Some(true) { c.dim } else { c.text });
    if let Some(m) = mute {
        ui.spot(i, if m { tr("Unmute") } else { tr("Mute") }, 16.0, Act::Mute).role = Role::Toggle(m);
    }
    ui.right(&percent(v), a.cut_right(44.0).inset(6.0, 0.0), 12.5, 600, c.dim);
    // No taller than this, or the ends of the line would no longer be its ends.
    let hold = rect(a.x + 8.0, a.cy() - 13.0, a.w - 16.0, 26.0);
    let line = rect(hold.x, hold.cy() - 2.0, hold.w, 4.0);
    ui.p.fill(line, 2.0, c.track);
    ui.p.fill(rect(line.x, line.y, (line.w * v).max(4.0), 4.0), 2.0, c.accent);
    ui.p.circle(line.x + line.w * v, line.cy(), 6.0, c.accent.mix(c.text, 0.35));
    let s = ui.spot(hold, label, 0.0, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

/// An icon with its name below. What is on is marked like an open app on the bar.
fn tool(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.icon(glyph, rect(r.x, r.y + 5.0, r.w, 22.0), 17.0, if lit { c.accent } else { c.text });
    if lit {
        ui.p.fill(rect(r.cx() - 7.0, r.y + 29.0, 14.0, 3.0), 1.5, c.accent);
    }
    // A long name takes two lines.
    let style = TextStyle { wrap: true, ..Ui::style(11.0, if lit { 600 } else { 400 }, if lit { c.text } else { c.dim }, Align::Center) };
    ui.p.text(label, rect(r.x + 3.0, r.y + 34.0, r.w - 6.0, 30.0), style);
    let s = ui.spot(r.inset(1.0, 0.0), label, 12.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

fn rule(ui: &Ui, a: &mut Rect) {
    let r = a.cut_top(RULE);
    ui.p.fill(rect(r.x + 4.0, r.y + 8.0, r.w - 8.0, 1.0), 0.0, ui.c.line);
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// A connection or a device: what it is, how it is, and where it leads.
pub struct Link<'a> {
    pub glyph: char,
    pub title: &'a str,
    pub sub: &'a str,
    pub on: bool,
    pub open: Act,
    /// Those that can be switched on and off.
    pub flip: Option<Act>,
}
/// Network, Bluetooth, sound and power, the same in every look.
pub fn links(st: &State) -> [Link<'_>; 4] {
    let n = &st.net;
    let page = |q| Act::Open(What::Quick(q));
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    let net = match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            let (glyph, sub) = if on { (net_glyph(st), name) } else { (g::WIFI[0], tr("Off")) };
            Link { glyph, title: "Wi-Fi", sub, on, open: page(Quick::Wifi), flip: Some(Act::Wifi(!on)) }
        }
        w => {
            let open = if w.is_some() { page(Quick::Wifi) } else { Act::Url("ms-settings:network".into()) };
            Link { glyph: net_glyph(st), title: tr("Network"), sub: name, on: n.online, open, flip: None }
        }
    };
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    let blue = Link { glyph: g::BLUETOOTH, title: "Bluetooth", sub, on: bt, open: page(Quick::Bluetooth), flip: n.bluetooth.map(|_| Act::Bluetooth(!bt)) };
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    let sound = Link {
        glyph: if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        title: tr("Sound"),
        sub: out.map_or(tr("No output"), |d| &d.name),
        on: !st.sound.muted && out.is_some(),
        open: page(Quick::Sound),
        flip: None,
    };
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    let power = Link { glyph: if saver { g::LEAF } else { g::SPEED }, title: tr("Power"), sub: plan, on: saver, open: page(Quick::Power), flip: None };
    [net, blue, sound, power]
}

/// Four switches and then four that only lead somewhere.
pub fn tools(st: &State, dark: bool) -> [(char, &'static str, Option<bool>, Act); 8] {
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let theme = Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }));
    [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::HIDE, tr("Presentation"), Some(st.presenting()), Act::Set(Rc::new(|c| c.alerts.presenting ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if dark { tr("Dark") } else { tr("Light") }, Some(dark), theme),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
    ]
}

/// How tall the programs in the background are, with the ones out of the list if those are shown.
pub fn programs_height(st: &State) -> f32 {
    let rows = |n: usize| n.div_ceil(TRAY_COLS) as f32 * TRAY_ROW;
    let (shown, tucked) = (st.background().len(), st.tucked().len());
    let list = if shown > 0 { 26.0 + rows(shown) } else { 0.0 };
    let more = if tucked > 0 { TRAY_MORE + if st.tray_open { rows(tucked) } else { 0.0 } } else { 0.0 };
    list + more
}
pub fn programs(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let (icons, tucked) = (st.background(), st.tucked());
    let grid = |ui: &mut Ui, a: &mut Rect, icons: &[usize], faint: bool| {
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(TRAY_ROW).columns(TRAY_COLS, 0.0)) {
                background(ui, *i, r.inset(1.0, 1.0));
                ui.picture(&IconRef::File(format!("tray:{i}")), rect(r.cx() - 10.0, r.y + 8.0, 20.0, 20.0));
                ui.center(&st.tray_name(*i), rect(r.x + 4.0, r.y + 33.0, r.w - 8.0, 16.0), 11.0, 400, if faint { c.faint } else { c.dim });
            }
        }
    };
    if !icons.is_empty() {
        let mut top = a.cut_top(26.0).inset(8.0, 0.0);
        ui.right(&icons.len().to_string(), top.cut_right(30.0), 12.5, 400, c.dim);
        ui.text(tr("In the background"), top, 12.5, 600, c.dim);
        grid(ui, a, &icons, false);
    }
    if !tucked.is_empty() {
        let r = a.cut_top(TRAY_MORE);
        ui.spot(r.inset(0.0, 1.0), tr("Hidden from the list"), 11.0, Act::TrayHidden).role = Role::Toggle(st.tray_open);
        let mut r = r.inset(8.0, 0.0);
        ui.p.icon(g::HIDE, r.cut_left(20.0), 13.0, c.dim);
        r.cut_left(6.0);
        ui.p.icon(if st.tray_open { g::DOWN } else { g::RIGHT }, r.cut_right(16.0), 10.0, c.faint);
        ui.right(&tucked.len().to_string(), r.cut_right(30.0), 12.5, 400, c.dim);
        ui.text(tr("Hidden from the list"), r, 12.5, 400, c.dim);
        if st.tray_open {
            grid(ui, a, &tucked, true);
        }
    }
}

/// How tall the end of the page is: the programs in the background and the last line.
pub fn end_height(st: &State) -> f32 {
    let programs = programs_height(st);
    (if programs > 0.0 { RULE + programs } else { 0.0 }) + RULE + FOOT
}
pub fn end(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if programs_height(st) > 0.0 {
        rule(ui, &mut a);
        programs(ui, &mut a);
    }

    // At the very bottom, also when Home next to it is taller.
    let mut foot = a.cut_bottom(FOOT);
    ui.p.fill(rect(foot.x + 4.0, foot.y - 9.0, foot.w - 8.0, 1.0), 0.0, c.line);
    foot.cut_left(6.0);
    for (glyph, label, act) in [
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::SETTINGS, tr("Settings"), Act::Settings),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::ACCESS, tr("Accessibility"), Act::Url("ms-settings:easeofaccess".into())),
    ] {
        let r = foot.cut_right(FOOT);
        ui.icon_button(r, glyph, label, act).tip = Some(label.into());
    }
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::date::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&format!("{}%{left}", b.percent), foot, 12.0, 400, c.text);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(18.0), 14.0, c.warn);
        foot.cut_left(5.0);
        ui.text(&format!("{} {}", st.app_name(m), tr("is listening")), foot, 12.0, 400, c.text);
    }
}

/// How tall the first page is in one of its looks, without the edges of the panel.
fn height(st: &State, ctx: Ctx, look: QuickLook) -> f32 {
    let light = brightness(st, ctx).is_some();
    match look {
        QuickLook::Before => super::quick_before::height(st, ctx),
        QuickLook::Lines => 4.0 * ROW + RULE + (1.0 + light as u8 as f32) * LEVEL + RULE + 2.0 * TOOL + end_height(st),
        QuickLook::Blocks => super::quick_blocks::height(light) + end_height(st),
        QuickLook::Shapes => super::quick_shapes::HEIGHT + end_height(st),
    }
}

/// A small picture of the first page in one of its looks, with what it would show now. What does not fit is cut off.
pub fn preview(ui: &mut Ui, r: Rect, look: QuickLook) {
    let (st, ctx) = (ui.st, ui.ctx);
    let high = height(st, ctx, look) + PAD * 2.0;
    let k = r.w / W;
    ui.p.clip(r);
    ui.p.miniature(rect(r.x, r.y, r.w, high * k), k, |p| {
        let mut small = Ui::new(p, st, ctx);
        let a = small.p.area().inset(PAD, PAD);
        page(&mut small, a, look);
    });
    ui.p.unclip();
}

fn main(ui: &mut Ui, a: Rect) {
    page(ui, a, ui.st.cfg.home.quick);
}
fn page(ui: &mut Ui, a: Rect, look: QuickLook) {
    match look {
        QuickLook::Before => super::quick_before::main(ui, a),
        QuickLook::Lines => lines(ui, a),
        QuickLook::Blocks => super::quick_blocks::main(ui, a),
        QuickLook::Shapes => super::quick_shapes::main(ui, a),
    }
}

fn lines(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    for l in links(st) {
        row(ui, a.cut_top(ROW), l);
    }
    rule(ui, &mut a);
    if let Some(s) = brightness(st, ui.ctx) {
        level(ui, a.cut_top(LEVEL), s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor), None);
    }
    let muted = st.sound.muted;
    level(ui, a.cut_top(LEVEL), if muted { 0.0 } else { st.sound.volume }, volume_glyph(st), tr("Volume"), Slide::Volume, Some(muted));
    rule(ui, &mut a);
    let mut all = tools(st, ui.c.dark).into_iter();
    for _ in 0..2 {
        for (r, (glyph, label, on, act)) in a.cut_top(TOOL).columns(4, 0.0).into_iter().zip(all.by_ref()) {
            tool(ui, r, glyph, label, on, act);
        }
    }
    end(ui, a);
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&format!("{}%", b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| format!("{} {}", smooth_core::date::span(m as i64 * 60), tr("left")))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

/// How loud one app is.
pub fn player(ui: &mut Ui, mut r: Rect, s: &smooth_platform::audio::Session) {
    let (st, c) = (ui.st, ui.c);
    r = r.inset(4.0, 2.0);
    let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
    let i = r.cut_left(32.0).center(30.0, 30.0);
    if s.exe.is_empty() {
        ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
    } else {
        ui.picture(&IconRef::App(s.exe.clone()), i);
    }
    ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
    r.cut_left(12.0);
    let mut top = r.cut_top(24.0);
    ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
    ui.text(&name, top, 12.5, 600, c.text);
    let line = r.cut_top(18.0);
    let v = if s.muted { 0.0 } else { s.volume };
    let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
    ui.p.fill(b, 3.0, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
    ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
    let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.secret(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&format!("{b}%"), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            if st.sound.sessions.is_empty() {
                ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
            }
            for s in &st.sound.sessions {
                player(ui, a.cut_top(56.0), s);
            }
        }
        Quick::Main => super::home::body(ui),
        _ => {}
    }
}
