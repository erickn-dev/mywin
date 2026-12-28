//! Notch no topo da tela: fininha em repouso, cresce com música e avisos, abre inteira com o mouse.
use crate::anim::{ease, flag};
use crate::canvas::{area, Canvas};
use crate::media::{Media, ART};
use crate::scene::mix;
use crate::widgets::{Look, Now};
use crate::bar::{load_icon, tile, Icon};
use crate::media::Note;
use crate::shots::{self, Shot};
use crate::sys::Chan;
use std::cell::RefCell;
use std::collections::HashMap;
use windows_sys::Win32::Foundation::{HWND, RECT};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hot { Prev, Play, Next, Seek, Vol, Mute, Net, Bell, Gear, Tab(usize), Row(usize), Del(usize), Btn(usize), Chan(usize), Quiet(usize), Out(usize), Pin(usize), Rec, Shot(usize) }
pub const TABS: [&str; 6] = ["Música", "Notificações", "Som", "Arquivos", "Copiados", "Lembretes"];
pub const FILES: usize = 3;

#[derive(Clone, Copy, PartialEq)]
pub enum Event { Volume, Power, Track, Note, Remind, Shot, Update, Rec, Video }

pub struct Notch {
    pub hwnd: HWND, pub mon: RECT, dpi: u32, real_dpi: u32, soft: bool, dark: bool, line: bool, music: bool, dot: f32, pub hold: u64, w: f32, h: f32, open: f32, mid: f32, glow: HashMap<Hot, f32>, pub tab: usize, slide: f32, turn: f32, pub top: usize, pub msg: (String, String), pub press: Option<(Hot, i32, i32)>, chans: Vec<f32>, lit: Vec<f32>, vol: f32, seek: f32, bars: [f32; 4], beat: u32,
    pub rect: RECT, hits: Vec<([i32; 4], Hot)>, pub hover: Option<Hot>, pub drag: Option<Hot>, pub big: bool, pub inside: u32, pub outside: u32,
    pub event: Option<(Event, u64)>, kind: Option<Event>, pub covered: bool, pub hidden: bool, pub moving: bool, pub level: Option<(i32, bool)>, pub power: Option<(u8, bool)>, pub live: bool, sheet: Option<(Canvas, usize)>, pub shot0: usize, pub flash: Option<(usize, f32)>, /** segundos de gravação da tela */ pub rec: Option<u64>,
}

pub struct View<'a> { pub now: &'a Now, pub media: Option<&'a Media>, pub city: Option<String>, pub notes: &'a [Note], pub news: bool, pub mix: &'a [Chan], pub outs: &'a [crate::sys::Out], pub fresh: bool, pub clips: &'a [crate::clip::Clip], pub clip_on: bool, pub shots: &'a [Shot], pub shelf: &'a [String], pub reminders: &'a [(u64, String)], pub unix: u64, pub icons: u8 }

const OPEN: i32 = 500;
const STRIP: i32 = 56;
const ROW: i32 = 46;
pub const ROWS: usize = 4;
pub const SHOTS: usize = 4;
/// Linhas de texto visíveis: os prints ocupam o lugar de duas.
pub fn rows(tab: usize, shots: bool) -> usize { if tab == 4 && shots { ROWS - 2 } else { ROWS } }
fn tall(tab: usize) -> i32 { STRIP + if tab == 0 { 204 } else { ROW * ROWS as i32 + 66 } }
const PILL: (i32, i32) = (284, 40);

