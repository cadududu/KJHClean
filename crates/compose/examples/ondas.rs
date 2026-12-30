//! Provisório: os quatro desenhos do som em uma janela, em dois momentos.
use smooth_compose::{parts::*, Gfx};
use smooth_shapes::{color::rgb, rect};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
fn main() -> Result<()> {
    unsafe {
        let _q = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let w = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, w!("STATIC"), w!("ondas"), WS_POPUP | WS_VISIBLE, 0, 0, 900, 400, None, None, None, None)?;
        let gfx = Gfx::new()?;
        let t = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(w, true)?;
        let root = gfx.compositor.CreateContainerVisual()?;
        t.SetRoot(&root)?;
        let back = gfx.compositor.CreateSpriteVisual()?;
        back.SetSize(windows_numerics::Vector2 { X: 900.0, Y: 400.0 })?;
        back.SetBrush(&gfx.compositor.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 10, G: 10, B: 14 })?)?;
        root.Children()?.InsertAtBottom(&back)?;
        let levels = [[0.0; 5], [0.3, 0.25, 0.2, 0.2, 0.1], [0.95, 0.8, 0.7, 0.6, 0.3], [1.0; 5]];
        let mut all = vec![];
        for (y, l) in levels.iter().enumerate() {
            for (x, look) in Look::ALL.into_iter().enumerate() {
                let k = 4.0;
                let v = Wave::new(&gfx, rect(20.0 + x as f32 * 220.0, 10.0 + y as f32 * 98.0, if x == 0 { 26.0 } else { 34.0 } * k, 20.0 * k), rgb(0xe0a060), look)?;
                root.Children()?.InsertAtTop(&v.visual)?;
                v.set(l, Duration::from_millis(60))?;
                all.push(v);
            }
        }
        println!("ok {}", all.len());
        let end = Instant::now() + Duration::from_secs(12);
        let mut m = MSG::default();
        while Instant::now() < end {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}
