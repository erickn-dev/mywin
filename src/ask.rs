//! Caixa de pergunta com o visual do MyWin: lembrete, tarefa e cidade.
use crate::anim::{ease, flag};
use crate::canvas::Canvas;
use crate::scene::mix;
use crate::widgets::Look;
use windows_sys::Win32::Foundation::{HWND, RECT};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Remind, Task, City, Event, Note, Layout }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Ok, Cancel, Field, Chip(usize) }
pub const TIMES: [(u64, &str); 5] = [(5, "5 min"), (15, "15 min"), (30, "30 min"), (60, "1 hora"), (120, "2 horas")];
const W: i32 = 440;

pub struct Ask {
    pub hwnd: HWND, pub kind: Kind, /** título próprio, no lugar do padrão */ pub head: String, /** dia do compromisso */ pub day: crate::daily::Day, /** nota que está sendo editada */ pub row: Option<usize>, pub text: Vec<char>, caret: usize, all: bool, first: usize, pub hover: Option<Hit>, glow: [f32; 8], pub chip: usize, slide: f32, a: f32,
    pub closing: bool, pub note: String, pub busy: bool, pub x: i32, pub y: i32, pub held: bool, pub blink: bool, dpi: i32, hits: Vec<([i32; 4], Hit)>, pub moving: bool,
}

impl Ask {
    pub fn new(hwnd: HWND, kind: Kind, text: &str, chip: usize, dpi: u32, screen: RECT) -> Self {
        let dpi = dpi as i32;
        let text: Vec<char> = text.chars().collect();
        let (x, y) = ((screen.left + screen.right - W * dpi / 96) / 2, screen.top + (screen.bottom - screen.top) * 28 / 100);
        Ask { hwnd, kind, head: String::new(), day: (0, 0, 0), row: None, caret: text.len(), all: !text.is_empty(), text, first: 0, hover: None, glow: [0.0; 8], chip, slide: chip as f32, a: 0.0, closing: false, note: String::new(), busy: false, x, y, held: false, blink: true, dpi, hits: vec![], moving: true }
    }
    pub fn gone(&self) -> bool { self.closing && self.a <= 0.0 }
    pub fn value(&self) -> String { self.text.iter().collect::<String>().trim().to_string() }
    pub fn at(&self, x: i32, y: i32) -> Option<Hit> { self.hits.iter().find(|h| x >= h.0[0] && y >= h.0[1] && x < h.0[0] + h.0[2] && y < h.0[1] + h.0[3]).map(|h| h.1) }

    fn wipe(&mut self) { if self.all { self.text.clear(); self.caret = 0; self.all = false } }
    pub fn insert(&mut self, s: &str) {
        self.wipe();
        for c in s.chars().map(|c| if c.is_control() { ' ' } else { c }) { if self.text.len() < if self.kind == Kind::Note { 300 } else { 120 } { self.text.insert(self.caret, c); self.caret += 1 } }
        self.note.clear();
        self.touch()
    }
    pub fn erase(&mut self, ahead: bool) {
        if self.all { self.wipe() } else if ahead { if self.caret < self.text.len() { self.text.remove(self.caret); } } else if self.caret > 0 { self.caret -= 1; self.text.remove(self.caret); }
        self.touch()
    }
    pub fn go(&mut self, to: i32) {
        self.caret = match to { -2 => 0, 2 => self.text.len(), d => (self.caret as i32 + d).clamp(0, self.text.len() as i32) as usize };
        self.all = false;
        self.touch()
    }
    pub fn select(&mut self) { self.all = !self.text.is_empty(); self.caret = self.text.len(); self.touch() }
    pub fn touch(&mut self) { self.blink = true; self.moving = true }
    /// Coloca o cursor perto do ponto clicado.
    pub fn click(&mut self, x: i32) {
        let x0 = 38 * self.dpi / 96;
        let px = 16 * self.dpi / 96;
        self.caret = (self.first..=self.text.len()).min_by_key(|&i| (x0 + Canvas::measure(&self.text[self.first..i].iter().collect::<String>(), px, 400) - x).abs()).unwrap_or(0);
        self.all = false;
        self.touch()
    }

