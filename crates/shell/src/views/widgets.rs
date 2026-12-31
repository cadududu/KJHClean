//! The panels that open above the smaller islands.
use super::bar::*;
use super::sky;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::config::{City, Count, Gauges, Island, Seat};
use smooth_core::date::{minutes, span, Date, DAY};
use smooth_core::downloads::Download;
use smooth_core::heat::Sensor;
use smooth_core::i18n::{capital, plural, tr, weekday, weekday_short};
use smooth_core::tasks::Entry;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::wins::Win;
use std::rc::Rc;

pub const PAD: f32 = 18.0;
const TOP: usize = 6;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 384.0),
        What::Windows(id) => {
            let n = windows(st, id).len().max(1);
            let cols = n.min(4) as f32;
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0).min(max))
        }
        What::Folder(_) if st.picks.is_some() => {
            let (n, cols) = (choices(st).len(), pick_cols(st));
            (cols as f32 * 84.0 + 24.0, (n.div_ceil(cols) as f32 * 86.0 + 24.0 + NAME).min(max))
        }
        What::Folder(id) => {
            let n = folder(st, id).map_or(0, |e| e.tasks.len()).max(2);
            (n.clamp(3, 4) as f32 * 84.0 + 24.0, (n.div_ceil(4) as f32 * 86.0 + 24.0 + NAME).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Downloads => (360.0, (PAD * 2.0 + 30.0 + if st.downloads.is_empty() { 96.0 } else { st.downloads.len() as f32 * ROW }).min(max)),
            Island::Mail if st.reading.is_some() && !st.presenting() => (420.0, max.min(600.0)),
            Island::Mail => {
                (420.0, (PAD * 2.0 + 30.0 + if st.presenting() || st.letters.iter().all(|l| l.1.is_empty()) { 140.0 } else { st.inbox().len() as f32 * LETTER + 44.0 }).min(max).min(600.0))
            }
            Island::Safe => super::safe::size(st, max),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::Rings => (340.0, (PAD * 2.0 + 34.0 + CHOICE + 2.0 * RING + more_heat(st).len() as f32 * GAUGE + if no_processor(st) { NOTE } else { 0.0 }).min(max)),
            Island::Temperature => (340.0, (PAD * 2.0 + 34.0 + if st.heat.is_empty() { 110.0 } else { st.heat.len() as f32 * GAUGE } + NOTE).min(max)),
            Island::Devices => (340.0, (PAD * 2.0 + 34.0 + if st.charges().is_empty() { 110.0 } else { st.charges().len().div_ceil(3) as f32 * RING } + NOTE + 40.0).min(max)),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Custom => (380.0, (PAD * 2.0 + 34.0 + if st.cfg.widgets.is_empty() { 96.0 } else { st.cfg.widgets.len() as f32 * 58.0 }).min(max)),
            Island::Clocks => (320.0, (PAD * 2.0 + 30.0 + City::ALL.len() as f32 * 40.0).min(max)),
            Island::Apps => {
                let n = st.shown().len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

/// A battery as a ring, three in a row.
const RING: f32 = 122.0;
/// A name, a number and a bar below them.
const GAUGE: f32 = 58.0;
/// What a panel cannot show, in up to three lines at its end.
const NOTE: f32 = 62.0;
const DRIVER: &str = "The temperature of the processor takes a driver, and KJH Clean installs none. If you use Core Temp, it appears here while that is open.";
/// What the rings say, to choose from.
const CHOICE: f32 = 46.0;

fn no_processor(st: &State) -> bool {
    smooth_core::heat::warmest(&st.heat, Sensor::Processor).is_none()
}
/// Below the rings: the other disks, and what else tells how warm it is. A name, words, a share, and where a click leads.
fn more_heat(st: &State) -> Vec<(String, String, f32, Island)> {
    let disks = st.stats.disks.iter().skip(1).map(|d| volume(st, d)).map(|g| (g.name.clone(), g.both(st), g.says(st).0, Island::Disk));
    let known = |p: &&smooth_core::heat::Part| p.kind == Sensor::Board || p.kind == Sensor::Disk && !st.stats.disks.iter().any(|d| p.letters.contains(&d.letter));
    let rest = st.heat.iter().filter(known).map(|p| (part_name(p), degrees(st, p.celsius), p.load(), Island::Temperature));
    disks.chain(rest).collect()
}
/// The name above the apps of a folder.
const NAME: f32 = 44.0;

/// The apps on the bar that can go into the folder in the panel. Those of other folders stay there.
fn choices(st: &State) -> Vec<&smooth_core::tasks::Task> {
    let free = |id: &str| id != smooth_core::tasks::OWN && st.folder_of(id).is_none_or(|f| f.id == st.folder);
    st.tasks.iter().filter(|t| free(&t.id)).collect()
}
fn pick_cols(st: &State) -> usize {
    if choices(st).len() > 20 {
        7
    } else {
        5
    }
}
fn picking(ui: &mut Ui, picks: &[String]) {
    let (st, c) = (ui.st, ui.c);
    let mut head = ui.p.area().inset(18.0, 0.0).cut_top(NAME + 8.0);
    let ready = picks.len() > 1;
    let done = head.cut_right(84.0).center(84.0, 32.0);
    if ready {
        ui.button(done, None, tr("Done"), Kind::Primary, Act::PickDone);
    }
    ui.text(tr("Choose the apps"), head, 14.0, 600, c.text);
    for (n, t) in choices(st).into_iter().enumerate() {
        let r = cell(n, pick_cols(st)).offset(0.0, NAME).inset(2.0, 2.0);
        let (name, on) = (st.app_name(&t.id), picks.contains(&t.id));
        if on {
            ui.p.fill(r, 14.0, c.accent.alpha(0.16));
        }
        ui.spot(r, &name, 14.0, Act::Picked(t.id.clone())).role = Role::Toggle(on);
        draw_sprite(ui.p, &c, &portrait(st, &t.id), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
        ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
        let mark = rect(r.right() - 24.0, r.y + 6.0, 18.0, 18.0);
        if on {
            ui.p.circle(mark.cx(), mark.cy(), 9.0, c.accent);
            ui.p.icon(g::CHECK, mark, 10.0, c.on_accent);
        } else {
            ui.p.ring(mark.cx(), mark.cy(), 8.0, 1.5, 1.0, c.faint, c.faint);
        }
    }
}

fn folder<'s>(st: &'s State, id: &str) -> Option<Entry<'s>> {
    st.entries().into_iter().find(|e| e.folder.is_some_and(|f| f.id == id))
}
/// An app or a folder with its name below.
fn tile(ui: &mut Ui, r: Rect, e: &Entry) {
    let (st, c) = (ui.st, ui.c);
    let r = r.inset(2.0, 2.0);
    let (name, act, menu) = named(st, e);
    let s = ui.spot(r, &name, 14.0, act);
    s.alt = menu;
    draw_sprite(ui.p, &c, &drawn(st, e), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
    ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
    if e.tasks.iter().any(|t| !t.windows.is_empty()) {
        let col = if e.tasks.iter().any(|t| st.alert(t)) { c.warn } else { c.accent };
        ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
    }
}
fn cell(n: usize, cols: usize) -> Rect {
    rect(12.0 + (n % cols) as f32 * 84.0, 12.0 + (n / cols) as f32 * 86.0, 84.0, 86.0)
}

fn windows<'s>(st: &'s State, id: &str) -> Vec<&'s Win> {
    st.wins.iter().filter(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect()
}
pub fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Folder(id) => {
            if let Some(picks) = &st.picks {
                return picking(ui, picks);
            }
            let Some(e) = folder(st, id) else { return };
            let mut head = ui.p.area().inset(14.0, 0.0).cut_top(NAME + 8.0);
            let pen = head.cut_right(32.0);
            head.cut_right(6.0);
            ui.icon_button(rect(pen.x, pen.y + 12.0, 32.0, 32.0), g::EDIT, tr("Choose the apps"), Act::Pick(id.clone()));
            ui.field(rect(head.x, head.y + 12.0, head.w, 32.0), Field::Folder, tr("Name of the folder"), None, 13.5);
            for (n, t) in e.tasks.iter().enumerate() {
                tile(ui, cell(n, 4).offset(0.0, NAME), &Entry { folder: None, tasks: vec![t] });
                // It can be pulled out onto the bar.
                ui.out.spots.last_mut().unwrap().drag = Some(t.id.clone());
            }
            return;
        }
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", exact(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, true);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(st.stats.cpu), r.cut_left(86.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, false);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} {}", bytes(d.free), tr("free")), t.cut_right(110.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Downloads => {
            title(ui, &mut a, tr("Downloads"), "");
            if st.downloads.is_empty() {
                ui.empty(a, g::DOWNLOAD, tr("Nothing is coming down"), tr("From browsers and from Steam"));
            } else {
                ui.out.body = Some((a, st.downloads.len() as f32 * ROW));
            }
        }
        Island::Safe => super::safe::draw(ui, a),
        Island::Mail if st.reading.is_some() && !st.presenting() => reading(ui, a),
        Island::Mail => {
            let n = st.unread_mail() as u64;
            title(ui, &mut a, tr("E-mail"), &if n > 0 { plural(n, "unread message", "unread messages") } else { String::new() });
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            let Some((address, state)) = st.mail.first() else {
                ui.empty(a, g::MAIL, tr("No e-mail connected"), tr("Gmail, with an app password"));
                ui.button(foot, None, tr("Connect"), Kind::Primary, Act::Open(What::Settings(Page::Mail)));
                return;
            };
            use smooth_platform::mail::State as Now;
            if st.presenting() {
                ui.empty(a, g::HIDE, tr("Hidden while you present"), "");
            } else if st.letters.iter().any(|l| !l.1.is_empty()) {
                ui.out.body = Some((a, st.inbox().len() as f32 * LETTER));
            } else {
                let says = match state {
                    Now::Refused => tr("Google did not accept it. Remove it and connect again"),
                    Now::Offline => tr("No connection. It tries again by itself"),
                    Now::Connected if !st.letters.is_empty() => tr("The inbox is empty"),
                    _ => tr("Connecting…"),
                };
                ui.empty(a, g::MAIL, says, "");
            }
            if *state == Now::Refused {
                ui.button(foot, None, tr("Settings"), Kind::Normal, Act::Open(What::Settings(Page::Mail)));
            } else {
                ui.button(foot, None, tr("Open Gmail"), Kind::Normal, Act::Url(smooth_core::mail::inbox(address)));
            }
        }
        Island::Rings => {
            title(ui, &mut a, tr("PC in rings"), "");
            let mut top = a.cut_top(CHOICE).inset(0.0, 6.0);
            let now = st.cfg.bar.rings;
            let to = |r: Gauges| Act::Set(Rc::new(move |c| c.bar.rings = r));
            let two = [(tr("Usage"), Gauges::Load), (tr("Temperature"), Gauges::Heat)].map(|(n, r)| (n.to_string(), now == r, to(r)));
            ui.segments(top.cut_right(210.0), &two);
            ui.text(tr("On the bar"), top, 12.5, 400, c.dim);
            let note = no_processor(st).then(|| a.cut_bottom(NOTE));
            for two in gauges(st).chunks(2) {
                for (g, r) in two.iter().zip(a.cut_top(RING).columns(2, 8.0)) {
                    let r = r.inset(0.0, 4.0);
                    ui.card(r);
                    let v = g.says(st).0;
                    let (x, y) = (r.cx(), r.y + 38.0);
                    ui.p.ring(x, y, 25.0, 5.0, v, load_color(&c, v), c.track);
                    gauge_icon(ui.p, rect(x - 12.0, y - 12.0, 24.0, 24.0), 18.0, g.island, c.text);
                    ui.center(&g.both(st), rect(r.x, r.y + 70.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.center(&g.name, rect(r.x + 6.0, r.y + 90.0, r.w - 12.0, 16.0), 11.0, 400, c.dim);
                    if g.island != Island::Rings {
                        ui.spot(r, &g.name, 14.0, Act::Open(What::Widget(g.island)));
                    }
                }
            }
            for (name, words, v, island) in more_heat(st) {
                if a.h < GAUGE {
                    break;
                }
                let r = a.cut_top(GAUGE);
                line(ui, r, &name, &words, v, load_color(&c, v));
                ui.spot(r.inset(0.0, 4.0), &name, 14.0, Act::Open(What::Widget(island)));
            }
            if let Some(n) = note {
                ui.para(tr(DRIVER), rect(n.x, n.y + 10.0, n.w, n.h - 10.0), 11.5, c.faint);
            }
        }
        Island::Temperature => {
            title(ui, &mut a, tr("Temperature"), "");
            a.cut_top(4.0);
            let note = a.cut_bottom(NOTE);
            for p in &st.heat {
                line(ui, a.cut_top(GAUGE), &part_name(p), &degrees(st, p.celsius), p.load(), load_color(&c, p.load()));
            }
            if st.heat.is_empty() {
                ui.empty(a, g::INFO, tr("No temperature to show"), tr("This PC does not tell programs any"));
            }
            if no_processor(st) {
                ui.para(tr(DRIVER), rect(note.x, note.y + 10.0, note.w, note.h - 10.0), 11.5, c.faint);
            }
        }
        Island::Devices => {
            title(ui, &mut a, tr("Device batteries"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(6.0);
            ui.button(foot, None, tr("Is a device missing? Copy details"), Kind::Normal, Act::CopyConnected);
            let note = a.cut_bottom(NOTE);
            let all = st.charges();
            for three in all.chunks(3) {
                for (d, r) in three.iter().zip(a.cut_top(RING).columns(3, 8.0)) {
                    let r = r.inset(0.0, 4.0);
                    ui.card(r);
                    let (x, y) = (r.cx(), r.y + 38.0);
                    ui.p.ring(x, y, 25.0, 5.0, d.charge.share(), charge_color(&c, d), c.track);
                    ui.p.icon(gadget_glyph(d.kind), rect(x - 12.0, y - 12.0, 24.0, 24.0), 18.0, c.text);
                    ui.center(&charge(d), rect(r.x, r.y + 70.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.center(&d.name, rect(r.x + 6.0, r.y + 90.0, r.w - 12.0, 16.0), 11.0, 400, c.dim);
                }
            }
            if all.is_empty() {
                ui.empty(a, g::BLUETOOTH, tr("No battery to show"), tr("Connect a Bluetooth device"));
            }
            ui.para(
                tr("Shows Bluetooth, Xbox, Logitech, HyperX and MCHOSE devices, and any other that follows the USB standard. The rest only tell the program of their maker."),
                rect(note.x, note.y + 10.0, note.w, note.h - 10.0),
                11.5,
                c.faint,
            );
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Clocks => {
            title(ui, &mut a, tr("World clock"), tr("Shown on the bar"));
            for city in City::ALL.iter().copied() {
                let on = st.cfg.bar.clocks.contains(&city);
                let mut r = a.cut_top(40.0);
                let name = tr(city.zone().0);
                let act = Act::Set(std::rc::Rc::new(move |c| if on { c.bar.clocks.retain(|x| *x != city) } else { c.bar.clocks.push(city) }));
                ui.toggle(r.cut_right(48.0), on, name, act);
                if let Some(t) = there(st, city) {
                    let day = t.div_euclid(DAY) - st.now.div_euclid(DAY);
                    ui.right(&st.clock(minutes(t)), r.cut_right(62.0), 14.0, 600, c.text);
                    let far = match day {
                        1.. => tr("tomorrow"),
                        0 => "",
                        _ => tr("yesterday"),
                    };
                    ui.right(far, r.cut_right(58.0), 11.5, 400, c.faint);
                }
                ui.text(name, r, 13.5, 400, c.text);
            }
        }
        Island::Custom => {
            title(ui, &mut a, tr("Custom widgets"), "");
            if st.cfg.widgets.is_empty() {
                ui.empty(a, g::BOLT, tr("No custom widgets yet"), tr("Add them in config.toml; see the example in settings"));
            } else {
                for (i, cfg) in st.cfg.widgets.iter().enumerate() {
                    let r = a.cut_top(58.0).inset(0.0, 4.0);
                    ui.card(r);
                    let mut q = r.inset(14.0, 9.0);
                    let reading = st.readings.get(i);
                    let value = match reading {
                        Some(x) if x.ok => format!("{}{}", x.value, if x.unit.is_empty() { String::new() } else { format!(" {}", x.unit) }),
                        Some(_) => tr("No reading").to_string(),
                        None => "…".to_string(),
                    };
                    let w = ui.p.measure(&value, 16.0, 600) + 8.0;
                    ui.right(&value, q.cut_right(w), 16.0, 600, c.text);
                    ui.text(&cfg.name, rect(q.x, q.y, q.w, 20.0), 13.5, 600, c.text);
                    ui.text(&cfg.source, rect(q.x, q.y + 20.0, q.w, 16.0), 11.0, 400, c.faint);
                    if !cfg.link.is_empty() {
                        ui.spot(r, &cfg.name, 16.0, Act::Url(cfg.link.clone()));
                    }
                }
            }
        }
        Island::Apps => {
            for (n, e) in st.shown().iter().skip(ui.ctx.apps).enumerate() {
                tile(ui, cell(n, 5), e);
            }
        }
        _ => {}
    }
}

/// When a message came: the time today, and how long ago before that.
fn came(st: &State, l: &smooth_core::mail::Letter) -> String {
    let at = l.at + st.now - utc(st);
    if Date::of(at) == Date::of(st.now) {
        st.clock(minutes(at))
    } else {
        super::home::ago(st, l.at)
    }
}
/// What became of an answer.
pub fn outcome(how: Result<(), smooth_core::smtp::Failed>) -> &'static str {
    use smooth_core::smtp::Failed;
    match how {
        Ok(()) => tr("Reply sent"),
        Err(Failed::Unsent) => tr("The reply was not sent. Try again"),
        Err(Failed::Unsure) => tr("It may not have been sent. Look in Gmail first"),
    }
}
/// The panel around a message that is being read.
fn reading(ui: &mut Ui, mut a: Rect) {
    use smooth_platform::mail::State as Now;
    let st = ui.st;
    let Some(r) = &st.reading else { return };
    let mut h = a.cut_top(32.0);
    a.cut_top(8.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::MailBack);
    h.cut_left(8.0);
    ui.text(tr("E-mail"), h, 15.0, 600, ui.c.text);
    let foot = a.cut_bottom(34.0);
    a.cut_bottom(10.0);
    if let Some(to) = r.page.iter().flatten().find_map(|p| p.reply.as_ref()) {
        let mut line = a.cut_bottom(38.0);
        a.cut_bottom(10.0);
        let says = match r.answer {
            Answering::OnItsWay => Some(tr("Sending…")),
            Answering::Sent => Some(outcome(Ok(()))),
            _ => None,
        };
        if let Some(says) = says {
            ui.center(says, line, 13.0, 600, ui.c.dim);
        } else {
            if let Answering::Failed(how) = r.answer {
                ui.center(outcome(Err(how)), a.cut_bottom(20.0), 12.5, 600, ui.c.text);
                a.cut_bottom(6.0);
            }
            let go = line.cut_right(38.0);
            line.cut_right(8.0);
            // Always the address itself: it need not be the one that wrote.
            ui.field(line, Field::Reply, &tr("Reply to {}").replace("{}", to), None, 13.5);
            let full = !st.draft(Field::Reply).trim().is_empty();
            ui.p.fill(go, 14.0, if full { ui.c.accent } else { ui.c.track });
            ui.p.icon(g::SEND, go, 15.0, if full { ui.c.on_accent } else { ui.c.faint });
            ui.spot(go, tr("Send"), 14.0, Act::Submit(Field::Reply));
        }
    }
    let page = if r.letter.thread > 0 { r.letter.page(&r.address) } else { smooth_core::mail::inbox(&r.address) };
    ui.button(foot, None, tr("Open in Gmail"), Kind::Normal, Act::Url(page));
    match &r.page {
        Some(Some(p)) => {
            let total = page_of(ui, rect(a.x, a.y, a.w, 1e5), r, p, false);
            ui.out.body = Some((a, total));
        }
        Some(None) => ui.empty(a, g::MAIL, tr("This message is not in the inbox any more"), ""),
        None if st.mail.iter().any(|m| m.0 == r.address && matches!(m.1, Now::Offline | Now::Refused)) => ui.empty(a, g::MAIL, tr("No connection. It tries again by itself"), ""),
        None => ui.empty(a, g::MAIL, tr("Opening…"), ""),
    }
}
/// The message itself. Returns how high it is.
fn page_of(ui: &Ui, r: Rect, open: &crate::state::OpenMail, p: &smooth_core::mail::Page, paint: bool) -> f32 {
    let (st, c, l) = (ui.st, ui.c, &open.letter);
    let mut a = r.inset(8.0, 0.0);
    // Measured once more for the paint, because only a part of it is painted at a time.
    let para = |a: &mut Rect, s: &str, size: f32, weight: u16, ink| {
        let h = ui.p.height(s, size, weight, a.w);
        let q = a.cut_top(h);
        if paint {
            ui.p.text(s, rect(q.x, q.y, q.w, h + 1.0), TextStyle { wrap: true, ..Ui::style(size, weight, ink, Align::Left) });
        }
    };
    para(&mut a, if l.subject.is_empty() { tr("No subject") } else { &l.subject }, 17.0, 600, c.text);
    a.cut_top(8.0);
    para(&mut a, &format!("{} · {}", l.from, came(st, l)), 13.0, 600, c.text);
    if p.address != l.from {
        para(&mut a, &p.address, 12.0, 400, c.dim);
    }
    a.cut_top(14.0);
    for s in &p.text {
        if s.is_empty() {
            a.cut_top(9.0);
        } else {
            para(&mut a, s, 13.5, 400, c.text);
            a.cut_top(3.0);
        }
    }
    if p.text.is_empty() {
        para(&mut a, tr("There are no words in this message, maybe only pictures. Gmail shows them"), 13.0, 400, c.dim);
    }
    if p.cut {
        a.cut_top(10.0);
        para(&mut a, tr("The message goes on in Gmail"), 12.5, 600, c.dim);
    }
    if !p.files.is_empty() {
        a.cut_top(14.0);
        para(&mut a, tr("Attached files"), 12.5, 600, c.dim);
        for f in &p.files {
            a.cut_top(6.0);
            let q = a.cut_top(36.0);
            if paint {
                ui.card(q);
                let mut q = q.inset(12.0, 0.0);
                ui.p.icon(g::FILE, q.cut_left(18.0), 14.0, c.dim);
                q.cut_left(8.0);
                ui.text(f, q, 13.0, 400, c.text);
            }
        }
    }
    a.y - r.y + 12.0
}
/// A line of the inbox.
const LETTER: f32 = 56.0;
fn message(ui: &mut Ui, r: Rect, address: &str, l: &smooth_core::mail::Letter) {
    let (st, c) = (ui.st, ui.c);
    let when = came(st, l);
    let subject = if l.subject.is_empty() { tr("No subject") } else { &l.subject };
    let s = ui.spot(r, &l.from, 12.0, Act::MailOpen(address.into(), l.clone()));
    s.detail = if l.seen { format!("{subject}, {when}") } else { format!("{}, {subject}, {when}", tr("Unread")) };
    let mut q = r.inset(8.0, 0.0);
    let dot = q.cut_left(16.0);
    if !l.seen {
        ui.p.fill(dot.center(8.0, 8.0), 4.0, c.accent);
    }
    let (weight, ink) = if l.seen { (400, c.dim) } else { (600, c.text) };
    let mut top = rect(q.x, r.cy() - 20.0, q.w, 20.0);
    let w = ui.p.measure(&when, 11.5, 400) + 4.0;
    ui.right(&when, top.cut_right(w), 11.5, 400, c.faint);
    top.cut_right(8.0);
    ui.text(&l.from, top, 13.5, weight, c.text);
    ui.text(subject, rect(q.x, r.cy() + 1.0, q.w, 18.0), 12.5, 400, ink);
}
/// One download with the space below it.
const ROW: f32 = 74.0;
fn coming(ui: &mut Ui, r: Rect, d: &Download) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let share = d.share();
    if let Some(v) = share {
        // The card fills up along with the ring.
        ui.p.clip(rect(r.x, r.y, r.w * v, r.h));
        ui.p.fill(r, 16.0, c.accent.alpha(0.14));
        ui.p.unclip();
    }
    let mut q = r.inset(14.0, 0.0);
    let ring = q.cut_left(38.0);
    ui.p.ring(ring.cx(), ring.cy(), 17.0, 3.4, share.unwrap_or(0.0), c.accent, c.track);
    match st.app(&d.what).filter(|_| d.file.is_empty() && !st.presenting()) {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), ring.center(18.0, 18.0)),
        None => ui.p.icon(g::DOWNLOAD, ring, 14.0, c.text),
    }
    q.cut_left(12.0);
    if let Some(v) = share {
        ui.right(&percent(v), q.cut_right(46.0), 14.0, 600, c.text);
    }
    let name = download(st, d);
    let line = |n: f32, h: f32| rect(q.x, r.cy() - 27.0 + n, q.w, h);
    ui.text(&name, line(0.0, 20.0), 13.0, 600, c.text);
    let from = if d.from.is_empty() { progress(d) } else { format!("{} · {}", d.from, progress(d)) };
    ui.text(&from, line(20.0, 17.0), 11.5, 400, c.dim);
    if d.rate > 0.0 {
        ui.text(&speed(d.rate), line(36.0, 17.0), 11.5, 600, c.accent);
    }
    let act = if d.file.is_empty() { Act::Url("steam://open/downloads".into()) } else { Act::Reveal(d.file.clone()) };
    ui.spot(r, &name, 16.0, act).detail = from;
}
fn line(ui: &mut Ui, r: Rect, name: &str, value: &str, v: f32, col: Color) {
    let c = ui.c;
    let r = r.inset(0.0, 4.0);
    ui.card(r);
    let mut q = r.inset(14.0, 9.0);
    let mut t = q.cut_top(20.0);
    ui.right(value, t.cut_right(92.0), 13.5, 600, c.text);
    ui.text(name, t, 13.0, 400, c.text);
    let b = rect(q.x, q.bottom() - 7.0, q.w, 6.0);
    ui.p.fill(b, 3.0, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * v).clamp(6.0, b.w), b.h), 3.0, col);
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}%") } else { format!("{p:.0}%") };
    smooth_core::i18n::comma(&s)
}
fn top(ui: &mut Ui, mut a: Rect, memory: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.text(if memory { tr("Takes the most memory") } else { tr("Works the hardest") }, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&if memory { exact(p.memory) } else { share(p.cpu) }, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    sky::draw(ui.p, &c, h.cut_left(46.0).center(46.0, 46.0), w.sky, w.day);
    h.cut_left(12.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} km/h", w.wind)), (tr("Humidity"), format!("{:.0}%", w.humidity))]) {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        sky::draw(ui.p, &c, rect(r.x, r.y + 19.0, r.w, 21.0), *s, (6..21).contains(h));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&chance(*rain), rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s, rain)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(28.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(100.0), 13.0, 400, c.text);
        sky::draw(ui.p, &c, r.cut_left(28.0).center(21.0, 21.0), *s, true);
        r.cut_left(6.0);
        ui.text(&chance(*rain), r.cut_left(34.0), 11.5, 400, c.accent);
        ui.right(&degrees(st, *l), r.cut_left(34.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (t, sky::warmth(&c, l + (h - l) * t))), true);
        if n == 0 {
            // Where it stands right now.
            let x = b.x + (b.w * (w.temp.clamp(l.min(*h), h.max(*l)) - lo) / k).clamp(2.5, b.w - 2.5);
            ui.p.circle(x, b.y + 2.5, 6.0, if c.dark { Color::BLACK.alpha(0.55) } else { Color::WHITE });
            ui.p.circle(x, b.y + 2.5, 4.0, if c.dark { Color::WHITE } else { c.text });
        }
    }
}
/// A chance of rain that is worth telling.
fn chance(rain: f32) -> String {
    if rain >= smooth_core::feeds::CHANCE {
        format!("{rain:.0}%")
    } else {
        String::new()
    }
}
pub fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {} {}", window_name(w), tr("at this pace runs out in"), span(s)))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = format!("{} {}", tr("Last seen"), span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let name = st.plan_name(p);
    let w = ui.p.measure(name, 14.0, 600).min(h.w) + 7.0;
    ui.text(name, h.cut_left(w), 14.0, 600, c.text);
    if name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => format!("{} {}", tr("resets in"), span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset to use", "resets to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = windows(st, id);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * 176.0, PREVIEW.0, PREVIEW.1);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &st.called(w), 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    let name = ui.st.called(w);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), name), Act::CloseWindow(w.hwnd));
    }
    ui.text(&name, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    ui.p.fill(shot, 9.0, ui.c.card);
    if !ui.st.faceless(w.hwnd) {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w == What::Widget(Island::Safe) {
        return super::safe::body(ui);
    }
    if *w == What::Widget(Island::Downloads) {
        for d in &st.downloads {
            let r = a.cut_top(ROW);
            coming(ui, rect(r.x, r.y, r.w, r.h - 8.0), d);
        }
        return;
    }
    if let (What::Widget(Island::Mail), Some(r)) = (w, &st.reading) {
        if let Some(Some(p)) = &r.page {
            page_of(ui, a, r, p, true);
        }
        return;
    }
    if *w == What::Widget(Island::Mail) {
        for (address, l) in st.inbox() {
            message(ui, a.cut_top(LETTER).inset(0.0, 1.0), address, l);
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}
