//! Which app buttons the bar shows, and matching windows to apps.

use crate::config::Folder;

/// The app that is also the desktop.
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub windows: Vec<isize>,
    pub pinned: bool,
}

/// The settings of this program among the apps, while they are open or minimised.
pub const OWN: &str = "own:settings";
/// They are drawn on the bar's own surface, so this stands for a window that does not exist.
pub const OWN_WINDOW: isize = -1;

/// One place on the bar: an app, or a folder with those of its apps that are there.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry<'a> {
    pub folder: Option<&'a Folder>,
    pub tasks: Vec<&'a Task>,
}
impl Entry<'_> {
    pub fn id(&self) -> &str {
        self.folder.map_or(&self.tasks[0].id, |f| &f.id)
    }
}
/// What stands on the bar. A folder is where the first of its apps would be.
pub fn entries<'a>(tasks: &'a [Task], folders: &'a [Folder]) -> Vec<Entry<'a>> {
    let mut out: Vec<Entry> = vec![];
    for t in tasks {
        let folder = folders.iter().find(|f| f.apps.contains(&t.id));
        match out.iter_mut().find(|e| folder.is_some() && e.folder == folder) {
            Some(e) => e.tasks.push(t),
            None => out.push(Entry { folder, tasks: vec![t] }),
        }
    }
    for e in &mut out {
        if let Some(f) = e.folder {
            e.tasks.sort_by_key(|t| f.apps.iter().position(|a| *a == t.id));
        }
    }
    out
}
/// The order of the apps after the place `from` has moved to `to`. A folder takes all of its apps along.
pub fn reorder(order: &[String], entries: &[Entry], from: usize, to: usize) -> Vec<String> {
    let mut list: Vec<&Entry> = entries.iter().collect();
    crate::layout::move_item(&mut list, from, to);
    let mut out: Vec<String> = list.iter().flat_map(|e| e.tasks.iter().map(|t| t.id.clone())).collect();
    // Hidden ones are not on the bar, but they come back some day.
    let rest: Vec<_> = order.iter().filter(|o| !out.contains(o)).cloned().collect();
    out.extend(rest);
    out
}

/// `order` is the user's arrangement and survives between calls; new apps go to its end.
/// `windows` are `(window, app id)`, front to back.
pub fn arrange(order: &mut Vec<String>, pins: &[String], windows: &[(isize, String)], hidden: &[String]) -> Vec<Task> {
    let mut seen = std::collections::HashSet::new();
    order.retain(|id| (pins.contains(id) || windows.iter().any(|w| w.1 == *id)) && seen.insert(id.clone()));
    for p in pins {
        if !order.contains(p) {
            // After the pin before it, so that pins keep their order when nothing was moved.
            let i = pins.iter().position(|x| x == p).unwrap_or(0);
            let at = pins[..i].iter().rev().find_map(|q| order.iter().position(|o| o == q)).map_or(0, |x| x + 1);
            order.insert(at, p.clone());
        }
    }
    // Older windows are at the back.
    for (_, id) in windows.iter().rev() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    order.iter().filter(|id| !hidden.contains(id)).map(|id| Task { id: id.clone(), windows: windows.iter().filter(|w| w.1 == *id).map(|w| w.0).collect(), pinned: pins.contains(id) }).collect()
}

/// Pins first and in their order, then the rest as it was. For when the pins become known after the open windows.
pub fn pins_first(order: &mut [String], pins: &[String]) {
    order.sort_by_key(|id| pins.iter().position(|p| p == id).unwrap_or(pins.len()));
}

