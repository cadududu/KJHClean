//! The panel of the safe: making it, opening it, the list, one password, and the form for a new one.
use super::widgets::{title, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::safe::Login;
use smooth_core::{rect, Rect};

const ROW: f32 = 54.0;
const FIELD: f32 = 42.0;
/// The search above the list.
const FIND: f32 = 46.0;
/// Room for a few lines about what cannot be undone, in any language.
const WORDS: f32 = 90.0;

pub fn size(st: &State, max: f32) -> (f32, f32) {
    let s = &st.safe;
    let trial = if st.trial { 24.0 } else { 0.0 };
    let inner = match (&s.open, s.page) {
        _ if st.presenting() => 140.0,
        (None, _) if s.exists => FIELD + 12.0 + 24.0 + 40.0,
        (None, _) => WORDS + 2.0 * FIELD + 8.0 + 12.0 + 24.0 + 40.0 + 42.0 + trial,
        (_, SafePage::New | SafePage::Edit(_)) => 3.0 * FIELD + 16.0 + 42.0 + 12.0 + 24.0 + 40.0,
        (_, SafePage::Care) => 3.0 * FIELD + 16.0 + 12.0 + 24.0 + 40.0 + 18.0 + 56.0 + 36.0,
        (_, SafePage::One(_) | SafePage::Sure(_)) => 2.0 * 62.0 + 24.0 + 36.0,
        (Some(l), SafePage::List) => (if l.logins.is_empty() { 100.0 } else { l.logins.len() as f32 * ROW }) + 48.0 + if s.many() { FIND } else { 0.0 },
    };
    (360.0, (PAD * 2.0 + 36.0 + inner).min(max).min(560.0))
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let s = &st.safe;
    if st.presenting() {
        title(ui, &mut a, tr("Passwords"), "");
        return ui.empty(a, g::HIDE, tr("Hidden while you present"), "");
    }
    let Some(safe) = &s.open else { return locked(ui, a) };
    match s.page {
        SafePage::List => {
            let mut h = a.cut_top(30.0);
            a.cut_top(6.0);
            ui.icon_button(h.cut_right(32.0).center(30.0, 30.0), g::LOCK, tr("Lock the safe"), Act::Safe(SafeAct::Lock));
            ui.icon_button(h.cut_right(34.0).center(30.0, 30.0), g::MORE, tr("Master password and copies"), Act::Safe(SafeAct::Care));
            ui.text(tr("Passwords"), h, 15.0, 600, ui.c.text);
            ui.button(a.cut_bottom(36.0), None, tr("Add a password"), Kind::Primary, Act::Safe(SafeAct::New));
            a.cut_bottom(12.0);
            if safe.logins.is_empty() {
                ui.empty(a, g::KEY, tr("No passwords yet"), "");
                return;
            }
            if s.many() {
                ui.field(a.cut_top(FIND - 8.0), Field::SafeFind, tr("Search the safe"), Some(g::SEARCH), 13.5);
                a.cut_top(8.0);
            }
            match shown(st).len() {
                0 => ui.empty(a, g::SEARCH, tr("Nothing found"), ""),
                n => ui.out.body = Some((a, n as f32 * ROW)),
            }
        }
        SafePage::New | SafePage::Edit(_) => {
            head(ui, &mut a, if s.page == SafePage::New { tr("Add a password") } else { tr("Edit") });
            ui.field(a.cut_top(FIELD), Field::SafeName, tr("Website or app"), Some(g::LINK), 13.5);
            a.cut_top(8.0);
            ui.field(a.cut_top(FIELD), Field::SafeUser, tr("User or e-mail"), Some(g::PERSON), 13.5);
            a.cut_top(8.0);
            ui.secret(a.cut_top(FIELD), Field::SafePassword, tr("Password"), Some(g::KEY), 13.5);
            a.cut_top(8.0);
            ui.button(a.cut_top(34.0), None, tr("Suggest a strong password"), Kind::Normal, Act::Safe(SafeAct::Suggest));
            a.cut_top(12.0);
            says(ui, a.cut_top(24.0));
            ui.button(a.cut_top(40.0), None, tr("Keep in the safe"), Kind::Primary, Act::Submit(Field::SafePassword));
        }
        SafePage::Care => {
            head(ui, &mut a, tr("Master password and copies"));
            if s.busy {
                return ui.empty(a, g::KEY, tr("One moment…"), "");
            }
            for (f, what) in [(Field::SafeOld, tr("Current master password")), (Field::SafeKey, tr("New master password")), (Field::SafeAgain, tr("Repeat the master password"))] {
                ui.secret(a.cut_top(FIELD), f, what, Some(g::LOCK), 13.5);
                a.cut_top(8.0);
            }
            a.cut_top(4.0);
            says(ui, a.cut_top(24.0));
            ui.button(a.cut_top(40.0), None, tr("Change the master password"), Kind::Primary, Act::Submit(Field::SafeAgain));
            a.cut_top(18.0);
            ui.para(tr("Keep a copy on a USB stick, in case this PC breaks. It is encrypted and opens with the master password of today."), a.cut_top(56.0), 12.0, ui.c.dim);
            ui.button(a.cut_top(36.0), None, tr("Save a copy"), Kind::Normal, Act::Safe(SafeAct::Copy));
        }
        SafePage::One(id) | SafePage::Sure(id) => {
            let Some(l) = safe.get(id) else { return };
            head(ui, &mut a, &l.name);
            let mut r = a.cut_top(54.0);
            a.cut_top(8.0);
            ui.card(r);
            if !l.user.is_empty() {
                ui.icon_button(r.cut_right(44.0).center(32.0, 32.0), g::COPY, tr("Copy the user"), Act::Safe(SafeAct::CopyUser(id)));
            }
            pair(ui, r, tr("User or e-mail"), if l.user.is_empty() { "–" } else { &l.user });
            let mut r = a.cut_top(54.0);
            a.cut_top(8.0);
            ui.card(r);
            ui.icon_button(r.cut_right(44.0).center(32.0, 32.0), g::COPY, tr("Copy the password"), Act::Safe(SafeAct::CopyPassword(id)));
            let hidden = st.hides(Field::SafePassword);
            let (glyph, what) = if hidden { (g::SHOW, tr("Show the password")) } else { (g::HIDE, tr("Hide the password")) };
            ui.icon_button(r.cut_right(34.0).center(32.0, 32.0), glyph, what, Act::Peek);
            // Always as many dots: how long it is concerns nobody either.
            pair(ui, r, tr("Password"), if hidden { "••••••••••" } else { l.password.show() });
            says(ui, a.cut_top(24.0));
            let foot = a.cut_top(36.0);
            if let SafePage::Sure(_) = s.page {
                let [no, yes] = foot.columns(2, 8.0)[..] else { return };
                ui.button(no, None, tr("Cancel"), Kind::Normal, Act::Safe(SafeAct::Show(id)));
                ui.button(yes, None, tr("Delete for good"), Kind::Primary, Act::Safe(SafeAct::Remove(id)));
            } else {
                let [delete, edit] = foot.columns(2, 8.0)[..] else { return };
                ui.button(delete, None, tr("Delete"), Kind::Normal, Act::Safe(SafeAct::Ask(id)));
                ui.button(edit, None, tr("Edit"), Kind::Normal, Act::Safe(SafeAct::Edit(id)));
            }
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, name: &str) {
    let mut h = a.cut_top(30.0);
    a.cut_top(6.0);
    ui.icon_button(h.cut_left(32.0).center(30.0, 30.0), g::BACK, tr("Back"), Act::Safe(SafeAct::Back));
    h.cut_left(6.0);
    ui.text(name, h, 15.0, 600, ui.c.text);
}
/// What went wrong, if anything did.
fn says(ui: &Ui, r: Rect) {
    if let Some(t) = ui.st.safe.trouble {
        ui.center(t, rect(r.x, r.y, r.w, 18.0), 12.0, 600, ui.c.text);
    }
}
fn pair(ui: &Ui, r: Rect, name: &str, value: &str) {
    let r = r.inset(14.0, 0.0);
    ui.text(name, rect(r.x, r.cy() - 19.0, r.w, 16.0), 11.5, 400, ui.c.dim);
    ui.text(value, rect(r.x, r.cy() - 2.0, r.w, 20.0), 13.5, 600, ui.c.text);
}
/// There is none yet, or it is locked.
fn locked(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let s = &st.safe;
    title(ui, &mut a, if s.exists { tr("Passwords") } else { tr("Create your safe") }, "");
    a.cut_top(6.0);
    let new = !s.exists;
    if new {
        ui.para(tr("Your passwords stay encrypted on this PC, and only the master password opens them. If you forget it, nobody can get them back."), a.cut_top(WORDS - 10.0), 12.5, ui.c.dim);
        a.cut_top(10.0);
    }
    if s.busy {
        return ui.empty(a, g::KEY, tr("Opening…"), "");
    }
    ui.secret(a.cut_top(FIELD), Field::SafeKey, tr("Master password"), Some(g::LOCK), 13.5);
    if new {
        a.cut_top(8.0);
        ui.secret(a.cut_top(FIELD), Field::SafeAgain, tr("Repeat the master password"), Some(g::LOCK), 13.5);
    }
    a.cut_top(12.0);
    says(ui, a.cut_top(24.0));
    let (label, f) = if new { (tr("Create the safe"), Field::SafeAgain) } else { (tr("Open the safe"), Field::SafeKey) };
    ui.button(a.cut_top(40.0), None, label, Kind::Primary, Act::Submit(f));
    if new {
        a.cut_top(8.0);
        ui.button(a.cut_top(34.0), None, tr("I already have a copy"), Kind::Quiet, Act::Safe(SafeAct::Bring));
    }
    if new && st.trial {
        a.cut_top(6.0);
        ui.center(tr("Nothing is saved"), a.cut_top(18.0), 12.0, 400, ui.c.dim);
    }
}

/// What the search leaves of the list.
fn shown(st: &State) -> Vec<&Login> {
    let query = if st.safe.many() { st.draft(Field::SafeFind) } else { "" };
    st.safe.open.as_ref().map_or(vec![], |s| s.find(query))
}
pub fn body(ui: &mut Ui) {
    let mut a = ui.p.area();
    if !ui.st.presenting() && ui.st.safe.page == SafePage::List {
        for l in shown(ui.st) {
            row(ui, a.cut_top(ROW).inset(0.0, 2.0), l);
        }
    }
}
fn row(ui: &mut Ui, r: Rect, l: &Login) {
    ui.spot(r, &l.name, 12.0, Act::Safe(SafeAct::Show(l.id))).detail = l.user.clone();
    let mut q = r.inset(8.0, 0.0);
    ui.icon_button(q.cut_right(34.0).center(32.0, 32.0), g::COPY, tr("Copy the password"), Act::Safe(SafeAct::CopyPassword(l.id))).detail = l.name.clone();
    letter(ui.p, &ui.c, &l.name, q.cut_left(32.0).center(30.0, 30.0));
    q.cut_left(10.0);
    if l.user.is_empty() {
        return ui.text(&l.name, q, 13.5, 600, ui.c.text);
    }
    ui.text(&l.name, rect(q.x, r.cy() - 19.0, q.w, 20.0), 13.5, 600, ui.c.text);
    ui.text(&l.user, rect(q.x, r.cy() + 1.0, q.w, 18.0), 12.0, 400, ui.c.dim);
}
