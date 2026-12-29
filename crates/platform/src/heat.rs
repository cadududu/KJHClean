//! How warm things are, as far as Windows tells any program: no driver, no administrator.
//! The processor's own sensor is not among them.
use smooth_core::heat::{Part, Sensor};
use std::mem::{offset_of, size_of};
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::IO::DeviceIoControl;

pub fn read() -> Vec<Part> {
    let mut all = graphics().unwrap_or_default();
    all.extend((0..8).filter_map(disk));
    all.extend(board());
    all
}

/// The same place the Task Manager looks.
fn graphics() -> Result<Vec<Part>> {
    let mut out = vec![];
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        for i in 0..8 {
            let Ok(a) = f.EnumAdapters1(i) else { break };
            let d = a.GetDesc1()?;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: d.AdapterLuid, hAdapter: 0 };
            if D3DKMTOpenAdapterFromLuid(&mut open).is_err() {
                continue;
            }
            let mut data = D3DKMT_ADAPTER_PERFDATA::default();
            let mut ask = D3DKMT_QUERYADAPTERINFO {
                hAdapter: open.hAdapter,
                Type: KMTQAITYPE_ADAPTERPERFDATA,
                pPrivateDriverData: &mut data as *mut _ as _,
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
            };
            let told = D3DKMTQueryAdapterInfo(&mut ask).is_ok();
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
            if told {
                // In tenths of a degree; 0 where the driver does not say.
                out.extend(Part::new(Sensor::Graphics, &crate::util::text(&d.Description), data.Temperature as f32 / 10.0));
            }
        }
    }
    Ok(out)
}

/// What a disk answers to a question, and how many bytes of it. Opened without any right to its contents.
fn ask(h: HANDLE, what: STORAGE_PROPERTY_ID) -> Option<([u64; 128], usize)> {
    let q = STORAGE_PROPERTY_QUERY { PropertyId: what, QueryType: PropertyStandardQuery, ..Default::default() };
    let (mut b, mut n) = ([0u64; 128], 0u32);
    unsafe { DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, Some(&mut n), None).ok()? };
    Some((b, (n as usize).min(size_of_val(&b))))
}
/// The answer as one of the structures of Windows, all of which are plain numbers.
fn told<T: Copy>(h: HANDLE, what: STORAGE_PROPERTY_ID) -> Option<T> {
    let (b, n) = ask(h, what)?;
    // `b` is aligned for all of them and `n` bytes of it were written.
    (n >= size_of::<T>() && align_of::<T>() <= align_of::<u64>()).then(|| unsafe { *(b.as_ptr() as *const T) })
}
fn disk(n: u32) -> Option<Part> {
    unsafe {
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{n}"));
        let h = Owned::new(CreateFileW(&path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?);
        // One with moving parts may be asleep, and asking could wake it.
        if told::<DEVICE_SEEK_PENALTY_DESCRIPTOR>(*h, StorageDeviceSeekPenaltyProperty)?.IncursSeekPenalty {
            return None;
        }
        let t = told::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>(*h, StorageDeviceTemperatureProperty)?;
        let first = (t.InfoCount > 0).then_some(t.TemperatureInfo[0])?;
        Part::new(Sensor::Disk, &model(*h).unwrap_or_default(), first.Temperature as f32)
    }
}
fn model(h: HANDLE) -> Option<String> {
    let (b, n) = ask(h, StorageDeviceProperty)?;
    let bytes: Vec<u8> = b.iter().flat_map(|x| x.to_ne_bytes()).take(n).collect();
    let at = offset_of!(STORAGE_DEVICE_DESCRIPTOR, ProductIdOffset);
    let at = u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize;
    // 0: it has no name.
    let name = bytes.get(at..).filter(|_| at > 0)?;
    Some(String::from_utf8_lossy(name.split(|c| *c == 0).next()?).trim().to_string())
}

/// The warmest zone the board tells of.
fn board() -> Option<Part> {
    unsafe {
        let mut q = PDH_HQUERY::default();
        if PdhOpenQueryW(None, 0, &mut q) != 0 {
            return None;
        }
        let kelvin = zones(q).into_iter().fold(0.0, f64::max);
        PdhCloseQuery(q);
        Part::new(Sensor::Board, "", (kelvin - 273.15) as f32)
    }
}
unsafe fn zones(q: PDH_HQUERY) -> Vec<f64> {
    unsafe {
        let mut c = PDH_HCOUNTER::default();
        if PdhAddEnglishCounterW(q, w!(r"\Thermal Zone Information(*)\Temperature"), 0, &mut c) != 0 || PdhCollectQueryData(q) != 0 {
            return vec![];
        }
        let (mut size, mut n) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, None);
        // The items come first and their names after them, hence bytes; as `u64`, so that they are aligned.
        let mut b = vec![0u64; size.div_ceil(8) as usize];
        if size == 0 || PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(b.as_mut_ptr() as _)) != 0 {
            return vec![];
        }
        let items = std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize);
        items.iter().filter(|i| matches!(i.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)).map(|i| i.FmtValue.Anonymous.doubleValue).collect()
    }
}

#[cfg(test)]
mod tests {
    /// Computers differ, and many say nothing: it must not fail, and must not make anything up.
    #[test]
    fn asking_is_harmless() {
        for _ in 0..3 {
            let all = super::read();
            println!("{all:?}");
            assert!(all.iter().all(|p| p.celsius > 0.0 && p.celsius <= 125.0), "{all:?}");
        }
    }
}
