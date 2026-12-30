//! What has a battery besides this computer, as far as Windows tells any program.
use smooth_core::gadgets::{Charge, Gadget, Kind};
use smooth_core::i18n::tr;
use windows::core::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Input::XboxController::*;

pub fn read() -> Vec<Gadget> {
    let near = crate::net::batteries().into_iter().filter_map(|d| Some(Gadget { charge: Charge::Percent(d.battery?), name: d.name, kind: d.kind, plugged: false }));
    let mut all: Vec<_> = near.collect();
    // On Bluetooth a controller is already in the list, with a number.
    if !all.iter().any(|g| g.kind == Kind::Pad) {
        all.extend(pads());
    }
    for g in crate::logitech::batteries().into_iter().chain(crate::dongles::batteries()).chain(crate::hid::batteries()) {
        if !all.iter().any(|o| o.name == g.name) {
            all.push(g);
        }
    }
    all
}

/// Controllers that speak the language of the Xbox. Only their batteries are asked for, never a button.
fn pads() -> Vec<Gadget> {
    type Ask = unsafe extern "system" fn(u32, BATTERY_DEVTYPE, *mut XINPUT_BATTERY_INFORMATION) -> u32;
    unsafe {
        // Only loaded when somebody wants to know.
        let Ok(lib) = LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return vec![] };
        let all = GetProcAddress(lib, s!("XInputGetBatteryInformation")).map_or(vec![], |f| {
            let ask: Ask = std::mem::transmute(f);
            (0..4)
                .filter_map(|i| {
                    let mut b = XINPUT_BATTERY_INFORMATION::default();
                    // One on a cable has none, or does not say.
                    let told = ask(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) == 0 && matches!(b.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH);
                    let name = if i == 0 { tr("Xbox controller").into() } else { format!("{} {}", tr("Xbox controller"), i + 1) };
                    told.then(|| Gadget { name, kind: Kind::Pad, charge: Charge::Step(b.BatteryLevel.0.min(3)), plugged: false })
                })
                .collect()
        });
        let _ = windows::Win32::Foundation::FreeLibrary(lib);
        all
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn asking_is_harmless() {
        for _ in 0..2 {
            let all = super::read();
            assert!(all.iter().all(|g| !g.name.is_empty() && (0.0..=1.0).contains(&g.charge.share())), "{all:?}");
        }
    }
}
