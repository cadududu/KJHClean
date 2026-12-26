//! A second, tiny process that waits for the first one to end, or to freeze. However that happens, the
//! Windows taskbar comes back.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;
/// What one ends with that did not answer any more.
const FROZEN: u32 = 102;

/// How the other process is doing, from what it answered so far.
#[derive(Default)]
struct Pulse {
    seen: bool,
    missed: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Health {
    Fine,
    Doubtful,
    Frozen,
}
impl Pulse {
    /// So many times in a row, each with a few seconds to think about it, about 25 seconds in all. A busy computer
    /// or one that just woke up is not mistaken for a frozen program.
    const PATIENCE: u32 = 5;
    /// `None` when there was nobody to ask.
    fn heard(&mut self, answer: Option<bool>) -> Health {
        match answer {
            Some(true) => *self = Pulse { seen: true, missed: 0 },
            // It is only starting.
            None if !self.seen => {}
            _ => self.missed += 1,
        }
        match self.missed {
            0 => Health::Fine,
            n if n < Self::PATIENCE => Health::Doubtful,
            _ => Health::Frozen,
        }
    }
}
/// Does the window all messages go through answer? Costs next to nothing when it does.
fn answers(pid: u32) -> Option<bool> {
    unsafe {
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, crate::win::HOST, None) {
            let mut owner = 0;
            GetWindowThreadProcessId(h, Some(&mut owner));
            if owner == pid {
                return Some(SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 3000, None).0 != 0);
            }
            after = Some(h);
        }
        None
    }
}
/// Wait until the process has ended. If it freezes, end it: nobody else would, and there would be no taskbar at all.
unsafe fn wait(p: HANDLE, pid: u32) {
    let mut pulse = Pulse::default();
    let mut pause = 10_000;
    while WaitForSingleObject(p, pause) == WAIT_TIMEOUT {
        let answer = answers(pid);
        pause = match pulse.heard(answer) {
            Health::Fine => 10_000,
            Health::Doubtful => 2000,
            // Windows is ending and takes care of everything itself.
            Health::Frozen if taskbar::left_hidden() => 10_000,
            Health::Frozen => {
                // Without its window it was about to end anyway, so it does not come back.
                let code = if answer.is_some() { FROZEN } else { 0 };
                if code == FROZEN {
                    let text = format!("{} {}\nThe interface stopped answering and was ended by the guard.\n", smooth_core::APP, env!("CARGO_PKG_VERSION"));
                    let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
                }
                let _ = TerminateProcess(p, code);
                10_000
            }
        };
    }
}

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, false, pid) else {
            return taskbar::restore();
        };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        wait(p, pid);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // Windows is ending, and the next session is to begin without the old taskbar.
    if taskbar::left_hidden() {
        return;
    }
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if comes_back(code, lived) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Whether a program that ended with this code after so many seconds is started again.
fn comes_back(code: u32, lived: i64) -> bool {
    // It takes a while to be sure that one is frozen, so that has to count for less.
    (code == PANIC || code >= 0xC000_0000) && lived > 60 || code == FROZEN && lived > 120
}

/// Stands for a data folder, however its name is written.
pub fn number(data: &std::path::Path) -> u64 {
    data.to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
/// Each data folder has its own instance.
fn name() -> HSTRING {
    HSTRING::from(format!("Local\\KjhClean-{:016x}", number(&util::profile_dir())))
}
pub fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_crash_brings_it_back() {
        let hour = 3600;
        for (code, lived, back) in [
            (0, hour, false),
            (1, hour, false),
            (PANIC, hour, true),
            (0xC000_0005, hour, true),
            (0xC000_0409, hour, true),
            (PANIC, 60, false),
            (0xC000_0005, 5, false),
            (FROZEN, hour, true),
            (FROZEN, 100, false),
        ] {
            assert_eq!(comes_back(code, lived), back, "{code:x} after {lived} s");
        }
    }
    #[test]
    fn frozen_only_after_a_long_silence() {
        let mut p = Pulse::default();
        // Starting up takes as long as it takes.
        assert!((0..100).all(|_| p.heard(None) == Health::Fine));
        assert_eq!(p.heard(Some(true)), Health::Fine);
        // Busy for a while, and back.
        assert!((1..Pulse::PATIENCE).all(|_| p.heard(Some(false)) == Health::Doubtful));
        assert_eq!(p.heard(Some(true)), Health::Fine);
        assert!((1..Pulse::PATIENCE).all(|_| p.heard(Some(false)) == Health::Doubtful));
        assert_eq!(p.heard(Some(false)), Health::Frozen);
        // The window is gone, but the process does not end.
        let mut p = Pulse { seen: true, missed: 0 };
        assert!((1..Pulse::PATIENCE).all(|_| p.heard(None) == Health::Doubtful));
        assert_eq!(p.heard(None), Health::Frozen);
        assert_eq!(answers(0), None);
    }
    #[test]
    fn notices_a_process_that_is_ended() {
        let mut child = Command::new(util::windows_file("ping.exe")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        assert!(!ended(child.id(), Duration::from_millis(50)));
        child.kill().unwrap();
        assert!(ended(child.id(), Duration::from_secs(5)));
        child.wait().unwrap();
    }
}
