//! Volume e rede. COM chamado direto pela vtable, para não carregar uma biblioteca inteira.
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry, MIB_IFROW};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoTaskMemFree};

type P = *mut c_void;
unsafe fn vt<T: Copy>(o: P, i: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const P)).add(i)) }
unsafe fn release(o: P) { if !o.is_null() { vt::<unsafe extern "system" fn(P) -> u32>(o, 2)(o); } }

/// Executa com o IAudioEndpointVolume da saída padrão.
fn endpoint<R>(f: impl FnOnce(P) -> Option<R>) -> Option<R> { device(GUID::from_u128(0x5CDF2C82_841E_4546_9722_0CF74078229A), f) }
fn device<R>(iid: GUID, f: impl FnOnce(P) -> Option<R>) -> Option<R> {
    const CLSID: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    const IID_ENUM: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    unsafe {
        let (mut en, mut dev, mut vol): (P, P, P) = (null_mut(), null_mut(), null_mut());
        CoCreateInstance(&CLSID, null_mut(), 23, &IID_ENUM, &mut en);
        if en.is_null() { return None }
        vt::<unsafe extern "system" fn(P, i32, i32, *mut P) -> i32>(en, 4)(en, 0, 1, &mut dev);
        if !dev.is_null() { vt::<unsafe extern "system" fn(P, *const GUID, u32, P, *mut P) -> i32>(dev, 3)(dev, &iid, 23, null_mut(), &mut vol); }
        let r = if vol.is_null() { None } else { f(vol) };
        release(vol);
        release(dev);
        release(en);
        r
    }
}

/// (volume em %, mudo)
pub fn volume() -> Option<(i32, bool)> {
    endpoint(|v| unsafe {
        let (mut l, mut m) = (0f32, 0i32);
        let a = vt::<unsafe extern "system" fn(P, *mut f32) -> i32>(v, 9)(v, &mut l);
        let b = vt::<unsafe extern "system" fn(P, *mut i32) -> i32>(v, 15)(v, &mut m);
        (a == 0 && b == 0).then_some(((l * 100.0).round() as i32, m != 0))
    })
}
pub fn set_volume(pct: i32) {
    endpoint(|v| unsafe {
        vt::<unsafe extern "system" fn(P, f32, *const GUID) -> i32>(v, 7)(v, pct.clamp(0, 100) as f32 / 100.0, std::ptr::null());
        if pct > 0 { vt::<unsafe extern "system" fn(P, i32, *const GUID) -> i32>(v, 14)(v, 0, std::ptr::null()); }
        Some(())
    });
}

/// Uma saída de som ligada ao PC.
#[derive(Clone, PartialEq, Debug)]
pub struct Out { id: Vec<u16>, pub name: String, pub on: bool }

unsafe fn dev_id(d: P) -> Vec<u16> {
    let mut s: *mut u16 = null_mut();
    if vt::<unsafe extern "system" fn(P, *mut *mut u16) -> i32>(d, 5)(d, &mut s) < 0 || s.is_null() { return vec![] }
    let n = (0..).take_while(|&i| *s.add(i) != 0).count();
    let v = std::slice::from_raw_parts(s, n + 1).to_vec();
    CoTaskMemFree(s as _);
    v
}
/// "Fones de ouvido (Realtek Audio)" vira "Fones de ouvido".
fn short(s: &str) -> String { s.split(" (").next().unwrap_or(s).trim().to_string() }
pub fn outputs() -> Vec<Out> {
    let mut out: Vec<Out> = vec![];
    unsafe {
        let (mut en, mut col, mut cur): (P, P, P) = (null_mut(), null_mut(), null_mut());
        CoCreateInstance(&GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E), null_mut(), 23, &GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6), &mut en);
        if en.is_null() { return out }
        vt::<unsafe extern "system" fn(P, i32, i32, *mut P) -> i32>(en, 4)(en, 0, 1, &mut cur);
        let now = if cur.is_null() { vec![] } else { dev_id(cur) };
        vt::<unsafe extern "system" fn(P, i32, u32, *mut P) -> i32>(en, 3)(en, 0, 1, &mut col);
        let mut n = 0u32;
        if !col.is_null() { vt::<unsafe extern "system" fn(P, *mut u32) -> i32>(col, 3)(col, &mut n); }
        for i in 0..n {
            let (mut d, mut st): (P, P) = (null_mut(), null_mut());
            vt::<unsafe extern "system" fn(P, u32, *mut P) -> i32>(col, 4)(col, i, &mut d);
            if d.is_null() { continue }
            let id = dev_id(d);
            vt::<unsafe extern "system" fn(P, u32, *mut P) -> i32>(d, 4)(d, 0, &mut st);
            let mut name = String::new();
            if !st.is_null() {
                // PROPVARIANT: o tipo nos 2 primeiros bytes e o ponteiro no oitavo; 31 é texto
                #[repr(C)] struct Key { g: GUID, id: u32 }
                let key = Key { g: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), id: 14 };
                let mut v = [0u64; 3];
                if vt::<unsafe extern "system" fn(P, *const Key, *mut u64) -> i32>(st, 5)(st, &key, v.as_mut_ptr()) >= 0 && v[0] as u16 == 31 && v[1] != 0 {
                    let s = v[1] as *const u16;
                    let n = (0..).take_while(|&i| *s.add(i) != 0).count();
                    name = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
                    CoTaskMemFree(s as _);
                }
            }
            if !id.is_empty() && !name.is_empty() { out.push(Out { on: id == now, id, name }) }
            release(st);
            release(d);
        }
        release(col);
        release(cur);
        release(en);
    }
    // o nome curto só serve se não confundir duas saídas
    let full: Vec<String> = out.iter().map(|o| o.name.clone()).collect();
    for (i, o) in out.iter_mut().enumerate() { let s = short(&full[i]); if full.iter().filter(|f| short(f) == s).count() == 1 { o.name = s } }
    out
}
/// Troca a saída padrão. O Windows não oferece isso oficialmente; é a mesma interface que o painel de som usa.
pub fn set_output(o: &Out) -> bool {
    unsafe {
        let mut p: P = null_mut();
        CoCreateInstance(&GUID::from_u128(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9), null_mut(), 23, &GUID::from_u128(0xF8679F50_850A_41CF_9C72_430F290290C8), &mut p);
        if p.is_null() { return false }
        // som em geral, música e chamadas
        let ok = (0..3).all(|role| vt::<unsafe extern "system" fn(P, *const u16, i32) -> i32>(p, 13)(p, o.id.as_ptr(), role) >= 0);
        release(p);
        ok
    }
}

