//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::toast::{activator, face, lines, offers, Face, Offers, Press};
use std::collections::HashSet;
use std::ffi::CStr;
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};
use windows::Win32::System::Com::{CLSIDFromString, CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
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
    pub offers: Offers,
    /// What its program registered to be told about clicks. Only looked up for new ones.
    pub told: Option<GUID>,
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
            offers: offers(&xml),
            told: known.iter().find(|n| n.id == *id).and_then(|n| n.told),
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
        offers: Offers::default(),
        told: None,
    })
}

/// The class that Windows starts when a notification of this program is clicked.
fn who_is_told(aumid: &str) -> Option<GUID> {
    let key = format!(r"Software\Classes\AppUserModelId\{aumid}");
    let own = || [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| crate::util::reg_text(root, &key, "CustomActivator"));
    let id = own().and_then(|s| guid(&s)).or_else(|| crate::apps::toast_activator(aumid)).or_else(|| guid(&activator(&manifest(aumid)?)?));
    id.filter(|g| *g != GUID::zeroed())
}
fn guid(s: &str) -> Option<GUID> {
    let s = format!("{{{}}}", s.trim().trim_matches(['{', '}']));
    unsafe { CLSIDFromString(&HSTRING::from(s)).ok() }
}
/// What the package of an app says about itself.
fn manifest(aumid: &str) -> Option<String> {
    let family = HSTRING::from(aumid.split_once('!')?.0);
    unsafe {
        let (mut n, mut len) = (0, 0);
        let _ = GetPackagesByPackageFamily(&family, &mut n, None, &mut len, None);
        let (mut names, mut text) = (vec![PWSTR::null(); n as usize], vec![0u16; len as usize]);
        if n == 0 || GetPackagesByPackageFamily(&family, &mut n, Some(names.as_mut_ptr()), &mut len, Some(PWSTR(text.as_mut_ptr()))) != ERROR_SUCCESS {
            return None;
        }
        let (mut place, mut len) = ([0u16; 1024], 1024);
        if GetPackagePathByFullName(*names.first()?, &mut len, Some(PWSTR(place.as_mut_ptr()))) != ERROR_SUCCESS {
            return None;
        }
        let place = PWSTR(place.as_mut_ptr()).to_string().ok()?;
        std::fs::read_to_string(Path::new(&place).join("AppxManifest.xml")).ok()
    }
}
/// Do what a click on the notification or on one of its buttons does: tell the program that sent it, the way
/// Windows does. Nothing is typed for the user. This may start the program, so not on the thread of the interface.
pub fn press(n: &Note, p: &Press) -> bool {
    if p.link {
        return crate::util::open(&p.args);
    }
    let Some(id) = &n.told else { return false };
    unsafe {
        let tell = || -> Result<()> {
            let c: INotificationActivationCallback = CoCreateInstance(id, None, CLSCTX_LOCAL_SERVER)?;
            // It may want to come to the front.
            let _ = CoAllowSetForegroundWindow(&c, None);
            c.Activate(&HSTRING::from(&n.aumid), &HSTRING::from(&p.args), &[])
        };
        tell().is_ok()
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = crate::util::patiently(UserNotificationListener::Current) else { return post(Event::Denied) };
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
            let new: Vec<u32> = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            for n in now.iter_mut().filter(|n| new.contains(&n.id)) {
                n.told = who_is_told(&n.aumid);
            }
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
    use std::sync::Mutex;
    use windows::Win32::Foundation::E_POINTER;
    use windows::Win32::System::Com::{CoInitializeEx, CoRegisterClassObject, CoRevokeClassObject, IClassFactory, IClassFactory_Impl, COINIT_MULTITHREADED, REGCLS_MULTIPLEUSE};
    use windows::Win32::UI::Notifications::{INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};

    /// Stands in for a program that sends notifications.
    #[implement(INotificationActivationCallback)]
    struct Program(&'static Mutex<Vec<String>>);
    impl INotificationActivationCallback_Impl for Program_Impl {
        fn Activate(&self, id: &PCWSTR, args: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, typed: u32) -> Result<()> {
            let said = unsafe { format!("{} {} {typed}", id.to_string().unwrap(), args.to_string().unwrap()) };
            self.0.lock().unwrap().push(said);
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Maker(&'static Mutex<Vec<String>>);
    impl IClassFactory_Impl for Maker_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, iid: *const GUID, out: *mut *mut std::ffi::c_void) -> Result<()> {
            if out.is_null() {
                return Err(E_POINTER.into());
            }
            let p: IUnknown = Program(self.0).into();
            unsafe { p.query(iid, out).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }
    #[test]
    fn a_button_reaches_the_program_that_sent_it() {
        static HEARD: Mutex<Vec<String>> = Mutex::new(vec![]);
        const ID: GUID = GUID::from_u128(0x6b1f6a0e_52c4_4b0e_9d3b_7a4d2f0c91e5);
        let sender = format!("KJH.Test.{}", std::process::id());
        let key = format!(r"Software\Classes\AppUserModelId\{sender}");
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let maker: IClassFactory = Maker(&HEARD).into();
            let kept = CoRegisterClassObject(&ID, &maker, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            crate::util::reg_set_text(HKEY_CURRENT_USER, &key, "CustomActivator", &format!("{{{ID:?}}}")).unwrap();
            let told = who_is_told(&sender);
            let _ = windows::Win32::System::Registry::RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key));
            assert_eq!(told, Some(ID));
            let mut n = Note { id: 1, app: String::new(), aumid: sender.clone(), title: String::new(), body: String::new(), at: 0, face: None, offers: Offers::default(), told };
            let read = Press { args: "read&id=7".into(), link: false };
            assert!(press(&n, &read));
            assert_eq!(*HEARD.lock().unwrap(), [format!("{sender} read&id=7 0")]);
            // Nobody to tell: whoever asked has to open the program instead.
            n.told = None;
            assert!(!press(&n, &read) && who_is_told(&sender).is_none());
            let _ = CoRevokeClassObject(kept);
        }
    }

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
