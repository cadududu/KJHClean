//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::config::Light;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

pub const W: f32 = 384.0;
/// With Home next to it.
pub const BOTH: f32 = W + SIDE + PAD * 2.0;
const SIDE: f32 = 400.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 9;
/// How tall the parts of the first page are.
const CARD: f32 = 86.0;
const LEVEL: f32 = 40.0;
const SWITCH: f32 = 90.0;
const SHORTCUT: f32 = 66.0;
const TRAY_ROW: f32 = 38.0;
const FOOT: f32 = 34.0;
/// Between two cards of a kind, and between one kind and the next.
const NEAR: f32 = 8.0;
const APART: f32 = 12.0;

/// The icon of a program in the background. Clicks go to the program, right ones too.
pub fn background(ui: &mut Ui, i: usize, q: Rect) {
    let t = &ui.st.tray[i];
    // Some tell which account or file they are busy with.
    let tip = if t.tip.is_empty() || ui.st.presenting() { tr("App in the background").to_string() } else { t.tip.replace(['\r', '\n'], " ") };
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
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
        Quick::Main if st.cfg.home.old_quick => PAD * 2.0 + super::quick_before::height(st, ctx),
        Quick::Main => {
            let levels = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let rows = st.background().len().div_ceil(TRAY_COLS) as f32;
            let tray = if rows > 0.0 { 30.0 + rows * TRAY_ROW + 6.0 + APART } else { 0.0 };
            PAD * 2.0 + 2.0 * CARD + NEAR + APART + levels * LEVEL + 8.0 + APART + SWITCH + NEAR + SHORTCUT + APART + tray + FOOT
        }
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

/// A connection: the card switches, the arrow in its corner leads further. The name gets the whole width.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 18.0, if on { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &format!("{title}: {sub}"), 18.0, act);
    s.role = Role::Toggle(on);
    let i = rect(r.x + 11.0, r.y + 10.0, 34.0, 34.0);
    ui.p.circle(i.cx(), i.cy(), 17.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    if let Some(m) = more {
        let b = rect(r.right() - 42.0, r.y + 6.0, 36.0, 36.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(b, &format!("{title}: {}", tr("more")), 18.0, m);
    }
    let a = r.inset(13.0, 0.0);
    ui.text(title, rect(a.x, r.y + 46.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, r.y + 63.0, a.w, 16.0), 11.5, 400, c.dim);
}

/// The icon, a line to drag and the number. The icon of the volume also mutes it.
fn level(ui: &mut Ui, r: Rect, value: f32, glyph: char, label: &str, slide: Slide, mute: Option<bool>) {
    let c = ui.c;
    let v = value.clamp(0.0, 1.0);
    let mut a = r.inset(8.0, 0.0);
    let i = a.cut_left(32.0).center(32.0, 32.0);
    ui.p.icon(glyph, i, 16.0, if mute == Some(true) { c.dim } else { c.text });
    if let Some(m) = mute {
        ui.spot(i, if m { tr("Unmute") } else { tr("Mute") }, 16.0, Act::Mute).role = Role::Toggle(m);
    }
    ui.right(&percent(v), a.cut_right(42.0).inset(4.0, 0.0), 12.0, 600, c.dim);
    // No taller than this, or the ends of the line would no longer be its ends.
    let hold = a.inset(12.0, 0.0).center(a.w - 24.0, 26.0);
    let line = rect(hold.x, hold.cy() - 4.0, hold.w, 8.0);
    ui.p.fill(line, 4.0, c.track);
    ui.p.fill(rect(line.x, line.y, (line.w * v).max(8.0), 8.0), 4.0, c.accent);
    ui.p.circle(line.x + line.w * v, line.cy(), 8.5, c.accent.mix(c.text, 0.35));
    let s = ui.spot(hold, label, 0.0, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

/// A name under an icon; a long one takes two lines.
fn caption(ui: &Ui, s: &str, r: Rect, weight: u16, color: Color) {
    ui.p.text(s, r, TextStyle { wrap: true, ..Ui::style(11.0, weight, color, Align::Center) });
}

/// Something that is on or off: a round button.
fn switch(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.circle(r.cx(), r.y + 32.0, 22.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, rect(r.x, r.y + 10.0, r.w, 44.0), 18.0, if on { c.on_accent } else { c.text });
    caption(ui, label, rect(r.x + 2.0, r.y + 57.0, r.w - 4.0, 30.0), if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    ui.spot(r.inset(2.0, 3.0), label, 15.0, act).role = Role::Toggle(on);
}

/// Something that opens.
fn shortcut(ui: &mut Ui, r: Rect, glyph: char, label: &str, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 15.0, c.card);
    ui.p.icon(glyph, rect(r.x, r.y + 10.0, r.w, 24.0), 17.0, c.text);
    caption(ui, label, rect(r.x + 3.0, r.y + 34.0, r.w - 6.0, 30.0), 400, c.dim);
    ui.spot(r, label, 15.0, act);
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    if ui.st.cfg.home.old_quick {
        return super::quick_before::main(ui, a);
    }
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let row = a.cut_top(CARD).columns(2, NEAR);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(NEAR);
    let row = a.cut_top(CARD).columns(2, NEAR);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    wide(ui, row[1], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    a.cut_top(APART);

    let screen = brightness(st, ui.ctx);
    let card = a.cut_top(LEVEL * (1.0 + screen.is_some() as u8 as f32) + 8.0);
    ui.p.fill(card, 18.0, c.card);
    let mut levels = card.inset(0.0, 4.0);
    if let Some(s) = screen {
        level(ui, levels.cut_top(LEVEL), s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor), None);
    }
    let muted = st.sound.muted;
    level(ui, levels.cut_top(LEVEL), if muted { 0.0 } else { st.sound.volume }, volume_glyph(st), tr("Volume"), Slide::Volume, Some(muted));
    a.cut_top(APART);

    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let dark = c.dark;
    let switches: [(char, &str, bool, Act); 4] = [
        (g::BELL, tr("Quiet"), st.cfg.alerts.do_not_disturb, Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::HIDE, tr("Presentation"), st.presenting(), Act::Set(Rc::new(|c| c.alerts.presenting ^= true))),
        (g::FOCUS, tr("Focus"), focus, if focus { Act::TimerStop } else { Act::Focus }),
        (
            g::BRUSH,
            if dark { tr("Dark") } else { tr("Light") },
            dark,
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark })),
        ),
    ];
    let card = a.cut_top(SWITCH);
    ui.p.fill(card, 18.0, c.card);
    for ((glyph, label, on, act), r) in switches.into_iter().zip(card.columns(4, 0.0)) {
        switch(ui, r, glyph, label, on, act);
    }
    a.cut_top(NEAR);
    let shortcuts: [(char, &str, Act); 4] = [
        (g::PICTURE, tr("Screenshot"), Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), Act::ColorPicker),
        (g::NIGHT, tr("Night light"), Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
    ];
    for ((glyph, label, act), r) in shortcuts.into_iter().zip(a.cut_top(SHORTCUT).columns(4, NEAR)) {
        shortcut(ui, r, glyph, label, act);
    }
    a.cut_top(APART);

    let icons = st.background();
    if !icons.is_empty() {
        let card = a.cut_top(30.0 + icons.len().div_ceil(TRAY_COLS) as f32 * TRAY_ROW + 6.0);
        ui.p.fill(card, 18.0, c.card);
        let mut b = card.inset(6.0, 0.0);
        let mut top = b.cut_top(30.0).inset(8.0, 0.0);
        ui.right(&icons.len().to_string(), top.cut_right(30.0), 11.5, 600, c.faint);
        ui.text(tr("In the background"), top, 12.0, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(b.cut_top(TRAY_ROW).columns(TRAY_COLS, 0.0)) {
                let q = r.center(36.0, 36.0);
                background(ui, *i, q);
                ui.picture(&IconRef::File(format!("tray:{i}")), q.center(20.0, 20.0));
            }
        }
        a.cut_top(APART);
    }

    // At the very bottom, also when Home next to it is taller.
    let mut foot = a.cut_bottom(FOOT);
    for (glyph, label, act) in [
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::ACCESS, tr("Accessibility"), Act::Url("ms-settings:easeofaccess".into())),
    ] {
        let r = foot.cut_right(FOOT);
        ui.p.circle(r.cx(), r.cy(), FOOT / 2.0, c.card);
        ui.icon_button(r, glyph, label, act).tip = Some(label.into());
        foot.cut_right(5.0);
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
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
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
                let mut r = a.cut_top(56.0).inset(4.0, 2.0);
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
        }
        Quick::Main => super::home::body(ui),
        _ => {}
    }
}
