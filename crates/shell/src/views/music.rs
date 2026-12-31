//! The song by itself: a large cover, where it is, its buttons and the volume.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::media::{Cmd, Repeat};

const W: f32 = 340.0;
const PAD: f32 = 24.0;
/// From the title down to the last buttons.
const WORDS: f32 = 238.0;
/// How large all the words together are.
const SONG: f32 = 18.0;

/// All the words are there, where the cover would be.
pub fn singing(st: &State) -> bool {
    st.cfg.home.lyrics && st.singing.unwrap_or(st.lyrics.is_some())
}
/// The lines of the song below each other, and how tall they are together.
fn lines<'s>(ui: &Ui, st: &'s State, w: f32) -> (Vec<(Rect, &'s str)>, f32) {
    let mut y = 0.0;
    let all = st.lyrics.iter().flat_map(|l| &l.lines).map(|(_, line)| {
        let h = if line.trim().is_empty() { 0.0 } else { ui.p.height(line, SONG, 600, w).ceil() + 14.0 };
        let r = rect(0.0, y, w, h);
        y += h;
        (r, line.as_str())
    });
    let all = all.collect();
    (all, y)
}
pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let now = st.sung();
    for (i, (r, line)) in lines(ui, st, ui.p.area().w).0.into_iter().enumerate() {
        let style = TextStyle { wrap: true, ..Ui::style(SONG, 600, Color::WHITE.alpha(if i == now { 1.0 } else { 0.42 }), Align::Left) };
        ui.p.text(line, rect(r.x, r.y + 7.0, r.w, r.h), style);
        // Nothing is sung between two verses, so there it stays with the last one.
        if i <= now && r.h > 0.0 {
            ui.out.follow = Some((r.y, r.h));
        }
    }
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    (W, (W - 14.0 + WORDS).min(ctx.h - 24.0))
}

/// Dark in the colour of the cover, whatever the theme: white words have to stand on it.
fn ground(st: &State) -> Color {
    let (h, s, _) = super::bar::music_color(st).hsl();
    Color::from_hsl(h, s.min(0.5), 0.11)
}

/// Lines of text with a note at their end: the words of the song.
fn words_icon(ui: &Ui, r: Rect, col: Color) {
    let r = r.center(17.0, 14.0);
    for (i, w) in [17.0, 9.0, 7.0].into_iter().enumerate() {
        ui.p.fill(rect(r.x, r.y + 0.5 + i as f32 * 5.0, w, 1.5), 0.75, col);
    }
    ui.p.icon(g::NOTE, rect(r.right() - 9.0, r.bottom() - 9.5, 10.0, 10.0), 10.0, col);
}

