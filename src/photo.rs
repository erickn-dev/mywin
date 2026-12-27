//! Fotos das notícias: baixa, decodifica com o GDI+ do Windows e guarda miniaturas quadradas na memória.
use std::ptr::{null, null_mut};
use std::sync::Once;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::UI::Shell::SHCreateMemStream;

pub const SIDE: i32 = 72;

pub fn fetch(url: &str) -> Option<Vec<u32>> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    decode(&crate::weather::bytes(host, &format!("/{path}"))?)
}

/// Miniatura w x h de um arquivo, preenchendo o quadro.
pub fn small(path: &str, w: i32, h: i32) -> Option<Vec<u32>> { open(&std::fs::read(path).ok()?, Some((w, h))).map(|r| r.2) }
/// A imagem inteira: (largura, altura, pixels).
pub fn whole(path: &str) -> Option<(i32, i32, Vec<u32>)> { open(&std::fs::read(path).ok()?, None) }
fn decode(b: &[u8]) -> Option<Vec<u32>> { open(b, Some((SIDE, SIDE))).map(|r| r.2) }

fn open(b: &[u8], fit: Option<(i32, i32)>) -> Option<(i32, i32, Vec<u32>)> {
    static START: Once = Once::new();
    unsafe {
        START.call_once(|| {
            let i = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
            let mut t = 0usize;
            GdiplusStartup(&mut t, &i, null_mut());
        });
        let st = SHCreateMemStream(b.as_ptr(), b.len() as u32) as *mut core::ffi::c_void;
        if st.is_null() { return None }
        let mut img: *mut GpBitmap = null_mut();
        let mut out = None;
        if GdipCreateBitmapFromStream(st as _, &mut img) == 0 && !img.is_null() {
            let (mut w, mut h) = (0u32, 0u32);
            GdipGetImageWidth(img as _, &mut w);
            GdipGetImageHeight(img as _, &mut h);
            let (w, h) = (w as i32, h as i32);
            let (tw, th) = fit.unwrap_or((w, h));
            // recorte central com a mesma proporção do quadro
            let (cw, ch) = if w as i64 * th as i64 > h as i64 * tw as i64 { ((h as i64 * tw as i64 / th.max(1) as i64) as i32, h) } else { (w, (w as i64 * th as i64 / tw.max(1) as i64) as i32) };
            let fine = w > 0 && h > 0 && cw > 0 && ch > 0 && w as i64 * h as i64 <= 40_000_000;
            let mut px = vec![0u32; if fine { (tw * th) as usize } else { 0 }];
            let mut dst: *mut GpBitmap = null_mut();
            if fine && GdipCreateBitmapFromScan0(tw, th, tw * 4, 0x000E_200B, px.as_mut_ptr() as _, &mut dst) == 0 {
                let mut g: *mut GpGraphics = null_mut();
                if GdipGetImageGraphicsContext(dst as _, &mut g) == 0 {
                    GdipSetInterpolationMode(g, if fit.is_some() { 7 } else { 5 });
                    let ok = GdipDrawImageRectRectI(g, img as _, 0, 0, tw, th, (w - cw) / 2, (h - ch) / 2, cw, ch, 2, null(), 0, null_mut()) == 0;
                    GdipDeleteGraphics(g);
                    if ok { out = Some(()) }
                }
                GdipDisposeImage(dst as _);
            }
            GdipDisposeImage(img as _);
            if out.is_some() { release(st); return Some((tw, th, px)) }
        }
        release(st);
        None
    }
}
unsafe fn release(o: *mut core::ffi::c_void) {
    let vt = *(o as *const *const unsafe extern "system" fn(*mut core::ffi::c_void) -> u32);
    (*vt.add(2))(o);
}