fn time(s: f64) -> String { let s = s as i64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
/// Encurta com reticências até caber.
pub fn fit(s: &str, px: i32, weight: i32, max: i32) -> String {
    type Fits = HashMap<(String, i32, i32, i32), String>;
    thread_local!(static SEEN: RefCell<Fits> = RefCell::new(HashMap::new()));
    // medir texto é caro e o quadro se repete muito durante a animação
    let line: String = s.chars().take(160).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let key = (line, px, weight, max);
    if let Some(r) = SEEN.with(|m| m.borrow().get(&key).cloned()) { return r }
    let r = cut(key.0.trim(), px, weight, max);
    SEEN.with(|m| { let mut m = m.borrow_mut(); if m.len() > 200 { m.clear() } m.insert(key, r.clone()); });
    r
}
fn cut(s: &str, px: i32, weight: i32, max: i32) -> String {
    if Canvas::measure(s, px, weight) <= max { return s.into() }
    let c: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0, c.len());
    while lo < hi {
        let m = (lo + hi + 1) / 2;
        if Canvas::measure(&(c[..m].iter().collect::<String>() + "…"), px, weight) <= max { lo = m } else { hi = m - 1 }
    }
    c[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

impl Notch {
    pub fn new(hwnd: HWND, mon: RECT, dpi: u32) -> Self {
        Notch { hwnd, mon, dpi, real_dpi: dpi, soft: false, dark: true, line: true, music: true, dot: 0.0, hold: 0, w: 40.0, h: 0.0, open: 0.0, mid: 0.0, glow: HashMap::new(), tab: 0, slide: 0.0, turn: 1.0, top: 0, msg: Default::default(), press: None, chans: vec![], lit: vec![], vol: 0.0, seek: 0.0, bars: [0.2; 4], beat: 0, rect: mon, hits: vec![], hover: None, drag: None,
            big: false, inside: 0, outside: 0, event: None, kind: None, covered: false, hidden: false, moving: true, level: None, power: None, live: false, sheet: None, shot0: 0, flash: None, rec: None }
    }
    /// Aparência própria da notch, separada do visual geral.
    pub fn setup(&mut self, c: &crate::config::Config) {
        self.soft = match c.notch_style { 1 => false, 2 => true, _ => c.glass };
        (self.dark, self.line, self.music) = (c.notch_dark, c.notch_line, c.notch_music);
        self.dpi = self.real_dpi * [88, 100, 114][c.notch_size.min(2) as usize] / 100;
    }
    pub fn at(&self, sx: i32, sy: i32) -> Option<(Hot, f32)> {
        let (x, y) = (sx - self.rect.left, sy - self.rect.top);
        self.hits.iter().find(|h| x >= h.0[0] && y >= h.0[1] && x < h.0[0] + h.0[2] && y < h.0[1] + h.0[3]).map(|h| (h.1, ((x - h.0[0]) as f32 / h.0[2] as f32).clamp(0.0, 1.0)))
    }
    /// Posição ao longo de um controle, mesmo com o mouse já fora dele.
    pub fn along(&self, h: Hot, sx: i32) -> f32 { self.hits.iter().find(|q| q.1 == h).map_or(0.0, |q| ((sx - self.rect.left - q.0[0]) as f32 / q.0[2] as f32).clamp(0.0, 1.0)) }
    pub fn over(&self, sx: i32, sy: i32) -> bool { sx >= self.rect.left - 2 && sx < self.rect.right + 2 && sy < self.rect.bottom + 4 && sy >= self.mon.top }
    pub fn pill(&self) -> bool { !self.big && (self.event.is_some() || self.rec.is_some() || (self.live && self.music && !self.covered)) }
    pub fn go(&mut self, tab: usize) { if tab != self.tab { self.tab = tab; self.turn = 0.0; self.top = 0; self.shot0 = 0; self.chans.clear(); self.hover = None } }
    /// Já abre na aba, sem animar a troca.
    pub fn jump(&mut self, tab: usize) { self.go(tab); self.turn = 1.0; self.slide = tab as f32 }
    /// Está abrindo ou fechando?
    pub fn turning(&self) -> bool { self.open > 0.0 && self.open < 1.0 }
    /// Um passo do equalizador.
    pub fn pulse(&mut self) { self.beat = self.beat.wrapping_add(1) }

    pub fn draw(&mut self, dt: f32, k: &Look, v: &View, icons: &mut HashMap<String, Icon>) {
        let k = &Look { glass: self.soft, ..*k };
        let dpi = self.dpi as i32;
        let d = |x: i32| x * dpi / 96;
        let pill = self.pill();
        if let Some((e, _)) = self.event { self.kind = Some(e) } else if self.rec.is_some() { self.kind = Some(Event::Rec) } else if self.live && pill { self.kind = Some(Event::Track) }
        let to = if self.hidden { (d(90), 0) } else if self.big { (d(OPEN), d(tall(self.tab))) } else if pill { (d(PILL.0), d(PILL.1)) } else { (d(108), if self.line { d(5) } else { 0 }) };
        self.moving = false;
        let rate = if self.big { 15.0 } else { 13.0 };
        let level = self.level.map_or(0.0, |l| l.0 as f32 / 100.0);
        let frac = v.media.map_or(0.0, |m| m.frac());
        for m in [ease(&mut self.w, to.0 as f32, dt, rate, 0.5), ease(&mut self.h, to.1 as f32, dt, rate, 0.4), ease(&mut self.open, flag(self.big), dt, 12.0, 0.01), ease(&mut self.mid, flag(pill), dt, 12.0, 0.01)] { self.moving |= m }
        if self.drag != Some(Hot::Seek) { ease(&mut self.seek, frac, dt.max(0.016), 14.0, 0.002); }
        self.moving |= ease(&mut self.vol, level, dt, if self.drag == Some(Hot::Vol) { 40.0 } else { 16.0 }, 0.003);
        for h in [self.hover, self.drag].into_iter().flatten() { self.glow.entry(h).or_insert(0.0); }
        for (h, g) in self.glow.iter_mut() { self.moving |= ease(g, flag(self.hover == Some(*h) || self.drag == Some(*h)), dt, 16.0, 0.01) }
        self.glow.retain(|h, g| *g > 0.0 || self.hover == Some(*h) || self.drag == Some(*h));
        self.moving |= ease(&mut self.slide, self.tab as f32, dt, 15.0, 0.005);
        self.moving |= ease(&mut self.dot, flag(v.news), dt, 12.0, 0.01);
        self.moving |= ease(&mut self.turn, 1.0, dt, 11.0, 0.01);
        if let Some((_, t)) = &mut self.flash { *t -= dt / 1.4; self.moving = true; if *t <= 0.0 { self.flash = None } }
        if self.tab == 2 {
            self.chans.resize(v.mix.len(), 0.0);
            self.lit.resize(v.outs.len(), 0.0);
            for (c, o) in self.lit.iter_mut().zip(v.outs) { self.moving |= ease(c, flag(o.on), dt, 14.0, 0.01) }
            for (c, m) in self.chans.iter_mut().zip(v.mix) { self.moving |= ease(c, if m.mute { 0.0 } else { m.vol }, dt, 18.0, 0.003) }
        }
        let playing = v.media.is_some_and(|m| m.playing);
        for i in 0..4 {
            let n = (self.beat.wrapping_mul(2654435761).rotate_left(i as u32 * 7 + 3) ^ self.beat.wrapping_mul(97 + i as u32 * 31)) % 100;
            let to = if playing { 0.25 + 0.75 * n as f32 / 100.0 } else { 0.2 };
            if pill || self.big { self.moving |= ease(&mut self.bars[i], to, dt, 11.0, 0.03) }
        }
        let (w, h) = ((self.w.round() as i32).max(8), self.h.round() as i32);
        let x = (self.mon.left + self.mon.right - w) / 2;
        // no estilo suave ela se solta do topo ao abrir
        let top = self.mon.top + if self.soft { (self.open * d(8) as f32).round() as i32 } else { 0 };
        self.rect = RECT { left: x, top, right: x + w, bottom: top + h };
        self.hits.clear();
        if h < 1 { Canvas::new(1, 1).present(self.hwnd, x, self.mon.top, 0.0); return }

        let bg = (if self.dark { mix(k.panel, 0x0B0A0A, if k.glass { 0.94 } else { 0.86 }) } else { mix(k.panel, 0x050409, 0.25) }) & 0xFFFFFF;
        let mut cv = Canvas::new(w, h);
        cv.px.fill(0xFF00_0000 | bg);
        // em repouso, um traço discreto indica onde passar o mouse
        cv.rect(0, 0, w, h, k.accent, 0.38 * (1.0 - self.open.max(self.mid)).clamp(0.0, 1.0));
        // e, com música, a faixa fininha mostra o andamento da música
        let slim = (1.0 - self.open.max(self.mid)).clamp(0.0, 1.0);
        if slim > 0.0 && v.media.is_some() { cv.rect(0, 0, (w as f32 * self.seek) as i32, h, k.accent, slim * if playing { 0.95 } else { 0.45 }) }
        let a = (self.mid * 1.6 - 0.6).clamp(0.0, 1.0) * (1.0 - self.open * 2.0).clamp(0.0, 1.0);
        if a > 0.0 { self.pill_body(&mut cv, k, v, a) }
        let a = (self.open * 1.8 - 0.8).clamp(0.0, 1.0);
        if self.open <= 0.0 { self.sheet = None }
        if self.open >= 1.0 { self.sheet = None; self.open_body(&mut cv, k, v, a, bg, icons) } else if self.open > 0.0 {
            // abrindo ou fechando: o conteúdo é desenhado uma vez e só desliza; refaz se a aba ou o destaque mudar
            let busy = self.turn < 1.0 || self.flash.is_some() || self.glow.values().any(|g| *g > 0.0 && *g < 1.0) || self.drag.is_some();
            if busy || self.sheet.as_ref().is_none_or(|s| s.1 != self.tab) {
                let mut s = Canvas::new(d(OPEN), d(tall(self.tab)));
                s.px.fill(0xFF00_0000 | bg);
                self.open_body(&mut s, k, v, 1.0, bg, icons);
                self.sheet = Some((s, self.tab));
            }
            if let (Some((s, _)), true) = (&self.sheet, a > 0.0) {
                let (sx, sy) = ((w - s.w) / 2, ((h - s.h) as f32 * (1.0 - self.open)) as i32);
                let f = (a * 256.0) as u32;
                for y in sy.max(0)..(sy + s.h).min(h) {
                    let (x0, x1) = (sx.max(0), (sx + s.w).min(w));
                    if x0 >= x1 { break }
                    let to = &mut cv.px[(y * w + x0) as usize..(y * w + x1) as usize];
                    let from = &s.px[((y - sy) * s.w + x0 - sx) as usize..((y - sy) * s.w + x1 - sx) as usize];
                    for (p, q) in to.iter_mut().zip(from) {
                        let rb = ((*p & 0xFF00FF) * (256 - f) + (*q & 0xFF00FF) * f) >> 8 & 0xFF00FF;
                        let g = ((*p & 0xFF00) * (256 - f) + (*q & 0xFF00) * f) >> 8 & 0xFF00;
                        *p = 0xFF00_0000 | rb | g;
                    }
                }
            }
        }

        // contorno: curva suave no modo Glass, degraus de pixel no modo Pixel
        let u = d(2).max(1);
        let r = if k.glass { (d(26) as f32).min(h as f32 * 0.5) } else { (d(8) as f32).min(h as f32 / 2.0) };
        let steps = (r as i32 / u).max(1);
        // o miolo não muda; só as bordas precisam de conta
        let side = r.ceil() as i32 + u + 1;
        for y in 0..h {
            let edge = h - 1 - y < u || w <= side * 2;
            for x in (0..if edge { w } else { side }).chain(if edge { 0..0 } else { w - side..w }) {
                let (ex, ey) = (x.min(w - 1 - x), h - 1 - y);
                let r = if k.glass && y < h / 2 { r * self.open } else { r };
                let ey = if k.glass && y < h / 2 { y } else { ey };
                let cov = if k.glass {
                    let (dx, dy) = ((r - ex as f32 - 0.5).max(0.0), (r - ey as f32 - 0.5).max(0.0));
                    (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)
                } else if ex / u + ey / u >= steps - 1 { 1.0 } else { 0.0 };
                let p = &mut cv.px[(y * w + x) as usize];
                if cov < 1.0 {
                    let c = (cov * 255.0) as u32;
                    let f = |s: u32| ((*p >> s & 255) * c / 255) << s;
                    *p = f(24) | f(16) | f(8) | f(0);
                } else if !k.glass && h > d(12) && (ey < u || ex < u || ex / u + ey / u == steps - 1) { *p = 0xFF00_0000 | mix(k.border, bg, 0.25) & 0xFFFFFF }
            }
        }
        cv.present(self.hwnd, x, top, 1.0);
    }

    fn cover(&self, cv: &mut Canvas, m: Option<&Media>, x: i32, y: i32, s: i32, k: &Look, a: f32) {
        let r = if k.glass { s as f32 * 0.2 } else { 0.0 };
        if let Some(art) = m.and_then(|m| m.art.as_ref()) {
            let q = ART as f32 / s as f32;
            let px: Vec<u32> = (0..s * s).map(|n| {
                let (i, j) = ((n % s) as f32, (n / s) as f32);
                let c = area(art, ART, i * q, j * q, (i + 1.0) * q, (j + 1.0) * q);
                (c[1] as u32) << 16 | (c[2] as u32) << 8 | c[3] as u32
            }).collect();
            cv.round(x as f32, y as f32, s as f32, s as f32, r, |i, j| (px[(((j - y).clamp(0, s - 1)) * s + (i - x).clamp(0, s - 1)) as usize], a));
        } else {
            cv.round(x as f32, y as f32, s as f32, s as f32, r, |_, _| (k.accent, 0.22 * a));
            note(cv, (x + s / 2) as f32, (y + s / 2) as f32, s as f32 * 0.66, k.accent, a);
        }
    }

    fn pill_body(&self, cv: &mut Canvas, k: &Look, v: &View, a: f32) {
        let dpi = self.dpi as i32;
        let d = |x: i32| x * dpi / 96;
        let (pw, ph) = (d(PILL.0), d(PILL.1));
        let (x, y) = ((cv.w - pw) / 2, cv.h - ph);
        let m = y + ph / 2;
        let line = |cv: &mut Canvas, s: &str, x: i32, w: i32, c: u32, a: f32| { let s = fit(s, d(13), 600, w); cv.text(&s, x, m - d(10), d(13), 600, c, a, 0); };
        match self.kind {
            Some(Event::Volume) => {
                let mute = self.level.is_some_and(|l| l.1);
                speaker(cv, (x + d(28)) as f32, m as f32, d(20) as f32, k.text, a, if mute { -1 } else { self.level.map_or(0, |l| l.0) });
                self.track(cv, (x + d(52)) as f32, m as f32, d(160) as f32, d(6) as f32, if mute { 0.0 } else { self.vol }, k, a);
                let s = if mute { "mudo".to_string() } else { format!("{}%", (self.vol * 100.0).round() as i32) };
                cv.text(&s, x + pw - d(20), m - d(10), d(13), 600, k.text, a, 1);
            }
            Some(Event::Power) => {
                let (p, ac) = self.power.unwrap_or((0, false));
                let c = if ac { 0x34C759 } else if p <= 20 { 0xFF453A } else { k.text };
                bolt(cv, (x + d(28)) as f32, m as f32, d(20) as f32, c, a);
                line(cv, if ac { "Carregando" } else if p <= 20 { "Bateria fraca" } else { "Na bateria" }, x + d(50), d(150), k.text, a);
                cv.text(&format!("{p}%"), x + pw - d(20), m - d(10), d(13), 600, c, a, 1);
            }
            Some(Event::Rec) => {
                let on = 0.55 + 0.45 * ((self.beat as f32) * 0.3).sin().abs();
                let s = d(12) as f32;
                cv.round((x + d(28)) as f32 - s / 2.0, m as f32 - s / 2.0, s, s, if k.glass { s / 2.0 } else { 0.0 }, |_, _| (0xFF453A, on * a));
                line(cv, "Gravando a tela", x + d(50), d(150), k.text, a);
                cv.text(&time(self.rec.unwrap_or(0) as f64), x + pw - d(20), m - d(10), d(13), 600, k.accent, a, 1);
            }
            Some(Event::Shot) => {
                if let Some(s) = v.shots.first() { thumb(cv, s, x + d(14), m - d(14), d(38), d(28), if k.glass { d(6) as f32 } else { 0.0 }, a) }
                line(cv, "Print pronto para arrastar", x + d(64), pw - d(80), k.text, a);
            }
            Some(e @ (Event::Note | Event::Remind | Event::Update | Event::Video)) => {
                tab_icon(cv, match e { Event::Note => 1, Event::Update => 20, Event::Video => 21, _ => 5 }, (x + d(28)) as f32, m as f32, d(19) as f32, k.accent, a);
                let s = if self.msg.1.is_empty() { self.msg.0.clone() } else { format!("{}: {}", self.msg.0, self.msg.1) };
                line(cv, &s, x + d(50), pw - d(72), k.text, a);
            }
            _ => {
                self.cover(cv, v.media, x + d(16), m - d(13), d(26), k, a);
                let Some(md) = v.media else { return };
                line(cv, &md.title, x + d(54), d(166), k.text, a);
                for (i, b) in self.bars.iter().enumerate() {
                    let bh = (b * d(18) as f32).max(d(3) as f32);
                    cv.round((x + pw - d(40) + i as i32 * d(6)) as f32, m as f32 - bh / 2.0, d(3) as f32, bh, if k.glass { d(3) as f32 / 2.0 } else { 0.0 }, |_, _| (k.accent, a));
                }
            }
        }
    }

    /// Barra de valor: lisa no estilo suave, em bloquinhos no pixel.
    fn track(&self, cv: &mut Canvas, x: f32, y: f32, w: f32, t: f32, v: f32, k: &Look, a: f32) {
        if k.glass {
            cv.round(x, y - t / 2.0, w, t, t / 2.0, |_, _| (k.text, 0.18 * a));
            if v > 0.0 { cv.round(x, y - t / 2.0, (w * v.min(1.0)).max(t), t, t / 2.0, |_, _| (k.accent, a)) }
            return;
        }
        let u = (self.dpi as i32 * 2 / 96).max(1);
        let (cell, step) = (u * 3, u * 4);
        let n = ((w as i32 + u) / step).max(1);
        let (top, th) = ((y - t / 2.0).round() as i32, (t.round() as i32).max(1));
        for i in 0..n {
            let on = (v.min(1.0) * n as f32 - i as f32).clamp(0.0, 1.0);
            cv.rect(x as i32 + i * step, top, cell, th, k.text, 0.16 * a * (1.0 - on));
            if on > 0.0 { cv.rect(x as i32 + i * step, top, cell, th, k.accent, on * a) }
        }
    }

    /// Fundo de botão ou linha: arredondado no suave, com os cantos em degrau no pixel.
    fn chip(&self, cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: f32) {
        if self.soft { cv.round(x as f32, y as f32, w as f32, h as f32, (r * self.dpi as i32 / 96) as f32, |_, _| (c, a)); return }
        let u = (self.dpi as i32 * 2 / 96).max(1);
        cv.rect(x + u, y, w - 2 * u, u, c, a);
        cv.rect(x, y + u, w, h - 2 * u, c, a);
        cv.rect(x + u, y + h - u, w - 2 * u, u, c, a);
    }

    fn open_body(&mut self, cv: &mut Canvas, k: &Look, v: &View, a: f32, bg: u32, icons: &mut HashMap<String, Icon>) {
        let dpi = self.dpi as i32;
        let d = |x: i32| x * dpi / 96;
        let w = d(OPEN);
        let x = (cv.w - w) / 2;
        // enquanto abre, o conteúdo desce junto; depois fica preso ao topo
        let y = ((cv.h - d(tall(self.tab))) as f32 * (1.0 - self.open)) as i32;
        let mut hits = vec![];
        let cy = y + d(28);
        cv.text(if self.tab == 0 && v.media.is_some_and(|m| !m.music) { "Vídeo" } else { TABS[self.tab] }, x + d(24), cy - d(11), d(15), 600, k.text, a * self.turn, 0);
        let first = x + w - d(126) - (TABS.len() as i32 - 1) * d(40);
        self.chip(cv, first - d(17) + (self.slide * d(40) as f32).round() as i32, cy - d(16), d(34), d(32), 10, k.accent, a);
        for i in 0..TABS.len() {
            let g = self.glow.get(&Hot::Tab(i)).copied().unwrap_or(0.0);
            let near = (1.0 - (self.slide - i as f32).abs()).clamp(0.0, 1.0);
            let cx = first + i as i32 * d(40);
            if near < 1.0 && g > 0.0 { self.chip(cv, cx - d(17), cy - d(16), d(34), d(32), 10, k.text, 0.10 * g * a * (1.0 - near)) }
            tab_icon(cv, i, cx as f32, cy as f32, d(18) as f32, mix(k.text, bg, near), a * (0.66 + 0.34 * near.max(g)));
            if i == 1 && self.dot > 0.0 { let s = d(7) as f32 * self.dot; cv.round((cx + d(9)) as f32 - s / 2.0, (cy - d(9)) as f32 - s / 2.0, s, s, if k.glass { s / 2.0 } else { 0.0 }, |_, _| (mix(k.accent, 0xFF5A4A, near), a)) }
            hits.push(([cx - d(20), y, d(40), d(STRIP)], Hot::Tab(i)));
        }
        // gravar a tela: bolinha; gravando, quadrado para parar
        let (rx, g, on) = (x + w - d(80), self.glow.get(&Hot::Rec).copied().unwrap_or(0.0), self.rec.is_some());
        if g > 0.0 { self.chip(cv, rx - d(17), cy - d(16), d(34), d(32), 10, k.text, 0.10 * g * a) }
        cv.glyph(rx as f32, cy as f32, d(19) as f32, if on { 0xFF453A } else { mix(k.text, 0xFF453A, g) }, a * if on { 1.0 } else { 0.66 + 0.34 * g }, |a, b| { let (dx, dy) = (a - 12.0, b - 12.0); let r = dx.hypot(dy); if on { dx.abs().max(dy.abs()) < 6.5 } else { r < 5.0 || (r > 7.8 && r < 9.8) } });
        hits.push(([rx - d(20), y, d(40), d(STRIP)], Hot::Rec));
        let (gx, g) = (x + w - d(36), self.glow.get(&Hot::Gear).copied().unwrap_or(0.0));
        if g > 0.0 { self.chip(cv, gx - d(17), cy - d(16), d(34), d(32), 10, k.text, 0.10 * g * a) }
        cv.glyph(gx as f32, cy as f32, d(19) as f32, k.text, a * (0.66 + 0.34 * g), |a, b| { let (dx, dy) = (a - 12.0, b - 12.0); let r = dx.hypot(dy); let t = (dy.atan2(dx) * 8.0).cos(); r > 3.4 && r < if t > 0.0 { 9.6 } else { 7.3 } });
        if v.fresh { let s = d(7) as f32; cv.round((gx + d(7)) as f32, (cy - d(12)) as f32, s, s, if k.glass { s / 2.0 } else { 0.0 }, |_, _| (k.accent, a)) }
        hits.push(([gx - d(20), y, d(40), d(STRIP)], Hot::Gear));
        cv.rect(x + d(24), y + d(STRIP) - 1, w - d(48), d(1).max(1), k.text, 0.10 * a);
        let y = y + d(STRIP);
        let a = a * self.turn;
        // a aba nova entra deslizando
        let x = x + ((1.0 - self.turn) * d(26) as f32) as i32;
        if self.tab == 0 { self.music(cv, k, v, a, bg, x, y, &mut hits) } else { self.list(cv, k, v, a, x, y + d(14), &mut hits, icons) }
        if self.big && self.open > 0.5 { self.hits = hits }
    }

    /// Ícone com transparência, para acompanhar a entrada da aba.
    fn app_icon(&self, cv: &mut Canvas, icons: &mut HashMap<String, Icon>, exe: &str, path: &str, name: &str, x: i32, y: i32, s: i32, mode: u8, k: &Look, a: f32) {
        let key = if exe.is_empty() { path } else { exe };
        let ic = icons.entry(key.to_string()).or_insert_with(|| load_icon(exe, path, 0));
        let mut t = Canvas::new(s + 6, s + 8);
        tile(&mut t, ic, name, 3, 3, s, mode, k, 0.0);
        for j in 0..t.h { for i in 0..t.w {
            let p = t.px[(j * t.w + i) as usize];
            let al = p >> 24;
            if al == 0 { continue }
            let f = |q: u32| ((p >> q & 255) * 255 / al).min(255) << q;
            cv.over(x + i - 3, y + j - 3, f(16) | f(8) | f(0), al as f32 / 255.0 * a);
        } }
    }

    fn list(&mut self, cv: &mut Canvas, k: &Look, v: &View, a: f32, x: i32, y: i32, hits: &mut Vec<([i32; 4], Hot)>, icons: &mut HashMap<String, Icon>) {
        let dpi = self.dpi as i32;
        let d = |x: i32| x * dpi / 96;
        let w = d(OPEN);
        let gl = |q: Hot| self.glow.get(&q).copied().unwrap_or(0.0);
        let count = [0, v.notes.len(), v.mix.len(), v.shelf.len(), v.clips.len(), v.reminders.len()][self.tab];
        let base = y;
        let strip = self.tab == 4 && !v.shots.is_empty();
        let rows = rows(self.tab, strip);
        if strip {
            let from = self.shot0.min(v.shots.len().saturating_sub(SHOTS));
            let (tw, th, gap) = (d(107), d(80), d(8));
            for (n, s) in v.shots.iter().enumerate().skip(from).take(SHOTS) {
                let q = Hot::Shot(n);
                let g = gl(q);
                let (tx, ty) = (x + d(24) + (n - from) as i32 * (tw + gap), y - (g * d(3) as f32).round() as i32);
                let r = if k.glass { d(10) as f32 } else { 0.0 };
                // moldura que acende sob o mouse
                cv.round((tx - d(2)) as f32, (ty - d(2)) as f32, (tw + d(4)) as f32, (th + d(4)) as f32, if k.glass { r + d(2) as f32 } else { 0.0 }, |_, _| (mix(k.text, k.accent, g), (0.14 + 0.86 * g) * a));
                thumb(cv, s, tx, ty, tw, th, r, a);
                let done = self.flash.filter(|f| f.0 == n).map_or(0.0, |f| (f.1 * 4.0).min(1.0));
                let say = done.max(g);
                if say > 0.0 {
                    let t = if done > 0.0 { "Copiado!" } else { "Arraste" };
                    let bh = d(22);
                    cv.rect(tx, ty + th - bh, tw, bh, if done > 0.0 { k.accent } else { 0x0B0A0A }, 0.86 * say * a);
                    cv.text(t, tx + (tw - Canvas::measure(t, d(12), 600)) / 2, ty + th - bh + d(2), d(12), 600, if done > 0.0 { 0x14110F } else { 0xFFFFFF }, say * a, 0);
                }
                hits.push(([tx, y, tw + gap / 2, th], q));
            }
        }
        let y = if strip { y + d(ROW) * 2 } else { y };
        let top = self.top.min(count.saturating_sub(rows));
        let empty = match self.tab { 1 => "Nenhuma notificação", 2 => "Nenhum app usando som", 3 => "Arraste arquivos até aqui para guardar", 4 if !v.clip_on => "Desligado: nada do que você copia é guardado", 4 => "O que você copiar aparece aqui", _ => "Escolha um tempo abaixo para criar" };
        if count == 0 && strip {
            let s = if v.clip_on { "Clique num print para copiar, ou arraste para qualquer app" } else { "Histórico de textos desligado; os prints aparecem assim mesmo" };
            cv.text(s, x + d(24), y + d(16), d(13), 400, k.text, 0.6 * a, 0);
        } else if count == 0 {
            tab_icon(cv, self.tab, (x + w / 2) as f32, (y + d(66)) as f32, d(40) as f32, k.accent, 0.8 * a);
            cv.text(empty, x + (w - Canvas::measure(empty, d(14), 400)) / 2, y + d(104), d(14), 400, k.text, 0.75 * a, 0);
            if self.tab == 4 && !v.clip_on { let s = "Fica só na memória e some ao fechar o MyWin"; cv.text(s, x + (w - Canvas::measure(s, d(12), 400)) / 2, y + d(128), d(12), 400, k.text, 0.5 * a, 0); }
        }
        for n in 0..rows.min(count - top.min(count)) {
            let i = top + n;
            let ry = y + n as i32 * d(ROW);
            let (rx, rw, rh) = (x + d(24), w - d(48), d(ROW - 6));
            let m = ry + rh / 2;
            if self.tab == 2 {
                let c = &v.mix[i];
                self.app_icon(cv, icons, &c.exe, "", &c.name, rx, m - d(15), d(30), v.icons, k, a);
                let s = fit(&c.name, d(14), 600, d(116));
                cv.text(&s, rx + d(44), m - d(10), d(14), 600, k.text, a, 0);
                let (bx, bw) = (rx + d(170), d(188));
                let lv = self.chans.get(i).copied().unwrap_or(c.vol);
                self.track(cv, bx as f32, m as f32, bw as f32, d(6) as f32 + d(3) as f32 * gl(Hot::Chan(i)), lv, k, a);
                hits.push(([bx, m - d(15), bw, d(30)], Hot::Chan(i)));
                cv.text(&format!("{}%", (lv * 100.0).round() as i32), rx + rw - d(42), m - d(9), d(12), 400, k.text, 0.75 * a, 1);
                let q = Hot::Quiet(i);
                if gl(q) > 0.0 { self.chip(cv, rx + rw - d(32), m - d(16), d(32), d(32), 16, k.text, 0.14 * gl(q) * a) }
                speaker(cv, (rx + rw - d(16)) as f32, m as f32, d(19) as f32, k.text, a, if c.mute { -1 } else { (c.vol * 100.0) as i32 });
                hits.push(([rx + rw - d(32), m - d(16), d(32), d(32)], q));
                continue;
            }
            let g = gl(Hot::Row(i)).max(gl(Hot::Del(i))).max(gl(Hot::Pin(i)));
            self.chip(cv, rx, ry, rw, rh, 12, k.text, (0.06 + 0.07 * g) * a);
            let (title, sub, right) = match self.tab {
                1 => { let q = &v.notes[i]; (if q.title.is_empty() { q.app.clone() } else { q.title.clone() }, if q.body.is_empty() { q.app.clone() } else { format!("{}: {}", q.app, q.body) }, String::new()) }
                3 => { let p = std::path::Path::new(&v.shelf[i]); (p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), p.parent().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), String::new()) }
                4 => { let c = &v.clips[i]; (c.text.clone(), if c.img.is_some() { "clique para copiar de novo".into() } else { String::new() }, String::new()) }
                _ => { let (t, s) = &v.reminders[i]; (s.clone(), String::new(), crate::daily::when(*t, v.unix)) }
            };
            let mut tx = rx + d(16);
            if self.tab == 3 { self.app_icon(cv, icons, "", &v.shelf[i], &title, rx + d(9), m - d(13), d(26), 3, k, a); tx = rx + d(48) }
            if let (4, Some(p)) = (self.tab, v.clips[i.min(v.clips.len().max(1) - 1)..].first().and_then(|c| c.img.as_ref())) { thumb(cv, &p.shot, rx + d(7), m - d(14), d(38), d(28), if k.glass { d(6) as f32 } else { 0.0 }, a); tx = rx + d(56) }
            let room = rx + rw - d(42) - tx - if self.tab == 4 { d(30) } else if right.is_empty() { 0 } else { d(76) };
            let s = fit(&title, d(13), 600, room);
            cv.text(&s, tx, if sub.is_empty() { m - d(10) } else { m - d(18) }, d(13), if self.tab == 4 { 400 } else { 600 }, k.text, a, 0);
            if !sub.is_empty() { let s = fit(&sub, d(11), 400, room); cv.text(&s, tx, m + d(1), d(11), 400, k.text, 0.62 * a, 0); }
            if !right.is_empty() { cv.text(&right, rx + rw - d(42), m - d(9), d(12), 400, k.accent, a, 1); }
            // tachinha: item fixado não some e fica salvo
            let pinable = self.tab == 4 && v.clips[i].img.is_none();
            if pinable {
                let (on, gp) = (flag(v.clips[i].pin), gl(Hot::Pin(i)));
                cv.glyph((rx + rw - d(50)) as f32, m as f32, d(17) as f32, mix(k.text, k.accent, on.max(gp)), a * on.max(0.25 + 0.65 * g).max(gp), |p, q| { let dx = (p - 12.0).abs(); (q > 3.0 && q < 5.4 && dx < 5.0) || ((5.4..12.0).contains(&q) && dx < 3.4) || ((12.0..14.4).contains(&q) && dx < 6.6) || ((14.4..21.5).contains(&q) && dx < 1.1) });
                hits.push(([rx + rw - d(66), ry, d(28), rh], Hot::Pin(i)));
            }
            let gd = gl(Hot::Del(i));
            cv.glyph((rx + rw - d(20)) as f32, m as f32, d(14) as f32, mix(k.text, 0xFF453A, gd), a * (0.35 + 0.65 * g), |p, q| { let (p, q) = (p - 12.0, q - 12.0); p.abs() < 8.0 && ((p - q).abs() < 1.9 || (p + q).abs() < 1.9) });
            hits.push(([rx + rw - d(38), ry, d(38), rh], Hot::Del(i)));
            hits.push(([rx, ry, rw - d(38), rh], Hot::Row(i)));
        }
        // posição na lista quando há mais itens do que cabem
        if count > rows {
            let (th, t0) = (d(ROW) * rows as i32 - d(6), y);
            let bh = th * rows as i32 / count as i32;
            cv.round((x + w - d(13)) as f32, (t0 + (th - bh) * top as i32 / (count - rows) as i32) as f32, d(3) as f32, bh as f32, if k.glass { 2.0 } else { 0.0 }, |_, _| (k.text, 0.3 * a));
        }
        let btns: &[&str] = match self.tab { 1 if count > 0 => &["Limpar tudo", "Central do Windows"], 1 => &["Central do Windows"], 2 => &["Ajustes"], 3 if count > 0 => &["Esvaziar"], 4 if !v.clip_on => &["Ligar histórico"], 4 if count > 0 => &["Buscar", "Limpar"], 5 => &["5 min", "15 min", "30 min", "1 hora", "2 horas"], _ => &[] };
        let mut bx = x + d(24);
        // saídas de som: a escolhida fica cheia, na cor de destaque
        if self.tab == 2 && !v.outs.is_empty() {
            // com muitas, a que está em uso nunca fica de fora
            let on = v.outs.iter().position(|o| o.on).unwrap_or(0);
            let from = on.saturating_sub(2);
            let n = v.outs.len().min(3) as i32;
            let room = (d(OPEN - 48) - Canvas::measure(btns[0], d(12), 600) - d(30) - n * d(8)) / n;
            for (i, o) in v.outs.iter().enumerate().skip(from).take(3) {
                let s = fit(&o.name, d(12), 600, room - d(28));
                let bw = Canvas::measure(&s, d(12), 600) + d(28);
                let (g, by) = (gl(Hot::Out(i)), base + d(ROW) * ROWS as i32 + d(4));
                let lit = self.lit.get(i).copied().unwrap_or(flag(o.on));
                self.chip(cv, bx, by, bw, d(32), 16, mix(k.text, k.accent, lit.max(g * 0.6)), (0.10 + 0.14 * g + 0.76 * lit) * a);
                cv.text(&s, bx + d(14), by + d(7), d(12), 600, mix(k.text, 0x14110F, lit), a, 0);
                hits.push(([bx, by, bw, d(32)], Hot::Out(i)));
                bx += bw + d(8);
            }
        }
        for (i, s) in btns.iter().enumerate() {
            let bw = Canvas::measure(s, d(12), 600) + d(30);
            let g = gl(Hot::Btn(i));
            let by = base + d(ROW) * ROWS as i32 + d(4);
            let call = self.tab == 4 && !v.clip_on; // ligar o histórico é o único passo possível: destaque
            self.chip(cv, bx, by, bw, d(32), 16, mix(k.text, k.accent, if call { 1.0 } else { g }), if call { a } else { (0.10 + 0.22 * g) * a });
            cv.text(s, bx + d(15), by + d(7), d(12), 600, if call { 0x14110F } else { k.text }, a, 0);
            hits.push(([bx, by, bw, d(32)], Hot::Btn(i)));
            bx += bw + d(8);
        }
    }

    fn music(&self, cv: &mut Canvas, k: &Look, v: &View, a: f32, bg: u32, x: i32, y: i32, hits: &mut Vec<([i32; 4], Hot)>) {
        let dpi = self.dpi as i32;
        let d = |x: i32| x * dpi / 96;
        let w = d(OPEN);
        let gl = |q: Hot| self.glow.get(&q).copied().unwrap_or(0.0);
        let ink = k.text;
        let cy = y + d(160);
        let (sx, bw);
        if let Some(md) = v.media {
            self.cover(cv, Some(md), x + d(24), y + d(18), d(104), k, a);
            let (tx, room) = (x + d(150), d(326));
            cv.text(if md.playing { "TOCANDO AGORA" } else { "PAUSADO" }, tx, y + d(17), d(11), 600, k.accent, 0.9 * a, 0);
            let t = fit(&md.title, d(20), 600, room);
            cv.text(&t, tx, y + d(33), d(20), 600, ink, a, 0);
            let t = fit(md.by(), d(14), 400, room);
            cv.text(&t, tx, y + d(61), d(14), 400, ink, 0.66 * a, 0);
            // andamento
            let by = y + d(97);
            if md.len > 1.0 {
                self.track(cv, tx as f32, by as f32, room as f32, d(5) as f32 + d(3) as f32 * gl(Hot::Seek), self.seek, k, a);
                hits.push(([tx, by - d(9), room, d(18)], Hot::Seek));
                cv.text(&time(self.seek as f64 * md.len), tx, y + d(105), d(11), 400, ink, 0.6 * a, 0);
                cv.text(&time(md.len), tx + room, y + d(105), d(11), 400, ink, 0.6 * a, 1);
            }
            for (q, cx) in [(Hot::Prev, 46), (Hot::Play, 104), (Hot::Next, 162)] {
                let main = q == Hot::Play;
                let cx = x + d(cx);
                // o botão cresce um pouco sob o mouse
                let s = d(if main { 52 } else { 42 }) + (d(4) as f32 * gl(q)).round() as i32;
                let face = if main { if k.glass { 0xFFFFFF } else { k.accent } } else { ink };
                self.chip(cv, cx - s / 2, cy - s / 2, s, s, 30, face, if main { a } else { (0.12 + 0.10 * gl(q)) * a });
                let c = if main { bg } else { ink };
                let (gx, gy, gs) = (cx as f32, cy as f32, d(if main { 25 } else { 20 }) as f32);
                match q {
                    Hot::Play if md.playing => cv.glyph(gx, gy, gs, c, a, |p, q| (4.5..19.5).contains(&q) && ((6.0..10.2).contains(&p) || (13.8..18.0).contains(&p))),
                    Hot::Play => cv.glyph(gx + d(1) as f32, gy, gs, c, a, |p, q| p > 6.5 && (p - 6.5) + (q - 12.0).abs() * 1.6 < 13.5),
                    _ => { let f = q == Hot::Prev; cv.glyph(gx, gy, gs, c, a, move |p, q| { let p = if f { 24.0 - p } else { p }; let r = (q - 12.0).abs(); (p > 4.5 && (p - 4.5) + r * 1.55 < 11.5 && p < 16.0) || ((16.4..19.0).contains(&p) && r < 7.2) }) }
                }
                hits.push(([cx - d(28), cy - d(27), d(56), d(54)], q));
            }
            (sx, bw) = (x + d(218), d(128));
        } else {
            let c = format!("{:02}:{:02}", v.now.hour, v.now.min);
            cv.text(&c, x + d(24), y + d(16), d(60), 600, ink, a, 0);
            const D: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
            const M: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
            let rx = x + w - d(24);
            cv.text(D[v.now.dow as usize % 7], rx, y + d(28), d(20), 600, ink, a, 1);
            cv.text(&format!("{} de {}", v.now.day, M[(v.now.month as usize + 11) % 12]), rx, y + d(56), d(14), 400, ink, 0.66 * a, 1);
            let s = v.city.clone().unwrap_or_else(|| "Nada tocando agora".into());
            let s = fit(&s, d(14), 400, w - d(48));
            cv.text(&s, x + d(24), y + d(100), d(14), 400, k.accent, 0.95 * a, 0);
            (sx, bw) = (x + d(38), d(300));
        }
        // volume e atalhos
        let mute = self.level.is_some_and(|l| l.1);
        let ghost = |cv: &mut Canvas, cx: i32, q: Hot| if gl(q) > 0.0 { self.chip(cv, cx - d(18), cy - d(18), d(36), d(36), 18, ink, 0.14 * gl(q) * a) };
        ghost(cv, sx, Hot::Mute);
        speaker(cv, sx as f32, cy as f32, d(20) as f32, ink, a, if mute { -1 } else { self.level.map_or(0, |l| l.0) });
        hits.push(([sx - d(18), cy - d(18), d(36), d(36)], Hot::Mute));
        let bx = sx + d(26);
        self.track(cv, bx as f32, cy as f32, bw as f32, d(7) as f32 + d(3) as f32 * gl(Hot::Vol), if mute { 0.0 } else { self.vol }, k, a);
        hits.push(([bx, cy - d(14), bw, d(28)], Hot::Vol));
        for (q, off) in [(Hot::Net, 84), (Hot::Bell, 40)] {
            let cx = x + w - d(off);
            ghost(cv, cx, q);
            let al = a * (0.78 + 0.22 * gl(q));
            if q == Hot::Bell { tab_icon(cv, 1, cx as f32, cy as f32, d(20) as f32, ink, al) } else {
                cv.glyph(cx as f32, cy as f32, d(21) as f32, ink, al, |a, b| { let (dx, dy) = (a - 12.0, b - 19.0); let r = dx.hypot(dy); r < 2.1 || (-dy > dx.abs() * 0.95 && ((r - 6.3).abs() < 1.2 || (r - 10.7).abs() < 1.2 || (r - 15.0).abs() < 1.2)) })
            }
            hits.push(([cx - d(20), cy - d(20), d(40), d(40)], q));
        }
    }
    pub fn preview(&mut self, h: Hot, v: f32) { match h { Hot::Seek => self.seek = v, Hot::Vol => { self.level = Some(((v * 100.0).round() as i32, false)) } Hot::Chan(i) => if let Some(c) = self.chans.get_mut(i) { *c = v }, _ => {} } }
}

