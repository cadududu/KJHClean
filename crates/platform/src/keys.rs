//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::Post;
use smooth_core::keys::{Combo, ALT as WITH_ALT, CTRL as WITH_CTRL, SHIFT as WITH_SHIFT, WIN as WITH_WIN};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// The Windows key on its own.
    Win,
    /// Win+1…9, counted from 0; with Shift: a new window.
    App(usize, bool),
    /// The keys at this place in `BOUND`.
    Bound(usize),
    /// Pressed while new keys are being chosen, as `Combo::packed`.
    Pressed(u32),
    /// Alt+Tab pressed; true goes backwards.
    Switch(bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
    /// Keys that may have changed the language of the keyboard. Windows got them too.
    Typing,
}

pub static WIN: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
/// How many shortcuts can be chosen freely.
pub const BINDINGS: usize = 8;
/// Which keys they are now, as `Combo::packed`; 0 for none.
pub static BOUND: [AtomicU32; BINDINGS] = [const { AtomicU32::new(0) }; BINDINGS];
/// New keys are being chosen: the next ones go to the settings and nowhere else.
pub static CHOOSING: AtomicBool = AtomicBool::new(false);
/// There is more than one keyboard to choose from.
pub static TYPING: AtomicBool = AtomicBool::new(false);
/// Set by the shell while the window switcher is open.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug)]
struct Machine {
    win: bool,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    /// Win+Space was pressed; it counts when Win is let go.
    space: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
}
impl Default for Machine {
    fn default() -> Self {
        Self { win: false, used: false, kept: false, alt: false, shift: false, alt_kept: false, space: false, down: [false; 256], eaten: [false; 256] }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
struct On {
    win: bool,
    alt_tab: bool,
    volume: bool,
    bound: [u32; BINDINGS],
    choosing: bool,
    typing: bool,
    switching: bool,
}

/// The modifiers as Windows sees them.
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

impl Machine {
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    fn agree(&mut self, vk: u16, h: Held) {
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        self.win &= h.win;
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
        if !h.alt {
            self.down[VK_RMENU.0 as usize] = false;
        }
        if !h.win {
            self.down[VK_LWIN.0 as usize] = false;
            self.down[VK_RWIN.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On) -> Verdict {
        let i = vk as usize & 255;
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn ctrl(&self) -> bool {
        self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize]
    }
    /// This key with everything that is held now. AltGr looks like Ctrl and Alt, but writes characters, so it is neither.
    fn combo(&self, vk: u16) -> u32 {
        let plain = !self.down[VK_RMENU.0 as usize];
        let with = [(self.win, WITH_WIN), (plain && self.ctrl(), WITH_CTRL), (plain && self.alt, WITH_ALT), (self.shift, WITH_SHIFT)];
        Combo { with: with.iter().filter(|w| w.0).map(|w| w.1).sum(), key: vk }.packed()
    }
    /// Kept from Windows. It must not think that Win or Alt was pressed alone.
    fn keep(&mut self, key: Option<Key>) -> Verdict {
        self.kept |= self.win;
        self.alt_kept |= self.alt;
        Verdict { swallow: true, mask: false, key }
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was {
                        (self.win, self.used, self.kept) = (true, false, false);
                    }
                } else {
                    self.win = false;
                    if std::mem::take(&mut self.space) && on.typing {
                        out.key = Some(Key::Typing);
                    }
                    if !self.used && (on.win || self.kept || on.choosing) {
                        out.mask = true;
                        if !self.kept && !on.choosing {
                            out.key = Some(Key::Win);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if !down {
                    if on.switching {
                        out.key = Some(Key::SwitchDone);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                    if on.typing && self.shift && out.key.is_none() {
                        out.key = Some(Key::Typing);
                    }
                }
                self.alt = down;
                if self.win {
                    self.used = true;
                }
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                if !down && on.typing && (self.alt || self.ctrl()) {
                    out.key = Some(Key::Typing);
                }
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                if !down && on.typing && self.shift {
                    out.key = Some(Key::Typing);
                }
                return out;
            }
            _ => {}
        }
        if on.choosing {
            let all = self.combo(vk);
            return self.keep((down && !was).then_some(Key::Pressed(all)));
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::Switch(self.shift)) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        if self.win || self.alt && self.ctrl() {
            let all = self.combo(vk);
            let k = match vk {
                0x31..=0x39 if on.win && self.win && !self.alt && !self.ctrl() => Some(Key::App(vk as usize - 0x31, self.shift)),
                _ => on.bound.iter().position(|b| *b == all).map(Key::Bound),
            };
            if k.is_some() {
                return self.keep(k.filter(|_| down && !was));
            }
        }
        if self.win && down {
            self.used = true;
            self.space |= v == VK_SPACE;
        }
        out
    }
}

thread_local! {
    static STATE: RefCell<(Machine, Option<Post<Key>>)> = RefCell::new((Machine::default(), None));
}

const OURS: usize = 0x534d_4f4f;

fn mask_key() {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe {
        SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32);
    }
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Press Ctrl+V for the user.
pub fn paste() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let on = On {
                    win: WIN.load(Relaxed),
                    alt_tab: ALT_TAB.load(Relaxed),
                    volume: VOLUME.load(Relaxed),
                    bound: std::array::from_fn(|i| BOUND[i].load(Relaxed)),
                    choosing: CHOOSING.load(Relaxed),
                    typing: TYPING.load(Relaxed),
                    switching: SWITCHING.load(Relaxed),
                };
                let v = STATE.with_borrow_mut(|(m, post)| {
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    let v = VIRTUAL_KEY(k.vkCode as u16);
                    if v == VK_SNAPSHOT || down && v == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) });
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        SWITCHING.store(false, Relaxed);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let v = m.step(k.vkCode as u16, down, &on);
                    if let (Some(key), Some(p)) = (v.key, post.as_ref()) {
                        // Before the shell gets to it, so the next key already goes to the switcher.
                        if matches!(key, Key::Switch(_)) {
                            SWITCHING.store(true, Relaxed);
                        }
                        p(key);
                    }
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Install the hook. Does nothing if it is already there.
pub fn start(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set((Machine::default(), Some(post)));
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
/// Remove the hook entirely, for example while a game runs.
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        SWITCHING.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// As they are at first: Win+S, Win+A, Win+B, Win+V.
    const BOUND: [u32; BINDINGS] = [Combo::win('S').packed(), Combo::win('A').packed(), Combo::win('B').packed(), V_ONLY[3], 0, 0, 0, 0];
    const V_ONLY: [u32; BINDINGS] = [0, 0, 0, Combo::win('V').packed(), 0, 0, 0, 0];
    const ALL: On = On { win: true, alt_tab: true, volume: true, bound: BOUND, choosing: false, typing: false, switching: false };
    const OFF: On = On { win: false, alt_tab: false, volume: false, bound: [0; BINDINGS], choosing: false, typing: false, switching: false };
    #[test]
    fn keys_of_ones_own() {
        const CTRL: u16 = VK_LCONTROL.0;
        const Q: u16 = 0x51;
        let mut on = ALL;
        on.bound[4] = Combo { with: WITH_CTRL | WITH_ALT, key: Q }.packed();
        on.bound[5] = Combo { with: WITH_WIN | WITH_SHIFT, key: Q }.packed();
        let v = run(&mut Machine::default(), &on, &[(CTRL, true), (ALT, true), (Q, true), (Q, true), (Q, false), (ALT, false), (CTRL, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: false, key: Some(Key::Bound(4)) });
        assert_eq!((v[3].key, v[3].swallow, v[4].swallow), (None, true, true));
        assert!(v[5].mask, "no menu opens because of Alt");
        // AltGr+Q is a character on many keyboards.
        let v = run(&mut Machine::default(), &on, &[(CTRL, true), (VK_RMENU.0, true), (Q, true), (Q, false), (VK_RMENU.0, false), (CTRL, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
        let v = run(&mut Machine::default(), &on, &[(LWIN, true), (VK_LSHIFT.0, true), (Q, true), (Q, false), (VK_LSHIFT.0, false), (LWIN, false)]);
        assert_eq!(v[2].key, Some(Key::Bound(5)));
        assert_eq!(v[5], Verdict { swallow: false, mask: true, key: None });
        // One modifier more or less is something else.
        for held in [&[CTRL][..], &[ALT], &[LWIN], &[CTRL, ALT, VK_LSHIFT.0]] {
            let mut m = Machine::default();
            for k in held {
                m.step(*k, true, &on);
            }
            assert_eq!(m.step(Q, true, &on), Verdict::default(), "{held:?}");
        }
    }
    #[test]
    fn choosing_new_keys() {
        let on = On { choosing: true, ..OFF };
        let v = run(&mut Machine::default(), &on, &[(LWIN, true), (0x44, true), (0x44, true), (0x44, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Pressed(Combo::win('D').packed())) });
        assert!(v[2].key.is_none() && v[2].swallow && v[3].swallow && v[4].mask, "Windows does nothing with them");
        let v = run(&mut Machine::default(), &On { choosing: true, ..ALL }, &[(LWIN, true), (LWIN, false), (VK_ESCAPE.0, true)]);
        assert_eq!(v[1], Verdict { swallow: false, mask: true, key: None }, "Win alone opens nothing now");
        assert_eq!(v[2].key, Some(Key::Pressed(VK_ESCAPE.0 as u32)));
        // What would never answer cannot be chosen either.
        let v = run(&mut Machine::default(), &on, &[(VK_LCONTROL.0, true), (VK_RMENU.0, true), (0x51, true)]);
        assert_eq!(v[2].key, Some(Key::Pressed(0x51)));
    }
    #[test]
    fn a_change_of_language_is_noticed_and_goes_to_windows() {
        let on = On { typing: true, ..ALL };
        let (win, space, alt, shift, ctrl) = (VK_LWIN.0, VK_SPACE.0, VK_LMENU.0, VK_LSHIFT.0, VK_LCONTROL.0);
        for keys in [
            [(win, true), (space, true), (space, false), (win, false)],
            [(alt, true), (shift, true), (shift, false), (alt, false)],
            [(alt, true), (shift, true), (alt, false), (shift, false)],
            [(ctrl, true), (shift, true), (shift, false), (ctrl, false)],
            [(ctrl, true), (shift, true), (ctrl, false), (shift, false)],
        ] {
            let v = run(&mut Machine::default(), &on, &keys);
            assert_eq!(v.iter().filter(|v| v.key == Some(Key::Typing)).count(), 1, "{keys:?}");
            assert!(v.iter().all(|v| !v.swallow && !v.mask), "{keys:?}");
            assert!(run(&mut Machine::default(), &ALL, &keys).iter().all(|v| v.key.is_none()), "{keys:?}");
        }
        // Capital letters are none of its business.
        assert!(run(&mut Machine::default(), &on, &[(shift, true), (0x41, true), (0x41, false), (shift, false)]).iter().all(|v| v.key.is_none()));
    }
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, bound: V_ONLY, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Bound(3)) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(On { bound: [0; BINDINGS], ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &On { win: false, bound: V_ONLY, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    /// What the shell is told while the switcher is open, and what never gets to the program behind it.
    #[test]
    fn keys_of_the_switcher() {
        const SHIFT: u16 = VK_LSHIFT.0;
        let on = On { switching: true, ..ALL };
        let open = || {
            let mut m = Machine::default();
            run(&mut m, &ALL, &[(ALT, true), (TAB, true), (TAB, false)]);
            m
        };
        // Forwards, backwards, and holding the key goes on.
        let v = run(&mut open(), &on, &[(TAB, true), (TAB, true), (TAB, false), (SHIFT, true), (TAB, true), (TAB, false), (SHIFT, false), (ALT, false)]);
        assert_eq!([v[0].key, v[1].key, v[4].key, v[7].key], [Some(Key::Switch(false)), Some(Key::Switch(false)), Some(Key::Switch(true)), Some(Key::SwitchDone)]);
        for k in [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_RETURN, VK_ESCAPE, VK_DELETE, VK_BACK] {
            let v = run(&mut open(), &on, &[(k.0, true), (k.0, false)]);
            assert_eq!(v[0], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(k.0)) });
            assert!(v[1].swallow && v[1].key.is_none(), "{k:?}");
        }
        // After Esc or Enter the shell has left: letting go of Alt tells nobody, and no menu opens because of it.
        let mut m = open();
        run(&mut m, &on, &[(VK_ESCAPE.0, true)]);
        let v = run(&mut m, &ALL, &[(VK_ESCAPE.0, false), (ALT, false), (0x41, true), (0x41, false)]);
        assert!(v[0].swallow, "its press was kept");
        assert_eq!(v[1], Verdict { swallow: false, mask: true, key: None });
        assert_eq!((&v[2], &v[3]), (&Verdict::default(), &Verdict::default()), "typing goes on as always");
        assert!(m.down.iter().all(|d| !d) && m.eaten.iter().all(|e| !e) && !m.alt && !m.shift && !m.win, "nothing is left held");
    }
    /// With the switcher of Windows, every key of it belongs to Windows.
    #[test]
    fn the_switcher_of_windows_gets_its_keys() {
        let on = On { alt_tab: false, ..ALL };
        let v = run(&mut Machine::default(), &on, &[(ALT, true), (TAB, true), (TAB, false), (VK_RIGHT.0, true), (VK_RIGHT.0, false), (VK_ESCAPE.0, true), (VK_ESCAPE.0, false), (ALT, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    /// AltGr writes characters. Outside of the switcher none of them is kept.
    #[test]
    fn altgr_types_on_a_brazilian_keyboard() {
        // Q, W, E, 1, 2, 3 and the key next to the left Shift.
        for k in [0x51, 0x57, 0x45, 0x31, 0x32, 0x33, VK_OEM_102.0] {
            let v = run(&mut Machine::default(), &ALL, &[(VK_LCONTROL.0, true), (VK_RMENU.0, true), (k, true), (k, false), (VK_RMENU.0, false), (VK_LCONTROL.0, false)]);
            assert!(v.iter().all(|v| *v == Verdict::default()), "{k:#x}");
        }
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false });
        assert_eq!(m.step(0x41, true, &ALL), Verdict::default(), "just the letter a");
    }
    #[test]
    fn everything_off_changes_nothing() {
        let v = run(&mut Machine::default(), &OFF, &[(LWIN, true), (0x31, true), (0x56, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
}
