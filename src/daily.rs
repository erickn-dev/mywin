//! Coisas do dia a dia dos widgets: calendário, foco (pomodoro) e bateria dos aparelhos Bluetooth.
use std::ffi::c_void;
use std::sync::Mutex;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime};

pub type Day = (i32, u32, u32);
#[derive(Default)]
pub struct Daily { /** meses para frente ou para trás */ pub off: i32, pub note_from: usize, pub focus: Focus, pub power: Vec<Power> }
#[derive(Clone, PartialEq, Debug)]
pub struct Power { pub name: String, pub pct: u8 }

// ------------------------------------------------------------------ calendário
pub fn today() -> Day { let t = unsafe { let mut t: SYSTEMTIME = std::mem::zeroed(); GetLocalTime(&mut t); t }; (t.wYear as i32, t.wMonth as u32, t.wDay as u32) }
pub fn days_in(y: i32, m: u32) -> u32 { match m { 2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
/// 0 = domingo (congruência de Zeller, versão de Sakamoto).
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    let y = if m < 3 { y - 1 } else { y };
    (y + y / 4 - y / 100 + y / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1] + d as i32).rem_euclid(7) as u32
}
pub fn month(from: Day, off: i32) -> (i32, u32) { let n = from.0 * 12 + from.1 as i32 - 1 + off; (n.div_euclid(12), n.rem_euclid(12) as u32 + 1) }
/// Dia que está numa casa da grade de 7 colunas.
pub fn cell(from: Day, off: i32, i: usize) -> Option<Day> {
    let (y, m) = month(from, off);
    let d = i as i32 - weekday(y, m, 1) as i32 + 1;
    (d >= 1 && d <= days_in(y, m) as i32).then_some((y, m, d as u32))
}
pub fn to_unix(d: Day, h: u32, min: u32) -> u64 {
    unsafe {
        let l = SYSTEMTIME { wYear: d.0 as u16, wMonth: d.1 as u16, wDayOfWeek: 0, wDay: d.2 as u16, wHour: h as u16, wMinute: min as u16, wSecond: 0, wMilliseconds: 0 };
        let (mut u, mut f): (SYSTEMTIME, FILETIME) = std::mem::zeroed();
        if TzSpecificLocalTimeToSystemTime(std::ptr::null(), &l, &mut u) == 0 || SystemTimeToFileTime(&u, &mut f) == 0 { return 0 }
        (((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000_000).saturating_sub(11_644_473_600)
    }
}
/// (dia, hora, minuto) no fuso deste PC.
pub fn from_unix(t: u64) -> (Day, u32, u32) {
    unsafe {
        let v = (t + 11_644_473_600) * 10_000_000;
        let f = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        FileTimeToSystemTime(&f, &mut u);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l);
        ((l.wYear as i32, l.wMonth as u32, l.wDay as u32), l.wHour as u32, l.wMinute as u32)
    }
}
/// "14:30 dentista", "às 9h médico", "dentista 18h30": separa a hora do texto. Sem hora, vale 9:00.
pub fn split_time(s: &str) -> (u32, u32, String) {
    let words: Vec<&str> = s.split_whitespace().collect();
    let hour = |w: &str| -> Option<(u32, u32)> {
        let w = w.to_lowercase();
        let (h, m) = w.split_once([':', 'h'])?;
        let (h, m) = (h.parse::<u32>().ok()?, if m.is_empty() { 0 } else { m.trim_end_matches("min").parse::<u32>().ok()? });
        (h < 24 && m < 60).then_some((h, m))
    };
    let Some((i, (h, m))) = words.iter().enumerate().find_map(|(i, w)| hour(w).map(|t| (i, t))) else { return (9, 0, words.join(" ")) };
    let from = if i > 0 && ["às", "as", "à"].contains(&words[i - 1].to_lowercase().as_str()) { i - 1 } else { i };
    (h, m, words[..from].iter().chain(&words[i + 1..]).copied().collect::<Vec<_>>().join(" "))
}
/// Quando vai acontecer, para a lista de lembretes.
pub fn when(at: u64, now: u64) -> String {
    let l = at.saturating_sub(now).div_ceil(60);
    if l < 60 { return format!("em {l} min") }
    if l < 720 { return format!("em {} h {:02}", l / 60, l % 60) }
    let (d, h, m) = from_unix(at);
    format!("{:02}/{:02} {h:02}:{m:02}", d.2, d.1)
}

// ------------------------------------------------------------------------ foco
#[derive(Clone, PartialEq)]
pub struct Focus { pub len: u32, pub rest: bool, pub on: bool, end: u64, left: u32, pub done: u32 }
impl Default for Focus { fn default() -> Self { Focus { len: 25, rest: false, on: false, end: 0, left: 25 * 60, done: 0 } } }
impl Focus {
    pub fn total(&self) -> u32 { 60 * if !self.rest { self.len } else if self.len >= 50 { 10 } else { 5 } }
    pub fn left(&self, now: u64) -> u32 { if self.on { self.end.saturating_sub(now) as u32 } else { self.left } }
    /// Já saiu do começo?
    pub fn started(&self, now: u64) -> bool { self.on || self.rest || self.left(now) != self.total() }
    pub fn toggle(&mut self, now: u64) { if self.on { self.left = self.left(now); self.on = false } else { self.end = now + self.left as u64; self.on = true } }
    pub fn reset(&mut self) { self.on = false; self.rest = false; self.left = self.total() }
    pub fn cycle(&mut self) { self.len = match self.len { 25 => 50, 50 => 15, _ => 25 }; self.reset() }
    /// Acabou uma etapa? Do foco passa direto para a pausa; depois da pausa espera a pessoa recomeçar.
    pub fn tick(&mut self, now: u64) -> Option<(&'static str, &'static str)> {
        if !self.on || now < self.end { return None }
        self.rest ^= true;
        self.left = self.total();
        if self.rest { self.done += 1; self.end = now + self.left as u64; Some(("Foco concluído", "hora de uma pausa")) } else { self.on = false; Some(("Fim da pausa", "clique no widget para voltar ao foco")) }
    }
}

// -------------------------------------------------------------------- baterias
pub static POWER: Mutex<Option<Vec<Power>>> = Mutex::new(None);
#[repr(C)] struct Key { g: GUID, id: u32 }
/// Bateria que o Windows já conhece dos aparelhos Bluetooth ligados agora.
fn devices() -> Vec<Power> {
    let mut out: Vec<Power> = vec![];
    unsafe {
        let dll = LoadLibraryW(crate::canvas::wide("cfgmgr32.dll").as_ptr());
        if dll.is_null() { return out }
        type Size = unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32;
        type List = unsafe extern "system" fn(*const u16, *mut u16, u32, u32) -> u32;
        type Find = unsafe extern "system" fn(*mut u32, *const u16, u32) -> u32;
        type Prop = unsafe extern "system" fn(u32, *const Key, *mut u32, *mut c_void, *mut u32, u32) -> u32;
        let f = |n: &std::ffi::CStr| GetProcAddress(dll, n.as_ptr() as _);
        let (Some(size), Some(list), Some(find), Some(prop)) = (f(c"CM_Get_Device_ID_List_SizeW"), f(c"CM_Get_Device_ID_ListW"), f(c"CM_Locate_DevNodeW"), f(c"CM_Get_DevNode_PropertyW")) else { return out };
        let (size, list, find, prop): (Size, List, Find, Prop) = (std::mem::transmute(size), std::mem::transmute(list), std::mem::transmute(find), std::mem::transmute(prop));
        const BATTERY: Key = Key { g: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), id: 2 };
        const LINKED: Key = Key { g: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), id: 15 };
        const NAME: Key = Key { g: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), id: 10 };
        for bus in ["BTHENUM", "BTHLE", "BTHLEDEVICE"] {
            let (w, mut n) = (crate::canvas::wide(bus), 0u32);
            // 0x101: só os do barramento pedido e presentes agora
            if size(&mut n, w.as_ptr(), 0x101) != 0 || n < 2 { continue }
            let mut b = vec![0u16; n as usize];
            if list(w.as_ptr(), b.as_mut_ptr(), n, 0x101) != 0 { continue }
            for id in b.split(|c| *c == 0).filter(|s| !s.is_empty()) {
                let id: Vec<u16> = id.iter().copied().chain([0]).collect();
                let mut node = 0u32;
                if find(&mut node, id.as_ptr(), 0) != 0 { continue }
                let (mut kind, mut pct, mut len) = (0u32, 0u8, 1u32);
                if prop(node, &BATTERY, &mut kind, &mut pct as *mut _ as _, &mut len, 0) != 0 || pct > 100 { continue }
                let (mut on, mut len) = (0xFFu8, 1u32);
                if prop(node, &LINKED, &mut kind, &mut on as *mut _ as _, &mut len, 0) != 0 { on = 0xFF }
                if on == 0 { continue }
                let (mut s, mut len) = ([0u16; 128], 256u32);
                if prop(node, &NAME, &mut kind, s.as_mut_ptr() as _, &mut len, 0) != 0 { continue }
                let s = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(128)]);
                let name = s.trim_end_matches(" Hands-Free AG").trim_end_matches(" Hands-Free").trim_end_matches(" Avrcp Transport").trim().to_string();
                if !name.is_empty() && !out.iter().any(|p| p.name == name) { out.push(Power { name, pct }) }
            }
        }
    }
    out
}
pub fn scan(main: isize, msg: u32, w: usize) {
    std::thread::spawn(move || {
        *POWER.lock().unwrap() = Some(devices());
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(main as _, msg, w, 0) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendario() {
        assert_eq!(weekday(2026, 12, 28), 1);
        assert_eq!(weekday(2024, 2, 29), 4);
        assert_eq!((days_in(2024, 2), days_in(2026, 2), days_in(1900, 2)), (29, 28, 28));
        assert_eq!((month((2026, 12, 5), 1), month((2026, 1, 5), -1)), ((2027, 1), (2025, 12)));
        assert_eq!((cell((2026, 12, 1), 0, 2), cell((2026, 12, 1), 0, 1), cell((2026, 12, 1), 0, 33)), (Some((2026, 12, 1)), None, None));
        assert_eq!(from_unix(to_unix((2026, 12, 30), 14, 30)), ((2026, 12, 30), 14, 30));
    }
    #[test]
    fn horas() {
        for (s, r) in [("14:30 dentista", (14, 30, "dentista")), ("às 9h médico", (9, 0, "médico")), ("jantar às 18h30 com a Bia", (18, 30, "jantar com a Bia")), ("prova", (9, 0, "prova")), ("pagar 3 contas", (9, 0, "pagar 3 contas")), ("25:00 x", (9, 0, "25:00 x"))] {
            let (h, m, t) = split_time(s);
            assert_eq!((h, m, t.as_str()), r, "{s}");
        }
    }
    #[test]
    fn foco() {
        let mut f = Focus::default();
        f.toggle(1000);
        assert_eq!((f.left(1060), f.tick(1060).is_some()), (24 * 60, false));
        f.toggle(1060); // pausou: o tempo não anda
        assert_eq!(f.left(9999), 24 * 60);
        f.toggle(2000);
        assert_eq!(f.tick(2000 + 24 * 60).unwrap().0, "Foco concluído");
        assert!(f.rest && f.on && f.done == 1);
        assert_eq!(f.tick(2000 + 29 * 60).unwrap().0, "Fim da pausa");
        assert!(!f.on && !f.rest && f.left(0) == 25 * 60);
    }
    #[test]
    #[ignore]
    fn baterias() { println!("BATERIAS {:?}", devices()) }
}
