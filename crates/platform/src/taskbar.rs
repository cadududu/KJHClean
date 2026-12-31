//! Hiding the Windows taskbar, and always being able to bring it back.
//!
//! Before anything is hidden the original state is written to a file. As long as that file
//! exists the taskbar is ours to restore: on exit, by the guard process, or on the next start.
use crate::util::data_dir;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{GetCurrentProcessId, CREATE_NO_WINDOW};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn note() -> PathBuf {
    data_dir().join("taskbar.txt")
}

/// Explorer's taskbars. The tray host of this app has the same class name and must not be touched.
pub fn explorer_bars() -> Vec<HWND> {
    let mut out = vec![];
    unsafe {
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != GetCurrentProcessId() && crate::util::process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\explorer.exe")) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
    }
    out
}
/// Has Explorer made its taskbar yet?
pub fn there() -> bool {
    !explorer_bars().is_empty()
}

fn data(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() }
}
fn set_state(state: u32) {
    if let Some(h) = explorer_bars().first() {
        let mut d = data(*h);
        d.lParam = LPARAM(state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

/// Whoever asks Explorer for something waits for its answer, and on some computers that takes very long. So a thread
/// of its own does the asking, one thing after the other, and the interface never stands still for it.
fn ask(what: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static ASKER: OnceLock<Sender<Job>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        crate::util::thread("taskbar", move || rx.into_iter().for_each(|job| job()));
        tx
    });
    let _ = asker.send(Box::new(what));
}
/// Wait until all that was asked so far is done, but not for longer than that.
pub fn finish(time: Duration) -> bool {
    let (tx, rx) = channel();
    ask(move || {
        let _ = tx.send(());
    });
    let since = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => return true,
            Err(RecvTimeoutError::Timeout) if since.elapsed() < time => unsafe {
                // Explorer may be waiting for one of our windows itself. This lets them answer, and nothing else.
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            },
            Err(_) => return false,
        }
    }
}

fn leave_note() -> PathBuf {
    data_dir().join("taskbar-stays-hidden.txt")
}
/// Windows is about to end. The taskbar stays as it is, so that the next session begins without it.
/// Explorer remembers that it hides itself, so should this program not start, it still comes when
/// the pointer touches the edge.
pub fn leave_hidden() {
    if hidden() {
        let _ = std::fs::write(leave_note(), "1");
    }
}
/// Was it left hidden for the next session, by `leave_hidden`?
pub fn left_hidden() -> bool {
    leave_note().exists()
}
/// The next session has begun, or the next version: from here on everything is as always.
pub fn carry_on() {
    let same = smooth_core::store::text_limited(&leave_note(), 16).is_ok_and(|t| t == NEXT);
    let _ = std::fs::remove_file(leave_note());
    if !hidden() {
        return;
    }
    if same {
        // Still the same Explorer, which knows already. Asking again could bring its taskbar into view.
        cover();
    } else {
        cover_again();
    }
}
/// What the note says when another version takes over at once.
const NEXT: &str = "next";
/// The running copy is about to make room for another version. It leaves the taskbar hidden, and the next one finds
/// it so: otherwise every update would flash the taskbar on all screens. Whoever calls this watches over it.
pub fn hand_over() -> bool {
    hidden() && std::fs::write(leave_note(), NEXT).is_ok()
}
/// Nobody took over. If nobody is there at all, the taskbar comes back.
pub fn take_back(running: bool) {
    let _ = std::fs::remove_file(leave_note());
    if !running {
        restore();
    }
}

