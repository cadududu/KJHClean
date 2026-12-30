//! What Start shows: the pins Windows has in its own Start menu, and which entries are only tools of Windows.
use crate::config::Folder;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Pin {
    /// The name Windows knows an app by.
    App(String),
    /// Where its shortcut is, possibly beginning with a variable such as `%APPDATA%`.
    Link(String),
}

/// The pins in the layout that Windows writes, in their order. What is in folders comes where the folder is.
pub fn pins(layout: &str) -> Vec<Pin> {
    let mut out = vec![];
    if let Ok(v) = serde_json::from_str::<Value>(layout.trim_start_matches('\u{feff}')) {
        if let Some(list) = v.get("pinnedList") {
            gather(list, &mut out);
        }
    }
    out
}
fn gather(v: &Value, out: &mut Vec<Pin>) {
    match v {
        Value::Array(a) => a.iter().for_each(|v| gather(v, out)),
        Value::Object(o) => {
            for (k, v) in o {
                let pin = match (k.to_lowercase().as_str(), v.as_str()) {
                    ("packagedappid" | "desktopappid", Some(s)) => Pin::App(s.into()),
                    ("desktopapplink", Some(s)) => Pin::Link(s.into()),
                    // A page of a browser. It names the browser, which is not what was pinned.
                    ("secondarytile", _) => continue,
                    _ => {
                        gather(v, out);
                        continue;
                    }
                };
                if !out.contains(&pin) {
                    out.push(pin);
                }
            }
        }
        _ => {}
    }
}

/// What a known folder of Windows is called at the beginning of an app's name: System32, its 32-bit twin and Windows.
const FOLDERS: [&str; 3] = ["{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}\\", "{d65231b0-b2f1-4857-a4ce-a8e7c6ea7d27}\\", "{f38bf404-1d43-42f2-9305-67de0b28fc23}\\"];
/// Programs of Windows that are apps like any other.
const APPS: [&str; 6] = ["explorer.exe", "notepad.exe", "mspaint.exe", "snippingtool.exe", "win32calc.exe", "mstsc.exe"];
/// Programs that only run a part of something else: a page of settings, a component, an installer. And two tools
/// that Windows itself starts with arguments.
const HELPERS: [&str; 7] = ["rundll32.exe", "regsvr32.exe", "mmc.exe", "control.exe", "msiexec.exe", "taskmgr.exe", "perfmon.exe"];

/// Whether an entry of the app list is a tool of Windows, the settings of a component or an uninstaller. Windows
/// keeps its own tools in a folder; that folder itself stays, so nothing is out of reach.
/// `windows`: where Windows is. `args`: the shortcut hands something to the program.
pub fn is_tool(id: &str, name: &str, target: &str, args: bool, windows: &str) -> bool {
    let (id, name, target) = (id.to_lowercase(), name.to_lowercase(), target.to_lowercase());
    if id.contains('!') || id.starts_with("steam:") || ["microsoft.windows.explorer", "microsoft.windows.administrativetools"].contains(&id.as_str()) {
        return false;
    }
    if ["microsoft.windows.controlpanel", "microsoft.windows.shell.rundialog"].contains(&id.as_str()) {
        return true;
    }
    let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_string();
    let program = file(&target);
    let removes = ["unins", "uninstall"].iter().any(|p| program.starts_with(p)) || ["uninstall ", "desinstalar "].iter().any(|p| name.starts_with(p));
    if removes || HELPERS.contains(&program.as_str()) || [".ax", ".dll", ".cpl", ".msc"].iter().any(|e| program.ends_with(e)) {
        return true;
    }
    // A prompt that somebody else's program has prepared for itself.
    if args || APPS.contains(&program.as_str()) {
        return false;
    }
    if let Some(rest) = FOLDERS.iter().find_map(|f| id.strip_prefix(f)) {
        return !APPS.contains(&file(rest).as_str());
    }
    let windows = windows.to_lowercase();
    // Installers keep pictures in there, and drivers their programs.
    let inside = target.strip_prefix(windows.trim_end_matches('\\')).filter(|_| !windows.is_empty()).and_then(|r| r.strip_prefix('\\'));
    inside.is_some_and(|r| (r.starts_with("system32\\") || r.starts_with("syswow64\\") || !r.contains('\\')) && !r.contains("\\driverstore\\"))
}

