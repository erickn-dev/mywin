//! Encaixe atrás dos ícones, monitores e detecção de janelas que cobrem a tela.
use crate::canvas::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::GetDpiForMonitor;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
pub struct Monitor { pub rc: RECT, pub work: RECT, pub dpi: u32, pub primary: bool }

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> i32 {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut mi) != 0 {
            let (mut dx, mut dy) = (96, 96);
            GetDpiForMonitor(m, 0, &mut dx, &mut dy);
            (*(l as *mut Vec<Monitor>)).push(Monitor { rc: mi.rcMonitor, work: mi.rcWork, dpi: dx, primary: mi.dwFlags & 1 != 0 });
        }
        1
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cb), &mut v as *mut _ as LPARAM) };
    v
}

pub fn progman() -> HWND { unsafe { FindWindowW(wide("Progman").as_ptr(), null()) } }

/// Devolve (janela-mãe, janela logo acima do wallpaper).
pub fn host() -> Option<(HWND, HWND)> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> i32 {
        if !FindWindowExW(h, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null()).is_null() {
            *(l as *mut HWND) = FindWindowExW(null_mut(), h, wide("WorkerW").as_ptr(), null());
            return 0;
        }
        1
    }
    unsafe {
        let pm = progman();
        if pm.is_null() { return None }
        let mut r = 0;
        SendMessageTimeoutW(pm, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut r);
        // Windows 11 24H2+: os ícones continuam dentro do Progman e o wallpaper entra logo abaixo deles.
        let view = FindWindowExW(pm, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null());
        if !view.is_null() { return Some((pm, view)) }
        let mut worker: HWND = null_mut();
        EnumWindows(Some(cb), &mut worker as *mut _ as LPARAM);
        Some((if worker.is_null() { pm } else { worker }, null_mut()))
    }
}

/// Para cada monitor, diz se uma janela maximizada ou em tela cheia esconde o desktop.
pub fn covered(mons: &[Monitor]) -> Vec<bool> {
    struct Ctx<'a> { mons: &'a [Monitor], out: Vec<bool>, pid: u32 }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> i32 {
        let c = &mut *(l as *mut Ctx);
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 { return 1 }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TRANSPARENT != 0 || (ex & WS_EX_LAYERED != 0 && ex & WS_EX_TOOLWINDOW != 0) { return 1 }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        for (i, m) in c.mons.iter().enumerate() {
            let w = m.work;
            if c.out[i] || r.left > w.left + 2 || r.top > w.top + 2 || r.right < w.right - 2 || r.bottom < w.bottom - 2 { continue }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            let mut cloak = 0u32;
            DwmGetWindowAttribute(h, 14, &mut cloak as *mut _ as _, 4);
            let mut cls = [0u16; 32];
            let n = GetClassNameW(h, cls.as_mut_ptr(), 32);
            let cls = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
            if pid != c.pid && cloak == 0 && cls != "Progman" && cls != "WorkerW" { c.out[i] = true }
        }
        1
    }
    unsafe {
        let mut c = Ctx { mons, out: vec![false; mons.len()], pid: GetCurrentProcessId() };
        EnumWindows(Some(cb), &mut c as *mut _ as LPARAM);
        c.out
    }
}
