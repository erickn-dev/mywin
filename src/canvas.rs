//! Tela com alfa pré-multiplicado para as janelas dos widgets.
use crate::font;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};
use windows_sys::Win32::Graphics::Gdi::*;

pub struct Canvas { pub w: i32, pub h: i32, pub px: Vec<u32> }

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Pinta `rgb` com alfa 0 a 255 por cima do pixel.
#[inline(always)]
fn blend(p: &mut u32, rgb: u32, a: u32) {
    // dois canais por vez; (v + 1 + v/256) / 256 é a divisão exata por 255 nessa faixa, sem estourar os 16 bits
    const M: u32 = 0x00FF_00FF;
    let two = |s: u32, d: u32| { let v = s * a + d * (255 - a) + 0x007F_007F; ((v + 0x0001_0001 + (v >> 8 & M)) >> 8) & M };
    *p = two(rgb & M, *p & M) | two((rgb >> 8 & 255) | 0x00FF_0000, *p >> 8 & M) << 8;
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self { Canvas { w, h, px: vec![0; (w * h) as usize] } }

    #[inline]
    pub fn over(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 { return }
        blend(&mut self.px[(y * self.w + x) as usize], rgb, (a.min(1.0) * 255.0) as u32);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32, a: f32) {
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        let (x, y) = (x.max(0), y.max(0));
        if x >= x1 || y >= y1 || a <= 0.0 { return }
        if a >= 1.0 { for yy in y..y1 { let r = (yy * self.w) as usize; self.px[r + x as usize..r + x1 as usize].fill(0xFF00_0000 | rgb & 0xFFFFFF) } return }
        let a = (a * 255.0) as u32;
        for yy in y..y1 { let r = (yy * self.w) as usize; for p in &mut self.px[r + x as usize..r + x1 as usize] { blend(p, rgb, a) } }
    }
    /// Como `round`, com uma cor só: o meio de cada linha é pintado de uma vez.
    pub fn solid(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: f32) {
        if a <= 0.0 { return }
        let r = r.min(w / 2.0).min(h / 2.0);
        let (x0, x1) = ((x as i32).max(0), ((x + w).ceil() as i32).min(self.w));
        for yy in (y as i32).max(0)..((y + h).ceil() as i32).min(self.h) {
            let dy = (yy as f32 + 0.5 - y - h / 2.0).abs() - h / 2.0;
            let near = if dy + r > 0.0 { r } else { 0.0 };
            let xl = (((x + near).ceil() as i32) + 1).clamp(x0, x1.max(x0));
            let xr = (((x + w - near).floor() as i32) - 1).clamp(xl, x1.max(xl));
            self.rect(xl, yy, xr - xl, 1, rgb, a.min(1.0) * (0.5 - dy).clamp(0.0, 1.0));
            for xx in (x0..xl).chain(xr..x1) {
                let qx = (xx as f32 + 0.5 - x - w / 2.0).abs() - w / 2.0 + r;
                let qy = dy + r;
                let cov = (0.5 - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r)).clamp(0.0, 1.0);
                if cov > 0.0 { self.over(xx, yy, rgb, a * cov) }
            }
        }
    }
    /// Retângulo arredondado suavizado; a cor vem de uma função (x, y) -> (rgb, alfa).
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, f: impl Fn(i32, i32) -> (u32, f32)) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let (x0, x1) = ((x as i32).max(0), ((x + w).ceil() as i32).min(self.w));
        for yy in (y as i32).max(0)..((y + h).ceil() as i32).min(self.h) {
            // a conta do canto só é feita perto das pontas; no meio da linha a cobertura é uma só
            let dy = (yy as f32 + 0.5 - y - h / 2.0).abs() - h / 2.0;
            let near = if dy + r > 0.0 { r } else { 0.0 };
            let xl = (((x + near).ceil() as i32) + 1).clamp(x0, x1.max(x0));
            let xr = (((x + w - near).floor() as i32) - 1).clamp(xl, x1.max(xl));
            let cov = (0.5 - dy).clamp(0.0, 1.0);
            if cov > 0.0 && xr > xl {
                let row = (yy * self.w) as usize;
                for (n, p) in self.px[row + xl as usize..row + xr as usize].iter_mut().enumerate() { let (c, a) = f(xl + n as i32, yy); blend(p, c, ((a * cov).clamp(0.0, 1.0) * 255.0) as u32) }
            }
            for xx in (x0..xl).chain(xr..x1) {
                let qx = (xx as f32 + 0.5 - x - w / 2.0).abs() - w / 2.0 + r;
                let qy = (yy as f32 + 0.5 - y - h / 2.0).abs() - h / 2.0 + r;
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { let (c, a) = f(xx, yy); self.over(xx, yy, c, a * cov) }
            }
        }
    }
    /// Ícone normalizado de ICON x ICON (alfa pré-multiplicado) no tamanho pedido; `pixel` reduz a 16x16 com poucos tons.
    /// `mask` recebe a posição em -1..1 e devolve a cobertura.
    pub fn icon(&mut self, src: &[u32], x: i32, y: i32, size: i32, pixel: bool, mask: impl Fn(f32, f32) -> f32) {
        let n = if pixel { 16 } else { size };
        let cell = if pixel { (size / 16).max(1) } else { 1 };
        let k = ICON as f32 / n as f32;
        for j in 0..n { for i in 0..n {
            let acc = area(src, ICON, i as f32 * k, j as f32 * k, (i + 1) as f32 * k, (j + 1) as f32 * k);
            if acc[0] < if pixel { 110.0 } else { 1.0 } { continue }
            let ch = |q: usize| { let v = (acc[q] / acc[0] * 255.0).min(255.0); if pixel { (v / 36.4).round() * 36.4 } else { v } } as u32;
            let c = ch(1).min(255) << 16 | ch(2).min(255) << 8 | ch(3).min(255);
            let m = mask((i as f32 + 0.5) / n as f32 * 2.0 - 1.0, (j as f32 + 0.5) / n as f32 * 2.0 - 1.0);
            self.rect(x + i * cell, y + j * cell, cell, cell, c, if pixel { 1.0 } else { acc[0] / 255.0 * m });
        } }
    }
    /// Ladrilho de cantos contínuos (superelipse) com sombra suave e leve degradê.
    pub fn plate(&mut self, x: i32, y: i32, size: i32, top: u32, low: u32) {
        let s = size as f32;
        for (grow, dy, a) in [(1.5, 1.6, 0.10), (0.8, 1.2, 0.14), (0.0, 0.8, 0.16)] {
            for j in -3..size + 5 { for i in -3..size + 3 {
                let (nx, ny) = (((i as f32 + 0.5) / s * 2.0 - 1.0), ((j as f32 + 0.5 - dy) / s * 2.0 - 1.0));
                let g = 1.0 + grow * 2.0 / s;
                self.over(x + i, y + j, 0, a * squircle(nx / g, ny / g, s * g));
            } }
        }
        for j in 0..size { for i in 0..size {
            let m = squircle((i as f32 + 0.5) / s * 2.0 - 1.0, (j as f32 + 0.5) / s * 2.0 - 1.0, s);
            self.over(x + i, y + j, crate::scene::mix(top, low, j as f32 / s), m);
        } }
    }
    /// Forma suavizada numa grade de 24x24 centrada em (cx, cy).
    pub fn glyph(&mut self, cx: f32, cy: f32, size: f32, rgb: u32, a: f32, inside: impl Fn(f32, f32) -> bool) {
        let (x0, y0, k) = (cx - size / 2.0, cy - size / 2.0, 24.0 / size);
        for y in y0.floor() as i32..=(y0 + size) as i32 { for x in x0.floor() as i32..=(x0 + size) as i32 {
            let n = (0..16).filter(|i| inside((x as f32 + (i % 4) as f32 / 4.0 + 0.125 - x0) * k, (y as f32 + (i / 4) as f32 / 4.0 + 0.125 - y0) * k)).count();
            if n > 0 { self.over(x, y, rgb, a * n as f32 / 16.0) }
        } }
    }
    pub fn measure(s: &str, px: i32, weight: i32) -> i32 { Canvas::new(1, 1).text(s, 0, 0, px, weight, 0, 0.0, 0) }
    /// Envia a tela para uma janela em camadas. O bitmap é reaproveitado entre os quadros.
    pub fn present(&self, hwnd: HWND, x: i32, y: i32, alpha: f32) {
        thread_local!(static BACK: std::cell::Cell<(HDC, HBITMAP, *mut u32, i32, i32)> = const { std::cell::Cell::new((null_mut(), null_mut(), null_mut(), 0, 0)) });
        unsafe {
            let (mut dc, mut bmp, mut bits, mut bw, mut bh) = BACK.get();
            if self.w > bw || self.h > bh {
                if dc.is_null() { dc = CreateCompatibleDC(null_mut()) }
                let (nw, nh) = ((self.w.max(bw) + 63) & !63, (self.h.max(bh) + 63) & !63);
                let (nb, nbits) = dib(dc, nw, nh);
                if nb.is_null() { return }
                SelectObject(dc, nb as _);
                if !bmp.is_null() { DeleteObject(bmp as _); }
                (bmp, bits, bw, bh) = (nb, nbits, nw, nh);
                BACK.set((dc, bmp, bits, bw, bh));
            }
            GdiFlush();
            for r in 0..self.h as usize { std::ptr::copy_nonoverlapping(self.px.as_ptr().add(r * self.w as usize), bits.add(r * bw as usize), self.w as usize) }
            let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
            let (pos, size, src) = (POINT { x, y }, SIZE { cx: self.w, cy: self.h }, POINT { x: 0, y: 0 });
            UpdateLayeredWindow(hwnd, null_mut(), &pos, &size, dc, &src, 0, &bf, ULW_ALPHA);
        }
    }
    pub fn pixel_text(&mut self, s: &str, x: i32, y: i32, scale: i32, rgb: u32) {
        font::each_pixel(s, |a, b| self.rect(x + a * scale, y + b * scale, scale, scale, rgb, 1.0));
    }
    /// Texto suavizado do Windows. `align`: 0 esquerda, 1 direita. Devolve a largura.
    /// Cada palavra é desenhada pelo Windows uma vez e guardada: criar fonte e bitmap a cada quadro era o que mais pesava.
    pub fn text(&mut self, s: &str, x: i32, y: i32, px: i32, weight: i32, rgb: u32, a: f32, align: i32) -> i32 {
        if s.is_empty() { return 0 }
        type Masks = std::collections::HashMap<(String, i32, bool), std::rc::Rc<Mask>>;
        thread_local!(static SEEN: std::cell::RefCell<(Masks, usize)> = std::cell::RefCell::new(Default::default()));
        let key = (s.to_string(), px, weight >= 600);
        let m = SEEN.with(|c| c.borrow().0.get(&key).cloned()).unwrap_or_else(|| {
            let m = std::rc::Rc::new(mask(s, px, weight));
            SEEN.with(|c| { let mut c = c.borrow_mut(); if c.1 > 1 << 20 || c.0.len() > 900 { c.0.clear(); c.1 = 0 } c.1 += m.px.len(); c.0.insert(key, m.clone()); });
            m
        });
        if a > 0.0 {
            let x0 = if align == 1 { x - m.adv } else { x };
            for (n, &c) in m.px.iter().enumerate() { if c > 0 { self.over(x0 + n as i32 % m.w, y + n as i32 / m.w, rgb, c as f32 / 255.0 * a) } }
        }
        m.adv
    }
}

