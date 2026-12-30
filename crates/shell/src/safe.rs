//! The safe for passwords: opening and locking it, and what is done with what is in it. The key lives here and nowhere
//! else, and goes with the lock.
use crate::app::{file, App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::safe::{check, Safe, Secret, Weak};
use smooth_platform::{clipboard, safe, util};

/// It locks itself when it was not used for so long.
const PATIENCE: u64 = 5 * 60_000;
/// How long a copied password stays on the clipboard.
const COPIED: u64 = 30_000;
/// All fields of the safe.
const FIELDS: [Field; 5] = [Field::SafeKey, Field::SafeAgain, Field::SafeName, Field::SafeUser, Field::SafePassword];

/// What came of opening or making it, and which try that was.
pub type Opened = (u32, Result<(safe::Key, Safe), safe::Trouble>);

fn path() -> std::path::PathBuf {
    file("senhas.kjh")
}
/// Whether the user has one.
pub fn exists() -> bool {
    safe::exists(&path())
}

impl App {
    /// Take what is in a field out of it. The memory is wiped with the answer.
    fn take_secret(&mut self, f: Field) -> Secret {
        self.dirty |= topic::EDIT;
        Secret::new(self.st.drafts.remove(&f).map_or(String::new(), |t| t.text))
    }
    pub fn forget_master(&mut self) {
        for f in [Field::SafeKey, Field::SafeAgain] {
            drop(self.take_secret(f));
        }
    }
    fn forget_form(&mut self) {
        for f in [Field::SafeName, Field::SafeUser, Field::SafePassword] {
            drop(self.take_secret(f));
        }
    }
    /// The panel is about to open.
    pub fn prepare_safe(&mut self) {
        let s = &mut self.st.safe;
        s.exists = exists();
        s.trouble = None;
        // What was being added is still there, for who had to look something up.
        if s.page != SafePage::New {
            s.page = SafePage::List;
        }
        let first = if s.open.is_none() { Some(Field::SafeKey) } else { None };
        self.set_field(first.filter(|_| !self.st.presenting()));
        self.safe_used();
    }
    /// It is in use, so it stays open for a while.
    pub fn safe_used(&mut self) {
        if self.st.safe.open.is_some() {
            self.later(Tick::SafeLock, PATIENCE);
        }
    }
    pub fn lock_safe(&mut self) {
        self.cancel(Tick::SafeLock);
        self.safe_key = None;
        let s = &mut self.st.safe;
        // An answer that is still on its way comes too late.
        (s.open, s.busy, s.turn, s.page, s.trouble) = (None, false, s.turn.wrapping_add(1), SafePage::List, None);
        s.exists = exists();
        if self.st.field.is_some_and(|f| FIELDS.contains(&f)) {
            self.set_field(None);
        }
        self.forget_master();
        self.forget_form();
        self.st.peek = false;
        self.dirty |= topic::SAFE;
    }
    pub fn safe_act(&mut self, a: SafeAct) {
        self.safe_used();
        self.dirty |= topic::SAFE;
        match a {
            SafeAct::Lock => self.lock_safe(),
            SafeAct::New => {
                self.forget_form();
                self.st.peek = false;
                (self.st.safe.page, self.st.safe.trouble) = (SafePage::New, None);
                self.set_field(Some(Field::SafeName));
            }
            SafeAct::Back => {
                self.set_field(None);
                self.forget_form();
                self.st.peek = false;
                (self.st.safe.page, self.st.safe.trouble) = (SafePage::List, None);
            }
            SafeAct::Show(id) => {
                self.st.peek = false;
                self.st.safe.page = SafePage::One(id);
            }
            SafeAct::CopyUser(id) => {
                if self.one(id).is_some_and(|l| self.copy(&l.user)) {
                    self.say(tr("Copied"), "");
                }
            }
            SafeAct::CopyPassword(id) => {
                let done = self.one(id).is_some_and(|l| self.run.hands_off || clipboard::write_secret(self.link_host(), l.password.show()));
                if done {
                    self.later(Tick::SafeClip, COPIED);
                    self.say(tr("Copied"), tr("It leaves the clipboard in 30 seconds"));
                }
            }
            SafeAct::Ask(id) => self.st.safe.page = SafePage::Sure(id),
            SafeAct::Remove(id) => {
                let Some(mut s) = self.st.safe.open.clone() else { return };
                s.remove(id);
                if self.keep_safe(s) {
                    self.st.safe.page = SafePage::List;
                }
            }
        }
    }
    fn one(&self, id: u64) -> Option<&smooth_core::safe::Login> {
        self.st.safe.open.as_ref()?.get(id)
    }
    /// Write it down. Only what is on the disk is shown as kept.
    fn keep_safe(&mut self, s: Safe) -> bool {
        let done = self.safe_key.as_ref().is_some_and(|k| k.save(&path(), &s).is_ok());
        self.st.safe.trouble = (!done).then(|| tr("The safe could not be saved. Nothing in it was changed"));
        if done {
            self.st.safe.open = Some(s);
        }
        self.dirty |= topic::SAFE;
        done
    }
    /// Enter in one of its fields.
    pub fn safe_submit(&mut self, f: Field) {
        self.safe_used();
        self.dirty |= topic::SAFE;
        match f {
            _ if self.st.safe.busy => {}
            Field::SafeKey if !self.st.safe.exists => self.set_field(Some(Field::SafeAgain)),
            Field::SafeKey => {
                if !self.st.draft(f).is_empty() {
                    let password = self.take_secret(f);
                    self.derive(move || safe::open(&path(), &password));
                }
            }
            Field::SafeAgain => {
                let wrong = check(self.st.draft(Field::SafeKey), self.st.draft(f)).err();
                self.st.safe.trouble = wrong.map(|w| match w {
                    Weak::Short => tr("Use at least 10 characters"),
                    Weak::Different => tr("The two are not the same"),
                });
                if wrong.is_none() {
                    let password = self.take_secret(Field::SafeKey);
                    self.forget_master();
                    self.derive(move || safe::create(&path(), &password));
                }
            }
            Field::SafeName => self.set_field(Some(Field::SafeUser)),
            Field::SafeUser => self.set_field(Some(Field::SafePassword)),
            Field::SafePassword => {
                let Some(mut s) = self.st.safe.open.clone() else { return };
                if self.st.draft(Field::SafeName).trim().is_empty() || self.st.draft(f).is_empty() {
                    self.st.safe.trouble = Some(tr("It needs a name and a password"));
                    return;
                }
                let password = Secret::new(self.st.draft(f).into());
                let Some(id) = s.add(self.st.draft(Field::SafeName), self.st.draft(Field::SafeUser), password) else {
                    self.st.safe.trouble = Some(tr("The safe is full"));
                    return;
                };
                // If it cannot be saved, what was typed stays.
                if self.keep_safe(s) {
                    self.safe_act(SafeAct::Back);
                    self.st.safe.page = SafePage::One(id);
                }
            }
            _ => {}
        }
    }
    /// Making the key takes about a second, so it happens elsewhere.
    fn derive(&mut self, work: impl FnOnce() -> Result<(safe::Key, Safe), safe::Trouble> + Send + 'static) {
        self.set_field(None);
        self.st.peek = false;
        let s = &mut self.st.safe;
        (s.busy, s.trouble, s.turn) = (true, None, s.turn.wrapping_add(1));
        let (turn, link) = (s.turn, self.link.clone());
        util::thread("safe", move || link.send(crate::jobs::Msg::Safe((turn, work()))));
    }
    pub fn safe_opened(&mut self, (turn, how): Opened) {
        if turn != self.st.safe.turn {
            return;
        }
        self.st.safe.busy = false;
        self.st.safe.exists = exists();
        self.dirty |= topic::SAFE;
        match how {
            Ok((key, s)) => {
                self.safe_key = Some(key);
                self.st.safe.open = Some(s);
                self.safe_used();
            }
            Err(e) => {
                self.st.safe.trouble = Some(match e {
                    safe::Trouble::Wrong => tr("This password does not open the safe"),
                    safe::Trouble::Unreadable => tr("The file of the safe cannot be read. It was left as it is"),
                    safe::Trouble::Unsaved => tr("The safe could not be saved. Nothing in it was changed"),
                });
                if matches!(self.panel(), Some(What::Widget(Island::Safe))) {
                    self.set_field(Some(Field::SafeKey));
                }
            }
        }
    }
    /// Take a copied password off the clipboard, unless something else is there by now.
    pub fn unclip(&mut self) {
        self.cancel(Tick::SafeClip);
        if !self.run.hands_off && !clipboard::forget_secret(self.link_host()) {
            // Another program is holding it.
            self.after(Tick::SafeClip, 1000);
        }
    }
}
