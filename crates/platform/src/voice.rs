//! The call somebody is in, and silencing the microphone or the sound of that one program.
//!
//! This is the volume mixer of Windows: no sound is read, and nothing is sent to the program or anywhere. The program
//! does not know either, so it does not show itself as muted. Only TeamSpeak can be asked to mute itself, for whoever
//! wants that; see `teamspeak`.
use crate::audio::{controls, enumerator};
use crate::teamspeak::{Link, Step, Told};
use crate::{util, Post};
use smooth_core::teamspeak;
use smooth_core::voice::{talks, Calls};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::Result;
use windows::Win32::Media::Audio::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub exe: String,
    /// In seconds since 1970.
    pub since: i64,
    pub mic_off: bool,
    pub sound_off: bool,
}
pub enum Cmd {
    /// Whether anybody wants to know.
    On(bool),
    /// Whether TeamSpeak is to mute itself.
    Inside(bool),
    /// Press our button in TeamSpeak once, for whoever is binding it there.
    Press,
    /// Silence the microphone of the call, or stop that.
    Mic(bool),
    Sound(bool),
    /// Give everything back, and say when that is done.
    End(Sender<()>),
}

struct Line {
    mic: bool,
    exe: String,
    active: bool,
    volume: ISimpleAudioVolume,
}
impl Line {
    fn off(&self) -> bool {
        unsafe { self.volume.GetMute() }.is_ok_and(|m| m.as_bool())
    }
}
/// What programs for talking play and record, on every device: a headset is often not the one Windows prefers.
fn lines(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Vec<Line> {
    let mut out = vec![];
    let mut of = || -> Result<()> {
        unsafe {
            let c = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..c.GetCount()? {
                for (s, volume, exe) in controls(&c.Item(i)?).unwrap_or_default().into_iter().filter(|c| talks(&c.2)) {
                    out.push(Line { mic: flow == eCapture, exe, active: s.GetState().is_ok_and(|s| s == AudioSessionStateActive), volume });
                }
            }
            Ok(())
        }
    };
    let _ = of();
    out
}
fn of<'a>(all: &'a [Line], exe: &'a str, mic: bool) -> impl Iterator<Item = &'a Line> {
    all.iter().filter(move |l| l.mic == mic && l.exe.eq_ignore_ascii_case(exe))
}
/// Returns whether there was anything to change, and it worked.
fn silence(all: &[Line], exe: &str, mic: bool, off: bool) -> bool {
    let done: Vec<bool> = of(all, exe, mic).map(|l| unsafe { l.volume.SetMute(off, std::ptr::null()) }.is_ok()).collect();
    !done.is_empty() && done.iter().all(|d| *d)
}
fn silent(all: &[Line], exe: &str, mic: bool) -> bool {
    let mut v: Vec<&Line> = of(all, exe, mic).collect();
    if v.iter().any(|l| l.active) {
        v.retain(|l| l.active);
    }
    !v.is_empty() && v.iter().all(|l| l.off())
}

/// The programs whose sound we have switched off. Windows remembers that for good, so it is written down until it
/// is undone, even if this program does not live to do it. A microphone it forgets by itself.
struct Owed {
    file: PathBuf,
    list: Vec<String>,
}
impl Owed {
    fn load(file: &Path) -> Owed {
        let text = smooth_core::store::text_limited(file, 16 * 1024).unwrap_or_default();
        Owed { file: file.into(), list: text.lines().filter(|l| talks(l)).map(String::from).collect() }
    }
    fn has(&self, exe: &str) -> bool {
        self.list.iter().any(|o| o.eq_ignore_ascii_case(exe))
    }
    /// `false` if it could not be written down.
    fn add(&mut self, exe: &str) -> bool {
        if !self.has(exe) {
            self.list.push(exe.into());
        }
        self.keep()
    }
    fn keep(&self) -> bool {
        if self.list.is_empty() {
            return std::fs::remove_file(&self.file).is_ok();
        }
        smooth_core::store::write_atomic(&self.file, self.list.join("\n").as_bytes()).is_ok()
    }
    /// Give back the sound of those that are there.
    fn settle(&mut self, all: &[Line], whose: impl Fn(&str) -> bool) {
        let before = self.list.len();
        self.list.retain(|o| !(whose(o) && silence(all, o, false, false)));
        if self.list.len() != before {
            self.keep();
        }
    }
}

/// How often to look during a call.
const LOOK: Duration = Duration::from_secs(2);
/// And while waiting for one, which is only done when the island is on the bar. The list Windows keeps of who uses
/// the microphone would tell without asking, but on some computers it stands still for months.
const WAIT: Duration = Duration::from_secs(3);

/// Runs until the sender is dropped. `file`: where it is noted what has to be undone. `tell` hears how far we have got
/// with TeamSpeak, and `None` while that is of no use or it is not open.
pub fn start(file: PathBuf, post: Post<Option<Call>>, tell: Post<Option<Step>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("voice", move || {
        let Ok(e) = enumerator() else { return };
        let mut owed = Owed::load(&file);
        if !owed.list.is_empty() {
            owed.settle(&lines(&e, eRender), |_| true);
        }
        let mut on = false;
        let mut call: Option<Call> = None;
        let mut calls = Calls::default();
        // Whose microphone was switched off here.
        let mut held: Vec<String> = vec![];
        // `blind`: our button was pressed to mute, and TeamSpeak has not told what it did.
        let (mut inside, mut link, mut blind) = (false, None::<Link>, false);
        let key = file.with_file_name("teamspeak.key");
        let mut step = None;
        let mut steps = move |link: Option<&Link>| {
            let now = link.map(Link::step);
            if now != step {
                step = now;
                tell(now);
            }
        };
        loop {
            let cmd = match if on { rx.recv_timeout(if call.is_some() { LOOK } else { WAIT }) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            };
            let mut done = None;
            let (mut want, mut press) = (None, false);
            match cmd {
                Some(Cmd::On(x)) => on = x,
                Some(Cmd::Inside(x)) => inside = x,
                Some(Cmd::Press) => press = true,
                Some(Cmd::Mic(off)) => want = Some((true, off)),
                Some(Cmd::Sound(off)) => want = Some((false, off)),
                Some(Cmd::End(tell)) => (on, done) = (false, Some(tell)),
                None => {}
            }
            if !on && call.is_none() {
                link = None;
                steps(None);
                if let Some(tell) = done {
                    let _ = tell.send(());
                }
                continue;
            }
            let mut all = lines(&e, eCapture);
            if call.is_none() && !inside && !all.iter().any(|l| l.active) {
                link = None;
                steps(None);
                continue;
            }
            all.extend(lines(&e, eRender));
            // As soon as TeamSpeak is there, not only in a call: it has to be able to ask for its permission.
            let there = all.iter().find(|l| teamspeak::is(&l.exe)).filter(|_| on && inside).map(|l| l.exe.as_str());
            if there.is_none() {
                (link, blind) = (None, false);
            } else if link.is_none() {
                link = Some(Link::new(&key, teamspeak::PORT));
            }
            steps(link.as_ref());
            if let Some(l) = link.as_ref().filter(|_| press) {
                l.press();
            }
            // It lets go of the microphone while it is muted. Whoever is on a server, muted or not, is in a call.
            let there = there.filter(|_| link.as_ref().is_some_and(|l| l.muted().is_some()));
            let names = |mic: bool| if on { all.iter().filter(|l| l.mic == mic && l.active).map(|l| l.exe.as_str()).collect() } else { vec![] };
            let (over, new) = calls.look(&names(true).into_iter().chain(there).collect::<Vec<_>>(), &names(false), util::now());
            for exe in &over {
                if held.iter().any(|h| h.eq_ignore_ascii_case(exe)) {
                    held.retain(|h| !h.eq_ignore_ascii_case(exe));
                    silence(&all, exe, true, false);
                }
            }
            if !over.is_empty() || !new.is_empty() {
                // What is new may have something left over from before.
                owed.settle(&all, |o| over.iter().chain(&new).any(|e| o.eq_ignore_ascii_case(e)));
            }
            let now = calls.now().cloned().map(|(exe, since)| {
                let link = link.as_ref().filter(|_| teamspeak::is(&exe));
                match want {
                    Some((true, off)) => {
                        held.retain(|h| !h.eq_ignore_ascii_case(&exe));
                        // At once. TeamSpeak may take a moment, or not answer at all.
                        let done = silence(&all, &exe, true, off) && off;
                        let told = link.filter(|l| off || blind || l.muted() == Some(true)).map(|l| l.mute(off));
                        blind = off && told == Some(Told::Nothing);
                        if off && told == Some(Told::Yes) {
                            silence(&all, &exe, true, false);
                        } else if done {
                            held.push(exe.clone());
                        }
                    }
                    Some((false, true)) => {
                        if owed.add(&exe) {
                            silence(&all, &exe, false, true);
                        }
                    }
                    Some((false, false)) => {
                        silence(&all, &exe, false, false);
                        owed.settle(&all, |o| o.eq_ignore_ascii_case(&exe));
                    }
                    None => {}
                }
                // Another microphone was chosen in a program: that one has to be silent as well. So does a call that
                // goes on behind another one, or it would hear what is said there.
                for h in held.iter().filter(|h| !silent(&all, h, true)) {
                    silence(&all, h, true, true);
                }
                Call { mic_off: silent(&all, &exe, true) || link.is_some_and(|l| l.muted() == Some(true)), sound_off: silent(&all, &exe, false), exe, since }
            });
            if now != call {
                call = now;
                post(call.clone());
            }
            if let Some(tell) = done {
                let _ = tell.send(());
            }
        }
    });
    tx
}
