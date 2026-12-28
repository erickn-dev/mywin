//! Desenho dos widgets nos estilos pixel e glass. Grade comum de 120x52 unidades.
use crate::canvas::Canvas;
use crate::font;
use crate::feeds::{ago, reais, News, Rate, COINS, TOPICS};
use crate::games::{self, Game};
use crate::scene::{mix, Img};
use crate::stats::Stats;
use crate::weather::{describe, Weather};

pub struct Theme { pub name: &'static str, pub panel: u32, pub border: u32, pub accent: u32, pub text: u32 }
pub const THEMES: [Theme; 9] = [
    Theme { name: "Sertão", panel: 0x2A1238, border: 0x8C3570, accent: 0xFCB45C, text: 0xFFF1DA },
    Theme { name: "Maresia", panel: 0x0B1740, border: 0x2F6C93, accent: 0x8FE0D8, text: 0xEFFAF6 },
    Theme { name: "Garoa", panel: 0x15102A, border: 0x5E3868, accent: 0xFF7FA0, text: 0xF6EEFF },
    Theme { name: "Vaga-lumes", panel: 0x07202A, border: 0x2F6E60, accent: 0xE4F27A, text: 0xF0FBE4 },
    Theme { name: "Aurora", panel: 0x0A1C34, border: 0x3A7490, accent: 0x6FF0B8, text: 0xF0FAFC },
    Theme { name: "Órbita", panel: 0x120C2C, border: 0x5A3F8A, accent: 0xF9B87A, text: 0xF4F0FF },
    Theme { name: "Ipê", panel: 0x1E3A2A, border: 0x6E8A3A, accent: 0xFFD84A, text: 0xFFFBE8 },
    Theme { name: "Recife", panel: 0x0A2A50, border: 0x2C86A8, accent: 0xFF9A6A, text: 0xEFFCFF },
    Theme { name: "Arraiá", panel: 0x241246, border: 0x7A3A70, accent: 0xFFC04A, text: 0xFFF4DC },
];
/// Aparência final: cores do tema com as edições da pessoa por cima.
#[derive(Clone, Copy, PartialEq)]
pub struct Look { pub glass: bool, pub panel: u32, pub border: u32, pub accent: u32, pub text: u32, pub opacity: f32, pub radius: i32, pub line: i32 }

impl Look {
    /// Mistura duas aparências, para a troca de tema ser gradual.
    pub fn blend(a: &Look, b: &Look, t: f32) -> Look {
        let c = |x: u32, y: u32| mix(x, y, t) & 0xFFFFFF;
        let i = |x: i32, y: i32| (x as f32 + (y - x) as f32 * t).round() as i32;
        if t >= 1.0 { return *b }
        Look { glass: b.glass, panel: c(a.panel, b.panel), border: c(a.border, b.border), accent: c(a.accent, b.accent), text: c(a.text, b.text),
            opacity: a.opacity + (b.opacity - a.opacity) * t, radius: i(a.radius, b.radius), line: i(a.line, b.line) }
    }
}

pub const COUNT: usize = 11;
pub const NAMES: [&str; COUNT] = ["Relógio", "Clima", "Uso do PC", "Notícias", "Finanças", "Tarefas", "Jogos", "Agenda", "Foco", "Notas", "Baterias"];
/// Alturas do clima simples e do completo; `WX_H` é a de agora, que passa pelas do meio enquanto ele abre ou fecha.
pub const WX: [i32; 2] = [55, 100];
pub static WX_H: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(100);
/// Tamanho de cada widget, em unidades.
pub fn dims(kind: usize) -> (i32, i32) { match kind { 1 => (120, WX_H.load(std::sync::atomic::Ordering::Relaxed)), 3 => (184, 104), 5 => (120, 94), 6 => (184, 96), 7 => (120, 106), 9 => (120, 94), _ => (W, H) } }
pub const NEWS: usize = 3;
pub const TASKS: usize = 4;
pub const GAMES: usize = 4;
pub const NOTES: usize = 3;

/// Parte clicável de um widget.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Head, Item(usize), Del(usize), Add }
/// O que está no ponto (x, y), em unidades; `n` é quantas linhas estão visíveis.
pub fn spot(kind: usize, x: i32, y: i32, n: usize) -> Option<Spot> {
    match kind {
        1 if y >= 59 => Some(Spot::Item(((x - 9) / 17).clamp(0, 5) as usize)),
        1 => Some(Spot::Head),
        3 if y < 19 => Some(Spot::Head),
        3 => Some((y - 19) / 28).filter(|i| (*i as usize) < n).map(|i| Spot::Item(i as usize)),
        4 => Some(((y - 7) / 13).clamp(0, 2)).map(|i| Spot::Item(i as usize)),
        5 if y >= 78 => Some(Spot::Add),
        5 if y >= 20 => Some((y - 20) / 14).filter(|i| (*i as usize) < n).map(|i| if x >= 106 { Spot::Del(i as usize) } else { Spot::Item(i as usize) }),
        6 if (18..80).contains(&y) => Some((x - 8) / 42).filter(|i| x >= 8 && (*i as usize) < n).map(|i| Spot::Item(i as usize)),
        7 if y < 18 => Some(Spot::Head),
        7 if (29..89).contains(&y) && (8..113).contains(&x) => Some(Spot::Item(((y - 29) / 10 * 7 + (x - 8) / 15) as usize)),
        8 if y < 32 && x >= 96 => Some(Spot::Item(1)),
        8 if y < 32 && x >= 74 => Some(Spot::Item(0)),
        8 => Some(Spot::Head),
        9 if y >= 78 => Some(Spot::Add),
        9 if y >= 20 => Some((y - 20) / 19).filter(|i| (*i as usize) < n).map(|i| if x >= 106 { Spot::Del(i as usize) } else { Spot::Item(i as usize) }),
        _ => None,
    }
}
pub const W: i32 = 120;
pub const H: i32 = 52;

pub struct Now { pub hour: u16, pub min: u16, pub day: u16, pub month: u16, pub dow: u16 }
pub struct Data<'a> { /** relógio das animações, em segundos */ pub t: f32, pub news: Option<&'a [News]>, pub from: usize, pub photos: &'a std::collections::HashMap<String, std::sync::Arc<Vec<u32>>>, pub topic: usize, pub unix: u64, pub rates: &'a [Option<Rate>], pub coins: [u8; 3], pub tasks: &'a [(bool, String)], pub task_from: usize, pub games: Option<&'a [Game]>, pub games_from: usize, /** jogo que acabou de ser clicado */ pub going: &'a str, pub hover: Option<Spot>, pub now: Now, pub weather: Option<&'a Weather>, pub city: &'a str, pub stats: Stats, pub daily: &'a crate::daily::Daily, pub reminders: &'a [(u64, String)], pub stickies: &'a [String], /** bateria do próprio PC */ pub pc: Option<u8> }
/// Pedaço do wallpaper que fica atrás do widget: (cena, x, y, pixels de tela por pixel de cena).
pub type Backdrop<'a> = Option<(&'a Img, f32, f32, f32)>;

