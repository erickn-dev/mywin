//! CPU, RAM e GPU (contadores de desempenho do Windows).
use crate::canvas::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Stats { pub cpu: i32, pub ram: i32, pub gpu: Option<i32> }

pub struct Sampler { idle: u64, total: u64, query: isize, counter: isize, buf: Vec<u64> }

fn ft(f: FILETIME) -> u64 { (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 }

impl Sampler {
    pub fn new() -> Self {
        let (mut query, mut counter) = (0isize, 0isize);
        unsafe {
            if PdhOpenQueryW(null(), 0, &mut query) == 0 {
                let p = wide("\\GPU Engine(*engtype_3D)\\Utilization Percentage");
                if PdhAddEnglishCounterW(query, p.as_ptr(), 0, &mut counter) != 0 { counter = 0 }
                PdhCollectQueryData(query);
            }
        }
        let mut s = Sampler { idle: 0, total: 0, query, counter, buf: vec![] };
        s.cpu();
        s
    }
    fn cpu(&mut self) -> i32 {
        unsafe {
            let (mut i, mut k, mut u): (FILETIME, FILETIME, FILETIME) = std::mem::zeroed();
            GetSystemTimes(&mut i, &mut k, &mut u);
            let (idle, total) = (ft(i), ft(k) + ft(u));
            let (di, dt) = (idle - self.idle, (total - self.total).max(1));
            self.idle = idle;
            self.total = total;
            (100 - (di * 100 / dt) as i32).clamp(0, 100)
        }
    }
    fn gpu(&mut self) -> Option<i32> {
        if self.counter == 0 { return None }
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, null_mut());
            if size == 0 { return None }
            self.buf.resize(size as usize / 8 + 1, 0);
            let items = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, items) != 0 { return None }
            let sum: f64 = (0..n as usize).map(|i| (*items.add(i)).FmtValue).filter(|v| v.CStatus < 2).map(|v| v.Anonymous.doubleValue).sum();
            Some((sum.round() as i32).clamp(0, 100))
        }
    }
    pub fn sample(&mut self) -> Stats {
        let ram = unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            GlobalMemoryStatusEx(&mut m);
            m.dwMemoryLoad as i32
        };
        Stats { cpu: self.cpu(), ram, gpu: self.gpu() }
    }
}
