use smooth_platform::inner::{start, Cmd};
use std::sync::{mpsc::channel, Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
#[test]
fn inner_the_slider_of_the_page() {
    let h: isize = std::env::var("JANELA").unwrap().trim().parse().unwrap();
    let h = move || HWND(h as _);
    let title = || {
        let mut b = [0u16; 200];
        let n = unsafe { GetWindowTextW(h(), &mut b) };
        String::from_utf16_lossy(&b[..n as usize])
    };
    let show = |c| {
        let _ = unsafe { ShowWindow(h(), c) };
    };
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let to = start(
        "chrome.exe",
        Arc::new(move |v| {
            let _ = tx.lock().unwrap().send(v);
        }),
    );
    show(SW_MINIMIZE);
    std::thread::sleep(Duration::from_secs(2));
    to.send(Cmd::Watch(true)).unwrap();
    let first = rx.recv_timeout(Duration::from_secs(4));
    println!("minimizada, nunca vista: {first:?}");
    assert!(first.is_err());
    to.send(Cmd::Watch(false)).unwrap();
    show(SW_RESTORE);
    let v = rx.recv_timeout(Duration::from_secs(12));
    println!("reaberta, cartao fechado: {v:?}");
    assert_eq!(v, Ok(Some(0.2)));
    to.send(Cmd::Watch(true)).unwrap();
    for (i, x) in [0.35f32, 0.36, 0.4, 0.45].into_iter().enumerate() {
        to.send(Cmd::Set(x)).unwrap();
        std::thread::sleep(Duration::from_millis(10 * i as u64));
    }
    std::thread::sleep(Duration::from_secs(3));
    let all: Vec<_> = rx.try_iter().collect();
    println!("arrastada: {all:?} {}", title());
    assert_eq!(all.last(), Some(&Some(0.45)));
    assert!(title().ends_with("ch 0.45"));
    show(SW_MINIMIZE);
    std::thread::sleep(Duration::from_secs(2));
    to.send(Cmd::Set(0.7)).unwrap();
    std::thread::sleep(Duration::from_secs(4));
    let all: Vec<_> = rx.try_iter().collect();
    println!("minimizada: {all:?} {}", title());
    assert_eq!(all, [Some(0.7)]);
    assert!(title().ends_with("ch 0.7"));
    for x in [0.5f32, 0.6, 0.65] {
        to.send(Cmd::Set(x)).unwrap();
        std::thread::sleep(Duration::from_millis(2500));
    }
    let all: Vec<_> = rx.try_iter().collect();
    println!("minimizada, tres vezes: {all:?} {}", title());
    assert_eq!(all, [Some(0.5), Some(0.6), Some(0.65)]);
    assert!(title().ends_with("ch 0.65"));
    show(SW_RESTORE);
    std::thread::sleep(Duration::from_secs(4));
    let all: Vec<_> = rx.try_iter().collect();
    println!("reaberta: {all:?}");
    assert!(all.is_empty());
    let _ = unsafe { PostMessageW(Some(h()), WM_CLOSE, Default::default(), Default::default()) };
    let v = rx.recv_timeout(Duration::from_secs(8));
    println!("fechada: {v:?}");
    assert_eq!(v, Ok(None));
}
