//! Doing what was asked for.
use crate::app::{App, Tick, ADJUST};
use crate::jobs;
use crate::overlay::{grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, voice, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        if !matches!(a, Act::Record(_)) {
            self.record(None);
        }
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        // Whatever is done next, the way there is no longer of interest.
        if self.st.sought.take().is_some() {
            self.dirty |= topic::VIEW;
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(p) != Some(i))) {
                    self.give_way();
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = matches!(w, What::Widget(smooth_core::config::Island::Apps) | What::Folder(_)).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),
            Act::Settings => self.settings(Some(at.monitor)),
            Act::Tuck => self.tuck(),
            Act::Own if self.stays() => self.tuck(),
            Act::Own => self.settings(Some(at.monitor)),
            Act::OwnClose => {
                if self.stays() {
                    self.close(true);
                }
                self.forget_settings();
            }

            Act::App(id) => self.app(&id),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| {
                    c.bar.pins = Some(v);
                    c.bar.ungroup(&id);
                });
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id.clone());
                }
                self.set(|c| {
                    c.bar.start_pins = Some(v);
                    c.bar.start_ungroup(&id);
                });
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::Unfold(id) => self.set(|c| c.bar.ungroup(&id)),
            Act::Folder(id) => {
                let on_bar = matches!(at.slot, Slot::Bar(_));
                if on_bar && self.st.unfolded.as_ref() == Some(&id) && self.st.cfg.bar.unfold {
                    self.st.unfolded = None;
                    self.dirty |= topic::APPS | topic::VIEW;
                } else if on_bar && self.unfold(&id, at.monitor) {
                    self.close(true);
                } else {
                    self.act(Act::Toggle(What::Folder(id)), at);
                }
            }
            Act::Pick(id) => {
                let apps = self.st.folder(&id).map_or_else(|| vec![id.clone()], |f| f.apps.clone());
                self.open(What::Folder(id), Some(at.monitor), None);
                self.st.picks = Some(apps);
            }
            Act::Picked(id) => {
                if let Some(p) = &mut self.st.picks {
                    match p.iter().position(|a| *a == id) {
                        Some(i) => _ = p.remove(i),
                        None => p.push(id),
                    }
                    self.dirty |= topic::VIEW;
                }
            }
            Act::PickDone => {
                let apps = self.st.picks.take().unwrap_or_default();
                let old = self.st.folder(&self.st.folder).map(|f| f.id.clone());
                self.fill_folder(old.as_deref(), apps);
                match self.st.folder_of(&self.st.folder).map(|f| f.id.clone()) {
                    // A new one still needs its name.
                    Some(id) if old.is_none() => self.act(Act::RenameFolder(id), at),
                    _ => self.dirty |= topic::VIEW,
                }
            }
            Act::Dissolve(id) => self.set(|c| c.bar.folders.retain(|f| f.id != id)),
            Act::RenameFolder(id) => {
                self.open(What::Folder(id), Some(at.monitor), None);
                self.set_field(Some(Field::Folder));
                if let Some(t) = self.st.drafts.get_mut(&Field::Folder) {
                    t.select_all();
                }
            }
            Act::ChooseIcon(id) => {
                self.make_room(true);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            Act::TakeOff(i) => {
                let Some((other, key)) = self.screens.iter().find(|s| s.m.id == at.monitor).map(|s| (s.ctx.other, s.m.key.clone())) else { return };
                self.set(|c| {
                    c.bar.change(&key, |b| {
                        b.islands_mut(other).retain(|x| *x != i);
                        if !b.has(i) {
                            b.afloat.remove(&i);
                            b.spots.remove(&i);
                        }
                    })
                });
            }
            Act::Piece(i) => {
                let (bar, other, _) = self.st.arranged();
                if !bar.islands(other).contains(&i) {
                    self.arrange(i, Some(usize::MAX));
                }
                self.st.pieces.chosen = Some(i);
                self.dirty |= topic::VIEW;
            }
            Act::Arrange(i, to) => self.arrange(i, to),
            Act::Adjust(on) => {
                self.st.adjusting = on;
                self.cancel(Tick::Adjust);
                if on {
                    self.after(Tick::Adjust, ADJUST);
                    self.say(tr("You can change the layout now"), tr("It locks again after two minutes without changes"));
                } else {
                    self.say(tr("The layout is locked"), "");
                }
            }
            Act::ArrangeUndo => {
                let (_, other, key) = self.st.arranged();
                let key = key.to_string();
                if let Some([was, _]) = self.st.pieces.undo.pop() {
                    self.set(|c| c.bar.change(&key, |b| *b.islands_mut(other) = was));
                }
                self.dirty |= topic::VIEW;
            }
            Act::Facet(f) => {
                self.st.facet = f;
                self.st.drafts.remove(&Field::Find);
                self.dirty |= topic::VIEW;
                // From another page.
                if self.panel() != Some(&What::Settings(Page::Look)) {
                    self.open(What::Settings(Page::Look), Some(at.monitor), None);
                }
            }
            Act::Restyle(back) => self.look_back(back),
            Act::ArrangeOther(other, screen) => {
                self.st.pieces = Pieces { other, screen, ..Default::default() };
                self.dirty |= topic::VIEW;
            }
            Act::Display(n) => {
                self.st.display = n;
                self.dirty |= topic::VIEW;
            }
            Act::Update | Act::Leave | Act::Autostart(_) | Act::CleanStart(_) | Act::ClaudeSetup if self.run.trial => {
                self.say(tr("Only trying"), tr("This would change your computer, so it waits until you start KJH Clean for good"));
            }
            Act::Try => {
                // It asks this copy to leave.
                if !crate::install::again(&["--try", "now"]) {
                    self.say(tr("That did not work"), "");
                }
            }
            Act::TryEnd(keep) => {
                if let Err(e) = if keep { crate::trial::keep(&self.st.cfg) } else { Ok(()) } {
                    self.say(tr("That did not work"), &e.to_string());
                } else {
                    // Opening the installer would install it, which nobody has asked for.
                    if !crate::install::opened_to_install() {
                        crate::install::again(&[]);
                    }
                    self.quit();
                }
            }
            Act::Update => self.update_now(),
            Act::CallBind => {
                // Time to go back to TeamSpeak, which only listens while it is asked to.
                let to = self.to.voice.clone();
                util::thread("bind", move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = to.send(voice::Cmd::Press);
                });
            }
            Act::CallMic(off) => {
                let _ = self.to.voice.send(voice::Cmd::Mic(off));
            }
            Act::CallSound(off) => {
                let _ = self.to.voice.send(voice::Cmd::Sound(off));
            }
            Act::Caller => {
                if let Some(id) = self.st.caller() {
                    self.show_app(id);
                }
            }
            Act::Player => {
                if let Some(id) = self.st.player() {
                    self.show_app(id);
                }
            }
            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::FocusFor(s) => self.timer(s, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Todos => {
                let open = self.is_open(&What::Home, at.monitor) && !self.soft && self.st.tab == Tab::Todo;
                self.st.tab = Tab::Todo;
                if open {
                    self.close(true)
                } else {
                    self.open(What::Home, Some(at.monitor), None)
                }
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                if let Some(n) = note.filter(|n| !n.aumid.is_empty()) {
                    self.app(&self.st.sender(&n));
                    self.give_way();
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotePress(id, i) => {
                if let Some(n) = self.told_note(id) {
                    if let Some(b) = n.offers.buttons.get(i).cloned() {
                        self.tell(n, b.press);
                    }
                }
            }
            Act::NoteReply(id) => {
                if let Some(n) = self.told_note(id) {
                    let open = n.offers.open.clone();
                    self.tell(n, open);
                }
            }
            Act::Notes => {
                let open = self.is_open(&What::Home, at.monitor) && !self.soft && self.st.tab == Tab::Notes;
                self.st.tab = Tab::Notes;
                if open {
                    self.close(true)
                } else {
                    self.open(What::Home, Some(at.monitor), None)
                }
            }
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::Typing => {
                smooth_platform::typing::next();
                self.after(Tick::Typing, 120);
            }
            Act::CopyConnected => jobs::connected(&self.link),
            Act::Lyrics if self.st.cfg.home.lyrics => {
                self.st.singing = Some(!crate::views::music::singing(&self.st));
                self.dirty |= topic::VIEW;
            }
            Act::Lyrics => {
                self.open(What::Settings(Page::Home), Some(at.monitor), None);
                self.st.sought = Some(tr("Lyrics"));
                self.reveal = true;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::AllApps => {
                self.st.all_apps ^= true;
                self.dirty |= topic::SEARCH;
            }
            Act::ArrangeBlocks => {
                self.st.arranging ^= true;
                self.st.all_apps = false;
                self.dirty |= topic::SEARCH;
            }
            Act::Block(b) => {
                use smooth_core::config::Block;
                let mut tiles = self.st.cfg.hub.tiles.clone();
                // Its block may be there but have nothing to show.
                let asleep = b == Block::Recent && !self.st.cfg.search.recent;
                if asleep {
                    tiles.retain(|t| t.block != b);
                    self.set(|c| c.search.recent = true);
                    crate::jobs::recent(&self.link);
                }
                smooth_core::hub::switch(&mut tiles, b);
                self.set_blocks(tiles);
                self.fill_blocks();
            }
            Act::BlocksUndo => {
                if let Some(v) = self.st.blocks.pop() {
                    self.set(|c| c.hub.tiles = v);
                    self.fill_blocks();
                }
            }
            Act::StartFolder(id) => self.start_folder(id),
            Act::RenameStartFolder(id) => {
                self.start_folder(Some(id));
                self.set_field(Some(Field::Folder));
                if let Some(t) = self.st.drafts.get_mut(&Field::Folder) {
                    t.select_all();
                }
            }
            Act::More => {
                self.st.more ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Peek => {
                self.st.peek ^= true;
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::MailOpen(address, letter) => {
                if self.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Mail(..))) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                let place = What::Widget(smooth_core::config::Island::Mail);
                if self.panel() != Some(&place) {
                    self.open(place, Some(at.monitor), None);
                }
                self.to.mail.leave();
                self.to.mail.read(&address, &letter);
                let this = Some((address.clone(), letter.id));
                let answer = if self.st.sending == this { Answering::OnItsWay } else { Answering::No };
                if self.st.reply_to != this {
                    self.st.drafts.remove(&Field::Reply);
                    self.st.reply_to = this;
                }
                self.st.reading = Some(crate::state::OpenMail { address, letter, page: None, answer });
                self.dirty |= topic::MAIL;
            }
            Act::MailBack => self.stop_reading(),
            Act::Safe(a) => self.safe_act(a),
            Act::MailRemove(address) => {
                self.stop_reading();
                self.to.mail.remove(&address);
                self.st.mail.retain(|m| m.0 != address);
                self.st.letters.retain(|m| m.0 != address);
                self.dirty |= topic::VIEW | topic::MAIL;
            }
            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            // What opens a program is up to it: one click for some, two for others.
            Act::TrayOpen(k) => {
                if let Some(i) = self.st.tray_at(k) {
                    self.tray_icon(i, at, tray::Click::Left);
                    self.tray_icon(i, at, tray::Click::Double);
                }
            }
            Act::TrayMore(k) => {
                if let Some(i) = self.st.tray_at(k) {
                    self.tray_icon(i, at, tray::Click::Right);
                }
            }
            Act::TrayHide(file, on) => {
                self.set(|c| {
                    c.bar.hidden_tray.retain(|f| *f != file);
                    if on {
                        c.bar.hidden_tray.push(file);
                    }
                });
                self.dirty |= topic::TRAY;
            }
            Act::TrayHidden => {
                self.st.tray_open ^= true;
                self.dirty |= topic::TRAY;
            }

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                // What was asked for in the settings must not come up behind them.
                if at.slot == Slot::Sheet {
                    self.make_room(false);
                } else {
                    self.give_way();
                }
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    if !self.stays() {
                        self.close(true);
                    }
                    let t = if self.st.presenting() { "" } else { &t };
                    self.say(tr("Copied"), t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Wear(s) => self.set(|c| s.wear(&mut c.look)),
            Act::OpenTheme => {
                self.make_room(true);
                jobs::open_theme(&self.link);
            }
            Act::KeepTheme(n) => {
                if let Some(s) = self.st.cfg.themes.get(n).cloned() {
                    self.make_room(true);
                    jobs::keep_theme(&self.link, s);
                }
            }
            Act::DropTheme(n) => self.set(|c| {
                if n < c.themes.len() {
                    c.themes.remove(n);
                }
            }),
            // A second click changes one's mind.
            Act::Record(s) => self.record(Some(s).filter(|s| self.st.recording.is_none_or(|r| r.0 != *s))),
            Act::Leave => {
                self.make_room(false);
                if let Err(e) = crate::install::ask_to_leave() {
                    self.say(tr("That did not work"), &e.message());
                }
            }
            Act::Autostart(on) | Act::CleanStart(on) => {
                let clean = matches!(a, Act::CleanStart(_));
                // Without the start there is nothing to be clean, but without the clean one there still is the start.
                let done = if clean && !on || clean && self.st.autostart { Ok(()) } else { crate::install::set_autostart(on) };
                let done = done.and_then(|()| if clean || !on { crate::install::at_once(clean && on) } else { Ok(()) });
                match done {
                    Ok(()) if clean || !on => self.set(|c| c.general.clean_start = clean && on),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), &e.message()),
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run(&util::windows_file("explorer.exe"), "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str) -> Vec<isize> {
        self.st.tasks.iter().find(|t| t.id == id).map(|t| t.windows.clone()).unwrap_or_default()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str) {
        let w = self.windows_of(id);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.give_way();
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.give_way();
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.give_way();
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// Always to the front: unlike on the bar, a second click does not mean "away with it".
    fn show_app(&mut self, id: String) {
        match self.windows_of(&id).first().copied() {
            Some(h) => {
                self.give_way();
                wins::activate(h);
            }
            None => self.launch(id, false),
        }
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.give_way();
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn told_note(&self, id: u32) -> Option<notify::Note> {
        self.st.toast.as_ref().map(|t| &t.note).filter(|n| n.id == id).cloned()
    }
    /// Hand a click over to the program the notification is from. If it cannot be told, it is at least opened.
    fn tell(&mut self, n: notify::Note, p: smooth_core::toast::Press) {
        let app = self.st.sender(&n);
        self.dismiss(n.id);
        self.give_way();
        util::thread("press", move || {
            if !notify::press(&n, &p) {
                apps::launch(&app, false);
            }
        });
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            tray::click(t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        if matches!(f, Field::SafeKey | Field::SafeOld | Field::SafeAgain | Field::SafeName | Field::SafeUser | Field::SafePassword | Field::SafeFind) {
            return self.safe_submit(f);
        }
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Find => {}
            Field::SafeKey | Field::SafeOld | Field::SafeAgain | Field::SafeName | Field::SafeUser | Field::SafePassword | Field::SafeFind => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::MailAddress => self.set_field(Some(Field::MailPassword)),
            Field::MailPassword => {
                let address = self.st.draft(Field::MailAddress).trim().to_string();
                if smooth_core::mail::server(&address).is_none() {
                    return self.say(tr("Only Gmail addresses work for now"), "");
                }
                let Some(password) = smooth_core::mail::app_password(&text) else {
                    // It stays, so that it can be looked at and put right.
                    return self.say(tr("That is not an app password"), tr("It has 16 letters. The password of your account is not accepted here"));
                };
                clear(self);
                self.st.peek = false;
                self.st.drafts.remove(&Field::MailAddress);
                self.set_field(None);
                self.st.mail.retain(|m| !m.0.eq_ignore_ascii_case(&address));
                self.st.letters.retain(|m| !m.0.eq_ignore_ascii_case(&address));
                self.to.mail.add(&address, password);
                // Who connects an account wants to see it.
                if !self.st.has(smooth_core::config::Island::Mail) {
                    let main = self.st.main_screen();
                    self.set(|c| c.bar.change(&main, |b| b.order.push(smooth_core::config::Island::Mail)));
                }
                self.dirty |= topic::VIEW | topic::MAIL;
            }
            Field::Reply => {
                if text.is_empty() || self.st.sending.is_some() {
                    return;
                }
                let Some(r) = self.st.reading.as_mut() else { return };
                let Some((to, about)) = r.page.iter().flatten().find_map(|p| Some((p.reply.clone()?, p.id.clone()))) else { return };
                r.answer = Answering::OnItsWay;
                let a = smooth_core::smtp::Answer { to, subject: r.letter.subject.clone(), text, about };
                self.st.sending = Some((r.address.clone(), r.letter.id));
                self.to.mail.answer(&r.address, r.letter.id, a);
                self.set_field(None);
                self.dirty |= topic::MAIL;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Theme => {
                let s = smooth_core::themes::Skin::of(&self.st.cfg.look, &text);
                if !s.name.is_empty() && self.add_theme(s) {
                    clear(self);
                    self.set_field(None);
                }
            }
            // In Start one can go on typing to search.
            Field::Folder if self.panel() == Some(&What::Start) => self.set_field(Some(Field::Search)),
            Field::Name | Field::Folder | Field::Font | Field::Github => self.set_field(None),
        }
    }
    /// Show the apps of a folder on the bar, if there is room for all of them without another island having to go.
    pub fn unfold(&mut self, id: &str, monitor: isize) -> bool {
        if !self.st.cfg.bar.unfold {
            return false;
        }
        let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) else { return false };
        let was = self.st.unfolded.take();
        let before = self.screens[n].fits(&self.st).0;
        self.st.unfolded = Some(id.into());
        let fits = self.screens[n].fits(&self.st) == (before, true);
        if !fits {
            self.st.unfolded = was;
        }
        self.dirty |= topic::APPS | topic::VIEW;
        fits
    }
    /// These apps are in that folder from now on, or in a new one.
    fn fill_folder(&mut self, id: Option<&str>, apps: Vec<String>) {
        if apps.len() < 2 {
            return;
        }
        let mut pins = self.st.pins().to_vec();
        // What is in a folder stays there, open or not.
        pins.extend(apps.iter().filter(|a| !self.st.pins().contains(a)).cloned());
        self.set(|c| {
            c.bar.pins = Some(pins);
            match c.bar.folders.iter_mut().find(|f| Some(f.id.as_str()) == id) {
                Some(f) => f.apps = apps,
                None => apps[1..].iter().for_each(|a| c.bar.group(a, &apps[0], tr("Folder"))),
            }
        });
        let entries = self.st.entries();
        self.st.order = smooth_core::tasks::reorder(&self.st.order, &entries, 0, 0);
        self.windows();
    }
    /// The blocks of Start from now on. One can go back.
    pub fn set_blocks(&mut self, tiles: Vec<smooth_core::config::Tile>) {
        if tiles == self.st.cfg.hub.tiles {
            return;
        }
        self.st.blocks.push(self.st.cfg.hub.tiles.clone());
        if self.st.blocks.len() > 50 {
            self.st.blocks.remove(0);
        }
        self.set(|c| c.hub.tiles = tiles);
    }
    /// Show what is in a folder of Start, or all pins again.
    pub fn start_folder(&mut self, id: Option<String>) {
        // Its name is written down before another folder takes the field.
        if self.st.field == Some(Field::Folder) {
            self.set_field(Some(Field::Search));
        }
        if let Some(id) = &id {
            let name = self.st.cfg.bar.start_folders.iter().find(|f| f.id == *id).map_or(String::new(), |f| f.name.clone());
            self.st.drafts.insert(Field::Folder, TextBox::new(&name));
            self.st.folder.clone_from(id);
        }
        self.st.start_folder = id;
        self.dirty |= topic::SEARCH | topic::EDIT;
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Folder if !t.is_empty() => {
                let id = self.st.folder.clone();
                self.set(|c| c.bar.folders.iter_mut().chain(&mut c.bar.start_folders).filter(|f| f.id == id).for_each(|f| f.name.clone_from(&t)))
            }
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.tip = None;
        self.dirty |= topic::VIEW;
        let Some((c, _, _, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
