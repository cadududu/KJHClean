//! How a second copy of the program talks to the one that runs: "show yourself" and "end".
//!
//! It used to be a window message, and anybody can send one of those, even a web page's sandbox. Now it is a pipe that
//! Windows itself guards: only the same user gets in, only from the same session, never from another computer, and
//! nothing that runs with less trust than a normal program. What such a program of the same user could still do is end
//! the process, as Task Manager does. No program can keep that from happening.
use crate::win::{push, Call, Ev};
use smooth_platform::util::{hwnd, thread};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What is sent: this and one letter. The answer is `YES`.
const HELLO: &[u8] = b"KJHC1 ";
const YES: &[u8] = b"KJHC1 ok";
/// How long one of the two waits for the other.
const PATIENCE: u32 = 1000;
/// More than this many at once is no person.
const WAITING: usize = 16;

fn encode(c: Call) -> Vec<u8> {
    [HELLO, &[c as u8]].concat()
}
fn decode(b: &[u8]) -> Option<Call> {
    match b.strip_prefix(HELLO)? {
        [n] if *n == Call::Show as u8 => Some(Call::Show),
        [n] if *n == Call::Quit as u8 => Some(Call::Quit),
        _ => None,
    }
}

struct Handle(HANDLE);
// A handle is a number that means the same in every thread.
unsafe impl Send for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Memory that Windows allocated and we have to give back.
struct Local(*mut core::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe {
            LocalFree(Some(HLOCAL(self.0)));
        }
    }
}

/// The user this process belongs to, as Windows writes it down: `S-1-5-21-…`.
fn user() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        let t = Handle(t);
        let mut n = 0;
        // The first time only to learn how long it is.
        let _ = GetTokenInformation(t.0, TokenUser, None, 0, &mut n);
        // As words, so that the pointers in it lie where they should.
        let mut b = vec![0u64; (n as usize).div_ceil(8).max(size_of::<TOKEN_USER>().div_ceil(8))];
        GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as _), (b.len() * 8) as u32, &mut n)?;
        text((*(b.as_ptr() as *const TOKEN_USER)).User.Sid)
    }
}
unsafe fn text(sid: PSID) -> Result<String> {
    unsafe {
        let mut p = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut p)?;
        let _free = Local(p.0 as _);
        Ok(p.to_string()?)
    }
}

/// Instances with different data are different programs, and every session has its own.
pub fn name(data: &std::path::Path) -> HSTRING {
    let mut session = 0;
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
    }
    HSTRING::from(format!(r"\\.\pipe\KjhClean-{session}-{:016x}", crate::guard::number(data)))
}

/// One operation that may take its time, and what came of it. After `time` milliseconds it is called off.
unsafe fn wait(h: HANDLE, time: u32, start: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Result<usize> {
    unsafe {
        let event = Handle(CreateEventW(None, true, false, None)?);
        let mut o = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut n = 0;
        match start(&mut o) {
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => return Ok(0),
            Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e),
            _ => {}
        }
        let late = WaitForSingleObject(event.0, time) != WAIT_OBJECT_0;
        if late {
            let _ = CancelIoEx(h, Some(&o));
        }
        // Always waited for: until then Windows may still write to what we would leave behind.
        GetOverlappedResult(h, &o, &mut n, true)?;
        Ok(n as usize)
    }
}

/// The end that listens.
pub struct Ear(Handle);
impl Ear {
    /// Fails when somebody already uses that name, and does not share it with them.
    pub fn new(name: &HSTRING) -> Result<Ear> {
        unsafe {
            let user = user()?;
            // Owner and only guest: this user. Whatever Windows trusts less than a normal program may not write to it.
            let rules = HSTRING::from(format!("O:{user}D:P(A;;FA;;;{user})S:(ML;;NWNRNX;;;ME)"));
            let mut d = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&rules, SDDL_REVISION_1, &mut d, None)?;
            let _free = Local(d.0);
            let how = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
            let open = PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED;
            let mode = PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
            let h = CreateNamedPipeW(name, open, mode, 1, 64, 64, 0, Some(&how));
            if h.is_invalid() {
                return Err(Error::from_thread());
            }
            Ok(Ear(Handle(h)))
        }
    }
    /// The next request, or `None` if somebody came who did not say anything sensible in time.
    pub fn hear(&self) -> Result<Option<Call>> {
        unsafe {
            let h = self.0 .0;
            wait(h, INFINITE, |o| ConnectNamedPipe(h, Some(o)))?;
            let mut b = [0u8; 64];
            let n = wait(h, PATIENCE, |o| ReadFile(h, Some(&mut b), None, Some(o)));
            let c = n.ok().and_then(|n| decode(&b[..n]));
            if c.is_some() && wait(h, PATIENCE, |o| WriteFile(h, Some(YES), None, Some(o))).is_ok() {
                // The other side hangs up once it has read the answer. Hanging up first would take it away.
                let _ = wait(h, PATIENCE, |o| ReadFile(h, Some(&mut b), None, Some(o)));
            }
            let _ = DisconnectNamedPipe(h);
            Ok(c)
        }
    }
}

