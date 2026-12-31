use smooth_platform::inner::{start, Cmd};
use std::sync::{mpsc::channel, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
fn win(k: &str) -> HWND {
    HWND(std::env::var(k).unwrap().trim().parse::<isize>().unwrap() as _)
}
fn title(h: HWND) -> String {
    let mut b = [0u16; 200];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms))
}
#[test]
fn inner_in_the_background() {
    let (page, other, how) = (win("JANELA"), win("OUTRA"), std::env::var("ESTADO").unwrap());
    let show = |h, c| unsafe {
        let _ = ShowWindow(h, c);
    };
    if how.ends_with("maximizada") {
        show(page, SW_MAXIMIZE);
        wait(800);
    }
    match how.as_str() {
        "coberta" | "coberta-maximizada" => {}
        "bandeja" => show(page, SW_HIDE),
        _ => show(page, SW_MINIMIZE),
    }
    wait(500);
    show(other, SW_MINIMIZE);
    wait(300);
    show(other, SW_MAXIMIZE);
    unsafe {
        let _ = SetForegroundWindow(other);
    }
    wait(2500);
    let state = || unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(page, &mut p).unwrap();
        (
            IsWindowVisible(page).as_bool(),
            IsIconic(page).as_bool(),
            GetWindowLongPtrW(page, GWL_EXSTYLE),
            GetWindowLongPtrW(page, GWL_STYLE),
            p.showCmd,
            p.flags.0 & 2,
            p.rcNormalPosition,
            GetForegroundWindow() == other,
        )
    };
    let was = state();
    println!("{how}: {was:?}");
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let to = start(
        "chrome.exe",
        Arc::new(move |v| {
            let _ = tx.lock().unwrap().send(v);
        }),
    );
    let t = Instant::now();
    to.send(Cmd::Watch(true)).unwrap();
    let (mut lost, mut got) = (0, None);
    while t.elapsed() < Duration::from_secs(12) && got.is_none() {
        got = rx.try_recv().ok();
        if unsafe { GetForegroundWindow() } != other {
            lost += 1
        }
        wait(5);
    }
    println!("achado {got:?} em {} ms, foco perdido {lost} vezes", t.elapsed().as_millis());
    assert_eq!((got, lost), (Some(Some(0.2)), 0));
    wait(1200);
    println!("{:?}", state());
    assert_eq!(state(), was);
    to.send(Cmd::Set(0.5)).unwrap();
    wait(1500);
    println!("{}", title(page));
    assert!(title(page).ends_with("0.5"));
    assert_eq!(state(), was);
}
