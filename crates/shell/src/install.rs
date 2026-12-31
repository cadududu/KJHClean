//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::guard;
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::{read_limited, write_atomic};
use smooth_core::APP;
use smooth_platform::{apps, logon, taskbar, util};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KJH Clean";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// Start this program once more.
pub fn again(how: &[&str]) -> bool {
    std::process::Command::new(exe()).args(how).spawn().is_ok()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &at_logon(&exe()))?;
        util::thread("logon", early);
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        util::thread("logon", || {
            let _ = logon::clear();
        });
    }
    Ok(())
}
/// How Windows starts it. Whoever comes second then leaves without a word.
pub const LOGON: &str = "--logon";
fn at_logon(exe: &Path) -> String {
    format!("\"{}\" {LOGON}", exe.display())
}
/// Ahead of the queue. Where that is not allowed, the entry under `Run` still does it, only later.
fn early() {
    let _ = logon::set(&exe().to_string_lossy(), LOGON);
}

/// Explorer lets the programs that start with Windows wait. With these it does not.
const SERIALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize";
const WAITS: [&str; 2] = ["StartupDelayInMSec", "WaitForIdleState"];
fn no_wait() -> PathBuf {
    util::data_dir().join("no-wait.txt")
}
/// Start without that wait, or give back what was there. Values somebody else has set stay as they are.
pub fn at_once(on: bool) -> Done {
    if on {
        let ours: Vec<&str> = WAITS.into_iter().filter(|w| util::reg_u32(HKEY_CURRENT_USER, SERIALIZE, w).is_none()).collect();
        if ours.is_empty() {
            return Ok(());
        }
        // First the note: what is not written down could not be undone.
        let was = smooth_core::store::text_limited(&no_wait(), 256).unwrap_or_default();
        smooth_core::store::write_atomic(&no_wait(), format!("{was}\n{}", ours.join("\n")).trim().as_bytes()).map_err(wrong)?;
        for w in ours {
            util::reg_set_u32(HKEY_CURRENT_USER, SERIALIZE, w, 0)?;
        }
        return Ok(());
    }
    let Ok(note) = smooth_core::store::text_limited(&no_wait(), 256) else { return Ok(()) };
    for w in WAITS.into_iter().filter(|w| note.lines().any(|l| l == *w)) {
        util::reg_delete(HKEY_CURRENT_USER, SERIALIZE, w);
    }
    let _ = std::fs::remove_file(no_wait());
    Ok(())
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\KJH Clean")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\KJH Clean.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    if let Some(pid) = call(Call::Quit) {
        guard::ended(pid, Duration::from_secs(10));
    }
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("KJH Clean is still running")))
}

/// The file people download is this program under another name, and opening it installs. Browsers add to the
/// name when it is downloaded twice.
pub fn is_installer(p: &Path) -> bool {
    p.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("kjh-clean-instalar"))
}
/// Whether this is the copy in the user's programs.
pub fn installed() -> bool {
    exe() == home().join("kjh-clean.exe")
}
pub fn opened_to_install() -> bool {
    is_installer(&exe())
}
/// Only what is in the file, as any installer does: a plain copy also takes along the note that it was
/// downloaded, and Windows would ask again every time it starts. Whole or not at all.
fn put(from: &Path, to: &Path) -> std::io::Result<()> {
    write_atomic(to, &std::fs::read(from)?)
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("kjh-clean.exe"));
    if from == to {
        return register(&from, &to);
    }
    let handed = taskbar::hand_over();
    let done = stop(&to).and_then(|()| std::fs::create_dir_all(home()).map_err(wrong)).and_then(|()| put(&from, &to).map_err(wrong)).and_then(|()| register(&from, &to));
    if handed {
        // The new copy clears the note as the first thing it does.
        let since = Instant::now();
        while done.is_ok() && taskbar::left_hidden() && since.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if taskbar::left_hidden() {
            taskbar::take_back(guard::running());
        }
    }
    done
}
/// The shortcut and the entry in Installed apps, and then the copy itself.
fn register(from: &Path, to: &Path) -> Done {
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", "KJH Clean (cadududu)"),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("URLInfoAbout", "https://github.com/cadududu/KJHClean"),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &at_logon(to))?;
        }
        // Not in the folder of the download, which could then not be moved.
        Command::new(to).current_dir(home()).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// What *Installed apps* in Windows does, from our own settings. It asks before anything happens.