/// What was asked for and not yet looked at. A message only says that there is something; what it is stands here,
/// where no other process can write.
static ASKED: Mutex<VecDeque<Call>> = Mutex::new(VecDeque::new());
/// Look at the list.
pub const LOOK: u32 = WM_APP + 3;

/// Listen, and tell the window with that handle.
pub fn listen(ear: Ear, host: isize) {
    thread("calls", move || {
        let mut wrong = 0;
        // Something is broken for good if it goes wrong again and again. Then it stays silent.
        while wrong < 20 {
            match ear.hear() {
                Ok(Some(c)) => {
                    wrong = 0;
                    let Ok(mut v) = ASKED.lock() else { return };
                    if v.len() < WAITING {
                        v.push_back(c);
                    }
                    drop(v);
                    unsafe {
                        let _ = PostMessageW(Some(hwnd(host)), LOOK, WPARAM(0), LPARAM(0));
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    wrong += 1;
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    });
}
/// Hand on what was asked for. Without a request this does nothing, whoever sent the message.
pub fn look() {
    let v: Vec<Call> = ASKED.lock().map(|mut v| v.drain(..).collect()).unwrap_or_default();
    v.into_iter().for_each(|c| push(Ev::Call(c)));
}

/// Send a request and wait for the answer: the process that gave it.
pub fn send(name: &HSTRING, c: Call) -> Option<u32> {
    unsafe {
        let open = || CreateFileW(name, (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None);
        let mut h = open();
        for _ in 0..5 {
            // Somebody else is just talking to it.
            if !h.as_ref().is_err_and(|e| e.code() == ERROR_PIPE_BUSY.to_hresult()) {
                break;
            }
            let _ = WaitNamedPipeW(name, PATIENCE);
            h = open();
        }
        let h = Handle(h.ok()?);
        // Anybody could have been first to use that name.
        if !ours(h.0) {
            return None;
        }
        let mut pid = 0;
        GetNamedPipeServerProcessId(h.0, &mut pid).ok()?;
        // It is about to open a window. Only that one process may come to the front.
        let _ = AllowSetForegroundWindow(pid);
        let said = encode(c);
        wait(h.0, PATIENCE, |o| WriteFile(h.0, Some(&said), None, Some(o))).ok()?;
        let mut b = [0u8; 64];
        let n = wait(h.0, PATIENCE * 3, |o| ReadFile(h.0, Some(&mut b), None, Some(o))).ok()?;
        (b[..n] == *YES).then_some(pid)
    }
}
/// Whether a pipe was made by a process of this user.
unsafe fn ours(h: HANDLE) -> bool {
    unsafe {
        let (mut owner, mut d) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        if GetSecurityInfo(h, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut owner), None, None, None, Some(&mut d)) != ERROR_SUCCESS {
            return false;
        }
        let _free = Local(d.0);
        matches!((text(owner), user()), (Ok(a), Ok(b)) if a == b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(what: &str) -> HSTRING {
        HSTRING::from(format!(r"\\.\pipe\KjhClean-test-{}-{what}", std::process::id()))
    }
    fn open(name: &HSTRING) -> Result<Handle> {
        unsafe { CreateFileW(name, (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).map(Handle) }
    }
    #[test]
    fn requests_arrive_and_rubbish_does_not() {
        let name = own("talk");
        assert_eq!(send(&name, Call::Show), None, "nobody is there");
        let ear = Ear::new(&name).unwrap();
        assert!(Ear::new(&name).is_err(), "nobody else can take the name");
        let heard = std::thread::spawn(move || (0..5).map(|_| ear.hear().unwrap()).collect::<Vec<_>>());
        let me = Some(std::process::id());
        assert_eq!(send(&name, Call::Show), me);
        for rubbish in [&b"quit"[..], b"KJHC1 \x03", b"KJHC1 \x02 and more"] {
            // As `send`, it may come while the one before is being seen off.
            let h = (0..100).find_map(|_| open(&name).inspect_err(|_| std::thread::sleep(Duration::from_millis(10))).ok()).unwrap();
            let _ = unsafe { wait(h.0, PATIENCE, |o| WriteFile(h.0, Some(rubbish), None, Some(o))) };
            // No answer.
            assert!(unsafe { wait(h.0, PATIENCE, |o| ReadFile(h.0, Some(&mut [0; 8]), None, Some(o))) }.is_err());
        }
        assert_eq!(send(&name, Call::Quit), me);
        assert_eq!(heard.join().unwrap(), [Some(Call::Show), None, None, None, Some(Call::Quit)]);
    }
    #[test]
    fn somebody_who_says_nothing_does_not_block_it() {
        let name = own("silent");
        let ear = Ear::new(&name).unwrap();
        let heard = std::thread::spawn(move || (0..2).map(|_| ear.hear().unwrap()).collect::<Vec<_>>());
        let silent = open(&name).unwrap();
        assert_eq!(send(&name, Call::Quit), Some(std::process::id()));
        drop(silent);
        assert_eq!(heard.join().unwrap(), [None, Some(Call::Quit)]);
    }
    /// What a browser gives to a web page, for example: the same user, but trusted less.
    #[test]
    fn a_sandbox_does_not_get_in() {
        let name = own("low");
        let ear = Ear::new(&name).unwrap();
        let refused = std::thread::scope(|s| {
            let as_low = || unsafe {
                let mut t = HANDLE::default();
                OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY, &mut t).unwrap();
                let t = Handle(t);
                let mut low = HANDLE::default();
                DuplicateTokenEx(t.0, TOKEN_QUERY | TOKEN_IMPERSONATE | TOKEN_ADJUST_DEFAULT, None, SecurityImpersonation, TokenImpersonation, &mut low).unwrap();
                let low = Handle(low);
                let mut sid = PSID::default();
                ConvertStringSidToSidW(w!("S-1-16-4096"), &mut sid).unwrap();
                let _free = Local(sid.0);
                let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } };
                SetTokenInformation(low.0, TokenIntegrityLevel, &label as *const _ as _, size_of_val(&label) as u32).unwrap();
                SetThreadToken(None, Some(low.0)).unwrap();
                open(&name).err().map(|e| e.code())
            };
            s.spawn(as_low).join().unwrap()
        });
        assert_eq!(refused, Some(ERROR_ACCESS_DENIED.to_hresult()));
        // The same without the sandbox.
        let heard = std::thread::spawn(move || ear.hear().unwrap());
        assert_eq!(send(&name, Call::Show), Some(std::process::id()));
        assert_eq!(heard.join().unwrap(), Some(Call::Show));
    }
    /// The real window, never shown, with messages as any other program could send them.
    #[test]
    fn forged_messages_do_nothing() {
        use crate::win;
        let home = std::env::temp_dir().join(format!("kjh-calls-{}", std::process::id()));
        std::env::set_var("KJH_HOME", &home);
        win::register().unwrap();
        let host = win::host().unwrap();
        let events = |time: u64| unsafe {
            let (since, mut all) = (std::time::Instant::now(), vec![]);
            while since.elapsed() < Duration::from_millis(time) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                all.extend(std::iter::from_fn(win::next));
                std::thread::sleep(Duration::from_millis(5));
            }
            all.retain(|e| matches!(e, Ev::Call(_)));
            all
        };
        unsafe {
            let old = RegisterWindowMessageW(w!("KjhCleanCall"));
            for (m, w, l) in [(old, 2, 0), (old, 1, 0), (LOOK, 2, 0), (WM_CLOSE, 0, 0), (WM_SYSCOMMAND, SC_CLOSE as usize, 0)] {
                PostMessageW(Some(hwnd(host)), m, WPARAM(w), LPARAM(l)).unwrap();
            }
            // Not an address of anything. Windows stops other programs from sending this one; it is not ours to rely on.
            SendMessageW(hwnd(host), WM_POWERBROADCAST, Some(WPARAM(PBT_POWERSETTINGCHANGE as usize)), Some(LPARAM(8)));
        }
        assert_eq!(events(200), []);
        assert!(unsafe { IsWindow(Some(hwnd(host))) }.as_bool());
        // The proper way it does arrive, one after the other.
        let asked = std::thread::spawn(|| (win::call(Call::Show), win::call(Call::Quit)));
        assert_eq!(events(1000), [Ev::Call(Call::Show), Ev::Call(Call::Quit)]);
        let me = Some(std::process::id());
        assert_eq!(asked.join().unwrap(), (me, me));
        win::destroy(host);
        std::env::remove_var("KJH_HOME");
    }
}
