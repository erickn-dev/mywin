//! Painel visual de personalização. Tudo desenhado na nossa Canvas, com regiões clicáveis.
use crate::anim::{ease, flag};
use crate::bar::{tile, Icon};
use crate::canvas::Canvas;
use crate::config::Config;
use crate::scene::{mix, Img, Scene};
use crate::feeds::TOPICS;
use crate::widgets::{self, Data, Look, NAMES, THEMES};
use std::collections::HashMap;
use windows_sys::Win32::Foundation::HWND;

pub const W: i32 = 900;
pub const H: i32 = 600;
const PAGES: [&str; 8] = ["Temas", "Estilo", "Widgets", "Barra", "Janelas", "Notch", "Extras", "Geral"];
const X: i32 = 196;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Act {
    Page(usize), Cmd(usize), Slide(usize), Sv, Hue, Color(usize), SaveStyle, UseStyle(usize), DelStyle(usize),
    City, Auto, AddApp, Site, NewLayout, Layout(usize), DelLayout(usize), PinSel(usize), PinMove(i32), PinDel, Quit,
}
type R = [i32; 4];

pub struct Panel {
    pub hwnd: HWND, pub page: usize, pub hover: Option<Act>, pub drag: Option<(Act, R)>, pub sel: usize, pub pin: usize,
    pub hsv: (f32, f32, f32), pub cv: Canvas, pub hits: Vec<(R, Act)>, pub dpi: u32, thumbs: Vec<Img>, look: Look,
    vals: HashMap<(u8, Act), f32>, pub dt: f32, pub moving: bool, pub enter: f32, pub fresh: Option<String>, pub keys: u8, cache: Vec<Vec<u32>>,
}

