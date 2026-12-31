//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Glass, Island, Language, Mark, Style};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// No picture, but as much room as with one.
const BLANK: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) if id == smooth_core::tasks::OWN => {
            let first = if st.gear == Some(true) { i(g::MINIMIZE, tr("Minimize"), Act::Tuck) } else { i(g::WINDOW, tr("Open"), Act::Settings) };
            vec![first, None, i(g::CLOSE, tr("Close"), Act::OwnClose)]
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let open = t.is_some_and(|t| !t.windows.is_empty());
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if t.is_some_and(|t| t.windows.len() > 1) {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.bar().icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            if st.locked() {
                // Folders are part of the layout.
            } else if st.folder_of(id).is_some() {
                v.push(i(g::FOLDER, tr("Take out of the folder"), Act::Unfold(id.clone())));
            } else {
                v.push(i(g::FOLDER, tr("Create a folder with…"), Act::Pick(id.clone())));
            }
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                let many = t.is_some_and(|t| t.windows.len() > 1);
                v.push(i(g::CLOSE, if many { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::Folder(id) => vec![
            i(g::FOLDER, tr("Open"), Act::Open(What::Folder(id.clone()))),
            i(g::EDIT, tr("Rename"), Act::RenameFolder(id.clone())),
            i(g::CHECK, tr("Choose the apps"), Act::Pick(id.clone())),
            None,
            i(g::APPS, tr("Ungroup the apps"), Act::Dissolve(id.clone())),
        ],
        Menu::StartFolder(id) => {
            let gone = id.clone();
            vec![
                i(g::FOLDER, tr("Open"), Act::StartFolder(Some(id.clone()))),
                i(g::EDIT, tr("Rename"), Act::RenameStartFolder(id.clone())),
                None,
                i(g::APPS, tr("Ungroup the apps"), Act::Set(Rc::new(move |c| c.bar.start_folders.retain(|f| f.id != gone)))),
            ]
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if st.bar().start_folders.iter().any(|f| f.apps.contains(id)) {
                let id = id.clone();
                v.push(i(g::FOLDER, tr("Take out of the folder"), Act::Set(Rc::new(move |c| c.bar.start_ungroup(&id)))));
            }
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar(of, other) => {
            // What is done here is done on this screen.
            let here = |f: fn(&mut smooth_core::config::Bar, Island, Island), x, o| {
                let key = st.screen();
                Act::Set(Rc::new(move |c| c.bar.change(&key, |b| f(b, x, o))))
            };
            let mut v = vec![];
            if !st.notes.is_empty() {
                v.extend([i(g::BELL, tr("Clear all notifications"), Act::NotesClear), None]);
            }
            // A locked layout is not taken apart from here either.
            let of = &of.filter(|_| !st.locked());
            if let Some(x) = of.filter(|x| st.bar().style == smooth_core::config::Style::Islands && !st.bar().apart && st.bar().afloat(*x).is_none()) {
                // What dragging one onto the other does, for those who do not drag.
                let row: Vec<_> = st.bar().islands(*other).iter().copied().filter(|i| super::bar::present(st, *i) && st.bar().afloat(*i).is_none()).collect();
                let at = row.iter().position(|i| *i == x);
                let near = at.into_iter().flat_map(|n| [n.checked_sub(1), Some(n + 1)]).flatten().filter_map(|n| row.get(n).copied());
                let (with, apart): (Vec<_>, Vec<_>) = near.partition(|o| st.bar().joined(x, *o));
                for o in apart {
                    v.push(i(g::ADD, &tr("Join with {}").replace("{}", super::settings::island_name(o)), here(|b, x, o| b.beside(x, o), x, o)));
                }
                if !with.is_empty() {
                    v.push(i(g::UNDO, tr("Separate from the others"), here(|b, x, _| b.part(x), x, x)));
                }
                if at.is_some() {
                    v.push(None);
                }
            }
            if let Some(x) = of.filter(|x| st.bar().spot(*x).is_some() && st.bar().afloat(*x).is_none()) {
                v.push(i(g::UNDO, tr("Put back in the row"), here(|b, x, _| _ = b.spots.remove(&x), x, x)));
            }
            if let Some(x) = of.filter(|x| x.floats()) {
                if st.bar().afloat(x).is_some() {
                    v.push(i(g::PIN, tr("Put back on the bar"), here(|b, x, _| _ = b.afloat.remove(&x), x, x)));
                }
                // What dragging it there does.
                if st.bar().free && !st.bar().edge.upright() && !st.bar().across(x) {
                    let top = st.bar().edge == Edge::Bottom;
                    let (glyph, label) = if top { (g::UP, tr("Move to the top of the screen")) } else { (g::LOWER, tr("Move to the bottom of the screen")) };
                    v.push(i(glyph, label, here(|b, x, _| b.afloat.entry(x).or_default().across = true, x, x)));
                }
                if x == Island::Status && !v.is_empty() && v.last().is_some_and(|l| l.is_some()) {
                    v.push(None);
                }
            }
            if let Some(x) = of.filter(|x| !x.fixed()) {
                v.push(i(g::CLOSE, &tr("Take {} off the bar").replace("{}", super::settings::island_name(x)), Act::TakeOff(x)));
                if x == Island::Weather {
                    v.push(i(g::GLOBE, tr("Weather options"), Act::Open(What::Settings(Page::Weather))));
                }
                v.push(None);
            }
            let lock = |label| i(g::LOCK, label, Act::Set(Rc::new(|c| c.bar.locked ^= true)));
            if st.adjusting {
                v.push(i(g::CHECK, tr("Done with the layout"), Act::Adjust(false)));
            } else if st.cfg.bar.locked {
                v.extend([i(g::EDIT, tr("Change the layout for a moment"), Act::Adjust(true)), lock(tr("Unlock the layout"))]);
            } else {
                v.push(lock(tr("Lock the layout")));
            }
            v.push(None);
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Settings),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Islands))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url(smooth_platform::util::windows_file("taskmgr.exe"))),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::POWER, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
            None,
            i(g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
            i(g::PICTURE, tr("Change the Start button"), Act::Open(What::Settings(Page::Search))),
        ],
        Menu::Language => {
            let mut v: Vec<_> = Language::ALL
                .iter()
                .map(|l| {
                    let l = *l;
                    let on = st.cfg.general.language == l;
                    i(if on { g::CHECK } else { BLANK }, super::settings::language_name(l), Act::Set(Rc::new(move |c| c.general.language = l)))
                })
                .collect();
            // The first one is no language, it follows Windows.
            v.insert(1, None);
            v
        }
        Menu::Style => Style::ALL
            .iter()
            .map(|s| {
                let s = *s;
                i(if st.bar().style == s { g::CHECK } else { BLANK }, super::settings::style_name(s), Act::Set(Rc::new(move |c| c.bar.style = s)))
            })
            .collect(),
        Menu::Crowd(left) => Island::ALL
            .iter()
            .filter(|x| left >> **x as u32 & 1 == 1)
            .map(|x| {
                let (name, act) = super::bar::stand_in(st, *x);
                i(g::RIGHT, &name, act)
            })
            .collect(),
        Menu::Games => {
            let mut all: Vec<(String, String)> = st.wins.iter().filter(|w| !w.exe.is_empty()).map(|w| (st.app_name(st.owner.get(&w.hwnd).unwrap_or(&w.exe)), w.exe.clone())).collect();
            all.sort_by_key(|a| a.0.to_lowercase());
            all.dedup_by(|a, b| a.1.eq_ignore_ascii_case(&b.1));
            all.truncate(18);
            all.into_iter()
                .map(|(name, exe)| {
                    let on = st.cfg.games.says(&exe) == Some(true);
                    i(if on { g::CHECK } else { BLANK }, &name, Act::Set(Rc::new(move |c| c.games.say(&exe, Some(true)))))
                })
                .collect()
        }
        Menu::Glass => Glass::ALL
            .iter()
            .map(|g| {
                let g = *g;
                i(if st.cfg.look.glass == g { g::CHECK } else { BLANK }, super::settings::glass_name(g), Act::Set(Rc::new(move |c| c.look.glass = g)))
            })
            .collect(),
        Menu::Mark => Mark::ALL
            .iter()
            .map(|m| {
                let m = *m;
                i(if st.cfg.bar.mark == m { g::CHECK } else { BLANK }, super::settings::mark_name(m), Act::Set(Rc::new(move |c| c.bar.mark = m)))
            })
            .collect(),
        Menu::Tray(k) => {
            // It may have gone while the menu was open.
            let Some(n) = st.tray_at(*k) else { return vec![] };
            let (exe, file) = (st.tray_exe(n), st.tray_file(n));
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::TrayOpen(*k)), i(g::MORE, tr("More actions"), Act::TrayMore(*k))];
            if !file.is_empty() {
                v.push(None);
                v.push(if st.tray_hidden(n) { i(g::SHOW, tr("Show again"), Act::TrayHide(file, false)) } else { i(g::HIDE, tr("Hide from the list"), Act::TrayHide(file, true)) });
                v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(exe.into())));
            }
            let pid = smooth_platform::tray::owner_pid(&st.tray[n]);
            if !smooth_platform::wins::is_shell(pid) {
                v.push(None);
                v.push(bad(g::STOP, tr("End task"), Act::EndProcess(pid)));
            }
            v
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, m: &Menu) -> (f32, f32) {
    let v = items(st, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let pic = q.cut_left(16.0);
        if i.glyph != BLANK {
            ui.p.icon(i.glyph, pic, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_joins_with_what_is_next_to_it_on_that_screen() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        st.cfg.bar.style = Style::Islands;
        st.cfg.bar.order = vec![Island::Status, Island::Pill, Island::Apps];
        st.cfg.bar.others = Some(vec![Island::Apps, Island::Status, Island::Pill]);
        let near = |other| items(&st, &Menu::Bar(Some(Island::Status), other)).into_iter().flatten().filter(|i| i.glyph == g::ADD).count();
        assert_eq!((near(false), near(true)), (1, 2));
    }
    #[test]
    fn a_locked_layout_is_not_changed_from_the_menu() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true });
        let changes = |st: &State| {
            let v: Vec<_> = items(st, &Menu::Bar(Some(Island::Memory), false)).into_iter().flatten().collect();
            (v.iter().any(|i| [g::ADD, g::UNDO, g::CLOSE].contains(&i.glyph)), v.iter().any(|i| matches!(i.act, Act::Adjust(true))))
        };
        st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps];
        st.each_bar();
        assert_eq!(changes(&st), (true, false));
        st.cfg.bar.locked = true;
        st.each_bar();
        assert_eq!(changes(&st), (false, true));
        st.adjusting = true;
        assert_eq!(changes(&st), (true, false));
    }
}
