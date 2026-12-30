//! The language the keyboard writes in. Every window may have its own, so it is asked of the one in front.
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Globalization::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

#[derive(Clone, Debug, PartialEq)]
pub struct Typing {
    /// `PT`; with a number where two keyboards write the same language.
    pub short: String,
    pub name: String,
}

fn all() -> Vec<HKL> {
    unsafe {
        let mut v = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        let n = GetKeyboardLayoutList(Some(&mut v)).max(0) as usize;
        v.truncate(n);
        v
    }
}
/// How the languages are told apart on the bar.
fn short(codes: &[String], i: usize) -> String {
    let same = codes.iter().filter(|c| **c == codes[i]).count();
    if same < 2 {
        return codes[i].clone();
    }
    format!("{} {}", codes[i], codes[..=i].iter().filter(|c| **c == codes[i]).count())
}
fn about(h: HKL, what: u32) -> String {
    unsafe {
        let mut name = [0u16; 85];
        // The lower half is the language, the upper one the keyboard.
        if LCIDToLocaleName(h.0 as usize as u32 & 0xffff, Some(&mut name), 0) == 0 {
            return String::new();
        }
        let mut out = [0u16; 128];
        let n = GetLocaleInfoEx(PCWSTR(name.as_ptr()), what, Some(&mut out));
        String::from_utf16_lossy(&out[..(n - 1).max(0) as usize])
    }
}
fn code(h: HKL) -> String {
    let c = about(h, LOCALE_SISO639LANGNAME).to_uppercase();
    if c.is_empty() {
        "?".into()
    } else {
        c
    }
}
fn front() -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }
}

/// What is written in now; `None` where there is only one keyboard, and nothing to tell.
pub fn now() -> Option<Typing> {
    let v = all();
    if v.len() < 2 {
        return None;
    }
    let h = front();
    let short = match v.iter().position(|x| *x == h) {
        Some(i) => short(&v.iter().map(|h| code(*h)).collect::<Vec<_>>(), i),
        None => code(h),
    };
    Some(Typing { short, name: about(h, LOCALE_SLOCALIZEDDISPLAYNAME) })
}
/// The window in front goes on with the next keyboard.
pub fn next() {
    let (v, h) = (all(), front());
    let i = v.iter().position(|x| *x == h).map_or(0, |i| (i + 1) % v.len());
    if let Some(to) = v.get(i) {
        unsafe {
            let _ = PostMessageW(Some(GetForegroundWindow()), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(to.0 as isize));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_keyboards_of_one_language_get_a_number() {
        let v = ["PT", "EN", "PT"].map(String::from);
        assert_eq!([0, 1, 2].map(|i| short(&v, i)), ["PT 1", "EN", "PT 2"]);
    }
    #[test]
    fn languages_have_names() {
        let h = |n: usize| HKL(n as _);
        assert_eq!((code(h(0x0416_0416)), code(h(0x0419_0419)), code(h(0x0409_0416))), ("PT".into(), "RU".into(), "PT".into()));
        assert!(!about(h(0x0409_0409), LOCALE_SLOCALIZEDDISPLAYNAME).is_empty());
    }
}