pub fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let f = |n: f32| { let k = (n + h * 6.0) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 };
    f(5.0) << 16 | f(3.0) << 8 | f(1.0)
}
pub fn to_hsv(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 { 0.0 } else if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

const TXT: u32 = 0xF3F1F8;

impl Panel {
    pub fn new(hwnd: HWND, dpi: u32, look: Look) -> Self {
        let thumbs = (0..THEMES.len()).map(|i| { let s = Scene::new(i, 456, 256); let mut im = Img::new(456, 256); s.render(4.3, &mut im); im }).collect();
        let d = |v: i32| v * dpi as i32 / 96;
        Panel { hwnd, page: 0, hover: None, drag: None, sel: 2, pin: 0, hsv: to_hsv(look.accent), cv: Canvas::new(d(W), d(H)), hits: vec![], dpi, thumbs, look, vals: HashMap::new(), dt: 0.0, moving: false, enter: 0.0, fresh: None, keys: 0, cache: vec![vec![]; THEMES.len()] }
    }
    pub fn d(&self, v: i32) -> i32 { v * self.dpi as i32 / 96 }
    pub fn at(&self, x: i32, y: i32) -> Option<(Act, R)> {
        self.hits.iter().rev().find(|(r, _)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]).map(|h| (h.1, h.0))
    }
    pub fn sync_color(&mut self, k: &Look) {
        let c = [k.panel, k.border, k.accent, k.text][self.sel];
        if hsv(self.hsv.0, self.hsv.1, self.hsv.2) != c { self.hsv = to_hsv(c) }
    }

    // ------------------------------------------------------------ elementos
    /// Valor animado por elemento; na primeira vez já começa no destino.
    fn val(&mut self, id: u8, a: Act, to: f32, rate: f32) -> f32 {
        let v = self.vals.entry((id, a)).or_insert(to);
        self.moving |= ease(v, to, self.dt, rate, 0.005);
        *v
    }
    /// Registra a região clicável e devolve o brilho do mouse em cima (0 a 1).
    fn hit(&mut self, r: R, a: Act) -> f32 {
        let q = r.map(|v| self.d(v));
        self.hits.push((q, a));
        let on = self.hover == Some(a);
        if !self.vals.contains_key(&(0, a)) { self.vals.insert((0, a), 0.0); }
        self.val(0, a, flag(on), 16.0)
    }
    /// Como `boxy`, com posição fracionária para movimento macio.
    fn boxf(&mut self, r: [f32; 4], rad: f32, c: u32, a: f32) {
        let k = self.dpi as f32 / 96.0;
        self.cv.solid(r[0] * k, r[1] * k, r[2] * k, r[3] * k, rad * k, c, a);
    }
    fn knob(&mut self, x: i32, y: i32, a: Act, on: bool) {
        let v = self.val(1, a, flag(on), 15.0);
        let acc = self.look.accent;
        self.boxy([x, y, 40, 22], 11, 0xFFFFFF, 0.2 * (1.0 - v));
        self.boxy([x, y, 40, 22], 11, acc, v);
        let c = if lum(acc) > 0.5 { mix(0xFFFFFF, 0x17131F, v) } else { 0xFFFFFF };
        self.boxf([x as f32 + 3.0 + 18.0 * v, y as f32 + 3.0, 16.0, 16.0], 8.0, c, 1.0);
    }
    fn text(&mut self, x: i32, y: i32, px: i32, w: i32, s: &str, c: u32, a: f32) -> i32 {
        let (x, y, px) = (self.d(x), self.d(y), self.d(px));
        self.cv.text(s, x, y, px, w, c, a, 0) * 96 / self.dpi as i32
    }
    fn mid(&mut self, r: R, px: i32, w: i32, s: &str, c: u32, a: f32) {
        let tw = Canvas::measure(s, self.d(px), w);
        let (x, y) = (self.d(r[0]) + (self.d(r[2]) - tw) / 2, self.d(r[1]) + (self.d(r[3]) - self.d(px) * 4 / 3) / 2);
        self.cv.text(s, x, y, self.d(px), w, c, a, 0);
    }
    fn boxy(&mut self, r: R, rad: i32, c: u32, a: f32) {
        let q = r.map(|v| self.d(v) as f32);
        let rad = self.d(rad) as f32;
        self.cv.solid(q[0], q[1], q[2], q[3], rad, c, a);
    }
    fn button(&mut self, r: R, s: &str, a: Act, strong: bool) {
        let on = self.hit(r, a);
        let acc = self.look.accent;
        if strong { self.boxy(r, 8, mix(acc, 0xFFFFFF, 0.2 * on), 1.0) } else { self.boxy(r, 8, 0xFFFFFF, 0.09 + 0.08 * on) }
        let c = if !strong { TXT } else if lum(acc) > 0.5 { 0x17131F } else { 0xFFFFFF };
        self.mid(r, 13, 600, s, c, 1.0);
    }
    fn seg(&mut self, x: i32, y: i32, w: i32, opts: &[(&str, Act, bool)]) {
        let n = opts.len() as i32;
        self.boxy([x, y, w * n + 6, 34], 9, 0x000000, 0.30);
        let acc = self.look.accent;
        let sel = opts.iter().position(|o| o.2);
        if let Some(i) = sel {
            let v = self.val(2, opts[0].1, i as f32, 15.0);
            self.boxf([(x + 3) as f32 + v * w as f32, (y + 3) as f32, w as f32, 28.0], 7.0, acc, 1.0);
        }
        for (i, (s, a, on)) in opts.iter().enumerate() {
            let r = [x + 3 + i as i32 * w, y + 3, w, 28];
            let h = self.hit(r, *a);
            if !*on { self.boxy(r, 7, 0xFFFFFF, 0.10 * h) }
            let v = self.val(1, *a, flag(*on), 15.0);
            let c = if lum(acc) > 0.5 { mix(TXT, 0x17131F, v) } else { 0xFFFFFF };
            self.mid(r, 13, if *on { 600 } else { 400 }, s, c, 1.0);
        }
    }
    fn toggle(&mut self, y: i32, name: &str, note: &str, a: Act, on: bool) {
        let r = [X, y, 680, 46];
        let h = self.hit(r, a);
        self.boxy(r, 10, 0xFFFFFF, 0.055 + 0.045 * h);
        self.text(X + 16, y + if note.is_empty() { 13 } else { 5 }, 14, 600, name, TXT, 1.0);
        if !note.is_empty() { self.text(X + 16, y + 24, 12, 400, note, TXT, 0.6); }
        self.knob(X + 624, y + 12, a, on);
    }
    fn half(&mut self, x: i32, y: i32, w: i32, name: &str, a: Act, on: bool) {
        let r = [x, y, w, 46];
        let h = self.hit(r, a);
        self.boxy(r, 10, 0xFFFFFF, 0.055 + 0.045 * h);
        self.text(x + 16, y + 13, 14, 600, name, TXT, 1.0);
        self.knob(x + w - 52, y + 12, a, on);
    }
    fn label(&mut self, x: i32, y: i32, s: &str) { self.text(x, y, 12, 600, s, TXT, 0.62); }
    fn slider(&mut self, x: i32, y: i32, name: &str, val: &str, pos: f32, id: usize) {
        self.label(x, y, name);
        let tw = Canvas::measure(val, self.d(12), 600) * 96 / self.dpi as i32;
        self.text(x + 220 - tw, y, 12, 600, val, TXT, 1.0);
        let acc = self.look.accent;
        let a = Act::Slide(id);
        let held = self.drag.is_some_and(|q| q.0 == a);
        let pos = self.val(1, a, pos, if held { 40.0 } else { 14.0 });
        let h = self.hit([x, y + 16, 220, 26], a).max(flag(held));
        let (fx, fy) = (x as f32, y as f32);
        self.boxf([fx, fy + 26.0, 220.0, 6.0], 3.0, 0xFFFFFF, 0.16);
        self.boxf([fx, fy + 26.0, (220.0 * pos).max(6.0), 6.0], 3.0, acc, 1.0);
        let g = 14.0 + 4.0 * h; // o botão cresce um pouco ao ser tocado
        self.boxf([fx + 206.0 * pos + (14.0 - g) / 2.0, fy + 29.0 - g / 2.0, g, g], g / 2.0, 0xFFFFFF, 1.0);
    }
    fn thumb(&mut self, i: usize, r: R) {
        let q = r.map(|v| self.d(v));
        let rad = self.d(12) as f32;
        if self.cache[i].is_empty() {
            let im = &self.thumbs[i];
            let (sx, sy) = (im.w as f32 / q[2] as f32, im.h as f32 / q[3] as f32);
            self.cache[i] = (0..q[2] * q[3]).map(|n| {
                let (fx, fy) = (((n % q[2]) as f32 + 0.5) * sx - 0.5, ((n / q[2]) as f32 + 0.5) * sy - 0.5);
                let (ix, iy) = ((fx.max(0.0) as i32).min(im.w - 2), (fy.max(0.0) as i32).min(im.h - 2));
                let (a, b) = ((fx - ix as f32).clamp(0.0, 1.0), (fy - iy as f32).clamp(0.0, 1.0));
                let p = |x: i32, y: i32| im.px[(y * im.w + x) as usize];
                mix(mix(p(ix, iy), p(ix + 1, iy), a), mix(p(ix, iy + 1), p(ix + 1, iy + 1), a), b)
            }).collect();
        }
        let c = &self.cache[i];
        self.cv.round(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32, rad, |x, y| (c[((y - q[1]) * q[2] + x - q[0]) as usize], 1.0));
    }

    // -------------------------------------------------------------- páginas
    pub fn paint(&mut self, cfg: &Config, data: &Data, icons: &mut HashMap<String, Icon>, auto: bool, look: Look) {
        self.look = look;
        self.moving = false;
        let look = self.look;
        self.hits.clear();
        let bg = mix(look.panel, 0x111018, 0.62);
        self.cv.px.fill(bg | 0xFF00_0000);
        self.boxy([0, 0, 176, H], 0, 0x000000, 0.22);
        let u = self.d(2).max(1);
        let (a, b) = (self.d(24), self.d(28));
        self.cv.pixel_text("MYWIN", a + u, b + u, u + u / 2, mix(bg, 0, 0.6));
        self.cv.pixel_text("MYWIN", a, b, u + u / 2, look.accent);
        // seleção que desliza entre as páginas
        let v = self.val(3, Act::Page(0), self.page as f32, 15.0);
        self.boxf([12.0, 76.0 + v * 44.0, 152.0, 38.0], 9.0, 0xFFFFFF, 0.13);
        self.boxf([12.0, 86.0 + v * 44.0, 3.0, 18.0], 1.0, look.accent, 1.0);
        for (i, p) in PAGES.iter().enumerate() {
            let r = [12, 76 + i as i32 * 44, 152, 38];
            let h = self.hit(r, Act::Page(i));
            if self.page != i { self.boxy(r, 9, 0xFFFFFF, 0.06 * h) }
            self.text(28, r[1] + 9, 14, if self.page == i { 600 } else { 400 }, p, TXT, if self.page == i { 1.0 } else { 0.78 });
        }
        self.text(24, H - 34, 11, 400, "As mudanças valem na hora", TXT, 0.45);
        self.text(X, 20, 24, 600, PAGES[self.page], TXT, 1.0);
        match self.page { 0 => self.themes(cfg), 1 => self.style(cfg, data), 2 => self.widgets(cfg), 3 => self.bar(cfg, icons), 4 => self.windows(cfg), 5 => self.notch(cfg), 6 => self.extras(cfg), _ => self.general(cfg, auto) }
        // a página entra subindo e ganhando opacidade
        self.moving |= ease(&mut self.enter, 1.0, self.dt, 12.0, 0.01);
        if self.enter < 1.0 {
            let (x0, w, h) = (self.d(177) as usize, self.cv.w as usize, self.cv.h as usize);
            let off = ((1.0 - self.enter) * self.d(22) as f32) as usize;
            let t = (self.enter * 256.0) as u32;
            let part = |c: u32| ((((bg & 0xFF00FF) * (256 - t) + (c & 0xFF00FF) * t) >> 8) & 0xFF00FF) | ((((bg & 0xFF00) * (256 - t) + (c & 0xFF00) * t) >> 8) & 0xFF00) | 0xFF00_0000;
            for y in (0..h).rev() {
                let (row, src) = (y * w, y.checked_sub(off).map(|s| s * w));
                for x in x0..w { let c = src.map_or(bg, |s| self.cv.px[s + x]); self.cv.px[row + x] = part(c) }
            }
        }
    }

    fn themes(&mut self, cfg: &Config) {
        for i in 0..THEMES.len() {
            let r = [X + (i as i32 % 3) * 230, 66 + (i as i32 / 3) * 134, 220, 124];
            let h = self.hit(r, Act::Cmd(100 + i));
            let on = cfg.theme == i;
            let v = self.val(1, Act::Cmd(100 + i), flag(on), 13.0);
            let o = [r[0] - 3, r[1] - 3, r[2] + 6, r[3] + 6];
            if v < 1.0 { self.boxy(o, 15, 0xFFFFFF, 0.35 * h * (1.0 - v)) }
            if v > 0.0 { let c = self.look.accent; self.boxy(o, 15, c, v) }
            self.thumb(i, r);
            self.boxy([r[0] + 8, r[1] + 92, 20 + Canvas::measure(THEMES[i].name, self.d(13), 600) * 96 / self.dpi as i32, 24], 7, 0x000000, 0.62);
            self.text(r[0] + 18, r[1] + 95, 13, 600, THEMES[i].name, 0xFFFFFF, 1.0);
        }
        self.label(X, 484, "VISUAL");
        self.seg(X, 504, 100, &[("Pixel", Act::Cmd(200), !cfg.glass), ("Glass", Act::Cmd(201), cfg.glass)]);
        self.label(X + 302, 484, "WALLPAPER");
        self.seg(X + 302, 504, 124, &[("Animado", Act::Cmd(311), cfg.wallpaper && !cfg.still), ("Parado", Act::Cmd(312), cfg.wallpaper && cfg.still), ("Do Windows", Act::Cmd(313), !cfg.wallpaper)]);
    }

    fn style(&mut self, cfg: &Config, data: &Data) {
        // prévia ao vivo
        let (px, py, pw, ph) = (self.d(X), self.d(60), self.d(680), self.d(152));
        let s = self.d(3).max(1);
        let im = &self.thumbs[cfg.theme];
        let oy = self.d(210);
        self.cv.round(px as f32, py as f32, pw as f32, ph as f32, self.d(12) as f32, |x, y| {
            let (a, b) = ((x - px) / s, (y - py + oy) / s);
            (im.px[(b.clamp(0, im.h - 1) * im.w + a.clamp(0, im.w - 1)) as usize] & 0xFFFFFF, 1.0)
        });
        let u = self.d(2).max(1);
        for (n, kind) in [0usize, 2].into_iter().enumerate() {
            let (x, y) = (self.d(60) + n as i32 * self.d(316), self.d(24));
            let c = widgets::render(kind, u, &self.look, data, Some((&self.thumbs[cfg.theme], x as f32, (y + oy) as f32, s as f32)));
            for j in 0..c.h { for i in 0..c.w {
                let p = c.px[(j * c.w + i) as usize];
                let a = p >> 24;
                if a == 0 { continue }
                let un = |s: u32| ((p >> s & 255) * 255 / a).min(255) << s;
                self.cv.over(px + x + i, py + y + j, un(16) | un(8) | un(0), a as f32 / 255.0);
            } }
        }
        self.seg(X, 222, 90, &[("Pixel", Act::Cmd(200), !cfg.glass), ("Glass", Act::Cmd(201), cfg.glass)]);
        self.button([X + 480, 222, 200, 34], "Voltar às cores do tema", Act::Cmd(900), false);
        let cols = [self.look.panel, self.look.border, self.look.accent, self.look.text];
        for (i, n) in ["Fundo", "Borda", "Destaque", "Texto"].iter().enumerate() {
            let r = [X, 270 + i as i32 * 45, 186, 40];
            let h = self.hit(r, Act::Color(i));
            self.boxy(r, 9, 0xFFFFFF, 0.05 + 0.05 * h);
            if i == 0 {
                let v = self.val(3, Act::Color(0), self.sel as f32, 15.0);
                let c = self.look.accent;
                self.boxf([X as f32, 270.0 + v * 45.0, 186.0, 40.0], 9.0, 0xFFFFFF, 0.12);
                self.boxf([X as f32, 281.0 + v * 45.0, 3.0, 18.0], 1.0, c, 1.0);
            }
            self.boxy([X + 13, r[1] + 9, 22, 22], 6, 0xFFFFFF, 0.5);
            self.boxy([X + 14, r[1] + 10, 20, 20], 5, cols[i], 1.0);
            self.text(X + 45, r[1] + 10, 13, 600, n, TXT, 1.0);
            self.text(X + 122, r[1] + 11, 12, 400, &format!("#{:06X}", cols[i]), TXT, 0.65);
        }
        // seletor de cor
        let sv = [X + 204, 270, 220, 142];
        let hue = [X + 204, 424, 220, 20];
        let (q, z) = (sv.map(|v| self.d(v)), hue.map(|v| self.d(v)));
        let (h, sa, v) = self.hsv;
        // com o matiz fixo, só saturação e brilho mudam de um pixel para o outro
        let tint = [5.0f32, 3.0, 1.0].map(|n| { let k = (n + h * 6.0) % 6.0; k.min(4.0 - k).clamp(0.0, 1.0) });
        let band: Vec<u32> = (0..=z[2]).map(|x| hsv(x as f32 / z[2] as f32, 1.0, 1.0)).collect();
        self.cv.round(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32, self.d(8) as f32, |x, y| {
            let (s, v) = ((x - q[0]) as f32 / q[2] as f32, 1.0 - (y - q[1]) as f32 / q[3] as f32);
            let f = |k: f32| ((v - v * s * k) * 255.0 + 0.5) as u32;
            (f(tint[0]) << 16 | f(tint[1]) << 8 | f(tint[2]), 1.0)
        });
        self.cv.round(z[0] as f32, z[1] as f32, z[2] as f32, z[3] as f32, self.d(8) as f32, |x, _| (band[(x - z[0]).clamp(0, z[2]) as usize], 1.0));
        self.hit(sv, Act::Sv);
        self.hit(hue, Act::Hue);
        let (cx, cy) = (sv[0] + (sa * 220.0) as i32, sv[1] + ((1.0 - v) * 142.0) as i32);
        self.boxy([cx - 8, cy - 8, 16, 16], 8, 0xFFFFFF, 1.0);
        self.boxy([cx - 6, cy - 6, 12, 12], 6, hsv(h, sa, v), 1.0);
        let hx = hue[0] + (h * 220.0) as i32;
        self.boxy([hx - 4, hue[1] - 3, 8, 26], 4, 0xFFFFFF, 1.0);
        self.boxy([hx - 2, hue[1] - 1, 4, 22], 2, hsv(h, 1.0, 1.0), 1.0);
        self.slider(X + 446, 270, "Opacidade", &format!("{}%", cfg.opacity), cfg.opacity as f32 / 100.0, 0);
        self.slider(X + 446, 328, "Cantos arredondados", &cfg.radius.to_string(), cfg.radius as f32 / 26.0, 1);
        self.slider(X + 446, 386, "Contorno", &cfg.line.to_string(), cfg.line as f32 / 3.0, 2);
        self.label(X, 468, "MEUS ESTILOS");
        for (i, s) in cfg.styles.iter().enumerate() {
            let r = [X + i as i32 * 66, 490, 58, 52];
            let h = self.hit(r, Act::UseStyle(i));
            { let v = self.val(1, Act::UseStyle(i), flag(*s == cfg.look()), 13.0).max(0.7 * h); let c = self.look.accent; self.boxy([r[0] - 2, r[1] - 2, 62, 56], 11, c, v) }
            self.boxy(r, 9, s.border, 1.0);
            self.boxy([r[0] + 2, r[1] + 2, 54, 48], 7, s.panel, 1.0);
            self.boxy([r[0] + 9, r[1] + 12, 24, 7], 3, s.text, 1.0);
            self.boxy([r[0] + 9, r[1] + 25, 38, 7], if s.glass { 3 } else { 0 }, s.accent, 1.0);
            let x = [r[0] + 40, r[1] + 1, 17, 17];
            let hx = self.hit(x, Act::DelStyle(i));
            let v = h.max(hx);
            if v > 0.0 { self.boxy(x, 8, mix(0x000000, 0xE5534B, hx), 0.85 * v); self.mid([x[0], x[1] - 1, 17, 17], 12, 600, "×", 0xFFFFFF, v) }
        }
        if cfg.styles.is_empty() { self.text(X, 504, 13, 400, "Ajuste as cores acima e salve o resultado para usar quando quiser.", TXT, 0.6); }
        if cfg.styles.len() < 8 { self.button([X + 536, 498, 144, 36], "Salvar estilo", Act::SaveStyle, true) }
    }

    fn widgets(&mut self, cfg: &Config) {
        for (i, n) in NAMES.iter().enumerate() { self.half(X + (i as i32 % 4) * 172, 60 + (i as i32 / 4) * 50, 164, n, Act::Cmd(300 + i), cfg.widgets[i]) }
        self.half(X + 3 * 172, 60 + 2 * 50, 164, "Clima simples", Act::Cmd(413), cfg.wx_simple);
        self.label(X, 216, "TAMANHO");
        self.seg(X, 236, 100, &[("Mini", Act::Cmd(601), cfg.size == 1), ("Normal", Act::Cmd(602), cfg.size == 2), ("Grande", Act::Cmd(603), cfg.size == 3), ("Gigante", Act::Cmd(604), cfg.size == 4)]);
        self.toggle(292, "Alinhar ao arrastar", "Os widgets grudam nas margens e uns nos outros", Act::Cmd(402), cfg.snap);
        self.toggle(346, "Travar posições", "Evita mover sem querer", Act::Cmd(403), cfg.lock);
        self.boxy([X, 412, 680, 56], 10, 0xFFFFFF, 0.055);
        self.text(X + 16, 420, 14, 600, "Cidade do clima e das notícias", TXT, 1.0);
        let c = if cfg.city.is_empty() { "Nenhuma. O clima só é buscado depois que você escolher." } else { &cfg.city };
        self.text(X + 16, 440, 12, 400, c, TXT, 0.6);
        self.button([X + 540, 423, 124, 34], if cfg.city.is_empty() { "Escolher" } else { "Trocar" }, Act::City, false);
        self.button([X + 500, 239, 180, 34], "Reorganizar widgets", Act::Cmd(406), false);
        self.label(X, 482, "TEMA DAS NOTÍCIAS");
        let opts: Vec<(&str, Act, bool)> = TOPICS.iter().enumerate().map(|(i, s)| (*s, Act::Cmd(610 + i), cfg.topic as usize == i)).collect();
        self.seg(X, 502, 96, &opts);
        self.text(X, 546, 12, 400, "Fontes: g1, ge, BBC Brasil e AwesomeAPI. No tema Cidade, o nome dela vai para o Google Notícias.", TXT, 0.6);
    }

    fn bar(&mut self, cfg: &Config, icons: &mut HashMap<String, Icon>) {
        self.toggle(64, "Usar a barra do MyWin", "Desligue para voltar à barra do Windows", Act::Cmd(320), cfg.bar);
        self.label(X, 122, "ÍCONES");
        let ic = cfg.bar_icons;
        self.seg(X, 142, 134, &[("Ladrilho branco", Act::Cmd(330), ic == 0), ("Ladrilho escuro", Act::Cmd(331), ic == 1), ("Cor do tema", Act::Cmd(332), ic == 2), ("Originais", Act::Cmd(333), ic == 3), ("Pixel art", Act::Cmd(334), ic == 4)]);
        self.label(X, 188, "FORMATO");
        self.seg(X, 208, 104, &[("Inteira", Act::Cmd(321), !cfg.bar_float), ("Flutuante", Act::Cmd(322), cfg.bar_float)]);
        self.label(X + 232, 188, "ALTURA");
        self.seg(X + 232, 208, 69, &[("Mini", Act::Cmd(350), cfg.bar_size == 0), ("Normal", Act::Cmd(351), cfg.bar_size == 1), ("Grande", Act::Cmd(352), cfg.bar_size == 2)]);
        self.label(X + 464, 188, "POSIÇÃO DOS APPS");
        self.seg(X + 464, 208, 104, &[("Centro", Act::Cmd(325), !cfg.bar_left), ("Esquerda", Act::Cmd(326), cfg.bar_left)]);
        self.half(X, 254, 176, "Hora e avisos", Act::Cmd(327), cfg.bar_clock);
        self.half(X + 184, 254, 176, "Wi-Fi e som", Act::Cmd(340), cfg.bar_status);
        self.seg(X + 368, 260, 102, &[("Junto", Act::Cmd(343), cfg.side == 0), ("Separado", Act::Cmd(344), cfg.side == 1), ("Sem nada", Act::Cmd(345), cfg.side == 2)]);
        self.label(X, 312, "APPS FIXADOS");
        let pins = cfg.pins.as_deref().unwrap_or(&[]);
        let look = self.look;
        self.boxy([X, 332, 680, 144], 12, 0x000000, 0.20);
        for (i, p) in pins.iter().enumerate().take(22) {
            let r = [X + 10 + (i as i32 % 11) * 60, 338 + (i as i32 / 11) * 66, 56, 60];
            let h = self.hit(r, Act::PinSel(i));
            let v = self.val(1, Act::PinSel(i), flag(self.pin == i), 14.0);
            self.boxy(r, 10, look.accent, 0.35 * v);
            self.boxy(r, 10, 0xFFFFFF, 0.10 * h * (1.0 - v));
            let key = if p.exe.is_empty() { &p.path } else { &p.exe };
            let ic = icons.entry(key.clone()).or_insert_with(|| crate::bar::load_icon(&p.exe, &p.path, 0));
            let o = if cfg.bar_icons == 4 { 8 } else { 12 };
            let s = self.d(56 - 2 * o);
            let (x, y) = (self.d(r[0] + o), self.d(r[1] + o + 2));
            tile(&mut self.cv, ic, &p.name, x, y, s, cfg.bar_icons, &look, h);
        }
        if pins.is_empty() { self.text(X + 20, 394, 13, 400, "Nenhum app fixado. Use o botão abaixo para adicionar.", TXT, 0.6); }
        self.button([X, 488, 150, 36], "Adicionar app...", Act::AddApp, true);
        if let Some(p) = pins.get(self.pin) {
            self.button([X + 164, 488, 40, 36], "‹", Act::PinMove(-1), false);
            self.button([X + 210, 488, 40, 36], "›", Act::PinMove(1), false);
            self.button([X + 256, 488, 100, 36], "Remover", Act::PinDel, false);
            let n: String = p.name.chars().take(36).collect();
            self.text(X + 372, 496, 13, 400, &n, TXT, 0.75);
        }
        self.text(X, 538, 12, 400, "Na barra: clique com o botão direito em um app para fixar, abrir outra janela ou fechar.", TXT, 0.6);
        self.text(X, 557, 12, 400, "Em \"Sem nada\", encoste o mouse no canto inferior direito para ver hora, status e ícones ocultos.", TXT, 0.6);
    }

    fn windows(&mut self, cfg: &Config) {
        // prévia: uma tela com uma janela maximizada
        let r = [X, 64, 392, 220];
        self.boxy([X - 3, 61, 398, 226], 15, 0x000000, 0.5);
        let q = r.map(|v| self.d(v));
        let im = &self.thumbs[cfg.theme];
        self.cv.round(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32, self.dpi as f32 / 8.0, |x, y| {
            (im.px[(((y - q[1]) * im.h / q[3]).min(im.h - 1) * im.w + ((x - q[0]) * im.w / q[2]).min(im.w - 1)) as usize], 1.0)
        });
        let k = self.look;
        let gap = self.val(4, Act::Slide(3), cfg.gap as f32, 14.0) * 0.5;
        let ring = self.val(4, Act::Slide(4), cfg.ring.min(cfg.gap) as f32, 14.0) * 0.5;
        let col = [k.accent, k.border, k.text][cfg.ring_color as usize];
        let (fx, fy, fw, fh) = (X as f32 + gap, 64.0 + gap, 392.0 - 2.0 * gap, 194.0 - 2.0 * gap);
        if ring > 0.1 { self.boxf([fx - ring, fy - ring, fw + 2.0 * ring, fh + 2.0 * ring], if k.glass { ring * 1.6 } else { 0.0 }, col, 1.0) }
        self.boxf([fx, fy, fw, fh], 0.0, 0xF4F4F7, 1.0);
        self.boxf([fx, fy, fw, 15.0], 0.0, 0xDDDDE4, 1.0);
        for i in 0..3 { self.boxf([fx + fw - 14.0 - i as f32 * 13.0, fy + 5.0, 6.0, 6.0], 3.0, [0xE5605A, 0x9A9AA6, 0x9A9AA6][i], 1.0) }
        for i in 0..5 { self.boxf([fx + 18.0, fy + 34.0 + i as f32 * 21.0, [210.0, 290.0, 250.0, 270.0, 160.0][i], 8.0], 4.0, 0xCBCBD6, 1.0) }
        self.boxf([X as f32 + 136.0, 264.0, 120.0, 16.0], 4.0, k.panel, 0.9);
        for i in 0..5 { self.boxf([X as f32 + 150.0 + i as f32 * 20.0, 267.0, 10.0, 10.0], 2.0, k.accent, 0.9) }
        self.slider(X + 424, 70, "Margem em volta", &format!("{} px", cfg.gap), cfg.gap as f32 / 40.0, 3);
        self.slider(X + 424, 132, "Espessura da borda", &if cfg.ring == 0 { "sem borda".into() } else { format!("{} px", cfg.ring) }, cfg.ring as f32 / 10.0, 4);
        self.label(X + 424, 194, "COR");
        self.seg(X + 424, 214, 80, &[("Destaque", Act::Cmd(346), cfg.ring_color == 0), ("Borda", Act::Cmd(347), cfg.ring_color == 1), ("Texto", Act::Cmd(348), cfg.ring_color == 2)]);
        self.text(X + 424, 258, 12, 400, "As cores vêm da página Estilo.", TXT, 0.6);
        self.toggle(304, "Contorno colorido na janela ativa", "Para janelas que não estão maximizadas. Precisa do Windows 11.", Act::Cmd(349), cfg.outline);
        self.text(X, 368, 12, 400, "A borda ocupa a margem, então precisa de alguns pixels de folga para aparecer.", TXT, 0.6);
        self.text(X, 387, 12, 400, "Jogos e vídeos em tela cheia não mudam.", TXT, 0.6);
    }

    fn notch(&mut self, cfg: &Config) {
        self.toggle(66, "Notch no topo da tela", "Passe o mouse no centro do topo para abrir", Act::Cmd(360), cfg.notch);
        self.label(X, 128, "ESTILO");
        self.seg(X, 148, 130, &[("Igual ao geral", Act::Cmd(370), cfg.notch_style == 0), ("Pixel", Act::Cmd(371), cfg.notch_style == 1), ("Suave", Act::Cmd(372), cfg.notch_style == 2)]);
        self.button([X + 530, 148, 150, 34], "Ver agora", Act::Cmd(381), false);
        self.label(X, 200, "TAMANHO");
        self.seg(X, 220, 104, &[("Compacta", Act::Cmd(375), cfg.notch_size == 0), ("Normal", Act::Cmd(376), cfg.notch_size == 1), ("Grande", Act::Cmd(377), cfg.notch_size == 2)]);
        self.label(X + 354, 200, "FUNDO");
        self.seg(X + 354, 220, 160, &[("Preto", Act::Cmd(373), cfg.notch_dark), ("Cor do tema", Act::Cmd(374), !cfg.notch_dark)]);
        self.toggle(274, "Notch inteligente", "Abre na aba que você deve querer; aprende com o uso, só neste PC", Act::Cmd(361), cfg.smart);
        self.toggle(326, "Mostrar a música", "Deixa capa e título visíveis enquanto toca", Act::Cmd(380), cfg.notch_music);
        self.toggle(378, "Avisar notificações", "Mostra quem mandou por alguns segundos", Act::Cmd(379), cfg.notch_notes);
        self.toggle(430, "Linha em repouso", "Sem ela, a notch some por completo até você passar o mouse", Act::Cmd(378), cfg.notch_line);
        self.toggle(482, "Histórico de copiados", "Guarda os últimos textos copiados, só na memória", Act::Cmd(382), cfg.clip);
    }

    fn extras(&mut self, cfg: &Config) {
        self.label(X, 66, "BICHINHO EM CIMA DA BARRA");
        let opts: Vec<(&str, Act, bool)> = crate::pet::NAMES.iter().enumerate().map(|(i, s)| (*s, Act::Cmd(620 + i), cfg.pet as usize == i)).collect();
        self.seg(X, 86, 110, &opts);
        self.toggle(130, "Também com janela maximizada", "Ele passeia por cima da parte de baixo da janela", Act::Cmd(624), cfg.pet_over);
        self.label(X, 196, "GRAVAÇÃO DE TELA");
        self.toggle(216, "Gravar o som do PC", "O microfone não é gravado", Act::Cmd(411), cfg.rec_sound);
        self.button([X, 272, 170, 36], if crate::rec::on() { "Parar gravação" } else { "Gravar a tela" }, Act::Cmd(412), true);
        self.text(X + 186, 281, 12, 400, "Ou Ctrl + Alt + R em qualquer lugar. Os vídeos ficam em Vídeos\\MyWin.", TXT, 0.6);
        self.label(X, 330, "ARRANJOS DE JANELAS");
        for (i, l) in cfg.layouts.iter().enumerate().take(6) {
            let r = [X + (i as i32 % 3) * 230, 350 + (i as i32 / 3) * 56, 220, 48];
            let h = self.hit(r, Act::Layout(i));
            self.boxy(r, 10, 0xFFFFFF, 0.055 + 0.055 * h);
            let s: String = l.name.chars().take(22).collect();
            self.text(r[0] + 14, r[1] + 6, 14, 600, &s, TXT, 1.0);
            let n = if l.slots.len() == 1 { "1 janela".to_string() } else { format!("{} janelas", l.slots.len()) };
            self.text(r[0] + 14, r[1] + 26, 11, 400, &if h > 0.5 { "abrir e arrumar".to_string() } else { n }, TXT, 0.6);
            let x = [r[0] + 190, r[1] + 13, 22, 22];
            let hx = self.hit(x, Act::DelLayout(i));
            self.boxy(x, 11, mix(0x000000, 0xE5534B, hx), 0.25 + 0.6 * hx);
            self.mid([x[0], x[1] - 1, 22, 22], 13, 600, "×", 0xFFFFFF, 0.6 + 0.4 * hx);
        }
        let y = 350 + (cfg.layouts.len().min(6) as i32 + 2) / 3 * 56;
        if cfg.layouts.is_empty() { self.text(X, 354, 13, 400, "Deixe seus programas como você gosta e salve. Depois um clique abre e arruma tudo.", TXT, 0.6); }
        let y = if cfg.layouts.is_empty() { 382 } else { y + 4 };
        self.button([X, y, 220, 36], "Salvar as janelas de agora", Act::NewLayout, false);
        if !cfg.layouts.is_empty() { self.text(X + 236, y + 9, 12, 400, "No lançador, digite \"arranjo\" para abrir um deles.", TXT, 0.6); }
    }

    fn general(&mut self, cfg: &Config, auto: bool) {
        self.label(X, 66, "FLUIDEZ DO WALLPAPER (QUADROS POR SEGUNDO)");
        self.seg(X, 86, 100, &[("8, mais leve", Act::Cmd(508), cfg.fps == 8), ("12", Act::Cmd(512), cfg.fps == 12), ("15", Act::Cmd(515), cfg.fps == 15), ("24", Act::Cmd(524), cfg.fps == 24)]);
        self.toggle(138, "Economizar na bateria", "Limita a animação a 5 quadros por segundo fora da tomada", Act::Cmd(401), cfg.battery);
        self.half(X, 190, 334, "Iniciar com o Windows", Act::Auto, auto);
        self.half(X + 346, 190, 334, "Animações", Act::Cmd(342), cfg.anim);
        self.toggle(242, "Modo jogo", "Com um jogo na frente, pausa o wallpaper e as buscas e segura os avisos", Act::Cmd(407), cfg.game_mode);
        self.toggle(294, "Avisar de versão nova", "Confere no GitHub algumas vezes por dia; nada é baixado sozinho", Act::Cmd(408), cfg.updates);
        let s = match self.keys { 1 => "Alt + Espaço abre a busca de apps, jogos, arquivos e contas", 2 => "Ctrl + Alt + Espaço abre a busca (outro programa já usa Alt + Espaço)", _ => "Um atalho abre a busca de apps, jogos, arquivos e contas" };
        self.toggle(346, "Lançador rápido", s, Act::Cmd(409), cfg.finder);
        let (now, new) = (crate::update::NOW, self.fresh.clone());
        let r = [X + 300, 416, 380, 36];
        match new {
            Some(v) => { let s = format!("Você tem a {now}. Saiu a {v}!"); self.text(r[0], 425, 13, 600, &s, TXT, 1.0); self.button([X + 540, 416, 140, 36], "Baixar no site", Act::Site, true) }
            None => { let s = format!("MyWin {now}"); self.text(X + 170, 425, 13, 400, &s, TXT, 0.6); }
        }
        self.button([X, 416, 150, 36], "Fechar o MyWin", Act::Quit, false);
        self.text(X, 464, 12, 400, "Ao fechar, a barra e o wallpaper do Windows voltam como estavam.", TXT, 0.6);
    }
}

