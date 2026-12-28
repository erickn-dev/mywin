//! Ladrilhos em pixel art: 20x20 células, com brilho em cima, base escura e desenho de poucas cores no centro.
use crate::canvas::{Canvas, ICON};
use crate::font;
use crate::scene::mix;

/// Desenho de 16x16 células; 0 = mostra o fundo do ladrilho.
pub struct Pix { pub bg: u32, pub cells: Vec<u32> }
pub const TILE: i32 = 20;

fn art(bg: u32, pal: [u32; 4], rows: [&str; 16]) -> Pix {
    let cells = rows.iter().flat_map(|r| r.bytes().map(move |b| if b == b'.' { 0 } else { pal[(b - b'a') as usize] | 0xFF00_0000 })).collect();
    Pix { bg, cells }
}

/// Desenhos próprios para apps comuns.
pub fn known(exe: &str) -> Option<Pix> {
    let e = exe.to_lowercase();
    let stem = e.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").to_string();
    Some(match stem.as_str() {
        "explorer" => art(0x3F7CCB, [0xD9962B, 0xF2B544, 0xFFD873, 0xFFE9A8], [
            "................", "................", "................", ".aaaaaa.........", ".abbbbbaaaaaaa..", ".abbbbbbbbbbbba.",
            ".addddddddddddd.", ".accccccccccccc.", ".accccccccccccc.", ".accccccccccccc.", ".accccccccccccc.", ".accccccccccccc.",
            ".abbbbbbbbbbbbb.", "................", "................", "................"]),
        "windowsterminal" | "cmd" | "powershell" | "pwsh" | "warp" => art(0x2B3347, [0x7DE08A, 0xF3F6FF, 0, 0], [
            "................", "................", "................", "..aa............", "..aaa...........", "...aaa..........",
            "....aaa.........", ".....aaa........", "....aaa.........", "...aaa..........", "..aaa...........", "..aa...bbbbbbb..",
            ".......bbbbbbb..", "................", "................", "................"]),
        // "EPIC GAMES" não cabe em 16 células: o escudo leva só a inicial
        "epicgameslauncher" | "epicwebhelper" => art(0x2C2C34, [0xF6F6F9, 0x23232A, 0, 0], [
            "..aaaaaaaaaaaa..", "..aaaaaaaaaaaa..", "..aaabbbbbbaaa..", "..aaabbbbbbaaa..", "..aaabbaaaaaaa..", "..aaabbaaaaaaa..",
            "..aaabbbbbaaaa..", "..aaabbbbbaaaa..", "..aaabbaaaaaaa..", "..aaabbaaaaaaa..", "..aaabbbbbbaaa..", "..aaabbbbbbaaa..",
            "..aaaaaaaaaaaa..", "..aaaaaaaaaaaa..", "....aaaaaaaa....", "......aaaa......"]),
        "code" | "cursor" | "windsurf" | "vscodium" => art(0x34436E, [0x6FE3E8, 0xF3F6FF, 0, 0], [
            "................", "................", "................", ".........bb.....", "....aa...bb.aa..", "...aa...bb...aa.",
            "..aa....bb....aa", ".aa.....bb.....a", ".aa....bb.....aa", "..aa...bb....aa.", "...aa..bb...aa..", "....aa.b...aa...",
            "................", "................", "................", "................"]),
        "systemsettings" => {
            let cells = (0..256).map(|i| {
                let (x, y) = ((i % 16) as f32 - 7.5, (i / 16) as f32 - 7.5);
                let r = x.hypot(y);
                let tooth = r < 7.4 && (x.abs() < 1.6 || y.abs() < 1.6 || (x.abs() - y.abs()).abs() < 1.6);
                if r > 2.4 && (r < 5.6 || tooth) { if y < -2.0 { 0xFFFFFFFF } else { 0xFFD3DAEA } } else { 0 }
            }).collect();
            Pix { bg: 0x66718C, cells }
        }
        _ => return None,
    })
}

