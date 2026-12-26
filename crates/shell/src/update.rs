//! Newer versions, from the releases of this project on GitHub and from nowhere else. The download is the same
//! installer people fetch by hand; it is started only when it is exactly the file its release describes.
use crate::install;
use smooth_core::config::Updates;
use smooth_core::store::write_atomic;
use smooth_platform::{util, web};
use std::path::PathBuf;
use std::process::Command;

pub const PAGE: &str = "https://github.com/cadududu/KJHClean/releases/latest";
const FILES: &str = "https://github.com/cadududu/KJHClean/releases/download";
const NAME: &str = "KJH-Clean-Instalar.exe";
/// Many times what it needs today.
const LARGEST: usize = 64 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    /// Nobody has asked yet.
    #[default]
    Unknown,
    Looking,
    /// This is the newest one.
    None,
    Found(String),
    /// Here, checked, and waiting for a quiet moment.
    Ready(String, PathBuf),
    Failed,
}

type Version = (u32, u32, u32);
fn version(s: &str) -> Option<Version> {
    let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok().filter(|_| p.len() < 6 && p.bytes().all(|b| b.is_ascii_digit())));
    let v = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(v)
}
/// The version a release page is about, if it is newer than `mine`.
fn newer(page: &str, mine: &str) -> Result<Option<String>, ()> {
    let v = version(page.rsplit_once("/releases/tag/").ok_or(())?.1).ok_or(())?;
    Ok((Some(v) > version(mine)).then(|| format!("{}.{}.{}", v.0, v.1, v.2)))
}
/// The sum in a list of `sum  name`.
fn sum_of(list: &str) -> Option<String> {
    let mut w = list.trim_start_matches('\u{feff}').lines().map(|l| l.split_whitespace()).find_map(|mut w| Some((w.next()?, w.next()?)).filter(|x| x.1.trim_start_matches('*') == NAME)).into_iter();
    w.next().map(|x| x.0.to_lowercase()).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn folder() -> PathBuf {
    util::data_dir().join("update")
}
/// The version that was started last, so that one that does not work is not started again and again.
fn note() -> PathBuf {
    util::data_dir().join("update.txt")
}
pub fn tried(v: &str) -> bool {
    smooth_core::store::read_limited(&note(), 100).is_ok_and(|t| t == v.as_bytes())
}
/// After a start: tidy up, and whether an update has just brought this version.
pub fn arrived() -> bool {
    let _ = std::fs::remove_dir_all(folder());
    let done = tried(env!("CARGO_PKG_VERSION"));
    if done {
        let _ = std::fs::remove_file(note());
    }
    done
}

/// Is there a newer one? With `fetch` it is brought along. Takes as long as the network does.
pub fn look(fetch: bool) -> Update {
    let found = web::leads_to(PAGE).ok().and_then(|p| newer(&p, env!("CARGO_PKG_VERSION")).ok());
    match found {
        None => Update::Failed,
        Some(None) => Update::None,
        Some(Some(v)) if !fetch => Update::Found(v),
        Some(Some(v)) => download(&v).map_or(Update::Failed, |p| Update::Ready(v, p)),
    }
}
fn download(v: &str) -> Option<PathBuf> {
    let sum = sum_of(&String::from_utf8(web::release(&format!("{FILES}/v{v}/SHA256.txt"), 4096).ok()?).ok()?)?;
    let file = web::release(&format!("{FILES}/v{v}/{NAME}"), LARGEST).ok()?;
    if !file.starts_with(b"MZ") || util::sha256(&file)? != sum {
        return None;
    }
    let to = folder().join(NAME);
    std::fs::create_dir_all(folder()).ok()?;
    write_atomic(&to, &file).ok()?;
    Some(to)
}
/// Seconds until the start of a session is over.
const SETTLED: u64 = 600;
/// What to do with a version that is here and waits for a good moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// Nobody wants it installed by itself any more.
    Never,
    Later,
    Now,
}
/// `mode` is what the settings say at this moment, not when it was fetched. `up` is for how many seconds this program
/// has been running: right after somebody signed in Windows knows of no input yet and calls that hours of silence,
/// while everything is still starting.
pub fn moment(mode: Updates, idle: u32, up: u64, busy: bool) -> Moment {
    match mode {
        Updates::Off | Updates::Tell => Moment::Never,
        Updates::Install if idle >= 120 && up >= SETTLED && !busy => Moment::Now,
        Updates::Install => Moment::Later,
    }
}
/// Start the installer. It asks this copy to leave, takes its place and starts the new one.
pub fn start(v: &str, file: &PathBuf) -> bool {
    write_atomic(&note(), v.as_bytes()).is_ok() && Command::new(file).current_dir(util::data_dir()).spawn().is_ok()
}

/// `--update`: all of it at once, for whoever asks on the command line.
pub fn now() -> windows::core::Result<()> {
    let wrong = |m: &str| Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, m));
    if !install::installed() {
        return wrong(smooth_core::i18n::tr("Only the installed copy can update itself"));
    }
    match look(true) {
        Update::Ready(v, p) if start(&v, &p) => Ok(()),
        Update::None => Ok(()),
        _ => wrong(smooth_core::i18n::tr("The update did not work. Nothing was changed")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_choice_counts() {
        // It was fetched to be installed, then somebody changed their mind.
        for mode in [Updates::Off, Updates::Tell] {
            for (idle, busy) in [(0, true), (0, false), (120, false), (90_000, false)] {
                assert_eq!(moment(mode, idle, 9000, busy), Moment::Never);
            }
        }
        assert_eq!(moment(Updates::Install, 119, 9000, false), Moment::Later);
        assert_eq!(moment(Updates::Install, 9000, 9000, true), Moment::Later);
        assert_eq!(moment(Updates::Install, 120, 9000, false), Moment::Now);
        // The computer has just been switched on.
        assert_eq!(moment(Updates::Install, 180_000, 83, false), Moment::Later);
        assert_eq!(moment(Updates::Install, 180_000, SETTLED, false), Moment::Now);
    }
    #[test]
    fn only_newer_versions_count() {
        let page = |v: &str| format!("https://github.com/a/b/releases/tag/{v}");
        assert_eq!(newer(&page("v0.5.10"), "0.5.9"), Ok(Some("0.5.10".into())));
        assert_eq!(newer(&page("v1.0.0"), "0.9.9"), Ok(Some("1.0.0".into())));
        for old in ["v0.5.9", "v0.5.8", "v0.4.99"] {
            assert_eq!(newer(&page(old), "0.5.9"), Ok(None), "{old}");
        }
        for bad in ["v1", "v1.2.3.4", "v1.2.3-beta", "v1.2.x", "../../x", "v1.2.+3", ""] {
            assert_eq!(newer(&page(bad), "0.5.9"), Err(()), "{bad}");
        }
        assert_eq!(newer("https://github.com/a/b/releases", "0.5.9"), Err(()));
    }
    #[test]
    fn the_sum_belongs_to_the_installer() {
        let s = "AB".repeat(32);
        assert_eq!(sum_of(&format!("\u{feff}{s}  {NAME}\r\n")), Some(s.to_lowercase()));
        assert_eq!(sum_of(&format!("{s}  other.exe")), None);
        assert_eq!(sum_of(&format!("abc  {NAME}")), None);
        assert_eq!(sum_of(""), None);
        assert_eq!(util::sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