fn lum(c: u32) -> f32 { ((c >> 16 & 255) as f32 * 0.30 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11) / 255.0 }

#[cfg(test)]
mod tests {
    use super::*;
    /// Tempo para desenhar cada página: cargo test tempo_do_painel -- --ignored --nocapture (com otimização)
    #[test]
    #[ignore]
    fn tempo_do_painel() {
        let c = Config::default();
        let mut p = Panel::new(std::ptr::null_mut(), 96, c.look());
        p.enter = 1.0;
        let d = Data { t: 0.0, news: None, from: 0, photos: &Default::default(), topic: 0, unix: 0, rates: &[], coins: [0; 3], tasks: &[], task_from: 0, games: None, games_from: 0, going: "", hover: None, now: widgets::Now { hour: 1, min: 1, day: 1, month: 1, dow: 1 }, weather: None, city: "", stats: Default::default(), daily: &Default::default(), reminders: &[], stickies: &[], pc: None };
        for i in 0..PAGES.len() {
            p.page = i;
            p.paint(&c, &d, &mut HashMap::new(), false, c.look());
            let best = (0..40).map(|_| { let t = std::time::Instant::now(); p.paint(&c, &d, &mut HashMap::new(), false, c.look()); t.elapsed().as_secs_f64() * 1000.0 }).fold(f64::MAX, f64::min);
            println!("{:8} {:.2} ms  soma {:x}", PAGES[i], best, p.cv.px.iter().fold(7u64, |a, &v| a.wrapping_mul(31).wrapping_add(v as u64)));
            crate::canvas::dump(&p.cv, &format!("mywin-painel{i}"));
        }
        let mut best = |n: &str, f: &mut dyn FnMut(&mut Panel)| { let b = (0..40).map(|_| { let t = std::time::Instant::now(); f(&mut p); t.elapsed().as_secs_f64() * 1000.0 }).fold(f64::MAX, f64::min); println!("  {n}: {b:.2} ms") };
        best("fundo", &mut |p| p.cv.px.fill(0xFF112233));
        best("lateral", &mut |p| p.boxy([0, 0, 176, H], 0, 0, 0.22));
        best("caixa 680x46", &mut |p| p.boxy([X, 100, 680, 46], 10, 0xFFFFFF, 0.05));
        best("texto", &mut |p| { p.text(X, 100, 14, 600, "Alinhar ao arrastar", TXT, 1.0); });
        best("texto apagado", &mut |p| { p.text(X, 100, 12, 400, "Os widgets grudam nas margens e uns nos outros", TXT, 0.6); });
        best("medida", &mut |_| { Canvas::measure("Alinhar ao arrastar", 14, 600); });
        best("botao", &mut |p| p.knob(X, 100, Act::Cmd(402), true));
        best("letreiro", &mut |p| p.cv.pixel_text("MYWIN", 20, 20, 3, 0xFFFFFF));
        best("widget", &mut |p| { widgets::render(2, 2, &p.look, &d, Some((&p.thumbs[0], 10.0, 10.0, 3.0))); });
    }
}
