//! The volume a player keeps for itself. Spotify has a slider of its own that Windows knows nothing about: its mixer
//! may say 100 % while Spotify plays at 30 %. That slider is reached the way a screen reader does it, inside this PC:
//! no login, nothing sent, and nothing else in the window is looked at.
use crate::util::process_path;
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::{HWND, LPARAM};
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
/// While it has not been found and nobody is looking: it can only be found while the window is on the screen.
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
fn tops(exe: &str) -> Vec<HWND> {
    let mine = |h: &HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
        process_path(pid).is_some_and(|p| p.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case(exe)))
    };
    windows_of(None).into_iter().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool() && class(*h).starts_with("Chrome_WidgetWin_")).filter(mine).collect()
}
/// What a window draws its page in. It may have none before it was ever on the screen.
fn pages(top: HWND) -> Vec<HWND> {
    windows_of(Some(top)).into_iter().filter(|h| class(*h) == "Chrome_RenderWidgetHostHWND").collect()
}
/// Covered or minimized, the page is not drawn, and what it tells is old.
fn drawn(page: HWND) -> bool {
    unsafe { IsWindowVisible(page) }.as_bool()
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

/// Runs until the sender is dropped. Does nothing before the first `Watch(true)`. `None` means that it is not known.
pub fn start(exe: &'static str, post: Post<Option<f32>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("inner volume", move || {
        let mut ui: Option<IUIAutomation> = None;
        let mut found: Option<Found> = None;
        let mut told = Told::default();
        let (mut watch, mut wanted) = (false, false);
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
                Cmd::Watch(w) => (watch, wanted) = (w, wanted || w),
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
                    // The first question only wakes the page up; the answer comes to the next one.
                    found = all.into_iter().flat_map(pages).filter(|p| drawn(*p)).find_map(|page| slider(ui, page).ok().flatten().map(|slider| Found { page, slider }));
                }
            }
            let before = told.value;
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
            if told.value != before {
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
