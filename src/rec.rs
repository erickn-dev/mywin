//! Gravação da tela em MP4 (H.264 + AAC) com o Media Foundation do Windows; usa o codificador da placa de vídeo quando ela tem um.
use crate::canvas::{dib, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static LIVE: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static SECS: AtomicU64 = AtomicU64::new(0);
pub static DONE: Mutex<Option<Result<String, String>>> = Mutex::new(None);
static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
const FPS: u64 = 20;

pub fn on() -> bool { LIVE.load(Ordering::Relaxed) }
pub fn secs() -> u64 { SECS.load(Ordering::Relaxed) }
pub fn stop() { STOP.store(true, Ordering::Relaxed) }
/// Ao sair do MyWin: espera o arquivo ser fechado, senão o vídeo não abre.
pub fn finish() { stop(); let w = WORKER.lock().ok().and_then(|mut w| w.take()); if let Some(w) = w { let _ = w.join(); } }

pub fn start(main: isize, msg: u32, area: RECT, sound: bool) {
    if LIVE.swap(true, Ordering::SeqCst) { return }
    STOP.store(false, Ordering::Relaxed);
    SECS.store(0, Ordering::Relaxed);
    let r = [area.left, area.top, area.right - area.left, area.bottom - area.top];
    let t = std::thread::spawn(move || {
        let path = file();
        let got = path.as_ref().map_err(|e| e.clone()).and_then(|p| {
            let r = run(p, r[2], r[3], sound, &mut Screen::new(r));
            // gravação que falhou não deixa um arquivo quebrado para trás
            if r.is_err() { let _ = std::fs::remove_file(p); }
            r.map(|_| p.clone())
        });
        *DONE.lock().unwrap() = Some(got);
        LIVE.store(false, Ordering::SeqCst);
        unsafe { PostMessageW(main as HWND, msg, 0, 0) };
    });
    if let Ok(mut w) = WORKER.lock() { *w = Some(t) }
}
fn file() -> Result<String, String> {
    let dir = crate::finder::folder(0x18989B1D_99B5_455B_841C_AB7C74E4DDFC).ok_or("não achei a pasta Vídeos")?.join("MyWin");
    std::fs::create_dir_all(&dir).map_err(|_| "não consegui criar a pasta em Vídeos")?;
    let ((y, m, d), h, mi) = crate::daily::from_unix(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    let base = format!("Gravação {y}-{m:02}-{d:02} {h:02}h{mi:02}");
    let p = (1..).map(|n| dir.join(if n == 1 { format!("{base}.mp4") } else { format!("{base} ({n}).mp4") })).find(|p| !p.exists()).unwrap();
    Ok(p.to_string_lossy().into_owned())
}

/// De onde vêm os quadros; nos testes, uma imagem inventada.
trait Source { fn frame(&mut self, out: *mut u32); }
struct Screen { dc: HDC, bmp: HBITMAP, bits: *mut u32, r: [i32; 4] }
impl Screen { fn new(r: [i32; 4]) -> Self { unsafe { let dc = CreateCompatibleDC(null_mut()); let (bmp, bits) = dib(dc, r[2], r[3]); SelectObject(dc, bmp as _); Screen { dc, bmp, bits, r } } } }
impl Drop for Screen { fn drop(&mut self) { unsafe { DeleteDC(self.dc); DeleteObject(self.bmp as _); } } }
impl Source for Screen {
    fn frame(&mut self, out: *mut u32) {
        unsafe {
            if self.bits.is_null() { return }
            let [x, y, w, h] = self.r;
            let s = GetDC(null_mut());
            BitBlt(self.dc, 0, 0, w, h, s, x, y, SRCCOPY);
            ReleaseDC(null_mut(), s);
            // o ponteiro do mouse não vem junto na cópia da tela
            let mut c: CURSORINFO = std::mem::zeroed();
            c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
            if GetCursorInfo(&mut c) != 0 && c.flags == CURSOR_SHOWING {
                let mut i: ICONINFO = std::mem::zeroed();
                if GetIconInfo(c.hCursor, &mut i) != 0 {
                    DrawIconEx(self.dc, c.ptScreenPos.x - x - i.xHotspot as i32, c.ptScreenPos.y - y - i.yHotspot as i32, c.hCursor, 0, 0, 0, null_mut(), DI_NORMAL);
                    DeleteObject(i.hbmMask as _);
                    if !i.hbmColor.is_null() { DeleteObject(i.hbmColor as _); }
                }
            }
            GdiFlush();
            std::ptr::copy_nonoverlapping(self.bits, out, (w * h) as usize);
        }
    }
}

type P = *mut c_void;
unsafe fn vt<T: Copy>(o: P, i: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const P)).add(i)) }
/// Ponteiro COM liberado sozinho.
struct Com(P);
impl Drop for Com { fn drop(&mut self) { if !self.0.is_null() { unsafe { vt::<unsafe extern "system" fn(P) -> u32>(self.0, 2)(self.0) }; } } }
impl Com {
    fn new(f: impl FnOnce(*mut P) -> i32) -> Option<Com> { let mut p = null_mut(); let r = f(&mut p); (r >= 0 && !p.is_null()).then_some(Com(p)) }
    fn u32(&self, k: u128, v: u32) { unsafe { vt::<unsafe extern "system" fn(P, *const GUID, u32) -> i32>(self.0, 21)(self.0, &GUID::from_u128(k), v) }; }
    fn pair(&self, k: u128, a: u32, b: u32) { unsafe { vt::<unsafe extern "system" fn(P, *const GUID, u64) -> i32>(self.0, 22)(self.0, &GUID::from_u128(k), (a as u64) << 32 | b as u64) }; }
    fn guid(&self, k: u128, v: u128) { unsafe { vt::<unsafe extern "system" fn(P, *const GUID, *const GUID) -> i32>(self.0, 24)(self.0, &GUID::from_u128(k), &GUID::from_u128(v)) }; }
}

