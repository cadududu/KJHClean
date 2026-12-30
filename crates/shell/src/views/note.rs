//! A notification of its own by the clock: it comes up, says how long it stays, and goes.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

/// A large notification: who, what, the time it has left, and what can be done about it.
struct Card {
    w: f32,
    h: f32,
    /// How high the text is.
    body: f32,
    buttons: Vec<(String, Act)>,
}
impl Card {
    const PAD: f32 = 16.0;
    const FACE: f32 = 52.0;
    const GAP: f32 = 14.0;
    const DIAL: f32 = 34.0;
    const BUTTON: f32 = 34.0;
    fn of(st: &State, sh: &Shared, t: &Toast) -> Card {
        let n = &t.note;
        let buttons = Self::buttons(st, t);
        let wide = |s: &str, size, weight| sh.measure(s, size, weight, None).0;
        let words = wide(&n.title, 15.0, 600).max(wide(&n.app, 12.0, 400)).max(wide(&n.body, 13.0, 400)).clamp(170.0, 290.0).ceil() + 2.0;
        // Buttons of the same width, with room for their words.
        let most = buttons.iter().map(|b| wide(&b.0, 13.0, 600) + 28.0).fold(0.0, f32::max).min(190.0);
        let row = most * buttons.len() as f32 + 8.0 * buttons.len().saturating_sub(1) as f32;
        let words = words.max(row - Self::GAP - Self::DIAL);
        // Two lines, no more.
        let two = sh.measure("A\nA", 13.0, 400, Some(words)).1;
        let body = if n.body.is_empty() { 0.0 } else { sh.measure(&n.body, 13.0, 400, Some(words)).1.min(two).ceil() };
        let text = 16.0 + if n.title.is_empty() { 0.0 } else { 21.0 } + body;
        let h = Self::PAD * 2.0 + text.max(Self::FACE) + if buttons.is_empty() { 0.0 } else { Self::BUTTON + 12.0 };
        Card { w: Self::PAD * 2.0 + Self::FACE + Self::GAP * 2.0 + words + Self::DIAL, h: h.ceil(), body, buttons }
    }
    /// The answer first, then what the program itself offers, as far as somebody can be told about it.
    fn buttons(st: &State, t: &Toast) -> Vec<(String, Act)> {
        let n = &t.note;
        if let To::Mail(who, letter) = &t.to {
            return vec![(tr("Open").into(), Act::MailOpen(who.clone(), letter.clone()))];
        }
        if n.aumid.is_empty() {
            return vec![];
        }
        if let To::Thread(id) = &t.to {
            return vec![(tr("Open").into(), Act::Agent(id.clone()))];
        }
        let mut v = vec![];
        if n.offers.reply {
            v.push((tr("Reply").to_string(), Act::NoteReply(n.id)));
        }
        let can = |p: &smooth_core::toast::Press| p.link || n.told.is_some();
        v.extend(n.offers.buttons.iter().enumerate().filter(|b| can(&b.1.press)).map(|(i, b)| (b.label.clone(), Act::NotePress(n.id, i))));
        if v.is_empty() && !st.sender(n).is_empty() {
            v.push((tr("Open").into(), Act::NoteOpen(n.id)));
        }
        v.truncate(2);
        v
    }
    fn draw(&self, ui: &mut Ui, r: Rect, t: &Toast) {
        let (n, c) = (&t.note, ui.c);
        // A click anywhere else leads to the program.
        let act = match &t.to {
            To::Sender => Act::NoteOpen(n.id),
            To::Thread(id) => Act::Agent(id.clone()),
            To::Mail(who, letter) => Act::MailOpen(who.clone(), letter.clone()),
        };
        ui.spot(r, &format!("{}: {}. {}", n.app, n.title, n.body), 0.0, act).glow = None;
        let mut a = r.inset(Self::PAD, Self::PAD);
        let face = rect(a.x, a.y, Self::FACE, Self::FACE);
        if matches!(t.to, To::Mail(..)) {
            ui.p.fill(face, Self::FACE * 0.26, c.track);
            ui.p.icon(g::MAIL, face, 22.0, c.accent);
        } else {
            super::bar::whose(ui, n, face);
        }
        a.cut_left(Self::FACE + Self::GAP);
        if !self.buttons.is_empty() {
            let row = a.cut_bottom(Self::BUTTON);
            for ((label, act), b) in self.buttons.iter().zip(row.columns(self.buttons.len(), 8.0)) {
                ui.button(b, None, label, Kind::Normal, act.clone());
            }
            a.cut_bottom(12.0);
        }
        let dial = a.cut_right(Self::DIAL).center(Self::DIAL, Self::DIAL);
        a.cut_right(Self::GAP);
        ui.p.ring(dial.cx(), dial.cy(), (dial.w - Countdown::LINE) / 2.0, Countdown::LINE, 0.0, c.track, c.track);
        ui.icon_button(dial, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        ui.out.dial = Some(Countdown { r: dial, until: t.until, whole: std::time::Duration::from_secs(ui.st.cfg.alerts.seconds as u64) });
        ui.text(&n.app, a.cut_top(16.0), 12.0, 400, c.dim);
        if !n.title.is_empty() {
            ui.text(&n.title, a.cut_top(21.0), 15.0, 600, c.text);
        }
        if self.body > 0.0 {
            ui.para(&n.body, rect(a.x, a.y, a.w, self.body), 13.0, c.text);
        }
    }
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    st.toast.as_ref().map_or((1.0, 1.0), |t| {
        let c = Card::of(st, sh, t);
        (c.w, c.h)
    })
}
pub fn draw(ui: &mut Ui) {
    let Some(t) = &ui.st.toast else { return };
    let a = ui.p.area();
    Card::of(ui.st, ui.p.shared(), t).draw(ui, a, t)
}

/// Between a notification and the number next to it.
pub const COUNT_GAP: f32 = 8.0;
pub fn count_size(st: &State, sh: &Shared) -> (f32, f32) {
    (12.0 + 24.0 + 9.0 + sh.measure(&st.stacked().to_string(), 14.0, 600, None).0.ceil() + 1.0 + 15.0, st.cfg.bar.thick)
}
/// The app and how many notifications there are from it.
pub fn count(ui: &mut Ui) {
    let Some(t) = &ui.st.toast else { return };
    let (n, mut a) = (ui.st.stacked().to_string(), ui.p.area());
    let q = super::radius(ui.st, &What::Count, a);
    ui.spot(a, tr("Notifications"), q, Act::Notes).detail = n.clone();
    a.cut_left(12.0);
    let app = IconRef::App(ui.st.sender(&t.note));
    ui.picture(&app, a.cut_left(24.0).center(24.0, 24.0));
    a.cut_left(9.0);
    ui.text(&n, a, 14.0, 600, ui.c.text);
}
