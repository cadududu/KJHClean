//! The battery of any USB device, whoever made it, that follows the HID standard: it describes itself, and one of the
//! values it describes is how full it is. Nothing is sent to it, no driver is needed, and keyboards are passed over.
use smooth_core::gadgets::{Charge, Gadget, Kind};
use std::mem::size_of_val;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;

/// Usage pages and usages of the HID tables.
const DESKTOP: u16 = 0x01;
const POWER: [u16; 2] = [0x84, 0x85];
/// Battery strength, relative and absolute state of charge.
const LEVELS: [(u16, u16); 3] = [(0x06, 0x20), (0x85, 0x64), (0x85, 0x65)];

pub fn batteries() -> Vec<Gadget> {
    let mut all: Vec<Gadget> = vec![];
    for path in paths().unwrap_or_default() {
        // What is on Bluetooth has been asked another way.
        let p = path.to_ascii_lowercase();
        if p.contains("{00001812-") || p.contains("{00001124-") {
            continue;
        }
        if let Some(g) = battery(&path).filter(|g| !all.iter().any(|o| o.name == g.name)) {
            all.push(g);
        }
    }
    all
}

/// Where devices of one maker answer questions in the language of Logitech. Never a keyboard or a mouse itself.
pub fn channels(maker: u16) -> Vec<String> {
    let mut all = paths().unwrap_or_default();
    all.retain(|p| unsafe {
        let Ok(h) = CreateFileW(&HSTRING::from(p.as_str()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) else { return false };
        let h = Owned::new(h);
        let mut id = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetAttributes(*h, &mut id) || id.VendorID != maker || !HidD_GetPreparsedData(*h, &mut data) {
            return false;
        }
        let told = Told(data);
        let mut caps = HIDP_CAPS::default();
        HidP_GetCaps(told.0, &mut caps) == HIDP_STATUS_SUCCESS
            && matches!((caps.UsagePage, caps.Usage), (0xff00, 2) | (0xff43, 0x0202))
            && caps.OutputReportByteLength == 20
            && caps.InputReportByteLength == 20
    });
    all
}

fn paths() -> Option<Vec<String>> {
    unsafe {
        let hid = HidD_GetHidGuid();
        let mut n = 0u32;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &hid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        // One may be plugged in between the two calls.
        let mut b = vec![0u16; n as usize + 1024];
        if CM_Get_Device_Interface_ListW(&hid, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        Some(b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect())
    }
}

/// What a device says about itself, freed in the end.
struct Told(PHIDP_PREPARSED_DATA);
impl Drop for Told {
    fn drop(&mut self) {
        unsafe {
            let _ = HidD_FreePreparsedData(self.0);
        }
    }
}

fn battery(path: &str) -> Option<Gadget> {
    unsafe {
        // Without any right to read, so what is typed or clicked can never arrive here.
        let h = Owned::new(CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?);
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(*h, &mut data) {
            return None;
        }
        let told = Told(data);
        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(told.0, &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        // Keyboards are nobody's business, and Windows shows a power supply as the battery of the computer.
        if caps.UsagePage == DESKTOP && matches!(caps.Usage, 6 | 7) || POWER.contains(&caps.UsagePage) {
            return None;
        }
        let kinds = [(HidP_Feature, caps.NumberFeatureValueCaps, caps.FeatureReportByteLength), (HidP_Input, caps.NumberInputValueCaps, caps.InputReportByteLength)];
        let level = kinds.into_iter().find_map(|(kind, n, long)| level(*h, &told, kind, n, long))?;
        let mut name = [0u16; 127];
        let named = HidD_GetProductString(*h, name.as_mut_ptr() as _, size_of_val(&name) as u32);
        let name = crate::util::text(&name).trim().to_string();
        let kind = match (caps.UsagePage, caps.Usage) {
            (DESKTOP, 2) => Kind::Mouse,
            (DESKTOP, 4 | 5) => Kind::Pad,
            _ => Kind::Other,
        };
        (named && !name.is_empty()).then_some(Gadget { name, kind, charge: Charge::Percent(level), plugged: false })
    }
}

unsafe fn level(h: HANDLE, told: &Told, kind: HIDP_REPORT_TYPE, n: u16, long: u16) -> Option<u8> {
    unsafe {
        if n == 0 || long == 0 {
            return None;
        }
        let mut all = vec![HIDP_VALUE_CAPS::default(); n as usize];
        let mut n = n;
        if HidP_GetValueCaps(kind, all.as_mut_ptr(), &mut n, told.0) != HIDP_STATUS_SUCCESS {
            return None;
        }
        all.iter().take(n as usize).find_map(|v| {
            let (from, to) = if v.IsRange { (v.Anonymous.Range.UsageMin, v.Anonymous.Range.UsageMax) } else { (v.Anonymous.NotRange.Usage, v.Anonymous.NotRange.Usage) };
            let usage = LEVELS.iter().find(|l| l.0 == v.UsagePage && (from..=to).contains(&l.1))?.1;
            // Only the report with the battery in it.
            let mut report = vec![0u8; long as usize];
            report[0] = v.ReportID;
            let asked = if kind == HidP_Feature { HidD_GetFeature(h, report.as_mut_ptr() as _, long as u32) } else { HidD_GetInputReport(h, report.as_mut_ptr() as _, long as u32) };
            let mut value = 0u32;
            if !asked || HidP_GetUsageValue(kind, v.UsagePage, Some(v.LinkCollection), usage, &mut value, told.0, &report) != HIDP_STATUS_SUCCESS {
                return None;
            }
            percent(value, v.LogicalMin, v.LogicalMax)
        })
    }
}

/// `None` for nothing at all, which is how a device says that it does not know yet.
fn percent(value: u32, min: i32, max: i32) -> Option<u8> {
    let (v, min, max) = (value as i64, min as i64, max as i64);
    (v > 0 && min >= 0 && max > min && (min..=max).contains(&v)).then(|| ((v - min) * 100 / (max - min)) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_become_percent() {
        assert_eq!(
            [(50, 0, 100), (255, 0, 255), (3, 1, 5), (0, 0, 100), (101, 0, 100), (5, 0, 0), (5, -127, 127)].map(|(v, a, b)| percent(v, a, b)),
            [Some(50), Some(100), Some(50), None, None, None, None]
        );
    }
}