const MAJOR: u128 = 0x48EBA18E_F8C9_4687_BF11_0A74C9F96A8F;
const SUB: u128 = 0xF7E34C9A_42E8_4714_B74B_CB29D72C35E5;
const VIDEO: u128 = 0x73646976_0000_0010_8000_00AA00389B71;
const AUDIO: u128 = 0x73647561_0000_0010_8000_00AA00389B71;
const RATE: u128 = 0x5FAEEAE7_0290_4C31_9E8A_C534F68D9DBA;
const CHANS: u128 = 0x37E48BF5_645E_4C5B_89DE_ADA9E29B696A;
const BITS: u128 = 0xF2DEB57F_40FA_4764_AA33_ED4F2D1FF669;
const BYTES: u128 = 0x1AAB75C8_CFEF_451C_AB95_AC034B8E1731;

struct Mf { buffer: unsafe extern "system" fn(u32, *mut P) -> i32, sample: unsafe extern "system" fn(*mut P) -> i32 }
impl Mf {
    unsafe fn write(&self, w: &Com, stream: u32, len: usize, at: u64, dur: u64, fill: impl FnOnce(*mut u8)) -> bool {
        let Some(b) = Com::new(|p| (self.buffer)(len as u32, p)) else { return false };
        let mut d: *mut u8 = null_mut();
        if vt::<unsafe extern "system" fn(P, *mut *mut u8, *mut u32, *mut u32) -> i32>(b.0, 3)(b.0, &mut d, null_mut(), null_mut()) < 0 || d.is_null() { return false }
        fill(d);
        vt::<unsafe extern "system" fn(P) -> i32>(b.0, 4)(b.0);
        vt::<unsafe extern "system" fn(P, u32) -> i32>(b.0, 6)(b.0, len as u32);
        let Some(s) = Com::new(|p| (self.sample)(p)) else { return false };
        vt::<unsafe extern "system" fn(P, i64) -> i32>(s.0, 36)(s.0, at as i64);
        vt::<unsafe extern "system" fn(P, i64) -> i32>(s.0, 38)(s.0, dur as i64);
        vt::<unsafe extern "system" fn(P, P) -> i32>(s.0, 42)(s.0, b.0);
        vt::<unsafe extern "system" fn(P, u32, P) -> i32>(w.0, 6)(w.0, stream, s.0) >= 0
    }
}

