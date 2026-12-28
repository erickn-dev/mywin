//! Histórico de textos e imagens copiados. Fica só na memória; nada é enviado.
use crate::canvas::wide;
use windows_sys::Win32::Foundation::{HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

pub fn listen(h: HWND, on: bool) { unsafe { RemoveClipboardFormatListener(h); if on { AddClipboardFormatListener(h); } } }

/// Imagem copiada, com uma miniatura para a lista.
pub struct Image { pub w: i32, pub h: i32, px: Vec<u32>, pub shot: crate::shots::Shot }
/// Um item do histórico: texto ou imagem. Só o texto fixado pela pessoa vai para o disco.
#[derive(Clone)]
pub struct Clip { pub text: String, pub img: Option<std::sync::Arc<Image>>, pub pin: bool, pub at: u64 }
const IMAGES: usize = 5;
impl Clip {
    pub fn text(s: String, pin: bool, at: u64) -> Self { Clip { text: s, img: None, pin, at } }
    fn same(&self, o: &Clip) -> bool { match (&self.img, &o.img) { (None, None) => self.text == o.text, (Some(a), Some(b)) => a.w == b.w && a.h == b.h && a.px == b.px, _ => false } }
    pub fn put(&self, h: HWND) { match &self.img { Some(i) => { write_image(h, "", i.w, i.h, &i.px); } None => write(h, &self.text) } }
}
/// Novo item no topo, depois dos fixados; sem repetir e com limite.
pub fn add(v: &mut Vec<Clip>, c: Clip) {
    if v.iter().any(|q| q.pin && q.same(&c)) { return }
    v.retain(|q| !q.same(&c));
    v.insert(v.iter().take_while(|q| q.pin).count(), c);
    let (mut n, mut pics) = (0, 0);
    v.retain(|q| { if q.pin { return true } n += 1; if q.img.is_some() { pics += 1 } n <= 20 && (q.img.is_none() || pics <= IMAGES) });
}
pub fn read_image(h: HWND, at: u64) -> Option<Clip> {
    unsafe {
        let f = |n: &str| RegisterClipboardFormatW(wide(n).as_ptr());
        if IsClipboardFormatAvailable(8) == 0 || IsClipboardFormatAvailable(f("ExcludeClipboardContentFromMonitorProcessing")) != 0 || IsClipboardFormatAvailable(f("Clipboard Viewer Ignore")) != 0 { return None }
        if !open(h) { return None }
        let d = GetClipboardData(8);
        let mut out = None;
        if !d.is_null() {
            let p = GlobalLock(d as _) as *const u8;
            if !p.is_null() { out = dib(std::slice::from_raw_parts(p, GlobalSize(d as _))); GlobalUnlock(d as _); }
        }
        CloseClipboard();
        let (w, h, px) = out?;
        let shot = crate::shots::Shot { path: String::new(), px: std::sync::Arc::new(shrink(w, h, &px)) };
        Some(Clip { text: format!("Imagem {w} × {h}"), img: Some(std::sync::Arc::new(Image { w, h, px, shot })), pin: false, at })
    }
}
/// CF_DIB de 24 ou 32 bits para pixels de cima para baixo.
fn dib(b: &[u8]) -> Option<(i32, i32, Vec<u32>)> {
    let n = |i: usize| b.get(i..i + 4).map(|q| i32::from_le_bytes([q[0], q[1], q[2], q[3]]));
    let (size, w, h, planes, comp) = (n(0)? as usize, n(4)?, n(8)?, n(12)?, n(16)?);
    let (bits, up, h) = (planes >> 16, h > 0, h.checked_abs()?);
    if w <= 0 || h <= 0 || w as i64 * h as i64 > 9_000_000 || !(bits == 32 || bits == 24) || !(comp == 0 || comp == 3) { return None }
    // as máscaras de cor vêm depois do cabeçalho antigo
    let from = size + if comp == 3 && size == 40 { 12 } else { 0 };
    let (step, row) = (bits as usize / 8, (w as usize * bits as usize).div_ceil(32) * 4);
    let d = b.get(from..from + row * h as usize)?;
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        let r = &d[if up { h as usize - 1 - y } else { y } * row..];
        for x in 0..w as usize { let q = &r[x * step..]; px.push(0xFF00_0000 | (q[2] as u32) << 16 | (q[1] as u32) << 8 | q[0] as u32) }
    }
    Some((w, h, px))
}
/// Miniatura do tamanho das dos prints, cortando a sobra.
fn shrink(w: i32, h: i32, px: &[u32]) -> Vec<u32> {
    let (tw, th) = (crate::shots::W, crate::shots::H);
    let k = (w as f32 / tw as f32).min(h as f32 / th as f32);
    let (x0, y0) = ((w as f32 - tw as f32 * k) / 2.0, (h as f32 - th as f32 * k) / 2.0);
    (0..tw * th).map(|i| {
        let mut c = [0u32; 3];
        for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let (x, y) = (x0 + ((i % tw) as f32 + a) * k, y0 + ((i / tw) as f32 + b) * k);
            let p = px[((y as i32).clamp(0, h - 1) * w + (x as i32).clamp(0, w - 1)) as usize];
            for (q, v) in c.iter_mut().enumerate() { *v += p >> (16 - q * 8) & 255 }
        }
        0xFF00_0000 | c[0] / 4 << 16 | c[1] / 4 << 8 | c[2] / 4
    }).collect()
}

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
        if !path.is_empty() { put(15, &f); }
        CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historico() {
        let mut v = vec![];
        for i in 0..30 { add(&mut v, Clip::text(format!("t{i}"), i == 3, 0)) }
        assert_eq!((v.len(), v[0].text.as_str(), v[1].text.as_str()), (21, "t3", "t29"));
        add(&mut v, Clip::text("t3".into(), false, 0)); // já está fixado
        add(&mut v, Clip::text("t20".into(), false, 0)); // volta ao topo
        assert_eq!((v.len(), v[0].text.as_str(), v[1].text.as_str()), (21, "t3", "t20"));
    }
    #[test]
    fn imagem() {
        // 2x1, 24 bits: linha de 8 bytes com 2 de sobra
        let mut b: Vec<u8> = [40u32, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        b.extend([1, 2, 3, 4, 5, 6, 0, 0]);
        let (w, h, px) = dib(&b).unwrap();
        assert_eq!((w, h, px.clone()), (2, 1, vec![0xFF030201, 0xFF060504]));
        assert_eq!(shrink(w, h, &px).len(), (crate::shots::W * crate::shots::H) as usize);
        assert!(dib(&b[..44]).is_none());
    }
}