/// Has this taskbar been made invisible?
fn veiled(h: HWND) -> bool {
    unsafe {
        let (mut alpha, mut how) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS::default());
        GetLayeredWindowAttributes(h, None, Some(&mut alpha), Some(&mut how)).is_ok() && how.contains(LWA_ALPHA) && alpha == 0
    }
}
/// Explorer shows its taskbar again whenever screens, strips or programs come and go. It is hidden again at once, but
/// the eye sees that. So it is transparent too, for as long as it is hidden. May wait for Explorer.
fn veil() {
    if RETURNED.load(SeqCst) || !hidden() {
        return;
    }
    for h in explorer_bars().into_iter().filter(|h| !veiled(*h)) {
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            // Layered windows are drawn in another way. One that is so by itself is left alone.
            if ex & WS_EX_LAYERED.0 as isize == 0 {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
            }
        }
    }
}
/// Visible again. This part needs no answer from Explorer; returns those that are to become ordinary windows again.
fn unveil(bars: &[HWND]) -> Vec<HWND> {
    let ours: Vec<HWND> = bars.iter().copied().filter(|h| veiled(*h)).collect();
    for h in &ours {
        unsafe {
            let _ = SetLayeredWindowAttributes(*h, COLORREF(0), 255, LWA_ALPHA);
        }
    }
    ours
}
fn ordinary(bars: Vec<HWND>) {
    for h in bars {
        unsafe {
            SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize));
            let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
        }
    }
}

/// It is being given back, so nobody may hide it again.
static RETURNED: AtomicBool = AtomicBool::new(false);

pub fn hidden() -> bool {
    note().exists()
}
pub fn hide() {
    ask(|| {
        let state = (!hidden()).then(|| unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32);
        if state.is_some_and(|s| smooth_core::store::write_atomic(&note(), s.to_string().as_bytes()).is_err()) {
            return;
        }
        RETURNED.store(false, SeqCst);
        // Out of sight first: that needs no answer.
        cover();
        veil();
        if state.is_some() {
            set_state(ABS_AUTOHIDE);
            cover();
        }
    });
}
/// Hide what Explorer has shown again.
pub fn cover() {
    if RETURNED.load(SeqCst) || !hidden() {
        return;
    }
    let bars = explorer_bars();
    if bars.iter().any(|h| !veiled(*h)) {
        // A new one, of another screen or another Explorer.
        ask(veil);
    }
    for h in bars {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                // Not waiting: if Explorer hangs, the bar must not hang with it.
                let _ = ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}
/// After Explorer restarted: its new taskbar knows nothing of the old one.
pub fn cover_again() {
    cover();
    ask(|| {
        // Told once more, it would come into view to show that it hides.
        let knows = || unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32 & ABS_AUTOHIDE != 0;
        if !RETURNED.load(SeqCst) && hidden() && !knows() {
            set_state(ABS_AUTOHIDE);
            cover();
        }
    });
}
/// While Windows starts, Explorer makes its taskbars one after the other, those of other screens last, and shows each of
/// them more than once. Whoever only hears of it afterwards is too late for the eye, and `ask` may still be waiting for
/// a busy Explorer. So for this long somebody looks all the time. Without a note there is nothing to do yet.
pub fn keep_down(time: Duration) {
    crate::util::thread("curtain", move || {
        let since = Instant::now();
        while since.elapsed() < time && !RETURNED.load(SeqCst) {
            if hidden() {
                for h in explorer_bars() {
                    if unsafe { IsWindowVisible(h).as_bool() } {
                        let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
                    }
                }
                veil();
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    });
}
/// Put everything back, without waiting for Explorer longer than that. The guard does what is not done by then.
pub fn give_back(time: Duration) {
    if left_hidden() {
        return;
    }
    ask(restore);
    if !time.is_zero() {
        finish(time);
    }
}
/// Put everything back. Safe to call at any time, from any process, but it waits for Explorer.
pub fn restore() {
    let Ok(t) = smooth_core::store::text_limited(&note(), 64) else { return };
    let bars = explorer_bars();
    if bars.is_empty() {
        // Explorer is not running; it will start with a visible taskbar and the note stays for later.
        return;
    }
    RETURNED.store(true, SeqCst);
    let ours = unveil(&bars);
    let show = || {
        for h in &bars {
            unsafe {
                let _ = ShowWindowAsync(*h, SW_SHOWNA);
            }
        }
    };
    show();
    // There are only two switches, whatever the file says.
    set_state(t.trim().parse().map_or(ABS_ALWAYSONTOP, |s: u32| s & (ABS_AUTOHIDE | ABS_ALWAYSONTOP)));
    ordinary(ours);
    // Not before Explorer has answered. If it never does, there still is something for the guard to go by.
    let _ = std::fs::remove_file(note());
    let _ = std::fs::remove_file(leave_note());
    // Another copy that is still running may have hidden it in the meantime.
    show();
}

/// A taskbar that hides itself can come back stuck in view, until the pointer passes over it.
/// Called once things have calmed down after `restore`.
pub fn settle() {
    let stuck = || unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        explorer_bars().into_iter().any(|h| {
            let mut r = RECT::default();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let ok = IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool();
            let s = m.rcMonitor;
            let inside = (r.right.min(s.right) - r.left.max(s.left)).max(0) * (r.bottom.min(s.bottom) - r.top.max(s.top)).max(0);
            // In use, or meant to be there: not stuck.
            ok && inside * 2 > (r.right - r.left) * (r.bottom - r.top) && !PtInRect(&r, p).as_bool()
        })
    };
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32;
    if state & ABS_AUTOHIDE != 0 && !hidden() && stuck() {
        set_state(ABS_ALWAYSONTOP);
        set_state(state);
    }
}

/// Reserves a strip along the screen edge, so maximised windows do not go under the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Bottom,
    Top,
    Left,
    Right,
}
pub struct Strip {
    hwnd: isize,
}
impl Strip {
    pub fn new(hwnd: isize, message: u32) -> Strip {
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uCallbackMessage = message;
            unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
        });
        Strip { hwnd }
    }
    pub fn set(&self, m: &crate::util::Monitor, at: At, deep: i32) {
        let (right, bottom) = (m.x + m.w, m.y + m.h);
        let (edge, r) = match at {
            At::Bottom => (ABE_BOTTOM, [m.x, bottom - deep, right, bottom]),
            At::Top => (ABE_TOP, [m.x, m.y, right, m.y + deep]),
            At::Left => (ABE_LEFT, [m.x, m.y, m.x + deep, bottom]),
            At::Right => (ABE_RIGHT, [right - deep, m.y, right, bottom]),
        };
        let strip = [self.hwnd as i64, edge as i64, r[0] as i64, r[1] as i64, r[2] as i64, r[3] as i64];
        ask(move || send_out(strip));
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        let h = self.hwnd;
        ask(move || {
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data(crate::util::hwnd(h))) };
        });
    }
}