pub fn set_mute(on: bool) { endpoint(|v| unsafe { vt::<unsafe extern "system" fn(P, i32, *const GUID) -> i32>(v, 14)(v, on as i32, std::ptr::null()); Some(()) }); }

#[derive(Clone, PartialEq)]
pub struct Chan { pub exe: String, pub name: String, pub vol: f32, pub mute: bool }

/// Percorre os apps que estão usando som: (executável, controle de volume).
fn each_session(mut f: impl FnMut(String, P)) {
    type Get = unsafe extern "system" fn(P, *mut P) -> i32;
    type Num = unsafe extern "system" fn(P, *mut i32) -> i32;
    type Qi = unsafe extern "system" fn(P, *const GUID, *mut P) -> i32;
    device(GUID::from_u128(0x77AA99A0_1BD6_484F_8BC7_2C654C9A9B6F), |m| unsafe {
        let mut en: P = null_mut();
        if vt::<Get>(m, 5)(m, &mut en) < 0 || en.is_null() { return None }
        let mut n = 0;
        vt::<Num>(en, 3)(en, &mut n);
        for i in 0..n {
            let (mut c, mut c2, mut v): (P, P, P) = (null_mut(), null_mut(), null_mut());
            if vt::<unsafe extern "system" fn(P, i32, *mut P) -> i32>(en, 4)(en, i, &mut c) < 0 || c.is_null() { continue }
            let (mut state, mut pid) = (2, 0);
            vt::<Num>(c, 3)(c, &mut state);
            vt::<Qi>(c, 0)(c, &GUID::from_u128(0xBFB7FF88_7239_4FC9_8FA2_07C950BE9C6D), &mut c2);
            vt::<Qi>(c, 0)(c, &GUID::from_u128(0x87CE5498_68D6_44E5_9215_6DA47EF883D8), &mut v);
            if !c2.is_null() { vt::<Num>(c2, 14)(c2, &mut pid); }
            if state != 2 && pid != 0 && !v.is_null() { let e = crate::bar::exe_of(pid as u32); if !e.is_empty() { f(e, v) } }
            release(v);
            release(c2);
            release(c);
        }
        release(en);
        Some(())
    });
}
pub fn sessions() -> Vec<Chan> {
    let mut out: Vec<Chan> = vec![];
    each_session(|exe, v| unsafe {
        if out.iter().any(|c| c.exe.eq_ignore_ascii_case(&exe)) { return }
        let (mut l, mut m) = (0f32, 0i32);
        vt::<unsafe extern "system" fn(P, *mut f32) -> i32>(v, 4)(v, &mut l);
        vt::<unsafe extern "system" fn(P, *mut i32) -> i32>(v, 6)(v, &mut m);
        let s = std::path::Path::new(&exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut c = s.chars();
        let name = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        out.push(Chan { exe, name, vol: l, mute: m != 0 });
    });
    out.sort_by_key(|c| c.name.to_lowercase());
    out
}
pub fn set_session(app: &str, vol: Option<f32>, mute: Option<bool>) {
    each_session(|exe, v| unsafe {
        if !exe.eq_ignore_ascii_case(app) { return }
        if let Some(x) = vol { vt::<unsafe extern "system" fn(P, f32, *const GUID) -> i32>(v, 3)(v, x.clamp(0.0, 1.0), std::ptr::null()); }
        if let Some(m) = mute { vt::<unsafe extern "system" fn(P, i32, *const GUID) -> i32>(v, 5)(v, m as i32, std::ptr::null()); }
    });
}

/// 0 sem rede, 1 Wi-Fi, 2 cabo. Só consulta a tabela de rotas local; nada é enviado.
pub fn network() -> u8 {
    unsafe {
        let mut i = 0;
        if GetBestInterface(u32::from_le_bytes([8, 8, 8, 8]), &mut i) != 0 { return 0 }
        let mut r: MIB_IFROW = std::mem::zeroed();
        r.dwIndex = i;
        if GetIfEntry(&mut r) != 0 { return 2 }
        if r.dwType == 71 { 1 } else { 2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Lista as saídas deste PC sem trocar nada: cargo test saidas -- --nocapture --ignored
    #[test]
    #[ignore]
    fn saidas() {
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        let v = outputs();
        for o in &v { println!("SAIDA {} | em uso: {}", o.name, o.on) }
        assert!(!v.is_empty());
    }
}