/// One place among the pins: an app, or a folder with those of its apps that are pinned.
#[derive(Clone, Debug, PartialEq)]
pub struct Place<'a> {
    pub folder: Option<&'a Folder>,
    pub apps: Vec<&'a str>,
}
impl Place<'_> {
    pub fn id(&self) -> &str {
        self.folder.map_or(self.apps[0], |f| &f.id)
    }
}
/// The pins with their folders. One stands where the first of its apps would be.
pub fn places<'a>(pins: &'a [String], folders: &'a [Folder]) -> Vec<Place<'a>> {
    let mut out: Vec<Place> = vec![];
    for p in pins {
        let folder = folders.iter().find(|f| f.apps.contains(p));
        match out.iter_mut().find(|e| folder.is_some() && e.folder == folder) {
            Some(e) => e.apps.push(p),
            None => out.push(Place { folder, apps: vec![p] }),
        }
    }
    for e in &mut out {
        if let Some(f) = e.folder {
            e.apps.sort_by_key(|a| f.apps.iter().position(|x| x == a));
        }
    }
    out
}
/// The pins after what is called `id` was put before the place with the number `to`. A folder takes its apps along.
pub fn put(pins: &[String], folders: &[Folder], id: &str, to: usize) -> Vec<String> {
    let mut all = places(pins, folders);
    if let Some(from) = all.iter().position(|p| p.id() == id) {
        let p = all.remove(from);
        all.insert(if from < to { to - 1 } else { to }.min(all.len()), p);
    }
    all.iter().flat_map(|p| p.apps.iter().map(|a| a.to_string())).collect()
}