/// Botão Iniciar: janela nas cores do tema.
pub fn start(k: &crate::widgets::Look) -> Pix {
    let c = [k.accent, mix(k.accent, k.border, 0.5), mix(k.accent, k.text, 0.5), k.border];
    let cells = (0..256).map(|i| {
        let (x, y) = (i % 16, i / 16);
        if !(2..14).contains(&x) || !(2..14).contains(&y) || x == 7 || x == 8 || y == 7 || y == 8 { 0 } else { c[(y / 8 * 2 + x / 8) as usize] | 0xFF00_0000 }
    }).collect();
    Pix { bg: mix(k.panel, k.text, 0.16), cells }
}

pub fn letter(name: &str, bg: u32) -> Pix {
    let mut cells = vec![0u32; 256];
    let c: String = name.chars().take(1).collect();
    font::each_pixel(&c, |x, y| for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let (px, py) = (3 + x * 2 + a, 1 + y * 2 + b);
        if (0..16).contains(&px) && (0..16).contains(&py) { cells[(py * 16 + px) as usize] = 0xFFFF_FFFF }
    });
    Pix { bg, cells }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 { (0..3).map(|i| (a[i] - b[i]).powi(2)).sum() }

/// Converte o ícone do app: reduz a 6 cores e deixa cada célula escolher a cor mais votada, o que mantém tudo nítido.
pub fn from_icon(px: &[u32]) -> Pix {
    let pts: Vec<Option<[f32; 3]>> = px.iter().map(|&p| {
        let a = p >> 24;
        (a > 128).then(|| [16, 8, 0].map(|s| ((p >> s & 255) * 255 / a).min(255) as f32))
    }).collect();
    let solid: Vec<[f32; 3]> = pts.iter().flatten().copied().collect();
    if solid.is_empty() { return Pix { bg: 0x2B3347, cells: vec![0; 256] } }
    // k-means com sementes bem afastadas entre si
    let mut mean = [0f32; 3];
    for p in &solid { for i in 0..3 { mean[i] += p[i] / solid.len() as f32 } }
    let mut cen = vec![solid.iter().copied().max_by(|a, b| dist(*a, mean).total_cmp(&dist(*b, mean))).unwrap()];
    while cen.len() < 6 {
        let far = |p: &[f32; 3]| cen.iter().map(|c| dist(*p, *c)).fold(f32::MAX, f32::min);
        let q = solid.iter().copied().max_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        if far(&q) < 500.0 { break }
        cen.push(q);
    }
    let pick = |cen: &[[f32; 3]], p: [f32; 3]| (0..cen.len()).min_by(|&a, &b| dist(cen[a], p).total_cmp(&dist(cen[b], p))).unwrap();
    let mut count = vec![0usize; cen.len()];
    for _ in 0..6 {
        let mut acc = vec![[0f32; 4]; cen.len()];
        for p in &solid { let i = pick(&cen, *p); for q in 0..3 { acc[i][q] += p[q] } acc[i][3] += 1.0 }
        for (i, a) in acc.iter().enumerate() { count[i] = a[3] as usize; if a[3] > 0.0 { for q in 0..3 { cen[i][q] = a[q] / a[3] } } }
    }
    let rgb = |c: [f32; 3]| (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
    let top = (0..cen.len()).max_by_key(|&i| count[i]).unwrap();
    let step = ICON / 16;
    // tons parecidos com o principal contam como o mesmo fundo (degradês)
    let same = |i: usize| i != usize::MAX && dist(cen[i], cen[top]) < 3600.0;
    // `detail`: peso do que não é fundo, para traço fino não perder a votação
    let vote = |detail: i32| {
        let mut idx = vec![usize::MAX; 256];
        for j in 0..16 { for i in 0..16 {
            let mut votes = vec![0; cen.len()];
            let mut n = 0;
            for b in 0..step { for a in 0..step {
                if let Some(p) = pts[((j * step + b) * ICON + i * step + a) as usize] { let c = pick(&cen, p); votes[c] += if same(c) { 10 } else { detail }; n += 1 }
            } }
            if n * 2 >= step * step { idx[(j * 16 + i) as usize] = (0..votes.len()).max_by_key(|&v| votes[v]).unwrap() }
        } }
        idx
    };
    let mut idx = vote(10);
    let at = |x: i32, y: i32| if (0..16).contains(&x) && (0..16).contains(&y) { idx[(y * 16 + x) as usize] } else { usize::MAX };
    let (mut edge, mut edge_same, mut filled, mut other) = (0, 0, 0, 0);
    for y in 0..16 { for x in 0..16 {
        let c = at(x, y);
        if c == usize::MAX { continue }
        filled += 1;
        if !same(c) { other += 1 }
        if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| at(x + a, y + b) == usize::MAX) { edge += 1; if same(c) { edge_same += 1 } }
    } }
    // logo que já tem fundo próprio: o ladrilho assume essa cor e sobra só o desenho
    // (só placas cheias, como quadrado e círculo: outras formas perderiam o contorno)
    let badge = filled >= 188 && edge_same * 10 >= edge * 8 && other * 100 >= filled * 5;
    if badge { idx = vote(17) }
    let bg = if badge { rgb(cen[top]) } else {
        let light = cen[top].iter().sum::<f32>() < 210.0; // desenho escuro pede ladrilho claro
        if light { 0xD9DEEA } else { mix(0x1D2540, rgb(cen[top]), 0.14) & 0xFFFFFF }
    };
    let cells = idx.iter().map(|&i| if i == usize::MAX || (badge && same(i)) { 0 } else { rgb(cen[i]) | 0xFF00_0000 }).collect();
    Pix { bg, cells }
}