pub fn ask_to_leave() -> Done {
    Command::new(exe()).arg("--uninstall").current_dir(home()).spawn().map(|_| ()).map_err(wrong)
}
/// When the file was replaced by hand: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("kjh-clean.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
    // Versions up to 0.5.78 only stood in the queue.
    if autostart() {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &at_logon(&to));
        // The bar is not on screen yet, and does not wait for this.
        util::thread("logon", early);
    }
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove KJH Clean from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("kjh-clean.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    let _ = claude_undo();
    set_autostart(false)?;
    // Not left to a thread: this process is about to end.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let _ = logon::clear();
    at_once(false)?;
    let _ = std::fs::remove_file(shortcut());
    smooth_platform::mail::vault::clear();
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("KJH_HOME").is_none() && util::data_dir().exists();
    if ours
        && ask(
            if crate::safe::exists() { tr("Delete your settings, notes, lists and saved passwords too?") } else { tr("Delete your settings, notes and lists too?") },
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    {
        let _ = std::fs::remove_dir_all(util::data_dir());
    }
    ask(tr("KJH Clean has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, but it can be moved. Windows clears that folder.
        let gone = std::env::temp_dir().join(format!("kjh-clean-removed-{}.exe", util::now()));
        let _ = std::fs::rename(&to, gone);
        let _ = std::fs::remove_dir(home());
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("KJH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("KJH Clean"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// Not repaired where it is broken: it is written back later.
fn settings_text(p: &Path) -> std::io::Result<String> {
    String::from_utf8(read_limited(p, 16 << 20)?).map_err(std::io::Error::other)
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match settings_text(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|c| c.contains(FLAG)))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        // Taking its place would mean running somebody else's command for them.
        Some(_) => return Err(tr("Claude Code already has a status line of your own; it was left as it is").into()),
        None => {}
    }
    let copy = p.with_extension("json.before-kjh");
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
fn claude_undo() -> Result<(), String> {
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    m.shift_remove("statusLine");
    write_settings(m)
}

/// The status line itself: remember the limits and print them. It starts no other program.
pub fn claude_line() {
    let mut json = String::new();
    // A few kilobytes, as a rule.
    let _ = std::io::stdin().take(4 << 20).read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " restantes" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_download_installs_when_opened() {
        for yes in ["KJH-Clean-Instalar.exe", "KJH-Clean-Instalar (1).exe", "kjh-clean-instalar - Copia.exe"] {
            assert!(is_installer(&Path::new(r"C:\Users\a\Downloads").join(yes)), "{yes}");
        }
        for no in ["kjh-clean.exe", "KJH Clean.exe", "instalar.exe"] {
            assert!(!is_installer(&Path::new(r"C:\KJH-Clean-Instalar").join(no)), "{no}");
        }
        assert!(!is_installer(&home().join("kjh-clean.exe")));
    }
    #[test]
    fn the_copy_is_whole_and_replaces_the_old_one() {
        let d = std::env::temp_dir().join(format!("kjh-install-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (from, to) = (d.join("KJH-Clean-Instalar.exe"), d.join("kjh-clean.exe"));
        let mark = |p: &Path| PathBuf::from(format!("{}:Zone.Identifier", p.display()));
        std::fs::write(&from, vec![7; 300_000]).unwrap();
        std::fs::write(mark(&from), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        std::fs::write(&to, "old").unwrap();
        put(&from, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), vec![7; 300_000]);
        assert!(std::fs::read(mark(&from)).is_ok() && std::fs::read(mark(&to)).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "nothing left behind");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
