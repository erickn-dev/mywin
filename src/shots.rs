//! Últimos prints: acompanha a pasta Capturas de Tela e guarda miniaturas só na memória. Nada é copiado nem enviado.
use crate::canvas::wide;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use windows_sys::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE};
use windows_sys::Win32::System::Threading::WaitForSingleObject;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const W: i32 = 160;
pub const H: i32 = 118;
const KEEP: usize = 12;

#[derive(Clone)]
pub struct Shot { pub path: String, pub px: std::sync::Arc<Vec<u32>> }
/// (lista, chegou um print novo)
pub static NEW: Mutex<Option<(Vec<Shot>, bool)>> = Mutex::new(None);
/// Imagem inteira pronta para a área de transferência: (caminho, largura, altura, pixels)
pub static FULL: Mutex<Option<(String, i32, i32, Vec<u32>)>> = Mutex::new(None);

fn folder() -> Option<PathBuf> {
    if cfg!(feature = "dev") { if let Ok(p) = std::env::var("MYWIN_PRINTS") { return Some(p.into()) } } // usado nos testes
    unsafe {
        let mut p = std::ptr::null_mut();
        let ok = windows_sys::Win32::UI::Shell::SHGetKnownFolderPath(&windows_sys::Win32::UI::Shell::FOLDERID_Screenshots, 0, std::ptr::null_mut(), &mut p) >= 0 && !p.is_null();
        let s = ok.then(|| { let n = (0..).take_while(|&i| *p.add(i) != 0).count(); String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) });
        windows_sys::Win32::System::Com::CoTaskMemFree(p as _);
        s.map(PathBuf::from)
    }
}
fn latest(dir: &PathBuf) -> Vec<String> {
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let x = p.extension()?.to_string_lossy().to_lowercase();
        if !["png", "jpg", "jpeg", "bmp"].contains(&x.as_str()) { return None }
        let m = e.metadata().ok()?;
        Some((m.modified().ok()?, m.len(), p.to_string_lossy().into_owned()))
    }).filter(|f| f.1 > 0 && f.1 < 40 << 20).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(KEEP).map(|f| f.2).collect()
}

pub fn watch(main: isize, msg: u32) {
    std::thread::spawn(move || {
        let mut have: Vec<Shot> = vec![];
        let mut first = true;
        loop {
            let Some(dir) = folder().filter(|d| d.is_dir()) else { std::thread::sleep(Duration::from_secs(30)); continue };
            let h = unsafe { FindFirstChangeNotificationW(wide(&dir.to_string_lossy()).as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) };
            // o arquivo pode ainda estar sendo gravado: o que não abrir é tentado de novo
            for wait in [0u64, 250, 700, 2000] {
                std::thread::sleep(Duration::from_millis(wait));
                let list = latest(&dir);
                let got: Vec<Shot> = list.iter().filter_map(|p| have.iter().find(|s| s.path == *p).cloned().or_else(|| Some(Shot { path: p.clone(), px: std::sync::Arc::new(crate::photo::small(p, W, H)?) }))).collect();
                let done = got.len() == list.len();
                if got.len() != have.len() || got.iter().zip(&have).any(|(a, b)| a.path != b.path) {
                    let fresh = !first && got.first().is_some_and(|g| !have.iter().any(|s| s.path == g.path));
                    have = got;
                    let mut q = NEW.lock().unwrap();
                    let fresh = fresh || q.as_ref().is_some_and(|q| q.1);
                    *q = Some((have.clone(), fresh));
                    drop(q);
                    unsafe { PostMessageW(main as _, msg, 0, 0) };
                }
                if done { break }
            }
            first = false;
            if h as isize == -1 || h.is_null() { std::thread::sleep(Duration::from_secs(5)); continue }
            unsafe { WaitForSingleObject(h, u32::MAX); FindCloseChangeNotification(h); }
            std::thread::sleep(Duration::from_millis(120));
        }
    });
}

/// Abre a imagem inteira fora da linha principal; quem recebe põe na área de transferência.
pub fn full(main: isize, msg: u32, path: String) {
    std::thread::spawn(move || {
        let Some((w, h, px)) = crate::photo::whole(&path) else { return };
        *FULL.lock().unwrap() = Some((path, w, h, px));
        unsafe { PostMessageW(main as _, msg, 1, 0) };
    });
}
