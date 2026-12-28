//! Música tocando em qualquer app (controles de mídia do Windows), por WinRT direto na vtable.
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{FILETIME, HWND};
use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromScan0, GdipCreateBitmapFromStream, GdipDeleteGraphics, GdipDisposeImage, GdipDrawImageRectRectI, GdipGetImageGraphicsContext, GdipGetImageHeight, GdipGetImageWidth, GdipSetInterpolationMode, GdiplusStartup, GdiplusStartupInput, GpBitmap, GpGraphics};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const ART: i32 = 96;
pub static ON: AtomicBool = AtomicBool::new(false);
pub static NOW: Mutex<Option<Media>> = Mutex::new(None);

#[derive(Clone, Default)]
pub struct Media { /** música de verdade, e não filme, série ou vídeo */ pub music: bool, pub title: String, pub artist: String, pub playing: bool, pos: f64, pub len: f64, at: u64, pub art: Option<Arc<Vec<u32>>> }
impl Media {
    /// Segundos tocados, contando o tempo desde a última leitura.
    pub fn secs(&self) -> f64 {
        let t = if self.playing { (unsafe { GetTickCount64() } - self.at) as f64 / 1000.0 } else { 0.0 };
        (self.pos + t).clamp(0.0, self.len.max(0.0))
    }
    /// Quem publicou. Sem essa informação o navegador manda só o endereço do site, que não interessa mostrar.
    pub fn by(&self) -> &str { if site(&self.artist) { "Vídeo no navegador" } else { &self.artist } }
    pub fn frac(&self) -> f32 { if self.len > 0.0 { (self.secs() / self.len) as f32 } else { 0.0 } }
}
fn site(artist: &str) -> bool { !artist.contains(' ') && artist.split('.').count() > 1 && artist.split('.').all(|p| !p.is_empty()) && artist.rsplit('.').next().is_some_and(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic())) }
/// "1x4", "S01E04", "T2 E5"
fn episode(title: &str) -> bool {
    let num = |s: &str| !s.is_empty() && s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit());
    let words: Vec<String> = title.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let mark = |w: &str| w.split_once('x').is_some_and(|(a, b)| num(a) && num(b)) || w.strip_prefix(['s', 't']).and_then(|r| r.split_once('e')).is_some_and(|(a, b)| num(a) && num(b));
    words.iter().any(|w| mark(w) || ["episodio", "episódio", "episode", "temporada", "season", "trailer", "dublado", "legendado"].contains(&w.as_str()))
        || words.windows(2).any(|p| p[0].strip_prefix(['s', 't']).is_some_and(num) && p[1].strip_prefix('e').is_some_and(num))
}
/// O navegador não diz se é música ou vídeo; decide pelas pistas. Na dúvida, não é música.
fn is_music(app: &str, title: &str, artist: &str, album: &str, len: f64) -> bool {
    let (app, t, a) = (app.to_lowercase(), title.to_lowercase(), artist.to_lowercase());
    if ["netflix", "primevideo", "disney", "hbo", "max.", "globoplay", "crunchyroll", "twitch", "stremio", "vlc", "mpc-", "mpv", "zunevideo"].iter().any(|n| app.contains(n)) { return false }
    if ["spotify", "deezer", "tidal", "applemusic", "itunes", "amazonmusic", "foobar", "winamp", "aimp", "musicbee"].iter().any(|n| app.contains(n)) { return true }
    if site(artist) || episode(title) { return false }
    if !album.is_empty() { return true }
    // sem álbum: duração de música e algum sinal no nome ou no canal
    (60.0..=720.0).contains(&len) && (a.ends_with(" - topic") || a.ends_with("vevo") || t.contains(" - ") || ["official", "oficial", "clipe", "lyric", "letra", "remix", "feat.", " ft.", "karaok", "acústico", "cover"].iter().any(|n| t.contains(n)))
}
#[derive(Clone, Copy)]
pub enum Cmd { Toggle, Next, Prev, Seek(f64), Wake, Dismiss(u32), Clear }

#[derive(Clone, PartialEq)]
pub struct Note { pub id: u32, pub app: String, pub aumid: String, pub title: String, pub body: String }
pub static NOTES: Mutex<Vec<Note>> = Mutex::new(vec![]);

type P = *mut c_void;
type Get = unsafe extern "system" fn(P, *mut P) -> i32;
type GetI = unsafe extern "system" fn(P, *mut i32) -> i32;
type GetL = unsafe extern "system" fn(P, *mut i64) -> i32;
unsafe fn vt<T: Copy>(o: P, i: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const P)).add(i)) }

