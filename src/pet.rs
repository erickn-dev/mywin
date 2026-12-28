//! Bichinho em pixel art que mora em cima da barra: passeia, senta, dorme, dança com a música e cansa com a bateria.
use crate::canvas::Canvas;
use windows_sys::Win32::Foundation::{HWND, RECT};

pub const NAMES: [&str; 4] = ["Nenhum", "Capivara", "Gato", "Fantasma"];
const CW: i32 = 24;
const CH: i32 = 24; // espaço acima da cabeça para pulo, notas e corações

// # contorno, o corpo, l claro, n focinho, e olho, p rosa; todos olhando para a direita
const CAPY: [&str; 11] = [
    "............###.......",
    "............#p#######.",
    "....########oooooooo##",
    "...#ooooooooooeoooonn#",
    "..#oooooooooooooooonn#",
    "..#ooooooooooooooolll#",
    "..#ooooooooooooooolll#",
    "..#ooooooooooo#######.",
    "..#oolllllloo#........",
    "...#ooooooooo#........",
    "....###..###..........",
];
const CAT: [&str; 11] = [
    ".........#.......#....",
    ".........##.....##....",
    "#........#o#####o#....",
    "#o#......#ooooooo#....",
    ".#o#.....#oeoooeo#....",
    ".#o#.#####poonoop#....",
    "..#oooooooolllll#.....",
    "..#ooooooooooo#.......",
    "..#ooollllllo#........",
    "...#ooooooooo#........",
    "....###..###..........",
];
const GHOST: [&str; 13] = [
    "......######..........",
    "....##oooooo##........",
    "...#oooooooooo#.......",
    "...#ooooeooeoo#.......",
    "...#ooooeooeoo#.......",
    "...#ooopoooopo#.......",
    "...#oooooooooo#.......",
    "..##oooooooooo##......",
    ".#oooooooooooooo#.....",
    "..##oooooooooo##......",
    "...#loollooloo#.......",
    "...#l##ll##ll##.......",
    "...##..##..##.........",
];
const HEART: [&str; 5] = [".#.#.", "#####", "#####", ".###.", "..#.."];
const NOTE: [&str; 6] = ["..##", "..#.", "..#.", "###.", "###.", ".#.."];
const ZED: [&str; 5] = ["####", "..#.", ".#..", "#...", "####"];

/// Cores: contorno, corpo, claro, focinho, olho, rosa.
fn ink(kind: u8) -> [u32; 6] { match kind { 2 => [0x3A2233, 0xF2A65A, 0xFFE3BC, 0xE86A7A, 0x3A2233, 0xF58FA0], 3 => [0x6A6FA8, 0xF4F5FF, 0xCDD2F5, 0x3A3560, 0x3A3560, 0xF7A8C4], _ => [0x4A2A1C, 0xB07445, 0xD9A06A, 0x3A2018, 0x24120C, 0xE08A78] } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Walk, Stand, Sit, Sleep, Dance }

pub struct World { pub rc: RECT, pub playing: bool, pub tired: bool, pub night: bool }
pub struct Pet { pub hwnd: HWND, kind: u8, x: f32, left: bool, act: Do, wait: f32, goal: f32, t: f32, jump: f32, love: f32, seed: u32, dpi: i32, fade: f32, pub shown: bool }

