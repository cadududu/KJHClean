//! What Start shows: the pins Windows has in its own Start menu, and which entries are only tools of Windows.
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
}
