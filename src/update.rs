//! Aviso de versão nova: lê no GitHub o número da última publicada. Nada é baixado nem instalado sozinho.
use std::sync::Mutex;

pub const NOW: &str = env!("CARGO_PKG_VERSION");
pub const SITE: &str = "https://mywin.souerick.com";
pub static FOUND: Mutex<Option<String>> = Mutex::new(None);

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut p = v.trim().trim_start_matches('v').split('.').map(|n| n.parse::<u32>().ok());
    Some([p.next()??, p.next()??, p.next().flatten().unwrap_or(0)])
}
pub fn newer(v: &str, than: &str) -> bool { matches!((parts(v), parts(than)), (Some(a), Some(b)) if a > b) }

pub fn check(main: isize, msg: u32, w: usize) {
    std::thread::spawn(move || {
        let v = crate::weather::bytes("api.github.com", "/repos/erickn-dev/mywin/releases/latest").and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        let Some(tag) = v.as_ref().and_then(|v| v["tag_name"].as_str()) else { return };
        if !newer(tag, NOW) { return }
        *FOUND.lock().unwrap() = Some(tag.trim_start_matches('v').to_string());
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(main as _, msg, w, 0) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versoes() {
        assert!(newer("v0.2.0", "0.1.9"));
        assert!(newer("0.10.0", "0.9.0"));
        assert!(!newer("v0.2.0", "0.2.0"));
        assert!(!newer("beta", "0.1.0"));
    }
}