/// Miniatura do print no tamanho pedido.
fn thumb(cv: &mut Canvas, s: &Shot, x: i32, y: i32, w: i32, h: i32, r: f32, a: f32) {
    let (sw, sh) = (shots::W, shots::H);
    cv.round(x as f32, y as f32, w as f32, h as f32, r, |i, j| {
        // média de quatro amostras: barata e suficiente para reduzir pouco
        let (i, j) = ((i - x).clamp(0, w - 1), (j - y).clamp(0, h - 1));
        let mut c = [0u32; 3];
        for (a, b) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
            let p = s.px[(((j * 4 + b) * sh / (h * 4)) * sw + (i * 4 + a) * sw / (w * 4)) as usize];
            for (q, v) in c.iter_mut().enumerate() { *v += p >> (16 - q * 8) & 255 }
        }
        ((c[0] / 4) << 16 | (c[1] / 4) << 8 | c[2] / 4, a)
    });
}

fn tab_icon(cv: &mut Canvas, i: usize, x: f32, y: f32, s: f32, c: u32, a: f32) {
    match i {
        0 => note(cv, x, y, s * 1.1, c, a),
        1 => cv.glyph(x, y, s, c, a, |a, b| {
            let dx = (a - 12.0).abs();
            let body = b > 4.5 && b < 16.5 && dx < if b < 10.0 { (36.0 - (b - 10.0).powi(2)).max(0.0).sqrt() } else { 6.0 + (b - 10.0) * 0.18 };
            body || (dx < 1.3 && b > 2.5 && b < 5.5) || ((16.5..18.3).contains(&b) && dx < 8.8) || (b > 19.0 && b < 21.6 && dx.hypot(b - 19.0) < 2.6)
        }),
        // três controles deslizantes
        2 => cv.glyph(x, y, s, c, a, |a, b| [(5.0, 15.0), (12.0, 8.0), (19.0, 13.0)].iter().any(|&(q, p): &(f32, f32)| ((a - q).abs() < 1.1 && b > 2.5 && b < 21.5) || (a - q).hypot(b - p) < 3.2)),
        3 => cv.glyph(x, y, s, c, a, |a, b| (a > 2.0 && a < 22.0 && b > 7.5 && b < 20.0) || (a > 2.0 && a < 11.0 - (6.5 - b).max(0.0) && b > 4.0 && b < 8.0)),
        4 => cv.glyph(x, y, s, c, a, |a, b| {
            let out = a > 4.0 && a < 20.0 && b > 4.0 && b < 22.0;
            let inn = a > 6.0 && a < 18.0 && b > 6.0 && b < 20.0;
            (out && !inn) || (a > 8.5 && a < 15.5 && b > 2.0 && b < 7.5) || (a > 8.5 && a < 15.5 && ((b - 11.5).abs() < 1.0 || (b - 15.5).abs() < 1.0))
        }),
        // vídeo: câmera
        21 => cv.glyph(x, y, s, c, a, |a, b| (a > 2.0 && a < 15.5 && b > 6.0 && b < 18.0) || (a > 16.5 && a < 22.0 && (b - 12.0).abs() < 1.5 + (a - 16.5) * 0.7)),
        // versão nova: seta para baixo numa bandeja
        20 => cv.glyph(x, y, s, c, a, |a, b| { let dx = (a - 12.0).abs(); (dx < 1.5 && b > 3.0 && b < 12.0) || (b > 9.5 && b < 16.0 && dx < 16.0 - b) || (b > 18.0 && b < 20.5 && dx < 9.0) }),
        _ => cv.glyph(x, y, s, c, a, |a, b| { let r = (a - 12.0).hypot(b - 12.0); (r < 10.0 && r > 7.9) || ((a - 12.0).abs() < 1.1 && b > 6.0 && b < 13.0) || ((b - 12.0).abs() < 1.1 && a > 11.0 && a < 16.5) }),
    }
}
fn note(cv: &mut Canvas, x: f32, y: f32, s: f32, c: u32, a: f32) {
    cv.glyph(x, y, s, c, a, |p, q| {
        let e = |cx: f32, cy: f32| ((p - cx) / 3.6).hypot((q - cy) / 2.8) < 1.0;
        e(7.0, 18.5) || e(17.0, 16.5) || ((8.9..10.6).contains(&p) && (5.5..18.5).contains(&q)) || ((18.9..20.6).contains(&p) && (3.5..16.5).contains(&q)) || ((8.9..20.6).contains(&p) && (q - (5.5 - (p - 8.9) * 0.17) - 1.6).abs() < 1.8)
    });
}
fn bolt(cv: &mut Canvas, x: f32, y: f32, s: f32, c: u32, a: f32) {
    cv.glyph(x, y, s, c, a, |p, q| if q < 13.4 { q > 2.5 && p < 17.5 - q * 0.45 + 1.0 && p > 13.6 - (q - 2.5) * 0.72 } else { q < 21.5 && p > 5.0 + (q - 10.6) * 0.45 && p < 18.4 - (q - 10.6) * 0.86 });
}
/// Alto-falante; `lv` negativo desenha o X de mudo.
fn speaker(cv: &mut Canvas, x: f32, y: f32, s: f32, c: u32, a: f32, lv: i32) {
    cv.glyph(x, y, s, c, a, |a, b| {
        let dy = (b - 12.0).abs();
        if (2.5..7.0).contains(&a) && dy < 3.2 { return true }
        if (7.0..12.0).contains(&a) && dy < 3.2 + (a - 7.0) * 0.85 { return true }
        if lv < 0 { let (p, q) = (a - 18.0, b - 12.0); return p.abs() < 3.2 && ((p - q).abs() < 1.4 || (p + q).abs() < 1.4) }
        let (dx, r) = (a - 11.0, (a - 11.0).hypot(b - 12.0));
        dx > dy * 0.8 && ((lv > 0 && (r - 5.0).abs() < 1.0) || (lv > 50 && (r - 8.6).abs() < 1.0))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Desenha a aba Arquivos, cheia e vazia: cargo test aba_arquivos -- --ignored
    #[test]
    #[ignore]
    fn aba_arquivos() {
        let list = ["C:\\Windows\\System32\\notepad.exe".to_string(), "C:\\Windows\\win.ini".into()];
        let n0 = Now { hour: 1, min: 1, day: 1, month: 1, dow: 1 };
        for soft in [false, true] { for full in [true, false] {
            let mut n = Notch::new(std::ptr::null_mut(), RECT { left: 0, top: 0, right: 1366, bottom: 768 }, 96);
            (n.soft, n.big, n.open, n.tab, n.slide) = (soft, true, 1.0, FILES, FILES as f32);
            n.glow.insert(Hot::Row(1), 1.0);
            let v = View { now: &n0, media: None, city: None, notes: &[], news: false, mix: &[], outs: &[], fresh: false, clips: &[], clip_on: true, shots: &[], shelf: if full { &list } else { &[] }, reminders: &[], unix: 1_000_000, icons: 4 };
            let k = Look { glass: soft, ..crate::config::Config::default().look() };
            let mut c = Canvas::new(OPEN, tall(FILES));
            c.px.fill(0xFF14_0B1C);
            n.open_body(&mut c, &k, &v, 1.0, 0x140B1C, &mut HashMap::new());
            let mut f = b"BM".to_vec();
            for q in [c.px.len() as u32 * 4 + 54, 0, 54, 40, c.w as u32, (-c.h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend_from_slice(&q.to_le_bytes()) }
            for p in &c.px { f.extend_from_slice(&p.to_le_bytes()) }
            std::fs::write(std::env::temp_dir().join(format!("mywin-cel{}{}.bmp", soft as u8, full as u8)), f).unwrap();
        } }
    }
}
