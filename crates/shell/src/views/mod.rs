//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod home;
pub mod hub;
pub mod menu;
pub mod music;
pub mod note;
pub mod quick;
mod quick_before;
mod quick_blocks;
mod quick_shapes;
pub mod safe;
pub mod settings;
pub mod sky;
pub mod start;
pub mod switcher;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;
use smooth_compose::parts::Look;
use smooth_core::config::Dance;

pub fn look(d: Dance) -> Look {
    match d {
        Dance::Bars => Look::Bars,
        Dance::Thin => Look::Thin,
        Dance::Curve => Look::Curve,
        Dance::Dots => Look::Dots,
    }
}

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const SECONDS: u32 = 1 << 23;
    pub const KEYS: u32 = 1 << 24;
    pub const CALL: u32 = 1 << 25;
    pub const DOWNLOADS: u32 = 1 << 26;
    pub const MAIL: u32 = 1 << 27;
    pub const SAFE: u32 = 1 << 28;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Music => tr("Music").into(),
        What::Note | What::Count => tr("Notifications").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Folder(id) => st.folder(id).map_or(String::new(), |f| f.name.clone()),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| st.called(x)),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Note | What::Count => PILL | NOTES | ICONS,
        What::Island(I::Status) => CLOCK | NOTES | SECONDS | NET | SOUND | POWER | WEATHER | PRIVACY | KEYS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network | I::Temperature | I::Rings) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network | I::Temperature | I::Rings) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::Agenda) => AGENDA | CLOCK | LISTS,
        What::Island(I::Todo) => LISTS,
        What::Island(I::Timer) => TIMER,
        What::Island(I::Clocks) | What::Widget(I::Clocks) => CLOCK | VIEW,
        What::Island(I::Call) => CALL | ICONS,
        What::Island(I::Battery | I::Devices) | What::Widget(I::Devices) => POWER,
        What::Island(I::Volume) => SOUND,
        What::Island(I::Weather) => WEATHER | VIEW,
        What::Island(I::Downloads) => DOWNLOADS,
        What::Widget(I::Downloads) => DOWNLOADS | ICONS,
        What::Island(I::Mail) => MAIL,
        What::Island(I::Safe) => SAFE,
        What::Widget(I::Safe) => SAFE | VIEW | EDIT,
        What::Widget(I::Mail) => MAIL | CLOCK | VIEW | EDIT,
        What::Island(I::Custom) | What::Widget(I::Custom) => VIEW,
        What::Widget(_) => VIEW,
        What::Home => SECONDS | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW,
        What::Music => SECONDS | MEDIA | SOUND | ICONS | VIEW,
        // It may have the day, the song, the to-dos and more in it.
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW | CLOCK | AGENDA | LISTS | MEDIA | SOUND | NOTES,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(Quick::Main) => SOUND | NET | POWER | TRAY | PRIVACY | ICONS | VIEW | EDIT | TIMER,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Windows(_) | What::Carried(_) => APPS | ICONS,
        What::Folder(_) => APPS | ICONS | VIEW | EDIT,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(i) => (format!("{i:?}"), String::new()),
        // Another notification is another page.
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("n{}{}", t.note.id, t.note.title)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Quick(Quick::Main) => ("quick".into(), String::new()),
        // The words of another song begin at their top.
        What::Music => ("music".into(), if music::singing(st) { format!("words{}", st.lyrics_for) } else { String::new() }),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), st.start_folder.clone().unwrap_or_default()),
        // While somebody types the list changes in place.
        What::Settings(_) if settings::finding(st) => ("settings".into(), "find".into()),
        What::Settings(Page::Look) => ("settings".into(), format!("look{:?}", st.facet)),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        // A message to read is another page than the list.
        What::Widget(I::Mail) => (format!("mail{:?}", st.reading.as_ref().map(|r| (&r.address, r.letter.id))), String::new()),
        What::Widget(I::Safe) => (format!("safe{}{}{:?}", st.safe.exists, st.safe.open.is_some(), st.safe.page), String::new()),
        What::Folder(id) => (format!("folder{id}{}", st.picks.is_some()), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Note => note::size(st, sh),
        What::Count => note::count_size(st, sh),
        What::Home => home::size(st, ctx),
        What::Music => music::size(ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(st: &State, w: &What, r: smooth_core::Rect) -> f32 {
    let q = match w {
        What::Island(i) => {
            let q = st.cfg.look.corners.bar((r.w.min(r.h) / 2.0).min(st.bar().thick / 2.0 + 1.0));
            // Its shadow is as round as that of the others, however large it is.
            return st.bar().afloat(*i).map_or(q, |a| q.min(st.cfg.look.corners.bar(20.0) / a.zoom));
        }
        What::Count => return st.cfg.look.corners.bar(r.h / 2.0),
        What::Note => 26.0,
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) => 24.0,
        _ => 28.0,
    };
    st.cfg.look.corners.panel(q)
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => {
            if ui.st.fuse == Some(*i) {
                // Let go here and they share their glass.
                let a = ui.p.area().inset(2.0, 2.0);
                ui.p.fill(a, radius(ui.st, w, a), ui.c.accent.alpha(0.4));
            }
            bar::draw(ui, *i)
        }
        What::Note => note::draw(ui),
        What::Count => note::count(ui),
        What::Home => home::draw(ui),
        What::Music => music::draw(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Music => music::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let themes = key(&st, &What::Settings(Page::Look));
        st.facet = Facet::Shape;
        assert_eq!(change(&themes, &key(&st, &What::Settings(Page::Look))), Change::Content);
        let shape = key(&st, &What::Settings(Page::Look));
        st.drafts.insert(Field::Find, smooth_core::edit::TextBox::new("m"));
        let found = key(&st, &What::Settings(Page::Look));
        assert_eq!(change(&shape, &found), Change::Content);
        st.drafts.insert(Field::Find, smooth_core::edit::TextBox::new("mo"));
        assert_eq!(change(&found, &key(&st, &What::Settings(Page::Look))), Change::InPlace);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
    #[test]
    fn the_clock_and_quick_settings_fit_on_a_laptop() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true };
        let mut st = State::new(Default::default(), look);
        let ctx = |w| Ctx { apps: 10, monitor: 1, other: false, tight: 0, left: 0, w, h: 1080.0 };
        // Every look has a height of its own and fits on a laptop.
        for look in smooth_core::config::QuickLook::ALL {
            st.cfg.home.quick = *look;
            let h = quick::size(&st, Ctx { h: 768.0, ..ctx(1366.0) }, Quick::Main).1;
            assert!((400.0..700.0).contains(&h), "{look:?}: {h}");
        }
        for month in [false, true] {
            st.month = month;
            let h = home::size(&st, Ctx { h: 768.0, ..ctx(1366.0) }).1;
            assert!((400.0..=744.0).contains(&h), "{month}: {h}");
        }
        // Both belong to the island where they are opened.
        assert!([What::Home, What::Quick(Quick::Main)].iter().all(|w| crate::overlay::grows_from(w) == Some(smooth_core::config::Island::Status)));
    }
}
