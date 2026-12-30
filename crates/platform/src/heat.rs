//! How warm things are, as far as Windows tells any program: no driver, no administrator.
//! The processor's own sensor is not among them. When Core Temp is open, which has a driver, it is asked instead.
use smooth_core::heat::{core_temp, health, sct, statistics, Part, Sensor, SHARED};
use std::mem::{offset_of, size_of};
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::IO::DeviceIoControl;

pub fn read() -> Vec<Part> {
    let mut all: Vec<Part> = processor().into_iter().collect();
    all.extend(graphics().unwrap_or_default());
    let letters = letters();
    let disks = (0..16).filter_map(|n| Some(Part { letters: letters.iter().filter(|l| l.1 == n).map(|l| l.0).collect(), ..disk(n)? }));
    let mut disks: Vec<Part> = disks.collect();
    // The one with Windows first, those without a letter last.
    disks.sort_by_key(|d| d.letters.first().copied().unwrap_or('['));
    all.extend(disks);
    all.extend(board());
    all
}

/// What Core Temp shares with every program while it is open. Only looked at.
fn processor() -> Option<Part> {
    unsafe {
        let open = [w!("CoreTempMappingObjectEx"), w!("CoreTempMappingObject")].into_iter().find_map(|n| OpenFileMappingW(FILE_MAP_READ.0, false, n).ok())?;
        let open = Owned::new(open);
        // Fails when there is less than that.
        let at = MapViewOfFile(*open, FILE_MAP_READ, 0, 0, SHARED);
        if at.Value.is_null() {
            return None;
        }
        // Core Temp goes on writing meanwhile, so this is a copy.
        let mut b = vec![0u8; SHARED];
        std::ptr::copy_nonoverlapping(at.Value as *const u8, b.as_mut_ptr(), SHARED);
        let _ = UnmapViewOfFile(at);
        Part::new(Sensor::Processor, "", core_temp(&b)?)
    }
}

/// Which letter is on which disk.
fn letters() -> Vec<(char, u32)> {
    let there = unsafe { GetLogicalDrives() };
    let of = |l: char| unsafe {
        let root = HSTRING::from(format!(r"{l}:\"));
        // Only what can be taken out and what is built in. A place on the network has no disk, and asking for it can take long.
        if !matches!(GetDriveTypeW(&root), 2 | 3) {
            return None;
        }
        let h = Owned::new(CreateFileW(&HSTRING::from(format!(r"\\.\{l}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?);
        let (mut d, mut n) = (STORAGE_DEVICE_NUMBER::default(), 0u32);
        DeviceIoControl(*h, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, Some(&mut d as *mut _ as _), size_of_val(&d) as u32, Some(&mut n), None).ok()?;
        Some((l, d.DeviceNumber))
    };
    ('A'..='Z').enumerate().filter(|(i, _)| there >> i & 1 == 1).filter_map(|(_, l)| of(l)).collect()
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
        let t = told::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>(*h, StorageDeviceTemperatureProperty).filter(|t| t.InfoCount > 0).map(|t| t.TemperatureInfo[0].Temperature as f32);
        // Not every disk answers Windows itself, but most keep notes that it can fetch.
        let t = t
            .filter(|t| *t > 0.0)
            .or_else(|| health(&log(*h, ProtocolTypeNvme, NVMeDataTypeLogPage.0, 2, 0)?))
            .or_else(|| sct(&log(*h, ProtocolTypeAta, AtaDataTypeLogPage.0, 0xe0, 0)?))
            .or_else(|| statistics(&log(*h, ProtocolTypeAta, AtaDataTypeLogPage.0, 4, 5)?))?;
        Part::new(Sensor::Disk, &model(*h).unwrap_or_default(), t)
    }
}
/// One page of the notes a disk keeps about itself. Windows allows this without any right to its contents.
fn log(h: HANDLE, language: STORAGE_PROTOCOL_TYPE, kind: i32, which: u32, page: u32) -> Option<[u8; PAGE]> {
    #[repr(C)]
    struct Asked {
        property: STORAGE_PROPERTY_ID,
        query: STORAGE_QUERY_TYPE,
        what: STORAGE_PROTOCOL_SPECIFIC_DATA,
        page: [u8; PAGE],
    }
    let head = size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>();
    let what = STORAGE_PROTOCOL_SPECIFIC_DATA {
        ProtocolType: language,
        DataType: kind as u32,
        ProtocolDataRequestValue: which,
        ProtocolDataRequestSubValue: page,
        ProtocolDataOffset: head as u32,
        ProtocolDataLength: PAGE as u32,
        ..Default::default()
    };
    let mut b = Asked { property: StorageDeviceProtocolSpecificProperty, query: PropertyStandardQuery, what, page: [0; PAGE] };
    let (at, long, mut n) = (&mut b as *mut Asked, size_of::<Asked>() as u32, 0u32);
    // The answer comes back in the place of the question, laid out the same way.
    unsafe { DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(at as _), long, Some(at as _), long, Some(&mut n), None).ok()? };
    (n == long && b.what.ProtocolDataOffset as usize == head && b.what.ProtocolDataLength as usize >= PAGE).then_some(b.page)
}
const PAGE: usize = 512;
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
    let zones = crate::pdh::Counter::open(w!(r"\Thermal Zone Information(*)\Temperature"))?.read();
    let kelvin = zones.into_iter().map(|z| z.1).fold(0.0, f64::max);
    Part::new(Sensor::Board, "", (kelvin - 273.15) as f32)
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
