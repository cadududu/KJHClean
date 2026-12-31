use smooth_platform::inner::{start, Cmd};
use std::sync::{mpsc::channel, Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
fn win(k: &str) -> isize { std::env::var(k).unwrap().trim().parse().unwrap() }
fn title(h: HWND) -> String { let mut b = [0u16; 200]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n as usize]) }
fn wait(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
#[test]
fn inner_leaves_the_focus_alone() {
    let (page, other) = (HWND(win("JANELA") as _), HWND(win("OUTRA") as _));
    let front = || unsafe { GetForegroundWindow() };
    let refocus = || { unsafe { let _ = ShowWindow(other, SW_MINIMIZE); wait(400); let _ = ShowWindow(other, SW_RESTORE); let _ = SetForegroundWindow(other); } wait(600); println!("  outra na frente: {}", front() == other); };
    let until = |x: &str| { let t = Instant::now(); while !title(page).ends_with(x) && t.elapsed().as_secs() < 3 { wait(1) } t.elapsed().as_millis() };
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    for (auto, x) in [(true, 0.31f64), (false, 0.32)] {
        let ui: IUIAutomation2 = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.unwrap();
        unsafe { ui.SetAutoSetFocus(auto).unwrap(); }
        let mut r = None;
        for _ in 0..10 { unsafe {
            let c = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_SliderControlTypeId.0)).unwrap();
            if let Ok(a) = ui.ElementFromHandle(page).and_then(|e| e.FindAll(TreeScope_Descendants, &c)) { if a.Length().unwrap() == 2 { r = Some(a.GetElement(1).unwrap().GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId).unwrap()); break; } }
        } wait(500); }
        refocus();
        let t = Instant::now(); unsafe { r.as_ref().unwrap().SetValue(x).unwrap(); } let a = t.elapsed().as_millis(); let b = until(&format!("ch {x}")); wait(300);
        println!("foco automatico {auto}: SetValue {a} ms, pagina +{b} ms, outra continua na frente: {}", front() == other);
        if !auto { assert_eq!(front(), other); }
    }
    let _ = IUIAutomation::IID;
    let (tx, rx) = channel(); let tx = Mutex::new(tx);
    let to = start("chrome.exe", Arc::new(move |v| { let _ = tx.lock().unwrap().send(v); }));
    to.send(Cmd::Watch(true)).unwrap(); println!("{:?}", rx.recv_timeout(Duration::from_secs(5)).unwrap());
    refocus();
    let mut late = vec![];
    for i in 0..30 { let v = 0.4 + i as f32 / 100.0; to.send(Cmd::Set(v)).unwrap(); late.push(until(&format!("ch {}", (v * 100.0).round() / 100.0))); wait(8); assert_eq!(front(), other); }
    println!("arrastar, atraso de cada passo em ms: {late:?} {}", title(page));
    assert!(title(page).ends_with("ch 0.69"));
}