pub const DOW: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
pub const MON: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
pub fn first3(s: &str) -> String { s.chars().take(3).collect() }

enum Shape { Disc(f32, f32, f32, u32), Rect(f32, f32, f32, f32, u32), Crescent(f32, f32, f32, u32) }

/// Com o tempo `t` andando, a chuva cai e o raio pisca.
fn icon(code: i32, day: bool, t: f32) -> Vec<Shape> {
    use Shape::*;
    let falls = |v: &mut Vec<Shape>, speed: f32, h: f32, c: u32| for (i, x) in [4., 8., 12., 6., 10.].into_iter().enumerate() { v.push(Rect(x, 11.0 + ([1.0, 2.0, 1.0, 3.5, 3.5][i] + t * speed) % 4.5, 1., h, c)) };
    let mut v = vec![];
    let sun = |v: &mut Vec<Shape>, x: f32, y: f32, r: f32| {
        if !day { v.push(Crescent(x, y, r + 1.0, 0xF4EFC6)); return }
        let k = r + 1.2;
        for (dx, dy) in [(0., -1.), (0., 1.), (1., 0.), (-1., 0.)] {
            v.push(Rect(x + dx * (k + 0.8) - 0.5, y + dy * (k + 0.8) - 0.5, 1.0 + dx.abs(), 1.0 + dy.abs(), 0xFFB648));
        }
        for (dx, dy) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] { v.push(Rect(x + dx * k * 0.85 - 0.5, y + dy * k * 0.85 - 0.5, 1., 1., 0xFFB648)) }
        v.push(Disc(x, y, r, 0xFFD65A));
    };
    let cloud = |v: &mut Vec<Shape>, y: f32, lit: u32, low: u32| {
        v.extend([Disc(4.5, y + 3., 3., low), Disc(12., y + 3., 3., low), Rect(4.5, y + 3., 7.5, 3., low), Disc(8., y + 1., 4., low),
            Disc(4.5, y + 2.2, 2.4, lit), Disc(8., y, 3.4, lit), Disc(11.8, y + 2.2, 2.4, lit)]);
    };
    match code {
        0 => sun(&mut v, 8., 8., 4.),
        1 | 2 => { sun(&mut v, 10.5, 5.5, 3.); cloud(&mut v, 8., 0xF2F6FF, 0xB9C6E2) }
        45 | 48 => for (i, x) in [(0, 2.), (1, 4.), (2, 1.), (3, 3.)] { v.push(Rect(x, 3. + i as f32 * 3., 11., 1.6, 0xC6D0E0)) },
        51..=67 | 80..=82 => { cloud(&mut v, 4.5, 0xD5DEF0, 0x93A3C6); falls(&mut v, 7.0, 1.6, 0x6FB8FF) }
        71..=77 | 85 | 86 => { cloud(&mut v, 4.5, 0xF2F6FF, 0xB4C2DE); falls(&mut v, 2.0, 1.0, 0xFFFFFF) }
        95..=99 => { cloud(&mut v, 4.5, 0xA9B2CC, 0x6C7698); falls(&mut v, 7.0, 1.6, 0x6FB8FF); if t % 2.6 < 2.0 { v.extend([Rect(8., 10.5, 2., 2., 0xFFE066), Rect(7., 12., 2., 1.5, 0xFFE066), Rect(7., 13.5, 1., 2., 0xFFE066)]) } }
        _ => cloud(&mut v, 6., 0xE4EAF6, 0xA5B2CE),
    }
    v
}

fn sample(shapes: &[Shape], x: f32, y: f32) -> Option<u32> {
    shapes.iter().rev().find_map(|s| match *s {
        Shape::Disc(cx, cy, r, c) => ((x - cx).hypot(y - cy) <= r).then_some(c),
        Shape::Rect(a, b, w, h, c) => (x >= a && x < a + w && y >= b && y < b + h).then_some(c),
        Shape::Crescent(cx, cy, r, c) => ((x - cx).hypot(y - cy) <= r && (x - cx - r * 0.5).hypot(y - cy + r * 0.35) > r * 0.85).then_some(c),
    })
}

fn draw_icon(cv: &mut Canvas, shapes: &[Shape], x: i32, y: i32, size: i32, pixel: bool) {
    if pixel {
        let s = size / 16;
        for j in 0..16 { for i in 0..16 { if let Some(c) = sample(shapes, i as f32 + 0.5, j as f32 + 0.5) { cv.rect(x + i * s, y + j * s, s, s, c, 1.0) } } }
        return;
    }
    let k = 16.0 / size as f32;
    for j in 0..size { for i in 0..size {
        for (a, b) in [(0.17, 0.17), (0.5, 0.17), (0.83, 0.17), (0.17, 0.5), (0.5, 0.5), (0.83, 0.5), (0.17, 0.83), (0.5, 0.83), (0.83, 0.83)] {
            // mistura progressiva das nove amostras
            if let Some(c) = sample(shapes, (i as f32 + a) * k, (j as f32 + b) * k) { cv.over(x + i, y + j, c, 0.36) }
        }
    } }
}

