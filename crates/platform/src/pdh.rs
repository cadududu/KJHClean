//! One of the counters Windows keeps, for all it counts at once.
use windows::core::*;
use windows::Win32::System::Performance::*;

pub struct Counter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
impl Counter {
    pub fn open(path: PCWSTR) -> Option<Counter> {
        unsafe {
            let mut c = Counter { query: Default::default(), counter: Default::default() };
            if PdhOpenQueryW(None, 0, &mut c.query) != 0 {
                // Nothing was opened, so nothing may be closed.
                std::mem::forget(c);
                return None;
            }
            (PdhAddEnglishCounterW(c.query, path, 0, &mut c.counter) == 0).then_some(c)
        }
    }
    /// What it says now of each thing. A rate says nothing until it was asked twice.
    pub fn read(&self) -> Vec<(String, f64)> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return vec![];
            }
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            // The items come first and their names after them, hence bytes; as `u64`, so that they are aligned.
            let mut b = vec![0u64; size.div_ceil(8) as usize];
            if size == 0 || PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, Some(b.as_mut_ptr() as _)) != 0 {
                return vec![];
            }
            let items = std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize);
            let good = items.iter().filter(|i| matches!(i.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA) && !i.szName.is_null());
            good.map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
        }
    }
}
impl Drop for Counter {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