/// How a second copy of the program is told to place a strip, see `place`.
pub const PLACE: &str = "--strip";

/// Windows gives the rectangle of a strip to the process that owns `Shell_TrayWnd`, in shared memory. But where our tray
/// host is in front that is ourselves, and to its own process it gives a mere address, which means nothing to Explorer when
/// the host passes it on. So another process has to ask.
fn send_out(strip: [i64; 6]) {
    let Ok(exe) = std::env::current_exe() else { return };
    let Ok(mut child) = Command::new(exe).arg(PLACE).args(strip.map(|n| n.to_string())).creation_flags(CREATE_NO_WINDOW.0).spawn() else { return };
    // If Explorer hangs, so does whoever asks it, and the next request must not wait for that.
    let since = Instant::now();
    while matches!(child.try_wait(), Ok(None)) {
        if since.elapsed() > Duration::from_secs(3) {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
/// The other process: window, edge, left, top, right, bottom. The window must have its `Strip` already.
pub fn place(args: &[String]) {
    let n: Vec<i64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let [h, edge, left, top, right, bottom] = n[..] else { return };
    let mut d = data(crate::util::hwnd(h as isize));
    d.uEdge = edge as u32;
    d.rc = RECT { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 };
    // No ABM_QUERYPOS: the bar's place is fixed, only the reservation matters.
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_waits_for_an_explorer_that_does_not_answer() {
        let (tx, rx) = channel::<()>();
        let (done, order) = channel();
        let first = done.clone();
        ask(move || {
            let _ = rx.recv();
            let _ = first.send(1);
        });
        ask(move || {
            let _ = done.send(2);
        });
        assert!(!finish(Duration::from_millis(30)), "it is still busy, and we go on");
        drop(tx);
        assert!(finish(Duration::from_secs(5)));
        assert_eq!(order.iter().collect::<Vec<_>>(), [1, 2]);
    }
}