struct Mask { w: i32, adv: i32, px: Vec<u8> }
fn mask(s: &str, px: i32, weight: i32) -> Mask {
    let t: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let face = wide(if weight >= 600 { "Segoe UI Semibold" } else { "Segoe UI" });
        let f = CreateFontW(-px, 0, 0, 0, if weight >= 600 { 600 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _,
            CLIP_DEFAULT_PRECIS as _, ANTIALIASED_QUALITY as _, 0, face.as_ptr());
        let of = SelectObject(dc, f as _);
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut sz);
        let (tw, th) = (sz.cx + 2, sz.cy);
        let mut out = Mask { w: tw.max(1), adv: sz.cx, px: vec![] };
        let (bmp, bits) = dib(dc, tw, th);
        if !bmp.is_null() {
            let ob = SelectObject(dc, bmp as _);
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, 0x00FF_FFFF);
            TextOutW(dc, 0, 0, t.as_ptr(), t.len() as i32);
            GdiFlush();
            out.px = std::slice::from_raw_parts(bits, (tw * th).max(0) as usize).iter().map(|c| *c as u8).collect();
            SelectObject(dc, ob);
            DeleteObject(bmp as _);
        }
        SelectObject(dc, of);
        DeleteObject(f as _);
        DeleteDC(dc);
        out
    }
}