impl Pet {
    pub fn new(hwnd: HWND, kind: u8, dpi: u32, seed: u32) -> Self { Pet { hwnd, kind, x: -1.0, left: false, act: Do::Stand, wait: 1.0, goal: 0.0, t: 0.0, jump: 0.0, love: 0.0, seed: seed | 1, dpi: dpi as i32, fade: 0.0, shown: false } }
    fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed % 1000) as f32 / 1000.0 }
    pub fn poke(&mut self) { if self.jump <= 0.0 { self.jump = 1.0 } self.love = 1.6; if self.act == Do::Sleep { self.act = Do::Stand; self.wait = 4.0 } }
    /// Parado e dormindo gasta menos: devolve o intervalo até o próximo quadro, em ms.
    pub fn pace(&self) -> u32 { if self.jump > 0.0 || self.love > 0.0 || self.fade < 1.0 { 33 } else { match self.act { Do::Walk => 40, Do::Dance => 60, Do::Sleep => 400, _ => 200 } } }

    /// Decide e anda. As posições são em pixels de tela.
    fn think(&mut self, dt: f32, w: &World) {
        let size = (CW * self.unit()) as f32;
        let (l, r) = (w.rc.left as f32 + 4.0, (w.rc.right as f32 - size - 4.0).max(w.rc.left as f32 + 4.0));
        if self.x < 0.0 { self.x = l + (r - l) * self.rnd() }
        self.x = self.x.clamp(l, r); // a barra pode ter encolhido
        self.t += dt;
        self.fade = (self.fade + dt * 3.0).min(1.0);
        self.jump = (self.jump - dt * 2.0).max(0.0);
        self.love = (self.love - dt).max(0.0);
        self.wait -= dt;
        // o mundo muda o humor
        if w.playing && !w.tired && !matches!(self.act, Do::Dance | Do::Walk) { self.act = Do::Dance; self.wait = 8.0 + 6.0 * self.rnd() }
        if !w.playing && self.act == Do::Dance { self.act = Do::Stand; self.wait = 1.0 }
        if self.act == Do::Walk {
            let v = if w.tired { 10.0 } else { 26.0 } * self.dpi as f32 / 96.0 * dt;
            self.left = self.goal < self.x;
            if (self.goal - self.x).abs() <= v { self.x = self.goal; self.act = Do::Stand; self.wait = 1.0 + 3.0 * self.rnd() } else { self.x += if self.left { -v } else { v } }
        } else if self.wait <= 0.0 {
            let k = self.rnd();
            let nap = if w.night { 0.5 } else if w.tired { 0.4 } else { 0.12 };
            if k < nap { self.act = Do::Sleep; self.wait = 20.0 + 40.0 * self.rnd() }
            else if k < nap + 0.2 { self.act = Do::Sit; self.wait = 4.0 + 8.0 * self.rnd() }
            else { self.goal = (self.x + (self.rnd() - 0.5) * 420.0).clamp(l, r); self.act = Do::Walk; self.wait = 99.0 }
        }
    }
    fn unit(&self) -> i32 { (self.dpi * 3 / 2 / 96).max(1) * if self.dpi < 128 { 2 } else { 1 } }

    fn paint(&self) -> Canvas {
        let u = self.unit();
        let mut c = Canvas::new(CW * u, CH * u);
        let art: &[&str] = match self.kind { 2 => &CAT, 3 => &GHOST, _ => &CAPY };
        let pal = ink(self.kind);
        let down = matches!(self.act, Do::Sit | Do::Sleep);
        let beat = (self.t * 2.4).fract();
        // deslocamentos em pixels da arte
        let hop = (self.jump * std::f32::consts::PI).sin() * 7.0 + if self.act == Do::Dance { (beat * std::f32::consts::PI).sin() * 2.0 } else { 0.0 };
        let float = if self.kind == 3 { 1.5 + (self.t * 2.0).sin() * 1.2 } else { 0.0 };
        let sink = if down && self.kind != 3 { 1 } else { 0 };
        let y0 = CH - art.len() as i32 - (hop + float).round() as i32 + sink;
        let shut = self.act == Do::Sleep || (self.t % 3.7) < 0.16;
        let flip = if self.act == Do::Dance { ((self.t * 1.2) as i32) % 2 == 0 } else { self.left };
        let step = if self.act == Do::Walk { (self.t * 7.0) as i32 % 2 } else { -1 };
        let last = art.len() as i32 - 1;
        for (j, row) in art.iter().enumerate() { for (i, p) in row.bytes().enumerate() {
            let q = match p { b'#' => 0, b'o' => 1, b'l' => 2, b'n' => 3, b'e' => 4, b'p' => 5, _ => continue };
            let (mut i, j) = (i as i32, j as i32);
            if self.kind != 3 && j == last {
                if down { continue }
                // as patinhas alternam
                if step >= 0 { i += if (i < 9) == (step == 0) { 1 } else { -1 } }
            }
            let col = if q == 4 && shut { pal[0] } else { pal[q] };
            let x = if flip { CW - 2 - i } else { i + 1 };
            // olho fechado vira um risquinho
            if q == 4 && shut { c.rect(x * u, (y0 + j) * u + u / 2, u, (u / 2).max(1), col, 1.0); c.rect(x * u, (y0 + j) * u, u, u / 2, pal[1], 1.0); continue }
            c.rect(x * u, (y0 + j) * u, u, u, col, 1.0);
        } }
        // pés de quem está em pé e parado ficam no chão; o resto sobe junto
        let head = if flip { 3 } else { CW - 8 };
        let mut stamp = |a: &[&str], x: i32, y: i32, col: u32, al: f32| for (j, r) in a.iter().enumerate() { for (i, p) in r.bytes().enumerate() { if p == b'#' { c.rect((x + i as i32) * u, (y + j as i32) * u, u, u, col, al) } } };
        if self.love > 0.0 { stamp(&HEART, head, (y0 - 6 - ((1.6 - self.love) * 2.0) as i32).max(0), 0xFF5A7A, self.love.min(1.0)) }
        else if self.act == Do::Sleep { let k = (self.t * 0.5).fract(); stamp(&ZED, head + (k * 2.0) as i32, (y0 - 5 - (k * 4.0) as i32).max(0), 0xFFFFFF, 1.0 - k) }
        else if self.act == Do::Dance { let k = (self.t * 0.6).fract(); stamp(&NOTE, head + 1, (y0 - 6 - (k * 3.0) as i32).max(0), 0xFFD84A, 1.0 - k) }
        c
    }
    pub fn step(&mut self, dt: f32, w: &World) {
        self.think(dt, w);
        let c = self.paint();
        // pisa um pixel para dentro da barra, para não parecer que flutua
        c.present(self.hwnd, self.x.round() as i32, w.rc.top - c.h + self.unit() / 2, self.fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fica_na_barra() {
        let rc = RECT { left: 500, top: 700, right: 800, bottom: 760 };
        let mut p = Pet::new(std::ptr::null_mut(), 1, 96, 7);
        let mut acts = vec![];
        for i in 0..20000 { p.think(0.1, &World { rc, playing: i > 15000, tired: false, night: false }); assert!(p.x >= 500.0 && p.x <= 800.0); if !acts.contains(&p.act) { acts.push(p.act) } }
        assert_eq!(acts.len(), 5, "{acts:?}");
    }
    /// cargo test amostra_bichos -- --ignored
    #[test]
    #[ignore]
    fn amostra_bichos() {
        let mut all = Canvas::new(6 * 124, 3 * 124);
        all.px.fill(0xFF2A1238);
        for kind in 1..=3u8 { for (n, act) in [Do::Stand, Do::Walk, Do::Walk, Do::Sit, Do::Sleep, Do::Dance].into_iter().enumerate() {
            let mut p = Pet::new(std::ptr::null_mut(), kind, 192, 3);
            (p.act, p.t, p.left) = (act, 0.3 + n as f32 * 0.15, n == 2);
            if n == 3 { p.love = 1.2 }
            let c = p.paint();
            for j in 0..c.h { for i in 0..c.w { let q = c.px[(j * c.w + i) as usize]; if q >> 24 > 0 { all.over(n as i32 * 124 + 14 + i, (kind as i32 - 1) * 124 + 24 + j, q & 0xFFFFFF, (q >> 24) as f32 / 255.0) } } }
        } }
        crate::canvas::dump(&all, "mywin-bichos");
    }
}