/// Where something that is dragged over a grid would go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Into a folder with this one.
    Onto(usize),
    /// Before this one, or after the last.
    Before(usize),
}
/// `x` and `y` in places of the grid from its first one. `joins`: whether it may go into a folder.
/// `None` where it is already, and away from the grid.
pub fn aim(n: usize, cols: usize, x: f32, y: f32, from: usize, joins: bool) -> Option<Aim> {
    if n == 0 || x < 0.0 || y < 0.0 || x >= cols as f32 || y >= n.div_ceil(cols) as f32 {
        return None;
    }
    let i = y as usize * cols + x as usize;
    let part = x.fract();
    let to = if i >= n {
        n
    } else if joins && i != from && (0.25..0.75).contains(&part) {
        return Some(Aim::Onto(i));
    } else {
        i + (part >= 0.5) as usize
    };
    (to != from && to != from + 1).then_some(Aim::Before(to))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_come_in_their_order() {
        let text = "\u{feff}".to_string()
            + r#"{"applyOnce":false,"pinnedList":[
            {"desktopAppLink":"%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\File Explorer.lnk"},
            {"packagedAppId":"Microsoft.Paint_8wekyb3d8bbwe!App"},
            {"secondaryTile":{"tileId":"x","packagedAppId":"Microsoft.MicrosoftEdge.Stable_8wekyb3d8bbwe!App"}},
            {"folder":{"name":"Games","items":[{"desktopAppID":"Valve.Steam"},{"packagedAppId":"Microsoft.Paint_8wekyb3d8bbwe!App"}]}},
            {"desktopAppId":"Chrome"}]}"#;
        let app = |s: &str| Pin::App(s.into());
        let link = Pin::Link(r"%APPDATA%\Microsoft\Windows\Start Menu\Programs\File Explorer.lnk".into());
        assert_eq!(pins(&text), [link, app("Microsoft.Paint_8wekyb3d8bbwe!App"), app("Valve.Steam"), app("Chrome")]);
        for bad in ["", "{", "[]", r#"{"pinnedList":7}"#, "<xml/>"] {
            assert_eq!(pins(bad), [], "{bad}");
        }
    }
    #[test]
    fn tools_are_told_from_apps() {
        let tool = |id: &str, name: &str, target: &str, args| is_tool(id, name, target, args, r"C:\Windows");
        for (id, name, target, args) in [
            (r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\iscsicpl.exe", "iSCSI Initiator", "", false),
            ("Microsoft.AutoGenerated.{1}", "iSCSI Initiator", r"C:\WINDOWS\system32\iscsicpl.exe", false),
            ("Microsoft.AutoGenerated.{2}", "LAV Splitter", r"C:\Windows\System32\rundll32.exe", true),
            ("Microsoft.AutoGenerated.{3}", "Services", r"C:\Windows\system32\services.msc", false),
            (r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\regedit.exe", "Registry Editor", r"C:\Windows\regedit.exe", false),
            ("Microsoft.Windows.ControlPanel", "Control Panel", "", false),
            ("Microsoft.AutoGenerated.{5}", "Task Manager", r"C:\Windows\system32\taskmgr.exe", true),
            ("x", "Uninstall Something", r"C:\S\remove.exe", false),
            ("x", "Something", r"C:\S\unins000.exe", false),
        ] {
            assert!(tool(id, name, target, args), "{name} {target}");
        }
        for (id, name, target, args) in [
            ("Microsoft.Windows.Explorer", "File Explorer", r"C:\Windows\explorer.exe", false),
            ("Microsoft.Windows.AdministrativeTools", "Windows Tools", r"C:\Windows\system32\control.exe", true),
            (r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe", "Notepad", "", false),
            ("Microsoft.AutoGenerated.{4}", "Build prompt", r"C:\Windows\system32\cmd.exe", true),
            ("Microsoft.Windows.RemoteDesktop", "Remote Desktop Connection", r"C:\Windows\system32\mstsc.exe", false),
            ("x", "Office", r"C:\Windows\Installer\{90}\word.exe", false),
            ("x", "Graphics", r"C:\Windows\System32\DriverStore\FileRepository\a\panel.exe", false),
            ("Chrome", "Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", false),
            ("x", "Elsewhere", r"C:\WindowsApps\a.exe", false),
            ("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", "", false),
            ("steam://rungameid/7", "Uninstall Simulator", "", false),
        ] {
            assert!(!tool(id, name, target, args), "{name} {target}");
        }
    }
    fn folder(id: &str, apps: &[&str]) -> Folder {
        Folder { id: id.into(), name: "x".into(), apps: apps.iter().map(|a| a.to_string()).collect() }
    }
    #[test]
    fn a_folder_among_the_pins_moves_as_one() {
        let pins: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).into();
        let all = [folder("start-folder:1", &["d", "b", "gone"])];
        let ids = |v: &[String]| places(v, &all).iter().map(|p| p.id().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(&pins), ["a", "start-folder:1", "c", "e"]);
        assert_eq!(places(&pins, &all)[1].apps, ["d", "b"]);
        assert_eq!(ids(&put(&pins, &all, "start-folder:1", 4)), ["a", "c", "e", "start-folder:1"]);
        assert_eq!(ids(&put(&pins, &all, "e", 0)), ["e", "a", "start-folder:1", "c"]);
        // Nothing gets lost, whatever is asked for.
        for (id, to) in [("a", 99), ("nobody", 0), ("start-folder:1", 0)] {
            let mut v = put(&pins, &all, id, to);
            v.sort();
            assert_eq!(v, pins, "{id} {to}");
        }
    }
    #[test]
    fn the_middle_of_a_tile_joins_and_its_sides_make_room() {
        // Eight in rows of six; the third one is dragged.
        let at = |x, y, joins| aim(8, 6, x, y, 2, joins);
        assert_eq!(at(0.5, 0.5, true), Some(Aim::Onto(0)));
        assert_eq!(at(0.1, 0.5, true), Some(Aim::Before(0)));
        assert_eq!(at(0.9, 0.5, true), Some(Aim::Before(1)));
        assert_eq!(at(0.4, 0.5, false), Some(Aim::Before(0)));
        // Over itself and right beside itself nothing changes.
        for x in [1.9, 2.1, 2.5, 2.9, 3.1] {
            assert_eq!(at(x, 0.2, true), None, "{x}");
        }
        assert_eq!(at(4.5, 1.5, true), Some(Aim::Before(8)));
        assert!([(-0.1, 0.0), (6.0, 0.0), (1.0, 2.0), (1.0, -0.5)].iter().all(|p| at(p.0, p.1, true).is_none()));
        assert_eq!(aim(0, 6, 0.5, 0.5, 0, true), None);
    }
}
