//! The volume a player keeps for itself. Spotify has a slider of its own that Windows knows nothing about: its mixer
//! may say 100 % while Spotify plays at 30 %. That slider is reached the way a screen reader does it, inside this PC:
//! no login, nothing sent, and nothing else in the window is looked at.
use crate::util::process_path;
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Keep the value fresh; only while someone is looking at it.
    Watch(bool),
    Set(f32),
}

pub const SPOTIFY: &str = "Spotify.exe";
const EVERY: Duration = Duration::from_millis(900);
/// While it has not been found and nobody is looking.
const SEEK: Duration = Duration::from_secs(3);

/// Covered or minimized, the window does what it is asked but keeps telling an older value, so that what was asked
/// counts until something else is told.
#[derive(Default)]
struct Told {
    value: Option<f32>,
    /// What it told last.
    last: Option<f32>,
    /// Asked for since then.
    asked: Vec<f32>,
}
impl Told {
    fn ask(&mut self, v: f32) {
        self.value = Some(v);
        self.asked.push(v);
    }
    fn tell(&mut self, v: f32) {
        let is = |o: &f32| (o - v).abs() < 0.002;
        let done = self.asked.last().is_none_or(is);
        if done || !(self.last.as_ref().is_some_and(is) || self.asked.iter().any(is)) {
            self.asked.clear();
            self.value = Some(v);
        }
        self.last = Some(v);
    }
}

/// How long a window that is not on the screen may take to draw its page.
const DRAWING: Duration = Duration::from_millis(2500);
/// How often that is tried each time the card opens.
const TRIES: u32 = 3;

struct Found {
    page: HWND,
    slider: IUIAutomationRangeValuePattern,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn windows_of(parent: Option<HWND>) -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    let to = LPARAM(&mut all as *mut _ as isize);
    unsafe {
        match parent {
            Some(p) => drop(EnumChildWindows(Some(p), Some(add), to)),
            None => drop(EnumWindows(Some(add), to)),
        }
    }
    all
}
/// Its windows, also those that are hidden by the clock.
fn tops(exe: &str) -> Vec<HWND> {
    let mine = |h: &HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
        process_path(pid).is_some_and(|p| p.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case(exe)))
    };
    let real = |h: &HWND| unsafe { IsWindowVisible(*h).as_bool() || (GetWindowTextLengthW(*h) > 0 && GetWindowLongPtrW(*h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0) };
    windows_of(None).into_iter().filter(|h| class(*h).starts_with("Chrome_WidgetWin_") && real(h)).filter(mine).collect()
}
/// What a window draws its page in. It may have none before it was ever on the screen.
fn pages(top: HWND) -> Vec<HWND> {
    windows_of(Some(top)).into_iter().filter(|h| class(*h) == "Chrome_RenderWidgetHostHWND").collect()
}
/// Covered or minimized, the page is not drawn, and what it tells is old.
fn drawn(page: HWND) -> bool {
    unsafe { IsWindowVisible(page) }.as_bool()
}
/// Whether any of it can be seen, going by a few points.
fn on_screen(top: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        if !IsWindowVisible(top).as_bool() || IsIconic(top).as_bool() || GetWindowRect(top, &mut r).is_err() {
            return false;
        }
        const N: i32 = 8;
        (0..N * N).any(|i| {
            let at = |from: i32, to: i32, n: i32| from + (to - from) * (2 * n + 1) / (2 * N);
            let h = WindowFromPoint(POINT { x: at(r.left, r.right, i % N), y: at(r.top, r.bottom, i / N) });
            GetAncestor(h, GA_ROOT) == top
        })
    }
}
/// A window that is drawn without being seen: fully transparent, without the keyboard, and back as it was in the end.
struct Unseen {
    top: HWND,
    style: isize,
    place: WINDOWPLACEMENT,
    visible: bool,
    above: Option<HWND>,
}
const STILL: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);
impl Unseen {
    fn new(top: HWND) -> Option<Unseen> {
        unsafe {
            let style = GetWindowLongPtrW(top, GWL_EXSTYLE);
            let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            // One that is always on top or transparent already has a mind of its own.
            if style as u32 & (WS_EX_LAYERED.0 | WS_EX_TOPMOST.0) != 0 || GetWindowPlacement(top, &mut place).is_err() {
                return None;
            }
            let me = Unseen { top, style, place, visible: IsWindowVisible(top).as_bool(), above: GetWindow(top, GW_HWNDPREV).ok() };
            SetWindowLongPtrW(top, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
            // Never without this: it would be in plain sight.
            SetLayeredWindowAttributes(top, COLORREF(0), 0, LWA_ALPHA).ok()?;
            // A window that was covered goes on taking itself for covered, but not one that was minimized.
            if !IsIconic(top).as_bool() {
                let _ = ShowWindow(top, SW_SHOWMINNOACTIVE);
            }
            let _ = ShowWindow(top, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(top, Some(HWND_TOPMOST), 0, 0, 0, 0, STILL);
            Some(me)
        }
    }
}
impl Drop for Unseen {
    fn drop(&mut self) {
        unsafe {
            let _ = SetWindowPos(self.top, Some(HWND_NOTOPMOST), 0, 0, 0, 0, STILL);
            if !self.visible {
                let _ = ShowWindow(self.top, SW_HIDE);
            } else if self.place.showCmd == SW_SHOWMINIMIZED.0 as u32 {
                let place = WINDOWPLACEMENT { showCmd: SW_SHOWMINNOACTIVE.0 as u32, ..self.place };
                let _ = SetWindowPlacement(self.top, &place);
            } else {
                let _ = SetWindowPos(self.top, self.above, 0, 0, 0, 0, STILL);
            }
            // Windows takes a moment to shrink it away.
            std::thread::sleep(Duration::from_millis(350));
            SetWindowLongPtrW(self.top, GWL_EXSTYLE, self.style);
        }
    }
}
/// Look in a window that is minimized, covered or hidden.
fn peek(ui: &IUIAutomation, top: HWND) -> Option<Found> {
    let _unseen = Unseen::new(top)?;
    let begun = Instant::now();
    while begun.elapsed() < DRAWING {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(f) = look(ui, top) {
            return Some(f);
        }
    }
    None
}
fn look(ui: &IUIAutomation, top: HWND) -> Option<Found> {
    // The first question only wakes the page up; the answer comes to the next one.
    pages(top).into_iter().filter(|p| drawn(*p)).find_map(|page| slider(ui, page).ok().flatten().map(|slider| Found { page, slider }))
}
/// Left alone, it brings the window to the front with every change, and the card closes under the mouse.
fn client() -> Result<IUIAutomation> {
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetAutoSetFocus(false)?;
        ui.cast()
    }
}
/// The volume is the only slider that goes from 0 to 1, in whatever language.
fn slider(ui: &IUIAutomation, page: HWND) -> Result<Option<IUIAutomationRangeValuePattern>> {
    unsafe {
        let sliders = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_SliderControlTypeId.0))?;
        let all = ui.ElementFromHandle(page)?.FindAll(TreeScope_Descendants, &sliders)?;
        let mut out = vec![];
        for i in 0..all.Length()? {
            let Ok(r) = all.GetElement(i)?.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId) else { continue };
            if r.CurrentMinimum()? == 0.0 && r.CurrentMaximum()? == 1.0 && !r.CurrentIsReadOnly()?.as_bool() {
                out.push(r);
            }
        }
        // With two of them there is no telling.
        Ok(if out.len() == 1 { out.pop() } else { None })
    }
}