/// Finds the installed app a window belongs to. `apps` are `(id, program behind the shortcut)`.
pub fn match_app(aumid: &str, exe: &str, apps: &[(&str, &str)]) -> Option<usize> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if !aumid.is_empty() {
        if let Some(i) = apps.iter().position(|a| same(a.0, aumid)) {
            return Some(i);
        }
    }
    if exe.is_empty() {
        return None;
    }
    // Folder windows do not say whose they are.
    if exe.to_lowercase().ends_with("\\explorer.exe") {
        if let Some(i) = apps.iter().position(|a| same(a.0, EXPLORER)) {
            return Some(i);
        }
    }
    if let Some(i) = apps.iter().position(|a| same(a.1, exe)) {
        return Some(i);
    }
    // Launchers that update themselves: `…\Name\Update.exe` or `…\Name\Name.exe` starts `…\Name\app-1.2\Name.exe`.
    let split = |p: &str| p.rfind('\\').map(|i| (p[..=i].to_lowercase(), p[i + 1..].to_lowercase()));
    let (dir, name) = split(exe)?;
    let same_name = apps.iter().position(|a| split(a.1).is_some_and(|(d, n)| (n == "update.exe" || n == name) && dir.starts_with(&d)));
    // Of some only the name of the program is known.
    let same_name = same_name.or_else(|| apps.iter().position(|a| a.1.len() > 4 && !a.1.contains(['\\', ':']) && same(a.1, &name)));
    // Games are below the folder of Steam, but they are not Steam.
    if same_name.is_some() || dir.contains("\\steamapps\\") {
        return same_name;
    }
    // Programs that leave their windows to a helper further down: `…\Steam.exe` to `…\bin\steamwebhelper.exe`,
    // `…\Name.Launcher.exe` to `…\v1.2\Name.Client.exe`.
    apps.iter().position(|a| {
        split(a.1).is_some_and(|(d, n)| {
            let own = n.trim_end_matches(".exe").trim_end_matches("launcher").trim_end_matches(['.', '-', '_', ' ']);
            own.len() > 2 && name.starts_with(own) && dir.len() > d.len() && dir.starts_with(&d)
        })
    })
}

