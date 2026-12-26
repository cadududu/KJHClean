//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::toast::{face, lines, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

fn list() -> Option<Db> {
    let dir = std::env::var_os("LOCALAPPDATA")?;
    Db::open(&Path::new(&dir).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
/// Has anything been written to that list? Asking Windows for the notifications keeps the processor busy for some
/// 15 ms, this for a few millionths of a second.
#[derive(Default)]
struct Calm {
    db: Option<Db>,
    version: Option<String>,
    looked: Option<Instant>,
}
impl Calm {
    /// However calm it is, look this often, in case the file was replaced or is not used any more.
    const TRUST: Duration = Duration::from_secs(30);
    /// `false` when it is time to look. Call it before looking, so that nothing falls in between.
    fn calm(&mut self, open: impl Fn() -> Option<Db>) -> bool {
        let trusted = self.looked.is_some_and(|t| t.elapsed() < Self::TRUST);
        if !trusted {
            // The number only means something to the connection that asked.
            self.db = open();
            self.looked = Some(Instant::now());
        }
        let now = self.db.as_ref().and_then(|d| d.rows(c"PRAGMA data_version", 0)?.pop()?.pop());
        let same = now.is_some() && now == self.version;
        self.version = now;
        trusted && same
    }
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = list()?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
    })
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        let mut calm = Calm::default();
        loop {
            // The change event only works for packaged apps, so look every now and then.
            let told = match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    true
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    true
                }
                Ok(Cmd::Look) => true,
                Err(RecvTimeoutError::Timeout) => false,
                Err(_) => break,
            };
            if calm.calm(list) && !told && late == 0 {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                calm.looked = None;
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                calm.looked = None;
                continue;
            };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            if seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 { ids } else { vec![] };
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calm_until_somebody_writes() {
        let file = std::env::temp_dir().join(format!("kjh-calm-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let other = Db::create(&file).unwrap();
        other.rows(c"PRAGMA journal_mode = WAL", 0).unwrap();
        other.rows(c"CREATE TABLE t (x)", 0).unwrap();
        let mut c = Calm::default();
        let open = || Db::open(&file);
        assert!(!c.calm(open), "the first look is always due");
        assert!(c.calm(open) && c.calm(open));
        other.rows(c"INSERT INTO t VALUES (?1)", 1).unwrap();
        assert!(!c.calm(open), "something was written");
        assert!(c.calm(open));
        other.rows(c"DELETE FROM t", 0).unwrap();
        assert!(!c.calm(open), "something was removed");
        // A list that cannot be read calms nobody.
        let mut c = Calm::default();
        assert!(!c.calm(|| None) && !c.calm(|| None));
        drop((c, other));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", file.display()));
        }
    }

    /// `cargo test -p smooth-platform what_a_look_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "measures this computer"]
    fn what_a_look_costs() {
        let mut c = Calm::default();
        c.calm(list);
        let t = Instant::now();
        let calm = (0..1000).filter(|_| c.calm(list)).count();
        println!("{:?} each, calm {calm} times of 1000", t.elapsed() / 1000);
        let l = UserNotificationListener::Current().unwrap();
        let t = Instant::now();
        for _ in 0..20 {
            let _ = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).map(|v| v.Size());
        }
        println!("{:?} for the list itself", t.elapsed() / 20);
    }
}
