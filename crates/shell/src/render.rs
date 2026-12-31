//! Draws any view into a file, without touching the screen: `kjh-clean --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::glass::{shade, BREATH};
use smooth_compose::parts::Wave;
use smooth_compose::{Bitmap, Finish, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Corners, Dance, Detailed, Edge, Folder, Glass, Island, QuickLook, Style};
use smooth_core::date::Date;
use smooth_core::downloads::Download;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::gadgets::{self, Charge, Gadget};
use smooth_core::heat::Sensor;
use smooth_core::ics::Event;
use smooth_core::keys::{Combo, Shortcut, Trouble, ALT, CTRL};
use smooth_core::mail::Letter;
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [start=windows] [weather=full] [pill=400] [edge=left] [style=strip] [glass=liquid] [along=ends] [reflect] [focus=16] [corners=soft] [thick=56] [all]`.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        if let Some(s) = val("start") {
            st.cfg.bar.icons.insert(crate::views::bar::START.into(), s.into());
        }
        if let Some(l) = val("lang") {
            smooth_core::i18n::speak(Default::default(), l);
            gfx.shared.set_locale(smooth_core::i18n::locale());
        }
        st.cfg.look.light = has("lite");
        st.cfg.bar.edge = match val("edge") {
            Some("top") => Edge::Top,
            Some("left") => Edge::Left,
            Some("right") => Edge::Right,
            _ => Edge::Bottom,
        };
        st.cfg.bar.style = match val("style") {
            Some("strip") => Style::Strip,
            Some("bare") => Style::Bare,
            Some("classic") => Style::Classic,
            Some("line") => Style::Line,
            _ => Style::Islands,
        };
        st.cfg.look.glass = match val("glass") {
            Some("flat") => Glass::Flat,
            Some("clear") => Glass::Clear,
            Some("liquid") => Glass::Liquid,
            _ => Glass::Live,
        };
        st.cfg.bar.reflect = has("reflect");
        st.cfg.look.corners = match val("corners") {
            Some("soft") => Corners::Soft,
            Some("sharp") => Corners::Sharp,
            _ => Corners::Round,
        };
        if let Some(t) = val("thick").and_then(|t| t.parse().ok()) {
            st.cfg.bar.thick = t;
        }
        // One of the themes that come with the program, by its place in the list.
        if let Some(s) = val("theme").and_then(|n| smooth_core::themes::ready().into_iter().nth(n.parse().ok()?)) {
            s.wear(&mut st.cfg.look);
            let accent = Color::parse(&s.accent).unwrap_or(st.accent);
            st.pal = Palette::new(s.theme != smooth_core::config::Theme::Light, accent, s.tint).over(Color::parse(&s.ground));
        }
        if has("all") {
            st.cfg.bar.order = Island::ALL.to_vec();
        }
        st.cfg.general.seconds = args.iter().any(|a| a == "seconds");
        if let Some(d) = val("weather") {
            st.cfg.bar.order.insert(0, Island::Weather);
            st.cfg.weather.detail = match d {
                "full" => Detailed::Full,
                "own" => Detailed::Own,
                _ => Detailed::Simple,
            };
        }
        if let Some(w) = val("pill").and_then(|w| w.parse().ok()) {
            st.cfg.bar.pill_width = w;
        }
        // So many minutes of 25 are over.
        if let Some(m) = val("focus").and_then(|m| m.parse::<u64>().ok()) {
            st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1500 - (m * 60).min(1500)), paused: None, focus: true });
        }
        match val("along") {
            Some("dock") => st.cfg.bar.along = smooth_core::config::Along::Dock,
            Some("left") => st.cfg.bar.along = smooth_core::config::Along::Left,
            _ => {}
        }
        if has("two") {
            let m = |n: i32, w, h| smooth_platform::util::Monitor { id: n as isize, name: String::new(), key: format!("s{n}"), x: 0, y: 0, w, h, scale: 1.0, primary: n == 0 };
            st.displays = vec![m(0, 2560, 1440), m(1, 1920, 1080)];
            st.display = 1;
            st.cfg.bar.own("s1", has("own"));
            if has("own") {
                st.cfg.bar.move_to("s1", Edge::Left);
                st.cfg.bar.own_row("s1", true, true);
                st.cfg.bar.change("s1", |b| b.order.retain(|i| *i != smooth_core::config::Island::Apps));
                st.each_bar();
                (st.pieces.other, st.pieces.screen) = (true, "s1".into());
            }
        }
        st.cfg.bar.locked = has("locked");
        if let Some(m) = val("air").and_then(|m| m.parse::<f32>().ok()) {
            st.cfg.bar.air = m;
        }
        if let Some(m) = val("mark").and_then(|m| m.parse::<usize>().ok()) {
            st.cfg.bar.mark = smooth_core::config::Mark::ALL[m];
        }
        match val("picture") {
            Some("small") => st.cfg.bar.picture = smooth_core::config::Size::Small,
            Some("large") => st.cfg.bar.picture = smooth_core::config::Size::Large,
            _ => {}
        }
        if has("chosen") {
            st.cfg.bar.order.push(Island::Timer);
            st.pieces.chosen = Some(Island::Timer);
        }
        if has("hides") {
            st.cfg.bar.hide = smooth_core::config::Hide::Always;
        }
        if has("controls") {
            st.controls = true;
            (st.code, st.timer) = (None, None);
        }
        if let Some(n) = val("small").and_then(|v| v.parse().ok()) {
            st.cfg.bar.small = Island::ALL.iter().map(|i| (*i, n)).collect();
        }
        st.facet = match val("facet") {
            Some("colours") => Facet::Colours,
            Some("shape") => Facet::Shape,
            Some("motion") => Facet::Motion,
            _ => Facet::Themes,
        };
        st.cfg.home.quick = match val("quick") {
            Some("before") => QuickLook::Before,
            Some("blocks") => QuickLook::Blocks,
            Some("shapes") => QuickLook::Shapes,
            _ => QuickLook::Lines,
        };
        if has("nameless") {
            st.cfg.general.name.clear();
        }
        st.trial = has("trial");
        st.more = has("more");
        if has("mail") {
            st.mail = vec![("ana@gmail.com".into(), os::mail::State::Connected)];
            st.letters = vec![("ana@gmail.com".into(), letters())];
            if has("read") {
                let letter = st.letters[0].1[0].clone();
                st.reading = Some(crate::state::OpenMail {
                    address: "ana@gmail.com".into(),
                    letter,
                    page: (!has("opening")).then(|| Some(page())),
                    answer: if has("failed") { Answering::Failed(smooth_core::smtp::Failed::Unsent) } else { Answering::No },
                });
                if has("failed") {
                    st.drafts.insert(Field::Reply, TextBox::new("Que ótimo! Levo a sobremesa no domingo."));
                }
            }
        }
        if let Some(what) = val("safe") {
            st.cfg.bar.order.push(Island::Safe);
            st.safe.exists = what != "new";
            if !matches!(what, "new" | "locked") {
                let mut s = smooth_core::safe::Safe::default();
                for (name, user) in [("Banco do Bairro", "ana.lima"), ("Loja de livros", "ana@example.com"), ("Roteador", ""), ("Streaming", "ana@example.com"), ("Biblioteca", "ana.lima")] {
                    s.add(name, user, smooth_core::safe::Secret::new("girassol-Trilha-42".into()));
                }
                st.safe.open = Some(if what == "empty" { Default::default() } else { s });
            }
            st.safe.page = match what {
                "form" => SafePage::New,
                "care" => SafePage::Care,
                "one" => SafePage::One(1),
                "edit" => SafePage::Edit(1),
                "sure" => SafePage::Sure(1),
                _ => SafePage::List,
            };
            st.peek = has("peek");
            if let Some(q) = val("find") {
                st.drafts.insert(Field::SafeFind, TextBox::new(q));
            }
            if what == "edit" {
                for (f, t) in [(Field::SafeName, "Banco do Bairro"), (Field::SafeUser, "ana.lima"), (Field::SafePassword, "h7K&Rm4x@QdW9p-Tz3nB")] {
                    st.drafts.insert(f, TextBox::new(t));
                }
            }
            if has("wrong") {
                st.safe.trouble = Some(smooth_core::i18n::tr("This password does not open the safe"));
                st.drafts.insert(Field::SafeKey, TextBox::new("uma frase longa"));
            }
        }
        st.cfg.alerts.presenting = has("present");
        st.cfg.home.dance = match val("dance") {
            Some("thin") => Dance::Thin,
            Some("curve") => Dance::Curve,
            Some("dots") => Dance::Dots,
            _ => Dance::Bars,
        };
        let name = args.first().map_or("bar", |s| s.as_str());
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

/// The first message in it.
fn page() -> smooth_core::mail::Page {
    let raw = "From: <leo@example.com>\nContent-Type: multipart/mixed; boundary=b\n\n--b\n\nOi, Ana!\n\nSeparei as fotos da viagem de domingo. Ficaram ótimas, principalmente as da trilha e as do pôr do sol na praia. As que têm todo mundo junto estão no arquivo que vai com esta mensagem.\n\nSe quiser as originais, elas estão aqui:\nhttps://fotos.example/viagem/domingo/abc123def456ghi789jkl012mno345pqr678\n\nNo próximo fim de semana a gente combina o almoço. A Marina disse que consegue levar a sobremesa, e o Pedro fica com as bebidas. Falta só escolher o lugar: pode ser aqui em casa, se não chover, ou no parque.\n\nUm abraço,\nLéo\n--b\nContent-Type: application/zip; name=\"fotos-da-trilha.zip\"\n\n--b\nContent-Type: application/pdf; name=\"roteiro do próximo passeio.pdf\"\n\n--b--";
    smooth_core::mail::Page::new(raw.as_bytes())
}
/// An inbox that nobody has.
fn letters() -> Vec<Letter> {
    let all = [
        ("Léo Martins", "Fotos da viagem de domingo", 6, false),
        ("Biblioteca Central", "Seu livro está pronto para retirada", 48, false),
        ("Marina Alves", "Re: almoço na sexta?", 190, true),
        ("Loja do Bairro", "Seu pedido saiu para entrega e chega ainda hoje, até as 18 horas, no endereço que você escolheu", 1600, false),
        ("Escola de Música", "Horários de janeiro", 3100, true),
        ("Pedro", "", 4700, true),
        ("Clube de Corrida", "Treino de sábado mudou de lugar", 6000, true),
        ("Ana Souza", "Receita do bolo", 9000, true),
        ("Condomínio", "Aviso: limpeza da caixa d'água", 12000, true),
    ];
    all.into_iter().zip(1..).map(|((from, subject, ago, seen), id)| Letter { id, thread: 1, from: from.into(), subject: subject.into(), at: os::util::now() - ago * 60, seen }).collect()
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        // The lines of a song: the usual two, one too long for its place, and the last one.
        "bar-lyrics" | "bar-words" | "bar-words-long" | "bar-words-last" | "settings-words" | "settings-sought" => {
            (st.code, st.timer) = (None, None);
            (st.cfg.home.lyrics, st.cfg.home.words) = (true, name != "bar-lyrics");
            let now = if name == "bar-words-long" { "Um verso bem mais comprido, que não cabe em uma linha só, ocupa o lugar das duas e fica menor" } else { "O verso que está sendo cantado" };
            let mut lines = vec![(80.0, now.to_string())];
            if name != "bar-words-last" {
                lines.push((120.0, "E aqui embaixo vem o próximo".into()));
            }
            st.lyrics = Some(smooth_core::lyrics::Lyrics { lines });
            if name == "settings-sought" {
                (st.cfg.home.lyrics, st.sought) = (false, Some(smooth_core::i18n::tr("Lyrics")));
            }
            return Some(if name.starts_with("settings") { vec![What::Settings(Page::Home)] } else { vec![] });
        }
        // The picture at the top of the README: several panels over the bar.
        "cover" => {
            st.code = None;
            // There is no picture for this one here.
            st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            return Some(vec![What::Quick(Quick::Main), What::Start, What::Folder("folder:1".into()), What::Weather]);
        }
        "bar-more" => {
            use Island::*;
            st.cfg.bar.order = vec![Temperature, Devices, Volume, Battery, Clocks, Downloads, Status, Pill, Apps, Tray, Agenda, Todo, Timer];
            st.code = None;
            // There is no picture for this one here.
            st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            trayed(st, 4);
            return Some(vec![]);
        }
        "bar-mail" => {
            use Island::*;
            st.cfg.bar.order = vec![Mail, Volume, Pill, Apps, Status];
            st.code = None;
            return Some(vec![]);
        }
        "bar-rings" | "bar-heat" => {
            use Island::*;
            if name == "bar-heat" {
                st.cfg.bar.rings = smooth_core::config::Gauges::Heat;
                st.heat.push(smooth_core::heat::Part::new(Sensor::Processor, "", 47.0).unwrap());
            }
            st.cfg.bar.order = vec![Rings, Temperature, Pill, Apps, Status];
            st.code = None;
            return Some(vec![]);
        }
        "call" | "call-muted" | "settings-call" => {
            use Island::*;
            (st.code, st.pieces.chosen) = (None, Some(Call));
            st.cfg.bar.order = vec![Pill, Apps, Call, Status];
            let off = name == "call-muted";
            let secs = if off { 3805 } else { 756 };
            st.call = Some(os::voice::Call { exe: r"C:\Windows\System32\notepad.exe".into(), since: os::util::now() - secs, mic_off: off, sound_off: off });
            return Some(if name == "settings-call" { vec![What::Settings(Page::Islands)] } else { vec![] });
        }
        "home" => What::Home,
        "music-words" | "music-wordless" => {
            (st.cfg.home.lyrics, st.singing) = (true, Some(true));
            let verses = [
                "Hoje a rua acordou cantando baixinho",
                "E eu fui atrás do som",
                "Tem um verso comprido demais para caber aqui, que continua por mais de uma linha, desce para a outra e vai até o fim sem perder nenhuma palavra",
                "Depois volta tudo ao normal",
            ];
            let lines = verses.iter().cycle().take(12).enumerate().map(|(i, v)| (20.0 + i as f64 * 25.0, v.to_string())).collect();
            st.lyrics = (name == "music-words").then_some(smooth_core::lyrics::Lyrics { lines });
            What::Music
        }
        "music" | "music-full" | "music-drift" => {
            (st.cfg.home.backdrop, st.cfg.home.drift) = (name != "music", name == "music-drift");
            // The player is quieter than the PC.
            let exe = st.track.as_ref().map(|t| t.app.clone()).unwrap_or_default();
            st.sound.sessions.push(smooth_platform::audio::Session { exe, volume: 0.35, muted: false, playing: true });
            if name != "music-drift" {
                st.track.as_mut()?.app = "Spotify.exe".into();
                st.sound.sessions.last_mut()?.exe = "Spotify.exe".into();
                st.inner = Some(smooth_platform::inner::Level { value: 0.6, sure: name == "music" });
            }
            What::Music
        }
        "music-plain" => {
            // A player without a cover, and with little to offer.
            st.cover = None;
            let t = st.track.as_mut()?;
            (t.cover, t.shuffle, t.repeat, t.can_seek, t.sources) = (None, None, None, false, 1);
            What::Music
        }
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        // One block on its way to the place of another, one being pulled larger, and some that are not there.
        "hub-arrange" | "hub-move" | "hub-size" => {
            st.cfg.hub.on = true;
            (st.arranging, st.blocks) = (true, vec![vec![]]);
            st.carry = match name {
                "hub-move" => Some(("block:0".into(), 600.0, 300.0)),
                "hub-size" => Some(("size:3".into(), 840.0, 600.0)),
                _ => None,
            };
            What::Start
        }
        "hub-work" | "hub-music" | "hub-everything" | "settings-blocks" => {
            use smooth_core::hub::Model;
            st.cfg.hub.on = true;
            st.places = smooth_platform::util::known_places();
            let model = match name {
                "hub-work" => Model::Work,
                "hub-music" => Model::Music,
                "hub-everything" => Model::Everything,
                _ => return Some(vec![What::Settings(Page::Search)]),
            };
            st.cfg.hub.tiles = model.tiles();
            What::Start
        }
        // Its calendar has something on it, and the player may be silent.
        "hub" | "hub-quiet" | "hub-small" | "hub-drag" | "hub-all" | "hub-more" => {
            st.cfg.hub.on = true;
            st.places = smooth_platform::util::known_places();
            use smooth_core::config::Block;
            for b in [Block::Mixer, Block::Notes, Block::Places] {
                if name == "hub-all" || name == "hub-more" {
                    smooth_core::hub::switch(&mut st.cfg.hub.tiles, b);
                }
            }
            if name == "hub-more" {
                st.cfg.hub.tiles.retain(|t| matches!(t.block, Block::Mixer | Block::Notes | Block::Places));
            }
            if name == "hub-quiet" {
                (st.track, st.todos, st.recent) = (None, vec![], vec![]);
            }
            if name == "hub-small" {
                st.cfg.hub.tiles.iter_mut().for_each(|t| (t.w, t.h) = (1, 1));
                st.cfg.repair();
            }
            st.carry = views::start::pinned(st).get(3).filter(|_| name == "hub-drag").map(|p| (p.clone(), 60.0, 80.0));
            What::Start
        }
        // Two folders among the pins, one of them open, and a pin on its way into the other.
        "start-folders" | "start-folder" | "start-drag" => {
            let pins = views::start::pinned(st);
            st.cfg.bar.start_pins = Some(pins.clone());
            if let [a, b, c, d, ..] = &pins[..] {
                st.cfg.bar.start_group(b, a, "Trabalho");
                st.cfg.bar.start_group(d, c, "Jogos");
            }
            st.start_folder = st.cfg.bar.start_folders.first().filter(|_| name == "start-folder").map(|f| f.id.clone());
            let name_of = if st.start_folder.is_some() { "Trabalho" } else { "" };
            st.drafts.insert(Field::Folder, TextBox::new(name_of));
            st.carry = pins.get(4).filter(|_| name == "start-drag").map(|p| (p.clone(), 60.0, 80.0));
            What::Start
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.clips_found();
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "switcher" => What::Switcher,
        "switcher-many" => {
            // More than one page, and the second one open.
            st.switch = st.switch.iter().copied().cycle().take(100).collect();
            st.selected = 70;
            What::Switcher
        }
        "folder" => What::Folder("folder:1".into()),
        "bar-unfold" => {
            (st.cfg.bar.unfold, st.unfolded) = (true, Some("folder:1".into()));
            return Some(vec![]);
        }
        "folder-pick" | "folder-new" => {
            let id = if name == "folder-pick" { "folder:1".to_string() } else { st.tasks[0].id.clone() };
            st.picks = Some(st.folder(&id).map_or_else(|| vec![id.clone()], |f| f.apps.clone()));
            st.folder.clone_from(&id);
            What::Folder(id)
        }
        "menu-bar" => What::Menu(Menu::Bar(Some(smooth_core::config::Island::Status), false)),
        "menu-folder" => What::Menu(Menu::Folder("folder:1".into())),
        "windows" => What::Windows("Notes".into()),
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        // A computer on a cable, without a battery, with many programs in the background.
        "quick-desktop" => {
            (st.battery, st.screens, st.timer) = (None, vec![], None);
            st.month = std::env::var("KJH_MONTH").is_ok();
            (st.net.name, st.net.wireless, st.net.wifi, st.net.bluetooth) = ("Ethernet".into(), false, None, Some(false));
            st.sound.devices[0] = os::audio::Device { id: "a".into(), name: "LG ULTRAGEAR (NVIDIA)".into(), headphones: false };
            st.in_use.microphone = vec!["Notes".into()];
            trayed(st, 9);
            What::Quick(Quick::Main)
        }
        // Some of them are out of the list, and the line below it is open.
        "quick-tucked" => {
            trayed(st, 9);
            st.cfg.bar.hidden_tray = vec!["steam.exe".into(), "onedrive.exe".into()];
            st.tray_open = std::env::var("KJH_MONTH").is_err();
            What::Quick(Quick::Main)
        }
        "menu-tray" => {
            trayed(st, 1);
            What::Menu(Menu::Tray((0, 0)))
        }
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-style" => What::Menu(Menu::Style),
        "menu-crowd" => What::Menu(Menu::Crowd(1 << Island::Memory as u32 | 1 << Island::Github as u32 | 1 << Island::Tray as u32)),
        "menu-games" => What::Menu(Menu::Games),
        "menu-mark" => What::Menu(Menu::Mark),
        "menu-glass" => What::Menu(Menu::Glass),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        "themes" => {
            let mut own = smooth_core::themes::ready().split_off(5);
            own.truncate(2);
            (own[0].name, own[1].name) = ("Praia".into(), "Do meu amigo".into());
            (own[0].accent, own[1].theme) = ("#2dd4bf".into(), smooth_core::config::Theme::Light);
            st.cfg.themes = own;
            st.looks.record(smooth_core::dress::Dress::of(&st.cfg), std::time::Instant::now());
            smooth_core::themes::ready()[1].wear(&mut st.cfg.look);
            What::Settings(Page::Look)
        }
        "islands" | "islands-drag" | "islands-other" => {
            use smooth_core::config::Island;
            st.cfg.bar.order = vec![Island::Weather, Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Volume];
            let was = vec![Island::Status, Island::Pill, Island::Apps];
            st.pieces.undo = vec![[was.clone(), st.cfg.bar.order.clone()]];
            st.pieces.chosen = Some(Island::Memory);
            if name == "islands-drag" {
                st.pieces.held = Some((Island::Battery, 330.0, 75.0));
            }
            if name == "islands-other" {
                (st.cfg.bar.all_screens, st.cfg.bar.others, st.pieces.other, st.pieces.chosen) = (true, Some(was), true, None);
            }
            What::Settings(Page::Islands)
        }
        "settings-find" | "settings-find-none" | "settings-find-music" | "settings-find-games" => {
            st.cfg.games.exes = vec!["cs2.exe".into()];
            st.cfg.games.not = vec!["photos.exe".into()];
            st.drafts.insert(
                Field::Find,
                TextBox::new(match name {
                    "settings-find-none" => "zzz",
                    "settings-find-music" => "música",
                    "settings-find-games" if smooth_core::i18n::tr("Games") == "Jeux" => "jeu",
                    "settings-find-games" => "jogo",
                    _ => "barra",
                }),
            );
            st.field = Some(Field::Find);
            What::Settings(Page::General)
        }
        "mail-typing" | "mail-peek" => {
            st.drafts.insert(Field::MailAddress, TextBox::new("maria@gmail.com"));
            st.drafts.insert(Field::MailPassword, TextBox::new("abcd efgh ijkl"));
            (st.field, st.peek) = (Some(Field::MailPassword), name.ends_with("peek"));
            What::Settings(Page::Mail)
        }
        "recording" => {
            st.cfg.keys.home = Combo { with: CTRL | ALT, key: 0x48 };
            st.cfg.keys.todo = Combo::win('D');
            st.recording = Some((Shortcut::Settings, Some(Trouble::Used(Shortcut::Quick))));
            What::Settings(Page::Keys)
        }
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "card" => {
                        use smooth_core::toast::{Button, Offers};
                        let mut n = st.notes.first().cloned()?;
                        (n.told, n.offers) =
                            (Some(Default::default()), Offers { reply: true, buttons: vec![Button { label: "Marcar como lida".into(), press: Default::default() }], ..Default::default() });
                        st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_millis(4500), to: To::Sender });
                        return Some(vec![What::Note, What::Count]);
                    }
                    "letter" => {
                        let l = letters().remove(0);
                        let n = os::notify::Note {
                            id: 0,
                            app: "E-mail".into(),
                            aumid: String::new(),
                            title: l.from.clone(),
                            body: l.subject.clone(),
                            at: 0,
                            face: None,
                            offers: Default::default(),
                            told: None,
                        };
                        st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_millis(4500), to: To::Mail("ana@gmail.com".into(), l) });
                        return Some(vec![What::Note]);
                    }
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "volume-app" => {
                        (st.volume_until, st.volume_app) = (Some(soon), st.tasks.first().map(|t| t.id.clone()));
                        st.sound.stepped = Some(os::audio::Stepped { volume: 0.4, times: 1 });
                    }
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                    // There is no picture for this one here.
                    st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// So many programs in the background, each a square of its own colour.
fn trayed(st: &mut State, n: usize) {
    let colours = [rgb(0x5865f2), rgb(0x1db954), rgb(0xff7043), rgb(0x26c6da)];
    st.tray = colours
        .iter()
        .cycle()
        .take(n)
        .map(|c| {
            let [b, g, r] = [c.b, c.g, c.r].map(|v| (v * 255.0) as u8);
            os::tray::Icon::sample("", Pixels { w: 16, h: 16, bgra: [b, g, r, 255].repeat(256) })
        })
        .collect();
    let names = ["Discord", "Spotify", "Steam", "Rockstar Games Launcher", "OneDrive"];
    st.tray_exes = names.iter().cycle().take(n).enumerate().map(|(i, name)| format!("C:\\Apps\\{name}{}.exe", if i < names.len() { String::new() } else { format!(" {i}") })).collect();
    for (i, t) in st.tray.iter().enumerate() {
        let picture = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
        st.icons.borrow_mut().insert(format!("tray:{i}"), picture);
    }
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32, flat: bool) {
    // The same fall-off as `GlassStyle`, built from rings.
    let (reach, soft, tight) = if flat { (9.0f32, 0.16, 0.06) } else { (32.0, 0.30, 0.10) };
    let finish = if flat { layout::finish(st) } else { Finish::Full };
    let much = if finish != Finish::Full {
        0.0
    } else if st.pal.dark {
        1.0
    } else {
        0.6
    };
    let mut under = 0.0;
    for g in (0..reach as i32).rev().map(|g| g as f32) {
        let want = shade(g, reach, soft * much, tight * much);
        let a = 1.0 - (1.0 - want) / (1.0 - under);
        p.fill(rect(r.x - g, r.y - g + (reach * 0.2).round(), r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(a));
        under = want;
    }
    let breath = if finish.open() { BREATH } else { 1.0 };
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)].map(|(at, c)| (at, c.alpha(c.a * breath))), false);
    if finish != Finish::Flat {
        p.stroke(r, radius, 1.0, st.pal.rim);
    }
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        // What lies below is only known now.
        if let Some((b, q)) = out.drift.take() {
            p.image(&b, p.area(), q, 1.0);
            let mut ui = Ui::new(p, st, ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            if s.mirror > 0.0 {
                p.mirrored(s.r, s.mirror, |p| draw_sprite(p, &st.pal, &s.draw, p.area()));
            }
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c, look)) = out.wave {
            Wave::still(p, r, c, look);
        }
        if let Some(d) = out.dial {
            p.ring(d.r.cx(), d.r.cy(), (d.r.w - Countdown::LINE) / 2.0, Countdown::LINE, d.share(), st.pal.text, Color::BLACK.alpha(0.0));
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        for w in &out.verse {
            p.text(&w.text, w.r, w.style);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            // `KJH_SCROLL` in the environment shows what is further down.
            let down = std::env::var("KJH_SCROLL").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, (h - r.h).max(0.0));
            p.inner(rect(r.x, r.y - down, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
/// The line along the edge of the screen; only for a bar at the bottom.
fn line(p: &mut Painter, st: &State, ctx: Ctx, all: &[(Island, Rect)], off: (f32, f32), scale: f32) {
    use smooth_compose::line;
    if st.cfg.bar.edge != Edge::Bottom {
        return;
    }
    let (deep, down) = (layout::shade(st), ctx.h + off.1);
    p.fill_gradient(rect(0.0, down - deep, ctx.w, deep), 0.0, &line::shade(&st.pal), false);
    let front = all.iter().find(|i| i.0 == Island::Apps).and_then(|i| Some(i.1.x + views::bar::front(st, ctx)?));
    let x = front.map_or(-line::WIDE, |x| ((x - line::WIDE / 2.0) * scale).round() / scale);
    let (track, gold) = line::colours(&st.pal);
    let full = st.timer.as_ref().map_or(0.0, |t| t.share()) * ctx.w;
    for (col, glow, end) in [(track, false, ctx.w), (gold, true, full)] {
        p.clip(rect(0.0, down - line::HIGH, end, line::HIGH));
        for (from, to, rise) in [(0.0, x, false), (x, x + line::WIDE, true), (x + line::WIDE, ctx.w, false)] {
            if to > from {
                p.inner(rect(from, down - line::HIGH, to - from, line::HIGH), |p| line::draw(p, 1.0, rise, col, glow));
            }
        }
        p.unclip();
    }
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, other: false, tight: 0, left: 0, w: std::env::args().find_map(|a| a.strip_prefix("narrow=")?.parse().ok()).unwrap_or(1920.0), h: 1080.0 };
    const GAP: f32 = 28.0;
    let many = list.len() > 1;
    let sizes: Vec<(f32, f32)> = list.iter().map(|x| views::size(st, sh, ctx, x)).collect();
    let (w, h) = match list.first() {
        Some(_) if many => {
            let w = sizes.iter().map(|s| s.0 + GAP).sum::<f32>() + 80.0 - GAP;
            (w.max(1600.0), sizes.iter().fold(0.0, |a: f32, s| a.max(s.1)) + 160.0)
        }
        None if st.cfg.bar.edge.upright() => (190.0, ctx.h),
        None => (ctx.w, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        if many {
            ctx.w = w;
            let mut x = (w - sizes.iter().map(|s| s.0 + GAP).sum::<f32>() + GAP) / 2.0;
            for (what, s) in list.iter().zip(&sizes) {
                let r = rect(x.round(), h - 90.0 - s.1, s.0, s.1);
                glass(p, st, r, views::radius(st, what, r), false);
                view(p, st, ctx, what, r);
                x += s.0 + GAP;
            }
        }
        match list.first().filter(|_| !many) {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                let off = (if st.cfg.bar.edge == Edge::Right { w - ctx.w } else { 0.0 }, h - ctx.h);
                let under = layout::plates(st, ctx, &all);
                for r in &under {
                    glass(p, st, r.offset(off.0, off.1), layout::plate_round(st, *r), true);
                }
                if st.cfg.bar.style == Style::Line {
                    line(p, st, ctx, &all, off, scale);
                }
                for (i, r) in all {
                    let bare = layout::bare(st, r, under.iter().copied());
                    let r = r.offset(off.0, off.1);
                    let what = What::Island(i);
                    if !bare {
                        glass(p, st, r, views::radius(st, &what, r), true);
                    }
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(st, x, r), false);
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ana".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "São Paulo".into(), region: "São Paulo, Brasil".into(), lat: -23.5, lon: -46.6 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorador", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Bloco de Notas", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculadora", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Configurações", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.cfg.bar.folders = vec![Folder { id: "folder:1".into(), name: "Ferramentas".into(), apps: ids[1..4].to_vec() }];
    st.drafts.insert(Field::Folder, TextBox::new("Ferramentas"));
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Imagens",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Lista da viagem",
                62 => "Receitas",
                _ => "Ideias para o jardim",
            };
            if w % 4 == 3 {
                st.flat.insert(*w);
            }
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Aurora".into(),
        artist: "Horas Calmas".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        shuffle: Some(true),
        repeat: Some(os::media::Repeat::Off),
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Fones de ouvido", true), dev("b", "Caixas de som", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
        stepped: None,
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery, kind: Default::default() };
    st.typing = Some(os::typing::Typing { short: "PT".into(), name: "Português (Brasil)".into() });
    st.net = os::net::Net {
        online: true,
        name: "Casa".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Casa", 90, true, true, true), wifi("Café Visitantes", 70, false, false, false), wifi("Biblioteca", 40, true, false, false)],
        blocked: false,
        failed: Some("Café Visitantes".into()),
        devices: vec![bt("Fones de ouvido", true, Some(80)), bt("Teclado", false, None)],
    };
    st.wifi_ask = Some("Biblioteca".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7, own: true }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Equilibrado".into(), active: true }, os::power::Plan { id: 2, name: "Alto desempenho".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953), disk('D', "Jogos", 120, 1862)], gpu: Some(0.17), down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let part = |k, n: &str, t| smooth_core::heat::Part::new(k, n, t).unwrap();
    st.heat = vec![part(Sensor::Graphics, "Radeon RX 7800 XT", 58.0), smooth_core::heat::Part { letters: vec!['C'], ..part(Sensor::Disk, "SSD NVMe 1 TB", 63.0) }, part(Sensor::Board, "", 41.0)];
    let gadget = |n: &str, kind, charge| Gadget { name: n.into(), kind, charge, plugged: false };
    st.gadgets = vec![
        gadget("Fones de ouvido", gadgets::Kind::Headphones, Charge::Percent(70)),
        gadget("Mouse", gadgets::Kind::Mouse, Charge::Percent(18)),
        gadget("Controle de Xbox", gadgets::Kind::Pad, Charge::Step(2)),
        gadget("Teclado", gadgets::Kind::Keyboard, Charge::Percent(92)),
    ];
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        offers: Default::default(),
        told: None,
    };
    st.notes = vec![
        note(1, "E-mail", "MSEdge", "Léo Martins", "Tudo certo para amanhã? Posso levar as fotos impressas.", 240),
        note(2, "Calendário", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Reunião de projeto", "Começa em 15 minutos na sala pequena", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Mensagens".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Encontro na entrada norte, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Mensagens".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Enviar a nota fiscal", false), ("Regar as plantas", false), ("Comprar as passagens", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Reunião de projeto", "Sala pequena", 0, 990, 45), ev("Jantar com a Bia", "", 0, 1140, 90), ev("Dentista", "", 2, 600, 30), ev("Dia da entrega", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Ligar para o banco".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, [Sky::Partly, Sky::Partly, Sky::Cloudy, Sky::Rain, Sky::Clear][i as usize % 5], i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7)
            .map(|i| {
                (
                    day.add(i),
                    11.0 + i as f32 * 2.0,
                    21.0 + (i % 5) as f32 * 4.0,
                    [Sky::Partly, Sky::Rain, Sky::Fog, Sky::Storm, Sky::Snow, Sky::Clear, Sky::Cloudy][i as usize],
                    [20.0, 80.0, 0.0, 90.0, 60.0, 0.0, 10.0][i as usize],
                )
            })
            .collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    let coming = |what: &str, from, file: &str, got: u64, total: u64, rate| Download { what: what.into(), from, file: file.into(), got: got << 20, total: (total > 0).then_some(total << 20), rate };
    st.downloads = vec![
        coming("gravação de campo.zip", "Edge", r"C:\a", 354, 1229, 5.03e7),
        coming("Notes", "Steam", "", 24_000, 60_000, 3.56e7),
        coming("fotos da viagem.zip", "Firefox", r"C:\b", 87, 0, 6.1e6),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    let recent = |name: &str, ago: i64| os::apps::Recent { name: name.into(), path: format!(r"C:\Windows\{name}"), at: os::util::now() - ago };
    st.recent = vec![recent("notepad.exe", 20), recent("win.ini", 320), recent("explorer.exe", 7600)];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