/// The pins, with those that cannot be started exchanged for the app they stand for. That is a helper pinned
/// from its window, or a name that only the shortcut on the taskbar uses. `shortcuts` are what is pinned there,
/// `(id, program)`. If the program is in no list of apps, it goes by its path. A pin that nobody recognises stays as it is.
pub fn mend(pins: &[String], shortcuts: &[(String, String)], apps: &[(&str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in pins {
        let known = apps.iter().any(|a| a.0 == p);
        let exe = if p.contains(":\\") { p } else { shortcuts.iter().find(|s| s.0 == *p).map_or("", |s| &s.1) };
        let app = if known { None } else { match_app("", exe, apps) };
        let id = match app {
            Some(i) => apps[i].0,
            // The name of a program alone starts nothing.
            None if known || !exe.contains('\\') || apps.is_empty() => p,
            None => exe,
        };
        let id = id.to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn ids(t: &[Task]) -> String {
        t.iter().map(|t| t.id.as_str()).collect()
    }
    #[test]
    fn pins_first_then_open_ones() {
        let mut o = vec![];
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let t = arrange(&mut o, &s(&["a", "b"]), &w, &[]);
        assert_eq!(ids(&t), "abxy");
        assert_eq!((t[2].windows.as_slice(), t[2].pinned, t[0].windows.len()), (&[1, 4][..], false, 0));
        // Moved by the user: the arrangement holds, a closed app leaves, a new pin finds its place.
        o = s(&["x", "a", "b", "y"]);
        let t = arrange(&mut o, &s(&["a", "c", "b"]), &w[..2], &[]);
        assert_eq!(ids(&t), "xacb");
        assert_eq!(ids(&arrange(&mut o, &s(&["a"]), &w, &s(&["x"]))), "aby");
    }
    #[test]
    fn a_folder_is_one_place() {
        let tasks: Vec<Task> = ["a", "b", "c", "d"].iter().map(|id| Task { id: id.to_string(), ..Default::default() }).collect();
        let folders = [Folder { id: "folder:1".into(), name: "F".into(), apps: s(&["d", "gone", "b"]) }];
        let e = entries(&tasks, &folders);
        assert_eq!(e.iter().map(|e| e.id()).collect::<Vec<_>>(), ["a", "folder:1", "c"]);
        assert_eq!(e[1].tasks.iter().map(|t| t.id.as_str()).collect::<String>(), "db");
        let o = s(&["a", "b", "hidden", "c", "d"]);
        assert_eq!(reorder(&o, &e, 1, 0), s(&["d", "b", "a", "c", "hidden"]));
        assert_eq!(reorder(&o, &e, 0, 2), s(&["d", "b", "c", "a", "hidden"]));
    }
    #[test]
    fn a_helper_belongs_to_its_app() {
        let apps = [("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Go", r"C:\P\go.exe")];
        assert_eq!(match_app("", r"C:\Steam\bin\cef\steamwebhelper.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\P\Vpn\v5.1\Vpn.Client.exe", &apps), Some(1));
        assert_eq!(match_app("", r"C:\Steam\steamapps\common\World\steamworld.exe", &apps), None, "a game is not Steam");
        assert_eq!(match_app("", r"C:\Steam\steamreport.exe", &apps), None, "next to the app, not below it");
        assert_eq!(match_app("", r"C:\P\Other\gopher.exe", &apps), None, "too short a name to go by");
    }
    #[test]
    fn a_program_known_only_by_name() {
        let apps = [("Team", "TeamSpeak.exe"), ("Empty", ""), ("Folder", r"C:\X\TeamSpeak.exe")];
        assert_eq!(match_app("", r"C:\L\TeamSpeak\TeamSpeak.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\X\TeamSpeak.exe", &apps), Some(2), "the whole path is better");
        assert_eq!(match_app("", r"C:\L\TeamSpeak\patcher.exe", &apps), None);
    }
    #[test]
    fn pins_that_cannot_be_started_are_exchanged() {
        let apps = [("Edge", r"C:\Edge\msedge.exe"), ("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe")];
        let shortcuts = [("Vpn.Taskbar", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Only.Pinned", r"D:\only.exe"), ("Edge", r"C:\old.exe")];
        let shortcuts = shortcuts.map(|(id, exe)| (id.to_string(), exe.to_string()));
        let pins = s(&["Edge", r"C:\Steam\bin\cef\steamwebhelper.exe", "Vpn.Taskbar", "Gone", r"C:\other.exe", "Steam", "Only.Pinned"]);
        let good = mend(&pins, &shortcuts, &apps);
        assert_eq!(good, s(&["Edge", "Steam", "Vpn", "Gone", r"C:\other.exe", r"D:\only.exe"]));
        assert_eq!(mend(&good, &shortcuts, &apps), good);
        assert_eq!(mend(&pins, &shortcuts, &[]), pins, "before the apps are known");
    }
    #[test]
    fn pins_that_come_late_still_lead() {
        let w = [(1, "c".to_string()), (2, "x".into()), (3, "a".into())];
        let mut o = vec![];
        arrange(&mut o, &[], &w, &[]);
        let pins = s(&["a", "b", "c"]);
        pins_first(&mut o, &pins);
        assert_eq!(ids(&arrange(&mut o, &pins, &w, &[])), "abcx");
    }
    #[test]
    fn whose_window() {
        let apps = [
            ("Brave", r"C:\Brave\brave.exe"),
            ("Discord.Discord", r"C:\L\Discord\Update.exe"),
            ("Edge", r"C:\Edge\msedge.exe"),
            ("Kit", r"C:\Windows\explorer.exe"),
            ("Microsoft.Windows.Explorer", ""),
        ];
        assert_eq!(match_app("", r"C:\Windows\Explorer.EXE", &apps), Some(4));
        assert_eq!(match_app("brave", r"C:\other.exe", &apps), Some(0));
        assert_eq!(match_app("", r"c:\edge\MSEDGE.exe", &apps), Some(2));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Discord.exe", &apps), Some(1));
        let apps = [("Discord.Discord", r"C:\L\Discord\Discord.exe")];
        assert_eq!(match_app("", r"C:\L\discord\app-1.0\Discord.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Tool.exe", &apps), None);
        assert_eq!(match_app("Unknown", r"C:\L\tool.exe", &apps), None);
        assert_eq!(match_app("", "", &[("a", "")]), None);
    }
}