pub fn draw(cv: &mut Canvas, p: &Pix, x: i32, y: i32, size: i32, hot: f32) {
    let c = size / TILE;
    if size % TILE != 0 {
        // tamanho quebrado: desenha com 1 pixel por célula e amplia pela média da área, sem células tortas
        let mut t = Canvas::new(TILE, TILE + 1);
        draw(&mut t, p, 0, 0, TILE, hot);
        let k = TILE as f32 / size as f32;
        for j in 0..size + (size + TILE - 1) / TILE {
            for i in 0..size {
                let (x0, y0, x1, y1) = (i as f32 * k, j as f32 * k, (i + 1) as f32 * k, (j + 1) as f32 * k);
                let mut s = [0f32; 4];
                for b in y0 as i32..(y1.ceil() as i32).min(TILE + 1) {
                    for a in x0 as i32..(x1.ceil() as i32).min(TILE) {
                        let w = (x1.min(a as f32 + 1.0) - x0.max(a as f32)).max(0.0) * (y1.min(b as f32 + 1.0) - y0.max(b as f32)).max(0.0) / (k * k);
                        let q = t.px[(b * TILE + a) as usize];
                        for (n, v) in s.iter_mut().enumerate() { *v += w * (q >> (24 - 8 * n) & 255) as f32 }
                    }
                }
                if s[0] < 1.0 { continue }
                let f = |v: f32| (v * 255.0 / s[0]).round().min(255.0) as u32;
                cv.over(x + i, y + j, f(s[1]) << 16 | f(s[2]) << 8 | f(s[3]), s[0] / 255.0);
            }
        }
        return;
    }
    let bg = mix(p.bg, 0xFFFFFF, 0.14 * hot);
    let (lit, low, dark) = (mix(bg, 0xFFFFFF, 0.38), mix(bg, 0x05030C, 0.28), mix(bg, 0x05030C, 0.48));
    cv.rect(x + c, y + TILE * c, (TILE - 2) * c, c, 0x000000, 0.45);
    for j in 0..TILE {
        let inset = if j == 0 || j == TILE - 1 { 1 } else { 0 };
        let col = match j { 0 => lit, 18 => low, 19 => dark, _ => bg };
        cv.rect(x + inset * c, y + j * c, (TILE - 2 * inset) * c, c, col, 1.0);
    }
    cv.rect(x, y + c, c, c, lit, 1.0);
    cv.rect(x + (TILE - 1) * c, y + c, c, c, lit, 1.0);
    for (i, &q) in p.cells.iter().enumerate() {
        if q != 0 { cv.rect(x + (2 + i as i32 % 16) * c, y + (1 + i as i32 / 16) * c, c, c, q & 0xFFFFFF, 1.0) }
    }
}
