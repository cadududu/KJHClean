//! Processor, memory, disks, network traffic. Read only while something shows them.
use crate::pdh::Counter;
use smooth_core::family::{owner, Member};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    /// 0–1. `None`: nobody asked, or Windows does not say.
    pub gpu: Option<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    per_process: std::collections::HashMap<u32, u64>,
    process_total: u64,
    disks: Vec<Disk>,
    asked: Option<Instant>,
    answer: Option<Receiver<Vec<Disk>>>,
    /// Open only while somebody wants the load of the graphics card.
    engines: Option<Counter>,
}

/// Disks fill up slowly.
const DISKS: Duration = Duration::from_secs(10);

/// What a program has in memory for itself alone, the number of the Task Manager.
fn memory(p: HANDLE) -> u64 {
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX2::default();
        if GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32).is_ok() {
            return c.PrivateWorkingSetSize as u64;
        }
        // Windows before 22H2 only knows what was set aside, which is more and hardly ever moves.
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        c.PrivateUsage as u64
    }
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, gpu: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let gpu = if gpu {
            self.graphics()
        } else {
            self.engines = None;
            None
        };
        Stats { gpu, cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: self.disks(), down, up }
    }

    /// The same place the Task Manager looks.
    fn graphics(&mut self) -> Option<f32> {
        if self.engines.is_none() {
            self.engines = Counter::open(w!(r"\GPU Engine(*)\Utilization Percentage"));
        }
        let all = self.engines.as_ref()?.read();
        smooth_core::load::busiest(all.iter().map(|(n, v)| (n.as_str(), *v)))
    }

    /// One that is asleep takes seconds to answer, and everything else must not wait for it.
    fn disks(&mut self) -> Vec<Disk> {
        if self.answer.is_none() && self.asked.is_none_or(|t| t.elapsed() >= DISKS) {
            let (tx, rx) = channel();
            crate::util::thread("disks", move || {
                let _ = tx.send(disks());
            });
            (self.asked, self.answer) = (Some(Instant::now()), Some(rx));
        }
        if let Some(rx) = &self.answer {
            // The first time there is nothing to show meanwhile.
            let wait = Duration::from_millis(if self.disks.is_empty() { 200 } else { 0 });
            match rx.recv_timeout(wait) {
                Ok(d) => (self.disks, self.answer) = (d, None),
                Err(RecvTimeoutError::Disconnected) => self.answer = None,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.disks.clone()
    }

    /// The hungriest apps, each with its helpers added to it.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let mut out: Vec<Process> = vec![];
        let mut seen = std::collections::HashMap::new();
        let mut all = std::collections::HashMap::new();
        let mut spent = vec![];
        let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let memory = memory(p);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let used = ft(k) + ft(u);
                    let cpu = self.per_process.get(&pid).map_or(0.0, |old| used.saturating_sub(*old) as f32 / dt as f32);
                    seen.insert(pid, used);
                    // These open programs of every kind, which stay on their own.
                    let opener = pid == GetCurrentProcessId() || exe.to_lowercase().starts_with(&windows);
                    all.insert(pid, Member { parent: e.th32ParentProcessID, exe, born: ft(a), opener });
                    spent.push((pid, cpu, memory));
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        for (pid, cpu, memory) in spent {
            let exe = &all[&owner(&all, pid)].exe;
            if exe.is_empty() {
                continue;
            }
            match out.iter_mut().find(|o| o.exe.eq_ignore_ascii_case(exe)) {
                Some(o) => {
                    o.cpu += cpu;
                    o.memory += memory;
                }
                None => out.push(Process { exe: exe.clone(), cpu, memory }),
            }
        }
        self.per_process = seen;
        self.process_total = total;
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

pub fn disks() -> Vec<Disk> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| unsafe {
            let letter = (b'A' + i as u8) as char;
            let root = HSTRING::from(format!("{letter}:\\"));
            if GetDriveTypeW(&root) != FIXED {
                return None;
            }
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The list has to follow what programs really use, and not what they once set aside.
    #[test]
    fn memory_is_live() {
        const BIG: usize = 96 << 20;
        let me = || memory(unsafe { GetCurrentProcess() });
        let before = me();
        let mut v = vec![0u8; BIG];
        v.iter_mut().step_by(4096).for_each(|b| *b = 1);
        std::hint::black_box(&v);
        let during = me();
        drop(v);
        let after = me();
        assert!(before > 0 && during > before + BIG as u64 * 9 / 10, "{before} {during}");
        assert!(after < during - BIG as u64 / 2, "{during} {after}");
    }
    #[test]
    fn the_list_is_sorted_by_memory() {
        let mut s = Sampler::default();
        let now = s.sample(true);
        assert!(now.mem_used > 0 && now.mem_used < now.mem_total);
        assert!(now.gpu.is_none_or(|v| (0.0..=1.0).contains(&v)), "{now:?}");
        let mut turns = 0;
        while s.sample(false).disks.is_empty() {
            turns += 1;
            assert!(turns < 50, "no disk ever answered");
        }
        let top = s.top(6, true);
        assert!(!top.is_empty() && top.windows(2).all(|p| p[0].memory >= p[1].memory), "{top:?}");
    }
}
