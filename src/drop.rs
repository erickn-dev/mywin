//! Recebe arrastar-e-soltar (OLE): passar um item sobre um app aberto traz a janela dele para a frente.
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{HWND, POINTL};
use windows_sys::Win32::System::Ole::{RegisterDragDrop, ReleaseStgMedium};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, ILFree, SHBindToParent, SHDoDragDrop, SHParseDisplayName};

type P = *mut c_void;
#[repr(C)]
struct Vt {
    qi: unsafe extern "system" fn(P, *const GUID, *mut P) -> i32,
    add: unsafe extern "system" fn(P) -> u32,
    rel: unsafe extern "system" fn(P) -> u32,
    enter: unsafe extern "system" fn(P, P, u32, POINTL, *mut u32) -> i32,
    over: unsafe extern "system" fn(P, u32, POINTL, *mut u32) -> i32,
    leave: unsafe extern "system" fn(P) -> i32,
    drop: unsafe extern "system" fn(P, P, u32, POINTL, *mut u32) -> i32,
}
#[repr(C)]
struct Target { vt: *const Vt }
unsafe impl Sync for Target {}

static VT: Vt = Vt { qi, add: one, rel: one, enter, over, leave, drop: on_drop };
static TARGET: Target = Target { vt: &VT };

unsafe extern "system" fn qi(this: P, id: *const GUID, out: *mut P) -> i32 {
    let i = &*id;
    // IUnknown e IDropTarget
    if (i.data1 == 0 || i.data1 == 0x122) && i.data2 == 0 && i.data3 == 0 && i.data4 == [0xC0, 0, 0, 0, 0, 0, 0, 0x46] { *out = this; 0 }
    else { *out = null_mut(); 0x8000_4002u32 as i32 }
}
unsafe extern "system" fn one(_: P) -> u32 { 1 }

/// Prefere "copiar", depois "atalho", depois "mover", conforme o que a origem permite.
fn choose(allowed: u32, can: bool) -> u32 { if !can { 0 } else if allowed & 1 != 0 { 1 } else if allowed & 4 != 0 { 4 } else { allowed & 2 } }

unsafe extern "system" fn enter(_: P, _: P, _: u32, p: POINTL, e: *mut u32) -> i32 { crate::drag_over(p.x, p.y, true); *e = choose(*e, crate::can_drop(p.x, p.y)); 0 }
unsafe extern "system" fn over(_: P, _: u32, p: POINTL, e: *mut u32) -> i32 { crate::drag_over(p.x, p.y, false); *e = choose(*e, crate::can_drop(p.x, p.y)); 0 }
unsafe extern "system" fn leave(_: P) -> i32 { crate::drag_end(); 0 }
unsafe extern "system" fn on_drop(_: P, data: P, _: u32, p: POINTL, e: *mut u32) -> i32 {
    let f = files(data);
    *e = choose(*e, !f.is_empty() && crate::can_drop(p.x, p.y));
    // "mover" faria a origem apagar o arquivo; aqui ele só é aberto
    if *e == 2 { *e = 0 }
    crate::drag_end();
    if !f.is_empty() { crate::dropped(p.x, p.y, f) }
    0
}

#[repr(C)]
struct Format { cf: u16, ptd: P, aspect: u32, index: i32, tymed: u32 }
#[repr(C)]
struct Medium { tymed: u32, h: P, unk: P }

unsafe fn files(data: P) -> Vec<String> {
    let mut v = vec![];
    if data.is_null() { return v }
    let f = Format { cf: 15, ptd: null_mut(), aspect: 1, index: -1, tymed: 1 }; // CF_HDROP
    let mut m = Medium { tymed: 0, h: null_mut(), unk: null_mut() };
    let get: unsafe extern "system" fn(P, *const Format, *mut Medium) -> i32 = std::mem::transmute(*(*(data as *const *const P)).add(3));
    if get(data, &f, &mut m) == 0 {
        for i in 0..DragQueryFileW(m.h as _, u32::MAX, null_mut(), 0) {
            let mut b = vec![0u16; DragQueryFileW(m.h as _, i, null_mut(), 0) as usize + 1];
            let n = DragQueryFileW(m.h as _, i, b.as_mut_ptr(), b.len() as u32);
            v.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        ReleaseStgMedium(&mut m as *mut _ as _);
    }
    v
}

pub fn register(h: HWND) { unsafe { RegisterDragDrop(h, &TARGET as *const _ as _) }; }

/// Começa a arrastar um arquivo para outro app. Só permite copiar ou criar atalho: o original nunca sai do lugar.
pub fn carry(h: HWND, path: &str) {
    OUT.store(true, std::sync::atomic::Ordering::Relaxed);
    haul(h, path);
    OUT.store(false, std::sync::atomic::Ordering::Relaxed);
}
/// O arquivo que está sendo arrastado saiu da própria notch.
pub static OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn haul(h: HWND, path: &str) {
    const FOLDER: GUID = GUID::from_u128(0x000214E6_0000_0000_C000_000000000046);
    const DATA: GUID = GUID::from_u128(0x0000010E_0000_0000_C000_000000000046);
    unsafe {
        let mut pidl = null_mut();
        if SHParseDisplayName(crate::canvas::wide(path).as_ptr(), null_mut(), &mut pidl, 0, null_mut()) < 0 || pidl.is_null() { return }
        let (mut dir, mut last): (P, _) = (null_mut(), null_mut());
        if SHBindToParent(pidl, &FOLDER, &mut dir, &mut last) >= 0 && !dir.is_null() {
            let vt = *(dir as *const *const P);
            let get: unsafe extern "system" fn(P, HWND, u32, *const P, *const GUID, *mut u32, *mut P) -> i32 = std::mem::transmute(*vt.add(10));
            let (item, mut data): (P, P) = (last as P, null_mut());
            if get(dir, h, 1, &item, &DATA, null_mut(), &mut data) >= 0 && !data.is_null() {
                let mut e = 0;
                SHDoDragDrop(h, data, null_mut(), 5, &mut e);
                let rel: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(*(*(data as *const *const P)).add(2));
                rel(data);
            }
            let rel: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(*vt.add(2));
            rel(dir);
        }
        ILFree(pidl);
    }
}
