//! Borda em volta das janelas maximizadas e contorno da janela ativa.
use crate::canvas::Canvas;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

pub struct Ring { pub hwnd: HWND, pub area: RECT, pub mon: usize, pub on: bool, pub a: f32, key: (i32, u32, i32) }

impl Ring {
    pub fn new(hwnd: HWND, area: RECT, mon: usize) -> Self { Ring { hwnd, area, mon, on: false, a: 0.0, key: (0, 0, 0) } }
    /// Moldura de `t` pixels colada por fora da área das janelas; os cantos externos são arredondados.
    pub fn paint(&mut self, t: i32, color: u32, radius: i32) {
        let (w, h) = (self.area.right - self.area.left + 2 * t, self.area.bottom - self.area.top + 2 * t);
        let mut c = Canvas::new(w, h);
        let r = (radius.min(t * 2)) as f32;
        let mut put = |x: i32, y: i32| {
            let (qx, qy) = ((x as f32 + 0.5 - w as f32 / 2.0).abs() - w as f32 / 2.0 + r, (y as f32 + 0.5 - h as f32 / 2.0).abs() - h as f32 / 2.0 + r);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            c.over(x, y, color, (0.5 - d).clamp(0.0, 1.0));
        };
        for y in 0..h { if y < t || y >= h - t { for x in 0..w { put(x, y) } } else { for x in (0..t).chain(w - t..w) { put(x, y) } } }
        c.present(self.hwnd, self.area.left - t, self.area.top - t, self.a);
        self.key = (t, color, radius);
    }
}

/// Cor do contorno que o próprio Windows 11 desenha; None devolve o padrão.
pub fn outline(h: HWND, color: Option<u32>) -> bool {
    let c = color.map_or(0xFFFF_FFFF, |c| (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255));
    unsafe { DwmSetWindowAttribute(h, 34, &c as *const _ as _, 4) == 0 }
}