    pub fn draw(&mut self, dt: f32, k: &Look) {
        if self.held { return }
        let dpi = self.dpi;
        let d = |v: i32| v * dpi / 96;
        self.moving = ease(&mut self.a, flag(!self.closing), dt, if self.closing { 20.0 } else { 14.0 }, 0.01);
        self.moving |= ease(&mut self.slide, self.chip as f32, dt, 16.0, 0.005);
        let id = |h: Hit| match h { Hit::Ok => 0, Hit::Cancel => 1, Hit::Field => 2, Hit::Chip(i) => 3 + i.min(4) };
        let on = self.hover.map(id);
        for (i, g) in self.glow.iter_mut().enumerate() { self.moving |= ease(g, flag(on == Some(i)), dt, 16.0, 0.01) }
        let glow = self.glow;
        let remind = self.kind == Kind::Remind;
        let (w, h) = (d(W), d(if remind { 250 } else { 204 }));
        let mut cv = Canvas::new(w, h);
        let soft = k.glass;
        let bg = mix(k.panel, 0x0B0A0A, 0.72) & 0xFFFFFF;
        let u = d(2).max(1);
        // no pixel, cantos em degrau; no suave, arredondados
        let shape = |cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: f32| {
            if soft { cv.round(x as f32, y as f32, w as f32, h as f32, d(r) as f32, |_, _| (c, a)); return }
            cv.rect(x + u, y, w - 2 * u, u, c, a);
            cv.rect(x, y + u, w, h - 2 * u, c, a);
            cv.rect(x + u, y + h - u, w - 2 * u, u, c, a);
        };
        let edge = mix(k.border, bg, if soft { 0.45 } else { 0.1 });
        let e = if soft { d(1).max(1) } else { u };
        shape(&mut cv, 0, 0, w, h, 24, edge, 1.0);
        shape(&mut cv, e, e, w - 2 * e, h - 2 * e, 23, bg, 1.0);
        let x = d(24);
        let (title, hint, ok) = match self.kind { Kind::Remind => ("Novo lembrete", "Do que você quer ser lembrado?", "Criar"), Kind::Task => ("Nova tarefa", "O que você precisa fazer?", "Adicionar"), Kind::City => ("Sua cidade", "O nome vai para o Open-Meteo, que informa o clima.", "Buscar"),
            Kind::Event => ("Novo compromisso", "Comece pela hora. Sem ela, o aviso toca às 9:00.", "Anotar"), Kind::Note => ("Nota", "Fica guardada só neste PC.", "Salvar"), Kind::Layout => ("Salvar arranjo", "Guarda os programas abertos e o lugar de cada janela.", "Salvar") };
        let title = if self.head.is_empty() { title } else { &self.head };
        cv.text(title, x, d(20), d(18), 600, k.text, 1.0, 0);
        let warn = !self.note.is_empty();
        cv.text(if warn { &self.note } else { hint }, x, d(47), d(13), 400, if warn { k.accent } else { k.text }, if warn { 1.0 } else { 0.66 }, 0);
        let mut hits = vec![];
        // campo de texto
        let (fy, fh, fw) = (d(76), d(44), w - 2 * x);
        shape(&mut cv, x, fy, fw, fh, 12, mix(k.accent, bg, 0.25), 1.0);
        shape(&mut cv, x + u, fy + u, fw - 2 * u, fh - 2 * u, 10, mix(bg, 0xFFFFFF, 0.07 + 0.03 * glow[2]), 1.0);
        let (px, room) = (d(16), fw - d(28));
        let wide = |a: usize, b: usize| Canvas::measure(&self.text[a..b].iter().collect::<String>(), px, 400);
        let mut first = self.first.min(self.caret);
        while first < self.caret && wide(first, self.caret) > room { first += 1 }
        let mut last = self.text.len();
        while last > self.caret && wide(first, last) > room { last -= 1 }
        let (tx, ty) = (x + d(14), fy + d(10));
        let cx = tx + if self.caret > first { wide(first, self.caret) } else { 0 };
        if self.all { let tw = wide(first, last); cv.rect(tx - d(2), fy + d(10), tw + d(4), fh - d(20), k.accent, 0.38) }
        if self.text.is_empty() { cv.text(match self.kind { Kind::Remind => "Ex.: tirar o bolo do forno", Kind::Task => "Ex.: comprar café", Kind::City => "Ex.: Campinas", Kind::Event => "Ex.: 14:30 dentista", Kind::Note => "Escreva aqui", Kind::Layout => "Ex.: Trabalho" }, tx + d(3), ty, px, 400, k.text, 0.35, 0); }
        cv.text(&self.text[first..last].iter().collect::<String>(), tx, ty, px, 400, k.text, 1.0, 0);
        if self.blink && !self.all { cv.rect(cx, fy + d(11), d(2).max(1), fh - d(22), k.accent, 1.0) }
        self.first = first;
        hits.push(([x, fy, fw, fh], Hit::Field));
        let mut y = fy + fh + d(14);
        if remind {
            let cw = (fw - d(8) * 4) / 5;
            let step = cw + d(8);
            shape(&mut cv, x + (self.slide * step as f32).round() as i32, y, cw, d(32), 16, k.accent, 1.0);
            for (i, (_, s)) in TIMES.iter().enumerate() {
                let bx = x + i as i32 * step;
                let near = (1.0 - (self.slide - i as f32).abs()).clamp(0.0, 1.0);
                shape(&mut cv, bx, y, cw, d(32), 16, k.text, (0.09 + 0.09 * glow[3 + i]) * (1.0 - near));
                cv.text(s, bx + (cw - Canvas::measure(s, d(13), 600)) / 2, y + d(6), d(13), 600, mix(k.text, bg, near), 1.0, 0);
                hits.push(([bx, y, cw, d(32)], Hit::Chip(i)));
            }
            y += d(46);
        }
        let (bw, bh) = (d(108), d(38));
        for (i, (s, q)) in [(ok, Hit::Ok), ("Cancelar", Hit::Cancel)].into_iter().enumerate() {
            let bx = w - x - bw - i as i32 * (bw + d(8));
            let g = glow[i];
            let main = q == Hit::Ok;
            if main { shape(&mut cv, bx, y, bw, bh, 19, mix(k.accent, 0xFFFFFF, 0.22 * g), if self.busy { 0.45 } else { 1.0 }) } else { shape(&mut cv, bx, y, bw, bh, 19, k.text, 0.10 + 0.09 * g) }
            cv.text(s, bx + (bw - Canvas::measure(s, d(14), 600)) / 2, y + d(8), d(14), 600, if main { bg } else { k.text }, 1.0, 0);
            hits.push(([bx, y, bw, bh], q));
        }
        self.hits = hits;
        cv.present(self.hwnd, self.x, self.y + ((1.0 - self.a) * d(18) as f32) as i32, self.a);
    }
}
