//! The battery of any USB device, whoever made it, that follows the HID standard: it describes itself, and one of the
//! values it describes is how full it is. Nothing is sent to it, no driver is needed, and keyboards are passed over.
use smooth_core::gadgets::{Charge, Gadget, Kind};
use std::mem::size_of_val;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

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

/// A place to ask things, as the device describes it.
pub struct Port {
    pub path: String,
    pub maker: u16,
    pub product: u16,
    pub page: u16,
    pub usage: u16,
    /// Length of a message to the device and of one from it, with the number of its kind in front.
    pub long: (usize, usize),
    /// Length of one of its settings.
    pub set: usize,
    /// The numbers of the kinds of message it takes.
    pub takes: Vec<u8>,
    pub name: String,
}

/// Every place of these makers that is theirs alone to define. Never a keyboard or a mouse itself.
pub fn ports(makers: &[u16]) -> Vec<Port> {
    paths().unwrap_or_default().into_iter().filter_map(port).filter(|p| makers.contains(&p.maker) && p.page >= 0xff00).collect()
}
/// Every place of every device but keyboards, as it describes itself.
pub fn everything() -> Vec<Port> {
    paths().unwrap_or_default().into_iter().filter_map(port).filter(|p| !(p.page == DESKTOP && matches!(p.usage, 6 | 7))).collect()
}
fn port(path: String) -> Option<Port> {
    unsafe {
        let h = Owned::new(CreateFileW(&HSTRING::from(path.as_str()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?);
        let mut id = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetAttributes(*h, &mut id) || !HidD_GetPreparsedData(*h, &mut data) {
            return None;
        }
        let told = Told(data);
        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(told.0, &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        let takes = numbers(&told, HidP_Output, caps.NumberOutputValueCaps, caps.NumberOutputButtonCaps);
        let long = (caps.OutputReportByteLength as usize, caps.InputReportByteLength as usize);
        Some(Port {
            path,
            maker: id.VendorID,
            product: id.ProductID,
            page: caps.UsagePage,
            usage: caps.Usage,
            long,
            set: caps.FeatureReportByteLength as usize,
            takes,
            name: product(*h).unwrap_or_default(),
        })
    }
}
/// The numbers of the kinds of message. Some makers describe theirs as values, others as a row of buttons.
unsafe fn numbers(told: &Told, kind: HIDP_REPORT_TYPE, values: u16, buttons: u16) -> Vec<u8> {
    let (mut v, mut n) = (vec![HIDP_VALUE_CAPS::default(); values as usize], values);
    if n > 0 && unsafe { HidP_GetValueCaps(kind, v.as_mut_ptr(), &mut n, told.0) } != HIDP_STATUS_SUCCESS {
        n = 0;
    }
    let (mut b, mut m) = (vec![HIDP_BUTTON_CAPS::default(); buttons as usize], buttons);
    if m > 0 && unsafe { HidP_GetButtonCaps(kind, b.as_mut_ptr(), &mut m, told.0) } != HIDP_STATUS_SUCCESS {
        m = 0;
    }
    let mut all: Vec<u8> = v.iter().take(n as usize).map(|v| v.ReportID).chain(b.iter().take(m as usize).map(|b| b.ReportID)).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The name the maker gave it.
unsafe fn product(h: HANDLE) -> Option<String> {
    let mut name = [0u16; 127];
    let named = unsafe { HidD_GetProductString(h, name.as_mut_ptr() as _, size_of_val(&name) as u32) };
    let name = crate::util::text(&name).trim().to_string();
    (named && !name.is_empty()).then_some(name)
}

/// Where a device answers questions. What is typed or clicked goes through another one, which is never opened to listen.
pub struct Channel {
    file: Owned<HANDLE>,
    done: Owned<HANDLE>,
}
impl Channel {
    pub fn open(path: &str) -> Option<Channel> {
        unsafe {
            let file = CreateFileW(&HSTRING::from(path), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            let file = Owned::new(file);
            Some(Channel { file, done: Owned::new(CreateEventW(None, true, false, None).ok()?) })
        }
    }
    /// Without any right to listen: only settings go through, never what is clicked.
    pub fn quiet(path: &str) -> Option<Channel> {
        unsafe {
            let file = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
            let file = Owned::new(file);
            Some(Channel { file, done: Owned::new(CreateEventW(None, true, false, None).ok()?) })
        }
    }
    /// Only to listen.
    pub fn ear(path: &str) -> Option<Channel> {
        unsafe {
            let file = CreateFileW(&HSTRING::from(path), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            let file = Owned::new(file);
            Some(Channel { file, done: Owned::new(CreateEventW(None, true, false, None).ok()?) })
        }
    }
    /// Write or read one message, and give up at `until`.
    pub fn pass(&self, m: &mut [u8], write: bool, until: Instant) -> Option<usize> {
        unsafe {
            let mut o = OVERLAPPED { hEvent: *self.done, ..Default::default() };
            ResetEvent(*self.done).ok()?;
            let r = if write { WriteFile(*self.file, Some(&*m), None, Some(&mut o)) } else { ReadFile(*self.file, Some(&mut *m), None, Some(&mut o)) };
            if r.is_err_and(|e| e.code() != ERROR_IO_PENDING.to_hresult()) {
                return None;
            }
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            let late = WaitForSingleObject(*self.done, left) != WAIT_OBJECT_0;
            if late {
                let _ = CancelIoEx(*self.file, Some(&o));
            }
            // Windows writes to `m` and `o` until this says that it is over, cancelled or not.
            let mut n = 0u32;
            GetOverlappedResult(*self.file, &o, &mut n, true).ok()?;
            Some(n as usize)
        }
    }
    /// Send a question the way Windows sends a setting, which is all that some devices listen to.
    pub fn send(&self, m: &[u8]) -> bool {
        unsafe { HidD_SetOutputReport(*self.file, m.as_ptr() as _, m.len() as u32) }
    }
    /// Send a question as a setting.
    pub fn put(&self, m: &[u8]) -> bool {
        unsafe { HidD_SetFeature(*self.file, m.as_ptr() as _, m.len() as u32) }
    }
    /// Read a setting. The first byte says which.
    pub fn get(&self, m: &mut [u8]) -> bool {
        unsafe { HidD_GetFeature(*self.file, m.as_mut_ptr() as _, m.len() as u32) }
    }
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
        let name = product(*h)?;
        let kind = match (caps.UsagePage, caps.Usage) {
            (DESKTOP, 2) => Kind::Mouse,
            (DESKTOP, 4 | 5) => Kind::Pad,
            _ => Kind::Other,
        };
        Some(Gadget { name, kind, charge: Charge::Percent(level), plugged: false })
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