pub const ICON: i32 = 64;

/// Cobertura de uma superelipse; o expoente 5 fica muito próximo do canto contínuo da Apple.
pub fn squircle(nx: f32, ny: f32, size: f32) -> f32 {
    let r = (nx.abs().powi(5) + ny.abs().powi(5)).powf(0.2);
    ((1.0 - r) * size / 2.0 + 0.5).clamp(0.0, 1.0)
}

/// Média [a, r, g, b] de uma área de uma imagem quadrada de lado `n`.
pub fn area(src: &[u32], n: i32, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
    let (mut acc, mut tot) = ([0f32; 4], 0f32);
    for sy in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(n) { for sx in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(n) {
        let a = (((sx + 1) as f32).min(x1) - (sx as f32).max(x0)) * (((sy + 1) as f32).min(y1) - (sy as f32).max(y0));
        let p = src[(sy * n + sx) as usize];
        for (q, v) in acc.iter_mut().enumerate() { *v += (p >> (24 - q * 8) & 255) as f32 * a }
        tot += a;
    } }
    // fora da imagem conta como transparente
    let full = ((x1 - x0) * (y1 - y0)).max(tot).max(1e-6);
    acc.map(|v| v / full)
}

pub fn bmi(w: i32, h: i32) -> BITMAPINFO {
    let mut b: BITMAPINFO = unsafe { std::mem::zeroed() };
    b.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    b.bmiHeader.biWidth = w;
    b.bmiHeader.biHeight = -h;
    b.bmiHeader.biPlanes = 1;
    b.bmiHeader.biBitCount = 32;
    b
}

pub unsafe fn dib(dc: HDC, w: i32, h: i32) -> (HBITMAP, *mut u32) {
    let info = bmi(w, h);
    let mut bits = null_mut();
    let b = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (b, bits as *mut u32)
}

/// Só para os testes: grava a tela em BMP na pasta temporária.
#[cfg(test)]
pub fn dump(c: &Canvas, name: &str) {
    let mut f = b"BM".to_vec();
    for q in [c.px.len() as u32 * 4 + 54, 0, 54, 40, c.w as u32, (-c.h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend_from_slice(&q.to_le_bytes()) }
    for p in &c.px { f.extend_from_slice(&(p | 0xFF00_0000).to_le_bytes()) }
    std::fs::write(std::env::temp_dir().join(format!("{name}.bmp")), f).unwrap();
}
