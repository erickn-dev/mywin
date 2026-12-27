//! Histórico de textos copiados. Fica só na memória: nada é gravado em disco nem enviado.
use crate::canvas::wide;
use windows_sys::Win32::Foundation::{HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

pub fn listen(h: HWND, on: bool) { unsafe { RemoveClipboardFormatListener(h); if on { AddClipboardFormatListener(h); } } }

/// Texto copiado agora. Respeita os avisos de "não guardar" que gerenciadores de senha usam.
pub fn read(h: HWND) -> Option<String> { get(h, true) }
/// Para colar numa caixa nossa: a pessoa pediu, então vale qualquer texto.
pub fn paste(h: HWND) -> Option<String> { get(h, false) }
/// Outro programa pode estar com a área de transferência aberta; tenta por um instante.
unsafe fn open(h: HWND) -> bool { (0..8).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(12)) } OpenClipboard(h) != 0 }) }
fn get(h: HWND, polite: bool) -> Option<String> {
    unsafe {
        let f = |n: &str| RegisterClipboardFormatW(wide(n).as_ptr());
        if polite && (IsClipboardFormatAvailable(f("ExcludeClipboardContentFromMonitorProcessing")) != 0 || IsClipboardFormatAvailable(f("Clipboard Viewer Ignore")) != 0) { return None }
        if !open(h) { return None }
        let mut keep = true;
        let v = GetClipboardData(f("CanIncludeInClipboardHistory"));
        if !v.is_null() { let p = GlobalLock(v as _) as *const u32; if !p.is_null() { if GlobalSize(v as _) >= 4 { keep = *p != 0 } GlobalUnlock(v as _); } }
        let mut out = None;
        let d = if keep || !polite { GetClipboardData(13) } else { std::ptr::null_mut() };
        if !d.is_null() {
            let p = GlobalLock(d as _) as *const u16;
            if !p.is_null() {
                let s = std::slice::from_raw_parts(p, (GlobalSize(d as _) / 2).min(20000));
                out = Some(String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]));
                GlobalUnlock(d as _);
            }
        }
        CloseClipboard();
        out.filter(|s| !s.trim().is_empty())
    }
}
pub fn write(h: HWND, s: &str) {
    unsafe {
        let w = wide(s);
        if !open(h) { return }
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        let p = if m.is_null() { std::ptr::null_mut() } else { GlobalLock(m) as *mut u16 };
        if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); GlobalUnlock(m); SetClipboardData(13, m as HANDLE); }
        CloseClipboard();
    }
}

/// Põe a imagem para colar com Ctrl+V; junto vai o arquivo, para o Explorador e afins.
pub fn write_image(h: HWND, path: &str, w: i32, ht: i32, px: &[u32]) -> bool {
    unsafe {
        if px.len() != (w * ht) as usize || !open(h) { return false }
        EmptyClipboard();
        let put = |cf: u32, b: &[u8]| {
            let m = GlobalAlloc(GMEM_MOVEABLE, b.len());
            if m.is_null() { return false }
            let p = GlobalLock(m) as *mut u8;
            if p.is_null() { return false }
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            GlobalUnlock(m);
            !SetClipboardData(cf, m as HANDLE).is_null()
        };
        // CF_DIB: cabeçalho de 40 bytes e linhas de baixo para cima
        let mut d = Vec::with_capacity(40 + px.len() * 4);
        for v in [40u32, w as u32, ht as u32, 1 | 32 << 16, 0, (px.len() * 4) as u32, 0, 0, 0, 0] { d.extend(v.to_le_bytes()) }
        for r in px.chunks_exact(w as usize).rev() { for p in r { d.extend((p | 0xFF00_0000).to_le_bytes()) } }
        let ok = put(8, &d);
        // CF_HDROP: DROPFILES e a lista de caminhos terminada em dois zeros
        let mut f: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
        for c in path.encode_utf16().chain([0, 0]) { f.extend(c.to_le_bytes()) }
        put(15, &f);
        CloseClipboard();
        ok
    }
}