/// Runs until the sender is dropped. Does nothing before the first `Watch(true)`. `None` means that it is not known,
/// and is also told when a search has come to nothing.
pub fn start(exe: &'static str, post: Post<Option<f32>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("inner volume", move || {
        let mut ui: Option<IUIAutomation> = None;
        let mut found: Option<Found> = None;
        let mut told = Told::default();
        let (mut watch, mut wanted) = (false, false);
        let mut tries = 0;
        let mut said = false;
        loop {
            let next = if watch {
                rx.recv_timeout(EVERY)
            } else if wanted && found.is_none() {
                rx.recv_timeout(SEEK)
            } else {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let mut set = None;
            let mut take = |c: Cmd| match c {
                Cmd::Watch(w) => {
                    if w && !watch {
                        (tries, said) = (TRIES, false);
                    }
                    (watch, wanted) = (w, wanted || w);
                }
                // A dragged slider sends many values; only the latest matters.
                Cmd::Set(v) => set = Some(v.clamp(0.0, 1.0)),
            };
            match next {
                Ok(c) => take(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            while let Ok(c) = rx.try_recv() {
                take(c);
            }
            if found.as_ref().is_some_and(|f| !unsafe { IsWindow(Some(f.page)) }.as_bool()) {
                found = None;
            }
            if found.is_none() && wanted {
                let all = tops(exe);
                if all.is_empty() && !watch {
                    // It is closed; the next look at the card starts over.
                    wanted = false;
                }
                if ui.is_none() {
                    ui = client().ok();
                }
                if let Some(ui) = &ui {
                    found = all.iter().find_map(|top| look(ui, *top));
                    // One that is on the screen wakes up by itself.
                    if found.is_none() && watch && tries > 0 {
                        tries -= 1;
                        if !all.iter().any(|top| on_screen(*top)) {
                            found = all.iter().find_map(|top| peek(ui, *top));
                        }
                    }
                }
            }
            let before = told.value;
            let mut gave_up = false;
            if let Some(f) = &found {
                let done = match set {
                    Some(v) => unsafe { f.slider.SetValue(v as f64) }.map(|_| told.ask(v)),
                    None => unsafe { f.slider.CurrentValue() }.map(|v| told.tell(v as f32)),
                };
                if done.is_err() {
                    found = None;
                }
            }
            if found.is_none() {
                told = Told::default();
            }
            if found.is_none() && watch && tries == 0 && !said {
                (gave_up, said) = (true, true);
            }
            if told.value != before || gave_up {
                post(told.value);
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_older_value_does_not_move_the_slider_back() {
        let mut t = Told::default();
        t.tell(0.4);
        assert_eq!(t.value, Some(0.4));
        t.ask(0.5);
        t.ask(0.6);
        // It is one step behind, or two.
        t.tell(0.4);
        t.tell(0.5);
        t.tell(0.5);
        assert_eq!(t.value, Some(0.6));
        t.tell(0.6);
        // Changed in the window itself, also back to what it was.
        t.tell(0.4);
        assert_eq!(t.value, Some(0.4));
        t.ask(0.7);
        t.tell(0.1);
        assert_eq!(t.value, Some(0.1));
    }
}