/// Ponteiro COM liberado sozinho.
struct Com(P);
impl Drop for Com { fn drop(&mut self) { if !self.0.is_null() { unsafe { vt::<unsafe extern "system" fn(P) -> u32>(self.0, 2)(self.0) }; } } }
impl Com {
    fn get(&self, i: usize) -> Option<Com> { unsafe { let mut o = null_mut(); let r = vt::<Get>(self.0, i)(self.0, &mut o); (r >= 0 && !o.is_null()).then_some(Com(o)) } }
    fn int(&self, i: usize) -> i32 { unsafe { let mut v = 0; vt::<GetI>(self.0, i)(self.0, &mut v); v } }
    fn long(&self, i: usize) -> i64 { unsafe { let mut v = 0; vt::<GetL>(self.0, i)(self.0, &mut v); v } }
    fn query(&self, id: &GUID) -> Option<Com> { unsafe { let mut o = null_mut(); let r = vt::<unsafe extern "system" fn(P, *const GUID, *mut P) -> i32>(self.0, 0)(self.0, id, &mut o); (r >= 0 && !o.is_null()).then_some(Com(o)) } }
    /// Espera uma operação assíncrona terminar (até 2 s) e devolve o resultado.
    fn wait(&self) -> Option<Com> {
        let info = self.query(&GUID::from_u128(0x00000036_0000_0000_C000_000000000046))?;
        for _ in 0..400 {
            match info.int(7) { 0 => std::thread::sleep(Duration::from_millis(5)), 1 => return self.get(8), _ => return None }
        }
        None
    }
}

/// Funções do WinRT carregadas na hora: em Windows sem elas, a mídia só fica desligada.
struct Rt {
    factory: unsafe extern "system" fn(P, *const GUID, *mut P) -> i32,
    make: unsafe extern "system" fn(*const u16, u32, *mut P) -> i32,
    free: unsafe extern "system" fn(P) -> i32,
    raw: unsafe extern "system" fn(P, *mut u32) -> *const u16,
    stream: unsafe extern "system" fn(P, *const GUID, *mut P) -> i32,
}
impl Rt {
    fn load() -> Option<Rt> {
        unsafe {
            let c = LoadLibraryW(crate::canvas::wide("combase.dll").as_ptr());
            let s = LoadLibraryW(crate::canvas::wide("shcore.dll").as_ptr());
            if c.is_null() || s.is_null() { return None }
            Some(Rt {
                factory: std::mem::transmute(GetProcAddress(c, c"RoGetActivationFactory".as_ptr() as _)?),
                make: std::mem::transmute(GetProcAddress(c, c"WindowsCreateString".as_ptr() as _)?),
                free: std::mem::transmute(GetProcAddress(c, c"WindowsDeleteString".as_ptr() as _)?),
                raw: std::mem::transmute(GetProcAddress(c, c"WindowsGetStringRawBuffer".as_ptr() as _)?),
                stream: std::mem::transmute(GetProcAddress(s, c"CreateStreamOverRandomAccessStream".as_ptr() as _)?),
            })
        }
    }
    fn text(&self, o: &Com, i: usize) -> String {
        unsafe {
            let (mut h, mut n) = (null_mut(), 0);
            if vt::<Get>(o.0, i)(o.0, &mut h) < 0 || h.is_null() { return String::new() }
            let p = (self.raw)(h, &mut n);
            let s = if p.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)) };
            (self.free)(h);
            s
        }
    }
    fn class(&self, name: &str, id: u128) -> Option<Com> {
        unsafe {
            let n: Vec<u16> = name.encode_utf16().collect();
            let (mut h, mut f) = (null_mut(), null_mut());
            if (self.make)(n.as_ptr(), n.len() as u32, &mut h) < 0 { return None }
            let r = (self.factory)(h, &GUID::from_u128(id), &mut f);
            (self.free)(h);
            if r < 0 || f.is_null() { return None }
            Some(Com(f))
        }
    }
    fn manager(&self) -> Option<Com> { self.class("Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager", 0x2050c4ee_11a0_57de_aed7_c97c70338245)?.get(6)?.wait() }
    /// Leitor de notificações, se o Windows permitir (Configurações > Privacidade > Notificações).
    fn listener(&self) -> Option<Com> { self.class("Windows.UI.Notifications.Management.UserNotificationListener", 0xff6123cf_4386_4aa3_b73d_b804e5b63b23)?.get(6).filter(|l| l.int(7) == 1) }
    fn notes(&self, l: &Com, old: &[Note]) -> Option<Vec<Note>> {
        type At = unsafe extern "system" fn(P, u32, *mut P) -> i32;
        let at = |v: &Com, i: u32| unsafe { let mut o = null_mut(); vt::<At>(v.0, 6)(v.0, i, &mut o); (!o.is_null()).then_some(Com(o)) };
        let list = unsafe { let mut o = null_mut(); vt::<At>(l.0, 10)(l.0, 1, &mut o); (!o.is_null()).then_some(Com(o)) }?.wait()?;
        let mut out = vec![];
        for i in 0..list.int(7).max(0) as u32 {
            let Some(n) = at(&list, i) else { continue };
            let id = n.int(8) as u32;
            if let Some(o) = old.iter().find(|o| o.id == id) { out.push(o.clone()); continue }
            let info = n.get(7);
            let app = info.as_ref().and_then(|a| a.get(8)).map(|d| self.text(&d, 6)).unwrap_or_default();
            let aumid = info.map(|a| self.text(&a, 7)).unwrap_or_default();
            let texts = (|| unsafe {
                let vis = n.get(6)?.get(8)?;
                let w: Vec<u16> = "ToastGeneric".encode_utf16().collect();
                let (mut h, mut b) = (null_mut(), null_mut());
                (self.make)(w.as_ptr(), w.len() as u32, &mut h);
                vt::<unsafe extern "system" fn(P, P, *mut P) -> i32>(vis.0, 9)(vis.0, h, &mut b);
                (self.free)(h);
                if b.is_null() { return None }
                let t = Com(b).get(11)?;
                Some((0..t.int(7).max(0) as u32).filter_map(|j| at(&t, j).map(|x| self.text(&x, 6))).collect::<Vec<_>>())
            })().unwrap_or_default();
            out.push(Note { id, app, aumid, title: texts.first().cloned().unwrap_or_default(), body: texts.get(1..).unwrap_or(&[]).join(" ") });
        }
        out.sort_by_key(|n| std::cmp::Reverse(n.id));
        Some(out)
    }
    /// Capa do disco, cortada em quadrado de ART x ART.
    fn art(&self, props: &Com) -> Option<Arc<Vec<u32>>> {
        let ras = props.get(15)?.get(6)?.wait()?;
        unsafe {
            let mut st = null_mut();
            if (self.stream)(ras.0, &GUID::from_u128(0x0000000c_0000_0000_C000_000000000046), &mut st) < 0 || st.is_null() { return None }
            let st = Com(st);
            let (mut img, mut dst, mut g): (*mut GpBitmap, *mut GpBitmap, *mut GpGraphics) = (null_mut(), null_mut(), null_mut());
            if GdipCreateBitmapFromStream(st.0, &mut img) != 0 || img.is_null() { return None }
            let (mut w, mut h) = (0, 0);
            GdipGetImageWidth(img as _, &mut w);
            GdipGetImageHeight(img as _, &mut h);
            let px = vec![0u32; (ART * ART) as usize];
            let side = w.min(h) as i32;
            let mut ok = false;
            if side > 0 && GdipCreateBitmapFromScan0(ART, ART, ART * 4, 0x000E_200B, px.as_ptr() as _, &mut dst) == 0 {
                if GdipGetImageGraphicsContext(dst as _, &mut g) == 0 {
                    GdipSetInterpolationMode(g, 7);
                    ok = GdipDrawImageRectRectI(g, img as _, 0, 0, ART, ART, (w as i32 - side) / 2, (h as i32 - side) / 2, side, side, 2, null(), 0, null_mut()) == 0;
                    GdipDeleteGraphics(g);
                }
                GdipDisposeImage(dst as _);
            }
            GdipDisposeImage(img as _);
            ok.then(|| Arc::new(px))
        }
    }
}