fn blur(b: (&Img, f32, f32, f32), w: i32, h: i32) -> (Vec<[f32; 3]>, i32, i32) {
    let (img, x, y, s) = b;
    let (gw, gh) = ((w as f32 / s) as i32 + 3, (h as f32 / s) as i32 + 3);
    let (x0, y0) = ((x / s) as i32, (y / s) as i32);
    let mut v: Vec<[f32; 3]> = Vec::with_capacity((gw * gh) as usize);
    for j in 0..gh { for i in 0..gw {
        let c = img.px[((y0 + j).clamp(0, img.h - 1) * img.w + (x0 + i).clamp(0, img.w - 1)) as usize];
        v.push([(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]);
    } }
    const R: i32 = 4;
    for pass in 0..4 {
        let src = v.clone();
        for j in 0..gh { for i in 0..gw {
            let mut acc = [0.0; 3];
            for k in -R..=R {
                let (a, b) = if pass % 2 == 0 { ((i + k).clamp(0, gw - 1), j) } else { (i, (j + k).clamp(0, gh - 1)) };
                let p = src[(b * gw + a) as usize];
                for q in 0..3 { acc[q] += p[q] }
            }
            v[(j * gw + i) as usize] = acc.map(|q| q / (2 * R + 1) as f32);
        } }
    }
    (v, gw, gh)
}

/// Fundo de widgets e da barra. `u` é o tamanho da unidade (o "pixel" do estilo pixel).
pub fn panel(cv: &mut Canvas, u: i32, k: &Look, bd: Backdrop) {
    let (w, h) = (cv.w, cv.h);
    if !k.glass {
        let (gw, gh) = (w as f32 / u as f32, h as f32 / u as f32);
        let r = (k.radius as f32 / 5.0).round();
        let edge = mix(k.panel, 0x000000, 0.55);
        for y in 0..h { for x in 0..w {
            let (cx, cy) = ((x / u) as f32 + 0.5, (y / u) as f32 + 0.5);
            let (qx, qy) = ((cx - gw / 2.0).abs() - gw / 2.0 + r, (cy - gh / 2.0).abs() - gh / 2.0 + r);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r; // distância até a borda, em unidades
            if d > -0.2 { continue }
            let ring = -d;
            if k.line > 0 && ring < 1.0 { cv.over(x, y, edge, 1.0) }
            else if ring < 1.0 + k.line as f32 && k.line > 0 { cv.over(x, y, if cy < 1.0 + k.line as f32 { mix(k.border, k.accent, 0.65) } else { k.border }, 1.0) }
            else { cv.over(x, y, k.panel, k.opacity.max(0.02)) }
        } }
        return;
    }
    let r = (k.radius * u) as f32;
    let b = bd.map(|b| (blur(b, w, h), b.3));
    let tint = 0.18 + k.opacity * 0.62;
    cv.round(0.0, 0.0, w as f32, h as f32, r, |x, y| match &b {
        Some(((v, gw, gh), s)) => {
            let (fx, fy) = (x as f32 / s, y as f32 / s);
            let (i, j) = ((fx as i32).min(gw - 2), (fy as i32).min(gh - 2));
            let (a, c) = (fx - i as f32, fy - j as f32);
            let at = |i: i32, j: i32, q: usize| v[(j * gw + i) as usize][q];
            let ch = |q: usize| (at(i, j, q) * (1.0 - a) + at(i + 1, j, q) * a) * (1.0 - c) + (at(i, j + 1, q) * (1.0 - a) + at(i + 1, j + 1, q) * a) * c;
            (mix((ch(0) as u32) << 16 | (ch(1) as u32) << 8 | ch(2) as u32, k.panel, tint), 1.0)
        }
        None => (k.panel, 0.25 + k.opacity * 0.65),
    });
    let (wf, hf) = (w as f32, h as f32);
    cv.round(0.0, 0.0, wf, hf, r, |_, y| (0xFFFFFF, 0.11 * (1.0 - y as f32 / hf).powi(2)));
    if k.line == 0 { return }
    let r = r.min(hf / 2.0);
    let sd = |x: i32, y: i32| {
        let qx = (x as f32 + 0.5 - wf / 2.0).abs() - wf / 2.0 + r;
        let qy = (y as f32 + 0.5 - hf / 2.0).abs() - hf / 2.0 + r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    };
    let edge = mix(k.border, 0xFFFFFF, 0.45);
    let t = k.line as f32 * u as f32 * 0.5 + 0.5;
    cv.round(0.0, 0.0, wf, hf, r, |x, y| (edge, (sd(x, y) + t + 0.5).clamp(0.0, 1.0) * (0.62 - 0.30 * y as f32 / hf)));
}

/// Foto da notícia; em pixel art no estilo pixel. Sem foto, um ícone do assunto.
fn photo(c: &mut Canvas, u: i32, glass: bool, x: i32, y: i32, px: Option<&[u32]>, title: &str) {
    const N: i32 = 24;
    let (x, y, s) = (x * u, y * u, N * u);
    let Some(px) = px else {
        let q = crate::topics::find(title);
        let r = if glass { 5.0 * u as f32 } else { 0.0 };
        let (top, low) = (mix(q.color, 0xFFFFFF, 0.10), mix(q.color, 0x000000, 0.22));
        c.round(x as f32, y as f32, s as f32, s as f32, r, |_, j| (mix(top, low, (j - y) as f32 / s as f32), 1.0));
        let dark = mix(q.color, 0x000000, 0.45);
        for (j, l) in q.art.lines().enumerate() { for (i, p) in l.bytes().enumerate() {
            let (px, py) = (x + (4 + i as i32) * u, y + (4 + j as i32) * u);
            match p { b'#' => { c.rect(px, py + u, u, u, dark, 0.55); c.rect(px, py, u, u, 0xFFFFFF, 1.0) } b'o' => c.rect(px, py, u, u, dark, 1.0), _ => {} }
        } }
        return;
    };
    let n = if glass { s } else { N };
    let k = crate::photo::SIDE as f32 / n as f32;
    let small: Vec<u32> = (0..n * n).map(|i| {
        let (a, b) = ((i % n) as f32 * k, (i / n) as f32 * k);
        let q = crate::canvas::area(px, crate::photo::SIDE, a, b, a + k, b + k);
        // no pixel, poucos tons por cor
        let f = |v: f32| (if glass { v } else { (v / 23.2).round() * 23.2 }).min(255.0) as u32;
        f(q[1]) << 16 | f(q[2]) << 8 | f(q[3])
    }).collect();
    if glass { c.round(x as f32, y as f32, s as f32, s as f32, 5.0 * u as f32, |i, j| (small[((j - y).clamp(0, n - 1) * n + (i - x).clamp(0, n - 1)) as usize], 1.0)) }
    else { for j in 0..n { for i in 0..n { c.rect(x + i * u, y + j * u, u, u, small[(j * n + i) as usize], 1.0) } } }
}
/// Capa do jogo; sem capa, o ícone dele sobre um cartão da mesma cor. `up` = sob o mouse.
fn cover(c: &mut Canvas, u: i32, t: &Look, x: i32, y: i32, g: &Game, up: bool) {
    const N: (i32, i32) = (38, 57);
    let (gx, gy, w, h) = (x * u, y * u, N.0 * u, N.1 * u);
    let r = if t.glass { 4.0 * u as f32 } else { 0.0 };
    let o = u as f32;
    if up { c.round(gx as f32 - o, gy as f32 - o, w as f32 + 2.0 * o, h as f32 + 2.0 * o, if t.glass { r + o } else { 0.0 }, |_, _| (t.accent, 1.0)) }
    // no pixel, cada ponto vale meia unidade: ainda é pixel art, mas dá para ler o nome na capa
    let s = if t.glass { 1 } else { (u / 2).max(1) };
    let (nw, nh) = (w / s, h / s);
    let cell = |c: &mut Canvas, i: i32, j: i32, q: [f32; 4]| c.rect(gx + i * s, gy + j * s, s, s, (q[1] as u32).min(255) << 16 | (q[2] as u32).min(255) << 8 | (q[3] as u32).min(255), 1.0);
    match g.pic.as_deref() {
        Some(p) if p.cover => {
            let (kx, ky) = (games::CW as f32 / nw as f32, games::CH as f32 / nh as f32);
            let small: Vec<u32> = (0..nw * nh).map(|i| {
                // média dos pontos da capa que caem nesta célula
                let (a, b) = ((i % nw) as f32 * kx, (i / nw) as f32 * ky);
                let (x0, y0) = (a as i32, b as i32);
                let (x1, y1) = (((a + kx).ceil() as i32).clamp(x0 + 1, games::CW), ((b + ky).ceil() as i32).clamp(y0 + 1, games::CH));
                let (mut m, mut n) = ([0u32; 3], 0);
                for j in y0..y1 { for i in x0..x1 { let q = p.px[(j * games::CW + i) as usize]; for (k, v) in m.iter_mut().enumerate() { *v += q >> (16 - 8 * k) & 255 } n += 1; } }
                let f = |v: u32| { let v = v as f32 / n as f32; (if t.glass { v } else { (v / 17.0).round() * 17.0 }).min(255.0) as u32 };
                f(m[0]) << 16 | f(m[1]) << 8 | f(m[2])
            }).collect();
            if t.glass { c.round(gx as f32, gy as f32, w as f32, h as f32, r, |i, j| (small[((j - gy).clamp(0, nh - 1) * nw + (i - gx).clamp(0, nw - 1)) as usize], 1.0)) }
            else { for j in 0..nh { for i in 0..nw { let q = small[(j * nw + i) as usize]; cell(c, i, j, [255.0, (q >> 16) as f32, (q >> 8 & 255) as f32, (q & 255) as f32]) } } }
        }
        p => {
            // cor média do ícone
            let px = p.map_or(&[][..], |p| &p.px);
            let mut m = [0u64; 4];
            for q in px { for (k, v) in m.iter_mut().enumerate() { *v += (q >> (24 - 8 * k) & 255) as u64 } }
            let v = |k: usize| (m[k] * 255 / m[0].max(1)).min(255) as u32;
            let base = if m[0] == 0 { t.border } else { v(1) << 16 | v(2) << 8 | v(3) };
            let (top, low) = (mix(mix(base, 0xFFFFFF, 0.12), t.panel, 0.25), mix(base, 0x000000, 0.62));
            c.round(gx as f32, gy as f32, w as f32, h as f32, r, |_, j| (mix(top, low, (j - gy) as f32 / h as f32), 1.0));
            let side = 26 * u;
            let (ix, iy) = (gx + (w - side) / 2, gy + (h - side) / 2);
            if !px.is_empty() { c.icon(px, ix, iy, side, false, |_, _| 1.0) }
            else { c.text(&g.name.chars().take(1).collect::<String>().to_uppercase(), gx + w / 2 - 6 * u, gy + 16 * u, 18 * u, 600, 0xFFFFFF, 0.95, 0); }
        }
    }
    if up {
        // triângulo de "jogar"
        c.round(gx as f32, gy as f32, w as f32, h as f32, r, |_, _| (0x000000, 0.35));
        let (cx, cy, d) = (gx + w / 2, gy + h / 2, 9 * u);
        c.round((cx - d) as f32, (cy - d) as f32, (2 * d) as f32, (2 * d) as f32, if t.glass { d as f32 } else { 0.0 }, |_, _| (t.accent, 1.0));
        for i in 0..8 { let k = if i < 4 { i + 1 } else { 8 - i }; c.rect(cx - 3 * u, cy + (i - 4) * u, (k * 3 / 2).max(1) * u, u, t.panel, 1.0) }
    }
}
fn head(c: &mut Canvas, u: i32, t: &Look, name: &str, side: &str, gw: i32, hot: bool) {
    if hot { line(c, u, t.glass, 4, 3, gw - 8, 15, t.text, 0.10) }
    if t.glass { c.text(name, 9 * u, 4 * u, 8 * u, 600, t.accent, 1.0, 0); } else { c.pixel_text(name, 8 * u, 7 * u, u, t.accent) }
    c.text(side, (gw - 9) * u, 6 * u, 11 * u / 2, 400, t.text, if hot { 1.0 } else { 0.6 }, 1);
}
fn line(c: &mut Canvas, u: i32, glass: bool, x: i32, y: i32, w: i32, h: i32, col: u32, a: f32) {
    let r = if glass { 4.0 * u as f32 } else { 0.0 };
    c.round((x * u) as f32, (y * u) as f32, (w * u) as f32, (h * u) as f32, r, |_, _| (col, a));
}
/// Quebra em até duas linhas; a segunda termina em reticências se ainda sobrar texto.
fn wrap(s: &str, px: i32, max: i32) -> Vec<String> {
    type Seen = std::collections::HashMap<(String, i32, i32), Vec<String>>;
    thread_local!(static SEEN: std::cell::RefCell<Seen> = std::cell::RefCell::new(Default::default()));
    let key = (s.chars().take(200).collect::<String>(), px, max);
    if let Some(v) = SEEN.with(|m| m.borrow().get(&key).cloned()) { return v }
    let mut out = vec![String::new()];
    for w in key.0.split_whitespace() {
        let cur = out.last().unwrap();
        let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if cur.is_empty() || Canvas::measure(&next, px, 600) <= max { *out.last_mut().unwrap() = next; continue }
        if out.len() == 2 {
            let mut l = out.pop().unwrap();
            while !l.is_empty() && Canvas::measure(&format!("{l}…"), px, 600) > max { l.pop(); }
            out.push(format!("{}…", l.trim_end()));
            break;
        }
        out.push(w.to_string());
    }
    // uma palavra só, maior que a linha
    for l in &mut out { if Canvas::measure(l, px, 600) > max { while !l.is_empty() && Canvas::measure(&format!("{l}…"), px, 600) > max { l.pop(); } l.push('…') } }
    SEEN.with(|m| { let mut m = m.borrow_mut(); if m.len() > 120 { m.clear() } m.insert(key, out.clone()); });
    out
}

pub fn render(kind: usize, u: i32, t: &Look, d: &Data, bd: Backdrop) -> Canvas {
    let (glass, accent) = (t.glass, t.accent);
    let (gw, gh) = dims(kind);
    let mut cv = Canvas::new(gw * u, gh * u);
    panel(&mut cv, u, t, bd);
    let c = &mut cv;
    let soft = mix(t.text, t.panel, 0.35);
    let n = &d.now;
    match (kind, glass) {
        (0, false) => {
            let s = format!("{:02}:{:02}", n.hour, n.min);
            let x = (W - font::width(&s) * 3) / 2;
            c.pixel_text(&s, x * u + u, 9 * u + u, 3 * u, mix(t.panel, 0, 0.7));
            c.pixel_text(&s, x * u, 9 * u, 3 * u, t.text);
            c.pixel_text(":", (x + 36) * u, 9 * u, 3 * u, accent);
            let s = format!("{} {} {}", first3(DOW[n.dow as usize]), n.day, first3(MON[n.month as usize - 1]));
            c.pixel_text(&s, (W - font::width(&s)) / 2 * u, 38 * u, u, accent);
        }
        (0, true) => {
            let s = format!("{:02}:{:02}", n.hour, n.min);
            c.text(&s, 10 * u, 0, 27 * u, 600, t.text, 1.0, 0);
            let s = format!("{}, {} de {}", DOW[n.dow as usize], n.day, MON[n.month as usize - 1]);
            c.text(&s, 11 * u, 35 * u, 7 * u, 400, t.text, 0.85, 0);
            c.round(98.0 * u as f32, 12.0 * u as f32, 11.0 * u as f32, 2.0 * u as f32, u as f32, |_, _| (accent, 1.0));
        }
        (1, _) => {
            let Some(w) = d.weather else {
                let (a, b) = if d.city.is_empty() { ("Sem cidade", "Clique aqui") } else { (d.city, "Buscando...") };
                let y = (gh - 34) / 2;
                draw_icon(c, &icon(2, true, 0.0), 8 * u, y * u, 32 * u, !glass);
                if glass { c.text(a, 46 * u, (y + 3) * u, 9 * u, 600, t.text, 1.0, 0); c.text(b, 46 * u, (y + 16) * u, 7 * u, 400, t.text, 0.75, 0); }
                else { c.pixel_text(&a.chars().take(11).collect::<String>(), 46 * u, (y + 6) * u, u, t.text); c.pixel_text(b, 46 * u, (y + 19) * u, u, accent) }
                return cv;
            };
            const RAIN: u32 = 0x6FB8FF;
            draw_icon(c, &icon(w.code, w.day, d.t), 8 * u, 6 * u, 32 * u, !glass);
            let small = 11 * u / 2;
            let temp = format!("{}°", w.temp);
            let x = if glass {
                c.text(&crate::notch::fit(d.city, 13 * u / 2, 600, 64 * u), 46 * u, 4 * u, 13 * u / 2, 600, t.text, 0.8, 0);
                46 * u + c.text(&temp, 46 * u, 9 * u, 17 * u, 600, t.text, 1.0, 0) + 4 * u
            } else {
                // nome comprido não cabe na letra grande: usa a menor em vez de cortar
                if d.city.chars().count() <= 11 { c.pixel_text(d.city, 46 * u, 7 * u, u, soft) } else { c.text(&crate::notch::fit(d.city, 13 * u / 2, 600, 66 * u), 46 * u, 6 * u, 13 * u / 2, 600, soft, 1.0, 0); }
                c.pixel_text(&temp, 46 * u, 17 * u, 2 * u, t.text);
                (46 + font::width(&temp) * 2 + 4) * u
            };
            // máxima e mínima com setinhas
            for (i, (v, col)) in [(w.max, accent), (w.min, RAIN)].into_iter().enumerate() {
                let y = 16 + i as i32 * 8;
                for j in 0..3 { let q = if i == 0 { j * 2 + 1 } else { 5 - j * 2 }; c.rect(x + (2 - q / 2) * u, (y + 3 + j) * u, q * u, u, col, 1.0) }
                c.text(&format!("{v}°"), x + 8 * u, y * u, 6 * u, 600, t.text, 0.85, 0);
            }
            c.text(&crate::notch::fit(describe(w.code), 6 * u, 600, 66 * u), 46 * u, 32 * u, 6 * u, 600, t.text, 0.9, 0);
            let steps = w.steps(d.unix);
            let on = match d.hover { Some(Spot::Item(i)) if i < steps.len() => Some(i), _ => None };
            // a frase conta o que vem; com o mouse numa hora, conta aquela hora
            let (say, rainy) = match on { Some(i) => { let q = steps[i]; (format!("{}h: {} · chuva {}%", q.h, describe(q.code).to_lowercase(), q.rain), q.rain >= 50) } None => w.outlook(d.unix) };
            let col = if rainy { RAIN } else { accent };
            c.glyph(12.0 * u as f32, 46.0 * u as f32, 9.0 * u as f32, col, 1.0, |a, b| if rainy { let r = (a - 12.0).hypot(b - 15.0); r < 6.5 || (b > 2.0 && b < 13.0 && (a - 12.0).abs() < (b - 2.0) * 0.5) } else { let r = (a - 12.0).hypot(b - 12.0); r < 5.5 || (r > 7.5 && r < 10.5 && ((a - 12.0).abs() < 1.3 || (b - 12.0).abs() < 1.3)) });
            c.text(&crate::notch::fit(&say, 6 * u, 600, 92 * u), 19 * u, 42 * u, 6 * u, 600, col, 1.0, 0);
            // daqui para baixo só aparece o que já couber na altura; a borda de baixo fica por cima
            if gh <= WX[0] { return cv }
            let cut = ((gh - 3) * u * c.w) as usize;
            let tail = c.px[cut..].to_vec();
            let s = if d.hover == Some(Spot::Head) { format!("Sol das {} às {}", w.rise, w.set) } else { format!("Sensação {}° · {}% umid. · {} km/h", w.feels, w.humid, w.wind) };
            c.text(&crate::notch::fit(&s, small, 400, 102 * u), 9 * u, 50 * u, small, 400, t.text, 0.72, 0);
            for (i, q) in steps.iter().enumerate() {
                let x = 9 + i as i32 * 17;
                if on == Some(i) { line(c, u, glass, x, 60, 17, 36, t.text, 0.14) }
                let mid = |c: &mut Canvas, s: &str, y: i32, w: i32, col: u32, a: f32| { let tw = Canvas::measure(s, small, w); c.text(s, x * u + (17 * u - tw) / 2, y * u, small, w, col, a, 0); };
                mid(c, &if i == 0 { "Já".to_string() } else { format!("{}h", q.h) }, 60, 400, if i == 0 { accent } else { t.text }, if i == 0 { 1.0 } else { 0.7 });
                draw_icon(c, &icon(q.code, q.day, d.t + i as f32 * 0.4), x * u + u / 2, 67 * u, 16 * u, !glass);
                mid(c, &format!("{}°", q.temp), 83, 600, t.text, 1.0);
                // chance de chuva
                line(c, u, glass, x + 2, 92, 13, 2, t.text, 0.14);
                let n = (13 * u * q.rain.clamp(0, 100) + 50) / 100;
                if n > 0 { c.rect((x + 2) * u, 92 * u, n, 2 * u, RAIN, 1.0) }
            }
            c.px[cut..].copy_from_slice(&tail);
        }
        (3, _) => {
            head(c, u, t, TOPICS[d.topic.min(6)], "trocar tema", gw, d.hover == Some(Spot::Head));
            let list = d.news.unwrap_or(&[]);
            if list.is_empty() {
                let s = if d.topic == 1 && d.city.is_empty() { "Clique aqui para escolher a cidade" } else if d.news.is_none() { "Buscando notícias..." } else { "Nenhuma notícia por aqui agora" };
                c.text(s, 9 * u, 46 * u, 7 * u, 400, t.text, 0.8, 0);
            }
            for (i, n) in list.iter().skip(d.from).take(NEWS).enumerate() {
                let y = 20 + i as i32 * 28;
                let hot = d.hover == Some(Spot::Item(i));
                if hot { line(c, u, glass, 4, y - 1, gw - 8, 27, t.text, 0.10) }
                let l = wrap(&n.title, 13 * u / 2, (gw - 46) * u);
                photo(c, u, glass, 8, y + 1, d.photos.get(&n.image).map(|p| p.as_slice()), &n.title);
                for (j, s) in l.iter().enumerate() { c.text(s, 37 * u, (y + j as i32 * 8) * u, 13 * u / 2, 600, if hot { accent } else { t.text }, 1.0, 0); }
                let s = [n.source.clone(), ago(n.at, d.unix)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                c.text(&s, 37 * u, (y + 1 + l.len() as i32 * 8) * u, 11 * u / 2, 400, t.text, 0.62, 0);
            }
        }
        (4, _) => {
            for (i, &k) in d.coins.iter().enumerate() {
                let y = 9 + i as i32 * 13;
                let q = k as usize % COINS.len();
                if d.hover == Some(Spot::Item(i)) { line(c, u, glass, 4, y - 3, gw - 8, 13, t.text, 0.10) }
                let r = d.rates.get(q).copied().flatten();
                let val = r.map_or("...".into(), |r| reais(r.value));
                let up = r.is_some_and(|r| r.change >= 0.0);
                let col = if up { 0x5EDB8B } else { 0xFF6B6B };
                let pct = r.map_or(String::new(), |r| format!("{:.1}%", r.change.abs()).replace('.', ","));
                // seta da variação
                if r.is_some() { for j in 0..3 { let w = if up { j * 2 + 1 } else { 5 - j * 2 }; c.rect((88 - w / 2) * u, (y + 2 + j) * u, w * u, u, col, 1.0) } }
                if glass {
                    c.text(COINS[q].1, 10 * u, (y - 2) * u, 7 * u, 600, t.text, 0.85, 0);
                    c.text(&val, 82 * u, (y - 2) * u, 7 * u, 600, t.text, 1.0, 1);
                    c.text(&pct, 111 * u, (y - 2) * u, 6 * u, 600, col, 1.0, 1);
                } else {
                    c.pixel_text(COINS[q].0, 8 * u, y * u, u, soft);
                    c.pixel_text(&val, (83 - font::width(&val)) * u, y * u, u, t.text);
                    c.text(&pct, 113 * u, (y - 1) * u, 6 * u, 600, col, 1.0, 1);
                }
            }
        }
        (6, _) => {
            let list = d.games.unwrap_or(&[]);
            head(c, u, t, "Jogos", if list.is_empty() { "" } else { "recentes" }, gw, false);
            if list.is_empty() {
                let s = if d.games.is_none() { "Procurando seus jogos..." } else { "Nenhum jogo encontrado neste PC" };
                c.text(s, 9 * u, 42 * u, 7 * u, 400, t.text, 0.8, 0);
                return cv;
            }
            let on = match d.hover { Some(Spot::Item(i)) => Some(i), _ => None };
            for (i, g) in list.iter().skip(d.games_from).take(GAMES).enumerate() { cover(c, u, t, 10 + i as i32 * 42, 20, g, on == Some(i)) }
            // nome de quem está sob o mouse; sem mouse, o primeiro da fila
            let g = &list[(d.games_from + on.unwrap_or(0)).min(list.len() - 1)];
            let busy = !d.going.is_empty();
            let when = if busy { String::new() } else { games::since(g.at, d.unix) };
            let room = (gw - 24) * u - Canvas::measure(&when, 6 * u, 400);
            let s = if busy { format!("Abrindo {}...", d.going) } else { g.name.clone() };
            let l = wrap(&s, 7 * u, room);
            let s = if l.len() > 1 { format!("{}…", l[0]) } else { l[0].clone() };
            c.text(&s, 10 * u, 81 * u, 7 * u, 600, if busy || on.is_some() { accent } else { t.text }, 1.0, 0);
            c.text(&when, (gw - 9) * u, 82 * u, 6 * u, 400, t.text, 0.65, 1);
        }
        (5, _) => {
            let done = d.tasks.iter().filter(|q| q.0).count();
            let s = if d.tasks.is_empty() { String::new() } else { format!("{done} de {}", d.tasks.len()) };
            head(c, u, t, "Tarefas", &s, gw, false);
            if d.tasks.is_empty() { c.text("Nada para fazer. Aproveite!", 9 * u, 40 * u, 7 * u, 400, t.text, 0.7, 0); }
            for (i, (ok, s)) in d.tasks.iter().skip(d.task_from).take(TASKS).enumerate() {
                let y = 20 + i as i32 * 14;
                let del = d.hover == Some(Spot::Del(i));
                let hot = del || d.hover == Some(Spot::Item(i));
                if hot { line(c, u, glass, 4, y, gw - 8, 13, t.text, 0.10) }
                // caixinha
                let (bx, by, b) = (9 * u, (y + 3) * u, 7 * u);
                if glass { c.round(bx as f32, by as f32, b as f32, b as f32, 2.0 * u as f32, |_, _| (if *ok { accent } else { t.text }, if *ok { 1.0 } else { 0.28 })) } else { c.rect(bx, by, b, b, if *ok { accent } else { t.text }, if *ok { 1.0 } else { 0.28 }) }
                if *ok { for (p, q) in [(1, 3), (2, 4), (3, 3), (4, 2), (5, 1)] { c.rect(bx + p * u, by + q * u, u, u * 3 / 2, t.panel, 1.0) } }
                let l = wrap(s, 13 * u / 2, (if hot { 82 } else { 92 }) * u);
                let mut l0 = l.first().cloned().unwrap_or_default();
                if l.len() > 1 { l0.push('…') }
                let w = c.text(&l0, 20 * u, (y + 1) * u, 13 * u / 2, 400, t.text, if *ok { 0.45 } else { 1.0 }, 0);
                if *ok { c.rect(20 * u, (y + 6) * u + u / 2, w, (u / 2).max(1), t.text, 0.5) }
                if hot { let x = 109; for p in 0..5 { for q in [p, 4 - p] { c.rect((x + p) * u, (y + 4 + q) * u, u, u, if del { 0xFF6B6B } else { t.text }, if del { 1.0 } else { 0.5 }) } } }
            }
            let hot = d.hover == Some(Spot::Add);
            if hot { line(c, u, glass, 4, 77, gw - 8, 13, t.text, 0.10) }
            c.rect(9 * u, 83 * u, 7 * u, u, accent, 1.0);
            c.rect(12 * u, 80 * u, u, 7 * u, accent, 1.0);
            c.text("Nova tarefa", 20 * u, 78 * u, 13 * u / 2, 600, accent, if hot { 1.0 } else { 0.85 }, 0);
        }
        (7, _) => {
            use crate::daily::*;
            let now = today();
            let (y, m) = month(now, d.daily.off);
            let name = MON[m as usize - 1];
            head(c, u, t, &(name[..1].to_uppercase() + &name[1..]), &y.to_string(), gw, d.hover == Some(Spot::Head));
            let mid = |c: &mut Canvas, s: &str, x: i32, y: i32, px: i32, w: i32, col: u32, a: f32| { let tw = Canvas::measure(s, px, w); c.text(s, x * u + (15 * u - tw) / 2, y * u, px, w, col, a, 0); };
            for (i, s) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() { mid(c, s, 8 + i as i32 * 15, 20, 11 * u / 2, 600, accent, 0.8) }
            let events: Vec<(Day, String)> = d.reminders.iter().map(|r| { let (q, h, m) = from_unix(r.0); (q, format!("{h:02}:{m:02} {}", r.1)) }).collect();
            let mut foot = None;
            for i in 0..42 {
                let Some(q) = cell(now, d.daily.off, i) else { continue };
                let (cx, cy) = (8 + i as i32 % 7 * 15, 29 + i as i32 / 7 * 10);
                let (own, hot) = (q == now, d.hover == Some(Spot::Item(i)));
                let busy = events.iter().filter(|e| e.0 == q).count();
                if own { line(c, u, glass, cx + 2, cy, 11, 10, accent, 1.0) } else if hot { line(c, u, glass, cx + 2, cy, 11, 10, t.text, 0.18) }
                mid(c, &q.2.to_string(), cx, cy, 6 * u, if own || busy > 0 { 600 } else { 400 }, if own { t.panel } else if busy > 0 { accent } else { t.text }, if q < now { 0.45 } else { 1.0 });
                if busy > 0 && !own { c.rect((cx + 6) * u, (cy + 9) * u, 3 * u, u, accent, 1.0) }
                if hot { foot = Some(events.iter().find(|e| e.0 == q).map_or_else(|| format!("Anotar no dia {}", q.2), |e| if busy > 1 { format!("{} (+{})", e.1, busy - 1) } else { e.1.clone() })) }
            }
            // sem o mouse, mostra o próximo compromisso
            let s = foot.or_else(|| events.first().map(|e| if e.0 == now { e.1.clone() } else { format!("{}/{} {}", e.0.2, e.0.1, e.1) })).unwrap_or_else(|| "Clique num dia para anotar".into());
            c.text(&crate::notch::fit(&s, 6 * u, 400, (gw - 18) * u), 9 * u, 93 * u, 6 * u, 400, t.text, 0.8, 0);
        }
        (8, _) => {
            let f = &d.daily.focus;
            let l = f.left(d.unix);
            let s = format!("{:02}:{:02}", l / 60, l % 60);
            if glass { c.text(&s, 10 * u, 2 * u, 22 * u, 600, t.text, 1.0, 0); } else { c.pixel_text(&s, 9 * u, 10 * u, 2 * u, t.text) }
            for (i, x) in [(0, 74), (1, 96)] {
                let hot = d.hover == Some(Spot::Item(i));
                let main = i == 0;
                let r = if glass { 9.0 * u as f32 } else { 0.0 };
                c.round((x * u) as f32, (8 * u) as f32, (18 * u) as f32, (18 * u) as f32, r, |_, _| if main { (if hot { mix(accent, 0xFFFFFF, 0.25) } else { accent }, 1.0) } else { (t.text, if hot { 0.28 } else { 0.14 }) });
                let ink = if main { t.panel } else { t.text };
                if !main { for j in 0..7 { for q in [j, 6 - j] { c.rect((x + 6 + q) * u, (14 + j) * u, u, u, ink, 0.9) } } }
                else if f.on { for q in [6, 10] { c.rect((x + q) * u, 13 * u, 2 * u, 8 * u, ink, 1.0) } }
                else { for j in 0..9 { let w = 5 - (j - 4i32).abs(); c.rect((x + 7) * u, (13 + j) * u - u / 2, w * u, u, ink, 1.0) } }
            }
            let s = if f.rest { "Pausa".to_string() } else { format!("Foco de {} min", f.len) };
            let hot = d.hover == Some(Spot::Head) && !f.started(d.unix);
            c.text(&s, 10 * u, 28 * u, 6 * u, 600, accent, 1.0, 0);
            let n = if hot { "trocar tempo".to_string() } else if f.done > 0 { format!("{} hoje", f.done) } else { String::new() };
            c.text(&n, (gw - 9) * u, 28 * u, 11 * u / 2, 400, t.text, 0.7, 1);
            let k = 1.0 - l as f32 / f.total() as f32;
            if glass {
                c.round(10.0 * u as f32, 41.0 * u as f32, 101.0 * u as f32, 3.0 * u as f32, 1.5 * u as f32, |_, _| (t.text, 0.18));
                if k > 0.0 { c.round(10.0 * u as f32, 41.0 * u as f32, (101.0 * k).max(3.0) * u as f32, 3.0 * u as f32, 1.5 * u as f32, |_, _| (accent, 1.0)) }
            } else { for i in 0..25 { c.rect((10 + i * 4) * u, 40 * u, 3 * u, 4 * u, if (i as f32) < k * 25.0 { accent } else { t.text }, if (i as f32) < k * 25.0 { 1.0 } else { 0.16 }) } }
        }
        (9, _) => {
            head(c, u, t, "Notas", &if d.stickies.len() > NOTES { d.stickies.len().to_string() } else { String::new() }, gw, false);
            if d.stickies.is_empty() { c.text("Anote algo para não esquecer", 9 * u, 40 * u, 7 * u, 400, t.text, 0.7, 0); }
            for (i, s) in d.stickies.iter().skip(d.daily.note_from).take(NOTES).enumerate() {
                let y = 20 + i as i32 * 19;
                let del = d.hover == Some(Spot::Del(i));
                let hot = del || d.hover == Some(Spot::Item(i));
                line(c, u, glass, 6, y, gw - 12, 18, t.text, if hot { 0.16 } else { 0.07 });
                c.rect(6 * u, y * u, 2 * u, 18 * u, [accent, t.border, mix(accent, t.border, 0.5)][(d.daily.note_from + i) % 3], 1.0);
                let l = wrap(s, 6 * u, (if hot { 88 } else { 98 }) * u);
                let y0 = if l.len() == 1 { y + 5 } else { y + 1 };
                for (j, q) in l.iter().enumerate() { c.text(q, 12 * u, (y0 + j as i32 * 8) * u, 6 * u, 400, t.text, 1.0, 0); }
                if hot { for p in 0..5 { for q in [p, 4 - p] { c.rect((106 + p) * u, (y + 7 + q) * u, u, u, if del { 0xFF6B6B } else { t.text }, if del { 1.0 } else { 0.5 }) } } }
            }
            let hot = d.hover == Some(Spot::Add);
            if hot { line(c, u, glass, 4, 78, gw - 8, 13, t.text, 0.10) }
            c.rect(9 * u, 84 * u, 7 * u, u, accent, 1.0);
            c.rect(12 * u, 81 * u, u, 7 * u, accent, 1.0);
            c.text("Nova nota", 20 * u, 79 * u, 13 * u / 2, 600, accent, if hot { 1.0 } else { 0.85 }, 0);
        }
        (10, _) => {
            let list: Vec<(&str, u8)> = d.pc.map(|p| ("Este PC", p)).into_iter().chain(d.daily.power.iter().map(|p| (p.name.as_str(), p.pct))).take(3).collect();
            if list.is_empty() { c.text("Nenhuma bateria por perto", 9 * u, 20 * u, 7 * u, 400, t.text, 0.8, 0); }
            let y0 = [21, 21, 14, 8][list.len()];
            for (i, (name, p)) in list.iter().enumerate() {
                let y = y0 + i as i32 * 13;
                let col = if *p <= 20 { 0xFF6B6B } else { accent };
                c.text(&crate::notch::fit(name, 13 * u / 2, 600, 50 * u), 9 * u, (y - 1) * u, 13 * u / 2, 600, t.text, 0.9, 0);
                // pilha: corpo, polo e carga
                let (bx, bw) = (62, 24);
                line(c, u, glass, bx, y, bw, 9, t.text, 0.22);
                c.rect((bx + bw) * u, (y + 3) * u, u, 3 * u, t.text, 0.4);
                c.rect((bx + 1) * u, (y + 1) * u, (((bw - 2) * u * *p as i32) / 100).max(u), 7 * u, col, 1.0);
                c.text(&format!("{p}%"), (gw - 9) * u, (y - 1) * u, 13 * u / 2, 600, if *p <= 20 { col } else { t.text }, 1.0, 1);
            }
        }
        _ => {
            for (i, (name, v)) in [("CPU", Some(d.stats.cpu)), ("RAM", Some(d.stats.ram)), ("GPU", d.stats.gpu)].into_iter().enumerate() {
                let y = 9 + i as i32 * 13;
                let val = v.map_or("--".into(), |v| format!("{v}%"));
                let pct = v.unwrap_or(0);
                let col = if pct >= 90 { 0xFF6B6B } else { accent };
                if glass {
                    c.text(name, 10 * u, (y - 2) * u, 7 * u, 600, t.text, 0.8, 0);
                    c.text(&val, 111 * u, (y - 2) * u, 7 * u, 600, t.text, 1.0, 1);
                    let (x, yy, w, h) = (31.0 * u as f32, (y as f32 + 2.0) * u as f32, 56.0 * u as f32, 3.0 * u as f32);
                    c.round(x, yy, w, h, h / 2.0, |_, _| (0xFFFFFF, 0.18));
                    c.round(x, yy, (w * pct as f32 / 100.0).max(h), h, h / 2.0, |_, _| (col, 1.0));
                } else {
                    c.pixel_text(name, 8 * u, y * u, u, soft);
                    c.pixel_text(&val, (W - 8 - font::width(&val)) * u, y * u, u, t.text);
                    c.rect(29 * u, y * u, 56 * u, 7 * u, 0x000000, 0.45);
                    for b in 0..11 {
                        let on = b * 100 < pct * 11;
                        c.rect((31 + b * 5) * u, (y + 1) * u, 4 * u - if b == 10 { u } else { 0 }, 5 * u, if on { col } else { t.border }, if on { 1.0 } else { 0.30 });
                    }
                }
            }
        }
    }
    cv
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Amostra do clima: cargo test amostra_clima -- --ignored
    #[test]
    #[ignore]
    fn amostra_clima() {
        use crate::weather::tests::day;
        let a = day(1, &[(5, 1), (10, 1), (25, 2), (60, 51), (75, 63), (70, 61), (40, 51), (20, 2), (5, 1), (0, 0), (0, 0), (0, 0)]);
        let b = day(95, &[(90, 95), (90, 95), (80, 65), (70, 63), (60, 61), (30, 3), (20, 3), (20, 2), (5, 1), (0, 0), (0, 0), (0, 0)]);
        for (g, glass) in [false, true].into_iter().enumerate() {
            let k = Look { glass, ..crate::config::Config::default().look() };
            let mut all = Canvas::new(1250, 216);
            for (n, (w, hover, h)) in [(Some(&a), None, 52), (Some(&b), Some(Spot::Head), 52), (Some(&b), Some(Spot::Item(1)), 78), (Some(&a), Some(Spot::Item(1)), 100), (None, None, 52)].into_iter().enumerate() {
                WX_H.store(h, std::sync::atomic::Ordering::Relaxed);
                let d = Data { t: 0.3, news: None, from: 0, photos: &Default::default(), topic: 0, unix: 7300, rates: &[], coins: [0; 3], tasks: &[], task_from: 0, games: None, games_from: 0, going: "", hover, now: Now { hour: 1, min: 1, day: 1, month: 1, dow: 1 }, weather: w, city: "Cidade Exemplo", stats: Default::default(), daily: &Default::default(), reminders: &[], stickies: &[], pc: None };
                let at = std::time::Instant::now();
                let c = render(1, 2, &k, &d, None);
                println!("clima {g} {n}: {:?}", at.elapsed());
                for j in 0..c.h { for i in 0..c.w { all.px[((j + 4) * all.w + 4 + n as i32 * 248 + i) as usize] = c.px[(j * c.w + i) as usize] } }
            }
            crate::canvas::dump(&all, &format!("mywin-clima{g}"));
        }
    }
    /// Amostra dos widgets do dia a dia: cargo test amostra_dia -- --ignored
    #[test]
    #[ignore]
    fn amostra_dia() {
        use crate::daily::*;
        let now = to_unix(today(), 8, 0);
        let mut daily = Daily { power: vec![Power { name: "Fone da sala".into(), pct: 15 }, Power { name: "Controle".into(), pct: 72 }], ..Default::default() };
        daily.focus.toggle(now - 500);
        let rem = [(to_unix(today(), 14, 30), "Dentista".to_string()), (now + 3 * 86400, "Pagar a internet".to_string())];
        let st = ["Senha do Wi-Fi está na geladeira".to_string(), "Ideias de presente: livro de receitas, caneca de pixel art, plantas pequenas".into(), "Ligar para a oficina".into()];
        for (g, glass) in [false, true].into_iter().enumerate() {
            let k = Look { glass, ..crate::config::Config::default().look() };
            let mut all = Canvas::new(1000, 230);
            let mut x = 4;
            for (kind, hover) in [(7, Some(Spot::Item(33))), (8, None), (9, Some(Spot::Item(1))), (10, None)] {
                let d = Data { t: 0.0, news: None, from: 0, photos: &Default::default(), topic: 0, unix: now, rates: &[], coins: [0; 3], tasks: &[], task_from: 0, games: None, games_from: 0, going: "", hover, now: Now { hour: 1, min: 1, day: 1, month: 1, dow: 1 }, weather: None, city: "", stats: Default::default(), daily: &daily, reminders: &rem, stickies: &st, pc: Some(84) };
                let c = render(kind, 2, &k, &d, None);
                for j in 0..c.h { for i in 0..c.w { all.px[((j + 4) * all.w + x + i) as usize] = c.px[(j * c.w + i) as usize] } }
                x += c.w + 8;
            }
            crate::canvas::dump(&all, &format!("mywin-dia{g}"));
        }
    }
}