/// O que está saindo na caixa de som, já em 48 kHz, 16 bits e estéreo.
struct Sound { client: Com, cap: Com }
impl Sound {
    fn new() -> Option<Sound> {
        unsafe {
            let en = Com::new(|p| CoCreateInstance(&GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E), null_mut(), 23, &GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6), p))?;
            let dev = Com::new(|p| vt::<unsafe extern "system" fn(P, i32, i32, *mut P) -> i32>(en.0, 4)(en.0, 0, 0, p))?;
            let client = Com::new(|p| vt::<unsafe extern "system" fn(P, *const GUID, u32, P, *mut P) -> i32>(dev.0, 3)(dev.0, &GUID::from_u128(0x1CB9AD4C_DBFA_4C32_B178_C2F568A703B2), 23, null_mut(), p))?;
            // WAVEFORMATEX: PCM, 2 canais, 48000 Hz, 192000 bytes/s, bloco de 4, 16 bits
            let f: [u16; 9] = [1, 2, 48000, 0, (192000u32 & 0xFFFF) as u16, (192000u32 >> 16) as u16, 4, 16, 0];
            // o que está tocando + conversão automática de formato, com 1 s de folga
            if vt::<unsafe extern "system" fn(P, i32, u32, i64, i64, *const u16, *const GUID) -> i32>(client.0, 3)(client.0, 0, 0x0002_0000 | 0x8000_0000 | 0x0800_0000, 10_000_000, 0, f.as_ptr(), null()) < 0 { return None }
            let cap = Com::new(|p| vt::<unsafe extern "system" fn(P, *const GUID, *mut P) -> i32>(client.0, 14)(client.0, &GUID::from_u128(0xC8ADBD64_E71E_48A0_A4DE_185C395CD317), p))?;
            if vt::<unsafe extern "system" fn(P) -> i32>(client.0, 10)(client.0) < 0 { return None }
            Some(Sound { client, cap })
        }
    }
    fn drain(&self, out: &mut Vec<u32>) {
        unsafe {
            loop {
                let (mut d, mut n, mut fl): (*mut u32, u32, u32) = (null_mut(), 0, 0);
                let r = vt::<unsafe extern "system" fn(P, *mut *mut u32, *mut u32, *mut u32, *mut u64, *mut u64) -> i32>(self.cap.0, 3)(self.cap.0, &mut d, &mut n, &mut fl, null_mut(), null_mut());
                if r != 0 || n == 0 { return }
                if fl & 2 != 0 || d.is_null() { out.resize(out.len() + n as usize, 0) } else { out.extend_from_slice(std::slice::from_raw_parts(d, n as usize)) }
                vt::<unsafe extern "system" fn(P, u32) -> i32>(self.cap.0, 4)(self.cap.0, n);
            }
        }
    }
}
impl Drop for Sound { fn drop(&mut self) { unsafe { vt::<unsafe extern "system" fn(P) -> i32>(self.client.0, 11)(self.client.0) }; } }