fn read(rt: &Rt, m: &Com, old: &Option<Media>, tries: &mut u32) -> Option<Media> {
    let s = m.get(6)?;
    let props = s.get(7)?.wait()?;
    let (title, artist) = (rt.text(&props, 6), rt.text(&props, 9));
    if title.is_empty() { return None }
    let playing = s.get(9).map(|i| i.int(7)) == Some(4);
    let mut md = Media { title, artist, playing, at: unsafe { GetTickCount64() }, ..Default::default() };
    if let Some(t) = s.get(8) {
        let sec = |v: i64| v as f64 / 1e7;
        md.len = sec(t.long(7) - t.long(6));
        md.pos = sec(t.long(10) - t.long(6));
        // o app informa a posição de tempos em tempos; soma o que passou desde então
        #[repr(C)] struct When { t: i64, _o: i32 }
        let mut w = When { t: 0, _o: 0 };
        unsafe { vt::<unsafe extern "system" fn(P, *mut When) -> i32>(t.0, 11)(t.0, &mut w) };
        let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        unsafe { GetSystemTimeAsFileTime(&mut f) };
        let gone = sec(((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) - w.t);
        if playing && (0.0..86400.0).contains(&gone) { md.pos += gone }
        md.pos = md.pos.clamp(0.0, md.len.max(0.0));
    }
    md.music = is_music(&rt.text(&s, 6), &md.title, &md.artist, &rt.text(&props, 10), md.len);
    let same = old.as_ref().filter(|o| o.title == md.title && o.artist == md.artist);
    if same.is_none() { *tries = 4 }
    md.art = same.and_then(|o| o.art.clone());
    // a capa costuma chegar um pouco depois do título
    if *tries > 0 { *tries -= 1; if let Some(a) = rt.art(&props) { md.art = Some(a) } }
    Some(md)
}

/// Roda numa thread própria e avisa a janela `main` com a mensagem `msg` quando algo muda.
pub fn start(main: isize, msg: u32) -> Sender<Cmd> {
    let (tx, rx): (Sender<Cmd>, Receiver<Cmd>) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        unsafe {
            CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
            let mut tok = 0;
            let inp = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
            GdiplusStartup(&mut tok, &inp, null_mut());
        }
        let Some(rt) = Rt::load() else { return };
        let (mut mgr, mut old, mut tries): (Option<Com>, Option<Media>, u32) = (None, None, 0);
        let (mut notes, mut beat): (Vec<Note>, u32) = (vec![], 0);
        loop {
            let on = ON.load(Ordering::Relaxed);
            let cmd = match rx.recv_timeout(Duration::from_millis(if on { 1000 } else { 5000 })) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return };
            if !on { continue }
            // notificações: a cada 3 s, ou logo após uma ação
            let act = match cmd { Some(Cmd::Dismiss(i)) => Some(Some(i)), Some(Cmd::Clear) => Some(None), _ => None };
            if beat % 3 == 0 || act.is_some() {
                let l = rt.listener();
                if let Some(l) = &l {
                    match act {
                        Some(Some(i)) => { unsafe { vt::<unsafe extern "system" fn(P, u32) -> i32>(l.0, 13)(l.0, i) }; }
                        Some(None) => { unsafe { vt::<unsafe extern "system" fn(P) -> i32>(l.0, 12)(l.0) }; }
                        None => {}
                    }
                }
                let new = match &l { Some(l) => rt.notes(l, &notes).unwrap_or_else(|| notes.clone()), None => vec![] };
                if new != notes || beat == 0 { *NOTES.lock().unwrap() = new.clone(); notes = new; unsafe { PostMessageW(main as HWND, msg, 1, 0) }; }
            }
            beat += 1;
            if mgr.is_none() { mgr = rt.manager() }
            let Some(m) = &mgr else { continue };
            if let (Some(c), Some(s)) = (cmd, m.get(6)) {
                let op = match c {
                    Cmd::Toggle => s.get(20), Cmd::Next => s.get(16), Cmd::Prev => s.get(17), Cmd::Wake | Cmd::Dismiss(_) | Cmd::Clear => None,
                    Cmd::Seek(v) => unsafe { let mut o = null_mut(); vt::<unsafe extern "system" fn(P, i64, *mut P) -> i32>(s.0, 24)(s.0, (v * 1e7) as i64, &mut o); (!o.is_null()).then_some(Com(o)) }
                };
                if op.is_some() { std::thread::sleep(Duration::from_millis(180)) }
            }
            let new = read(&rt, m, &old, &mut tries);
            let changed = match (&old, &new) {
                (None, None) => false,
                (Some(a), Some(b)) => a.title != b.title || a.artist != b.artist || a.playing != b.playing || a.music != b.music || a.art.is_some() != b.art.is_some() || (a.len - b.len).abs() > 0.5 || (a.secs() - b.secs()).abs() > 1.5
                    || matches!((&a.art, &b.art), (Some(x), Some(y)) if !Arc::ptr_eq(x, y) && x != y),
                _ => true,
            };
            if changed { *NOW.lock().unwrap() = new.clone(); old = new; unsafe { PostMessageW(main as HWND, msg, 0, 0) }; }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn musica_ou_video() {
        let c = "Chrome";
        for (app, t, a, al, len, want) in [
            (c, "Rauls: 1x4", "xn--80adalaab0boiodbce7addhh.delivery", "", 3094.0, false),
            (c, "Série S01E04", "Canal", "", 300.0, false), (c, "Série T2 E5", "Canal", "", 300.0, false),
            (c, "Um filme inteiro - dublado", "Canal", "", 6000.0, false), (c, "Minha rotina na roça", "Canal", "", 500.0, false),
            (c, "Aula 3 - Matemática", "Professor", "", 2400.0, false), (c, "Banda - Canção (Clipe Oficial)", "Banda", "", 240.0, true),
            (c, "Canção", "Banda - Topic", "", 200.0, true), (c, "Canção", "Banda", "Disco", 200.0, true),
            ("Spotify.exe", "Podcast 1x2", "Alguém", "", 5000.0, true), ("vlc.exe", "Filme - 2020", "", "", 300.0, false),
        ] { assert_eq!(is_music(app, t, a, al, len), want, "{t}") }
        assert!(site("www.site.com.br") && !site("Sr. Banda") && !site("Banda") && !site("M.I.A."));
    }
}