/// A thin line that can be pulled.
fn line(ui: &mut Ui, r: Rect, v: f32, label: &str, slide: Option<Slide>) {
    let v = v.clamp(0.0, 1.0);
    let bar = r.center(r.w, 5.0);
    ui.p.fill(bar, 2.5, Color::WHITE.alpha(0.22));
    if v > 0.0 {
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), 5.0), 2.5, Color::WHITE.alpha(0.92));
    }
    if let Some(slide) = slide {
        let s = ui.spot(r, label, 0.0, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let Some(t) = &st.track else { return };
    let all = ui.p.area();
    let q = super::radius(st, &What::Music, all);
    let base = ground(st);
    ui.c = Palette::new(true, super::bar::music_color(st), 1.0);
    let c = ui.c;

    // The cover runs to the edges and melts into the ground below.
    let words = all.h - WORDS;
    if let Some(k) = st.cover.as_ref().filter(|_| st.cfg.home.backdrop) {
        // All of it can be seen, but the words still have to stand out from the brightest cover.
        if st.cfg.home.drift && st.look.animations && !st.cfg.look.light {
            ui.out.drift = Some((k.1.clone(), q));
        } else {
            ui.p.fill(all, q, base);
            ui.p.image(&k.1, all, q, 1.0);
        }
        let veil = [(0.0, 0.18), (0.35, 0.3), (0.62, 0.68), (1.0, 0.84)].map(|(at, a)| (at, base.alpha(a)));
        ui.p.fill_gradient(all, q, &veil, false);
    } else {
        ui.p.fill(all, q, base);
        let top = rect(0.0, 0.0, all.w, all.w.min(all.h));
        match &st.cover {
            Some(k) => ui.p.image(&k.1, top, q, 1.0),
            None => {
                let tint = super::bar::music_color(st);
                ui.p.fill_gradient(top, q, &[(0.0, base.mix(tint, 0.55)), (1.0, base)], false);
                let free = rect(0.0, 0.0, all.w, all.h - WORDS);
                ui.picture(&IconRef::App(t.app.clone()), free.center(96.0, 96.0));
            }
        }
        // All of it is gone before its lower corners begin to round.
        let end = (words + 14.0).min(top.bottom() - q);
        let from = (words - 180.0).max(0.0);
        let fade = rect(0.0, from, all.w, (end - from).max(1.0));
        let melt = [(0.0, 0.0), (0.25, 0.1), (0.5, 0.42), (0.75, 0.82), (1.0, 1.0)].map(|(at, a)| (at, base.alpha(a)));
        ui.p.fill_gradient(fade, 0.0, &melt, false);
        // What is left of the cover under the words.
        ui.p.fill(rect(0.0, fade.bottom() - 0.5, all.w, all.h - fade.bottom() + 0.5 - q), 0.0, base);
    }

    let name = st.player().map(|id| st.app_name(&id)).unwrap_or_default();
    if singing(st) {
        ui.p.fill(all, q, base);
        // The button for another player has its corner.
        let top = if t.sources > 1 { 48.0 } else { 14.0 };
        let r = rect(PAD, top, all.w - PAD * 2.0, words - top - 10.0);
        if st.lyrics.is_some() {
            let high = lines(ui, st, r.w).1;
            ui.out.body = Some((r, high));
        } else {
            let style = TextStyle { wrap: true, ..Ui::style(14.0, 400, Color::WHITE.alpha(0.72), Align::Center) };
            ui.p.text(tr("No synced words for this song"), rect(r.x, r.cy() - 20.0, r.w, 60.0), style);
        }
    } else if !name.is_empty() {
        let s = ui.spot(rect(0.0, 0.0, all.w, words), &tr("Open {}").replace("{}", &name), q, Act::Player);
        s.glow = None;
    }
    if t.sources > 1 {
        let r = rect(all.w - 44.0, 12.0, 32.0, 32.0);
        ui.p.circle(r.cx(), r.cy(), 16.0, Color::BLACK.alpha(0.45));
        ui.p.icon(g::CAST, r, 13.0, Color::WHITE);
        ui.spot(r, tr("Another player"), 16.0, Act::Media(Cmd::Other));
    }

    let mut a = rect(PAD, words, all.w - PAD * 2.0, all.h - words);
    ui.text(&t.title, a.cut_top(28.0), 20.0, 600, Color::WHITE);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, a.cut_top(20.0), 13.5, 400, Color::WHITE.alpha(0.72));
    a.cut_top(8.0);
    let (bar, times) = (a.cut_top(18.0), a.cut_top(16.0));
    if t.duration > 0.0 {
        let now = t.now();
        line(ui, bar, (now / t.duration) as f32, tr("Position"), t.can_seek.then_some(Slide::Seek));
        let faint = Color::WHITE.alpha(0.62);
        // Both change in the same second.
        let (past, end) = (now as i64, t.duration as i64);
        ui.text(&countdown(past), times, 11.5, 400, faint);
        ui.right(&format!("-{}", countdown((end - past).max(0))), times, 11.5, 400, faint);
    }
    a.cut_top(4.0);
    let keys = a.cut_top(48.0);
    let mut key = |x: f32, glyph, big: f32, label: &str, cmd| {
        let r = rect(keys.cx() + x - 23.0, keys.y + 1.0, 46.0, 46.0);
        ui.p.icon(glyph, r, big, Color::WHITE);
        ui.spot(r, label, 23.0, Act::Media(cmd));
    };
    if t.can_prev {
        key(-82.0, g::PREV, 22.0, tr("Previous"), Cmd::Prev);
    }
    key(0.0, if t.playing { g::PAUSE } else { g::PLAY }, 30.0, if t.playing { tr("Pause") } else { tr("Play") }, Cmd::Toggle);
    if t.can_next {
        key(82.0, g::NEXT, 22.0, tr("Next"), Cmd::Next);
    }
    a.cut_top(6.0);

    let mut sound = a.cut_top(28.0);
    let r = sound.cut_left(28.0);
    sound.cut_left(8.0);
    let sound = sound.center(sound.w, 18.0);
    // Only the player gets louder or quieter; the rest of the PC stays as it is.
    if let Some(s) = st.player_sound().filter(|_| !(st.inner_sought && st.on_spotify())) {
        // Spotify's own slider when it is known, so that both show the same.
        let (volume, slide, sure) = match st.player_inner() {
            Some(v) => (v.value, Slide::Inner(s.exe.clone()), v.sure),
            None => (s.volume, Slide::App(s.exe.clone()), true),
        };
        ui.p.icon(super::bar::loud_glyph(volume, s.muted), r, 15.0, Color::WHITE.alpha(0.8));
        let label = format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") });
        ui.spot(r, label.trim_end(), 14.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        line(ui, sound, if s.muted { 0.0 } else { volume }, tr("Volume"), Some(slide));
        if !sure {
            // Paler until Spotify shows the same.
            ui.p.fill(sound.center(sound.w, 5.0), 2.5, base.alpha(0.4));
            if let Some(s) = ui.out.spots.last_mut() {
                s.tip = Some(tr("Sent to Spotify, which has not shown it yet").into());
            }
        }
    } else {
        ui.p.icon(g::VOLUME[0], r, 15.0, Color::WHITE.alpha(0.3));
        line(ui, sound, 0.0, "", None);
    }
    a.cut_top(8.0);

    // Only what this player can do.
    let mut more = vec![];
    if let Some(on) = t.shuffle {
        more.push((g::SHUFFLE, tr("Shuffle"), Some(on), Act::Media(Cmd::Shuffle(!on))));
    }
    // Words come from the internet, so switching them on happens where that is explained.
    more.push((g::NOTE, tr("Lyrics"), Some(singing(st)), Act::Lyrics));
    more.push((g::HEADPHONES, tr("Sound output"), None, Act::Open(What::Quick(Quick::Sound))));
    if let Some(r) = t.repeat {
        let (glyph, label, next) = match r {
            Repeat::Off => (g::REPEAT, tr("Repeat"), Repeat::All),
            Repeat::All => (g::REPEAT, tr("Repeat"), Repeat::One),
            Repeat::One => (g::REPEAT_ONE, tr("Repeat this song"), Repeat::Off),
        };
        more.push((glyph, label, Some(r != Repeat::Off), Act::Media(Cmd::Repeat(next))));
    }
    for ((glyph, label, on, act), r) in more.iter().zip(a.cut_top(34.0).columns(more.len(), 0.0)) {
        let r = r.center(34.0, 34.0);
        let lit = *on == Some(true);
        let col = if lit { c.accent } else { Color::WHITE.alpha(0.72) };
        if *glyph == g::NOTE {
            words_icon(ui, r, col);
        } else {
            ui.p.icon(*glyph, r, 16.0, col);
        }
        if lit {
            ui.p.circle(r.cx(), r.bottom() - 2.0, 1.8, c.accent);
        }
        let s = ui.spot(r, label, 17.0, act.clone());
        s.tip = Some((*label).to_string());
        if let Some(on) = on {
            s.role = Role::Toggle(*on);
        }
    }
}
