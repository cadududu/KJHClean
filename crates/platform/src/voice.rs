//! The call somebody is in, and silencing the microphone or the sound of that one program.
//!
//! This is the volume mixer of Windows and nothing else: no sound is read, and nothing is sent to the program or
//! anywhere. The program does not know either, so it does not show itself as muted.
use crate::audio::{controls, enumerator};
use crate::{util, Post};
use smooth_core::voice::talks;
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

/// Runs until the sender is dropped. `file`: where it is noted what has to be undone.
pub fn start(file: PathBuf, post: Post<Option<Call>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("voice", move || {
        let Ok(e) = enumerator() else { return };
        let mut owed = Owed::load(&file);
        if !owed.list.is_empty() {
            owed.settle(&lines(&e, eRender), |_| true);
        }
        let mut on = false;
        let mut call: Option<Call> = None;
        // The microphone was switched off here.
        let mut held = false;
        loop {
            let cmd = match if on { rx.recv_timeout(if call.is_some() { LOOK } else { WAIT }) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            };
            let mut done = None;
            let mut want = None;
            match cmd {
                Some(Cmd::On(x)) => on = x,
                Some(Cmd::Mic(off)) => want = Some((true, off)),
                Some(Cmd::Sound(off)) => want = Some((false, off)),
                Some(Cmd::End(tell)) => (on, done) = (false, Some(tell)),
                None => {}
            }
            if !on && call.is_none() {
                if let Some(tell) = done {
                    let _ = tell.send(());
                }
                continue;
            }
            let mut all = lines(&e, eCapture);
            if call.is_none() && !all.iter().any(|l| l.active) {
                continue;
            }
            all.extend(lines(&e, eRender));
            let records = |exe: &str| of(&all, exe, true).any(|l| l.active);
            // Some let go of the microphone while they are muted. As long as one plays on, the call is not over.
            let same = call.as_ref().filter(|c| records(&c.exe) || of(&all, &c.exe, false).any(|l| l.active)).map(|c| (c.exe.clone(), c.since));
            let next = if !on { None } else { same.or_else(|| all.iter().find(|l| l.mic && l.active).map(|l| (l.exe.clone(), util::now()))) };
            if let Some(was) = call.as_ref().filter(|c| next.as_ref().is_none_or(|n| n.0 != c.exe)) {
                if std::mem::take(&mut held) {
                    silence(&all, &was.exe, true, false);
                }
                owed.settle(&all, |o| o.eq_ignore_ascii_case(&was.exe));
            }
            let now = next.map(|(exe, since)| {
                if call.as_ref().is_none_or(|c| c.exe != exe) {
                    // Left over from before.
                    owed.settle(&all, |o| o.eq_ignore_ascii_case(&exe));
                }
                match want {
                    Some((true, off)) => held = silence(&all, &exe, true, off) && off,
                    Some((false, true)) => {
                        if owed.add(&exe) {
                            silence(&all, &exe, false, true);
                        }
                    }
                    Some((false, false)) => {
                        silence(&all, &exe, false, false);
                        owed.settle(&all, |o| o.eq_ignore_ascii_case(&exe));
                    }
                    // Another microphone was chosen in the program: that one has to be silent as well.
                    None if held && !silent(&all, &exe, true) => {
                        silence(&all, &exe, true, true);
                    }
                    None => {}
                }
                Call { mic_off: silent(&all, &exe, true), sound_off: silent(&all, &exe, false), exe, since }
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