fn run(path: &str, w: i32, h: i32, sound: bool, src: &mut dyn Source) -> Result<(), String> {
    unsafe {
        CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
        let r = encode(path, w, h, sound, src);
        CoUninitialize();
        r
    }
}
unsafe fn encode(path: &str, w: i32, h: i32, sound: bool, src: &mut dyn Source) -> Result<(), String> {
    let missing = || "falta o Media Foundation neste Windows".to_string();
    let (a, b) = (LoadLibraryW(wide("mfplat.dll").as_ptr()), LoadLibraryW(wide("mfreadwrite.dll").as_ptr()));
    if a.is_null() || b.is_null() { return Err(missing()) }
    let f = |d, n: &std::ffi::CStr| GetProcAddress(d, n.as_ptr() as _).ok_or_else(missing);
    let startup: unsafe extern "system" fn(u32, u32) -> i32 = std::mem::transmute(f(a, c"MFStartup")?);
    let shutdown: unsafe extern "system" fn() -> i32 = std::mem::transmute(f(a, c"MFShutdown")?);
    let attrs: unsafe extern "system" fn(*mut P, u32) -> i32 = std::mem::transmute(f(a, c"MFCreateAttributes")?);
    let kind: unsafe extern "system" fn(*mut P) -> i32 = std::mem::transmute(f(a, c"MFCreateMediaType")?);
    let mf = Mf { buffer: std::mem::transmute(f(a, c"MFCreateMemoryBuffer")?), sample: std::mem::transmute(f(a, c"MFCreateSample")?) };
    let writer: unsafe extern "system" fn(*const u16, P, P, *mut P) -> i32 = std::mem::transmute(f(b, c"MFCreateSinkWriterFromURL")?);
    if startup(0x0002_0070, 0) < 0 { return Err(missing()) }
    let r = (|| {
        // com a placa primeiro; se o codificador dela recusar, vai pelo processador
        let (sw, stream) = [1u32, 0].iter().find_map(|&hw| {
            let opt = Com::new(|p| attrs(p, 1))?;
            opt.u32(0xA634A91C_822B_41B9_A494_4DE4643612B0, hw);
            let sw = Com::new(|p| writer(wide(path).as_ptr(), null_mut(), opt.0, p))?;
            let (out, inp) = (Com::new(|p| kind(p))?, Com::new(|p| kind(p))?);
            for m in [&out, &inp] {
                m.guid(MAJOR, VIDEO);
                m.u32(0xE2724BB8_E676_4806_B4B2_A8D6EFB44CCD, 2); // quadro inteiro, sem entrelaçar
                m.pair(0x1652C33D_D6B2_4012_B834_72030849A37D, (w & !1) as u32, (h & !1) as u32);
                m.pair(0xC459A2E8_3D2C_4E44_B132_FEE5156C7BB0, FPS as u32, 1);
                m.pair(0xC6376A1E_8D0A_4027_BE45_6D9A0AD39BB6, 1, 1);
            }
            out.guid(SUB, 0x34363248_0000_0010_8000_00AA00389B71);
            out.u32(0x20332624_FB0D_4D9E_BD0D_CBF6786C102E, (w as u32 * h as u32 * 4).clamp(2_000_000, 12_000_000));
            inp.guid(SUB, 0x00000016_0000_0010_8000_00AA00389B71);
            inp.u32(0x644B4E48_1E02_4516_B0EB_C01CA9D49AC6, (w & !1) as u32 * 4);
            let mut n = 0u32;
            let add = vt::<unsafe extern "system" fn(P, P, *mut u32) -> i32>(sw.0, 3);
            let set = vt::<unsafe extern "system" fn(P, u32, P, P) -> i32>(sw.0, 4);
            (add(sw.0, out.0, &mut n) >= 0 && set(sw.0, n, inp.0, null_mut()) >= 0).then_some((sw, n))
        }).ok_or("o codificador de vídeo não aceitou a tela")?;
        // o som é opcional: sem ele, grava só a imagem
        let sound = if sound { Sound::new() } else { None };
        let voice = sound.as_ref().and_then(|_| {
            let (out, inp) = (Com::new(|p| kind(p))?, Com::new(|p| kind(p))?);
            for m in [&out, &inp] { m.guid(MAJOR, AUDIO); m.u32(RATE, 48000); m.u32(CHANS, 2); m.u32(BITS, 16) }
            out.guid(SUB, 0x00001610_0000_0010_8000_00AA00389B71);
            out.u32(BYTES, 20000);
            inp.guid(SUB, 0x00000001_0000_0010_8000_00AA00389B71);
            inp.u32(BYTES, 192000);
            inp.u32(0x322DE230_9EEB_43BD_AB7A_FF412251541D, 4);
            let mut n = 0u32;
            (vt::<unsafe extern "system" fn(P, P, *mut u32) -> i32>(sw.0, 3)(sw.0, out.0, &mut n) >= 0 && vt::<unsafe extern "system" fn(P, u32, P, P) -> i32>(sw.0, 4)(sw.0, n, inp.0, null_mut()) >= 0).then_some(n)
        });
        if vt::<unsafe extern "system" fn(P) -> i32>(sw.0, 5)(sw.0) < 0 { return Err("o codificador de vídeo não começou".to_string()) }
        let (t0, mut n, mut played, mut pcm) = (Instant::now(), 0u64, 0u64, Vec::<u32>::new());
        let (ew, eh) = ((w & !1) as usize, (h & !1) as usize);
        let mut full = vec![0u32; (w * h) as usize];
        let mut fine = true;
        while fine && !STOP.load(Ordering::Relaxed) {
            let now = t0.elapsed();
            SECS.store(now.as_secs(), Ordering::Relaxed);
            let tick = (now.as_nanos() as u64 * FPS / 1_000_000_000).max(n); // quadro atrasado é pulado, não acumulado
            src.frame(full.as_mut_ptr());
            fine = mf.write(&sw, stream, ew * eh * 4, tick * 10_000_000 / FPS, 10_000_000 / FPS, |d| for y in 0..eh { std::ptr::copy_nonoverlapping(full.as_ptr().add(y * w as usize), (d as *mut u32).add(y * ew), ew) });
            if let (Some(s), Some(v)) = (&sound, voice) {
                pcm.clear();
                s.drain(&mut pcm);
                // com tudo em silêncio o Windows não manda nada: completa para o som não adiantar
                let due = (t0.elapsed().as_micros() as u64 * 48 / 1000).saturating_sub(played + pcm.len() as u64);
                if due > 9600 { let mut q = vec![0u32; due as usize]; q.append(&mut pcm); pcm = q }
                if !pcm.is_empty() {
                    fine &= mf.write(&sw, v, pcm.len() * 4, played * 10_000_000 / 48000, pcm.len() as u64 * 10_000_000 / 48000, |d| std::ptr::copy_nonoverlapping(pcm.as_ptr() as *const u8, d, pcm.len() * 4));
                    played += pcm.len() as u64;
                }
            }
            n = tick + 1;
            let next = Duration::from_nanos(n * 1_000_000_000 / FPS);
            if let Some(d) = next.checked_sub(t0.elapsed()) { std::thread::sleep(d) }
        }
        let end = vt::<unsafe extern "system" fn(P) -> i32>(sw.0, 11)(sw.0);
        if !fine { return Err("a gravação parou no meio; confira o espaço em disco".into()) }
        if end < 0 || n == 0 { Err("não consegui fechar o vídeo".into()) } else { Ok(()) }
    })();
    shutdown();
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake { w: i32, n: i32 }
    impl Source for Fake { fn frame(&mut self, out: *mut u32) { self.n += 1; for i in 0..self.w * 768 { unsafe { *out.add(i as usize) = if (i % self.w - self.n * 12).abs() < 60 { 0xFFFCB45C } else { 0xFF2A1238 } } } } }
    /// Grava 3 s de uma imagem inventada (nunca a tela): cargo test grava -- --nocapture --ignored
    #[test]
    #[ignore]
    fn grava() {
        let p = std::env::temp_dir().join("mywin-teste.mp4");
        let _ = std::fs::remove_file(&p);
        std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(3)); stop() });
        let r = run(&p.to_string_lossy(), 1366, 768, true, &mut Fake { w: 1366, n: 0 });
        println!("GRAVOU {r:?} {} bytes", std::fs::metadata(&p).map_or(0, |m| m.len()));
        r.unwrap();
        // só o tempo da cópia da tela; nada é guardado
        let mut s = Screen::new([0, 0, 1366, 768]);
        let mut b = vec![0u32; 1366 * 768];
        let t = Instant::now();
        for _ in 0..20 { s.frame(b.as_mut_ptr()) }
        println!("COPIA {:?} por quadro", t.elapsed() / 20);
    }
}
