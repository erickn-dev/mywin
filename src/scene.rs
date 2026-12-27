//! Cenas animadas em pixel art, geradas por código. A parte estática é desenhada uma vez;
//! a cada quadro só se copia o fundo e se desenha o que se move.
use crate::font;
mod extra;

#[derive(Clone)]
pub struct Img { pub w: i32, pub h: i32, pub px: Vec<u32> }

const OPAQUE: u32 = 0xFF00_0000;

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let ch = |s: u32| (((a >> s & 255) * (256 - t) + (b >> s & 255) * t) >> 8) << s;
    OPAQUE | ch(16) | ch(8) | ch(0)
}

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
fn dith(x: i32, y: i32) -> f32 { (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0 }

/// Degradê com poucos tons e pontilhado, para manter a cara de pixel art.
fn ramp(stops: &[u32], t: f32, x: i32, y: i32) -> u32 {
    let n = (stops.len() - 1) as f32;
    let f = t.clamp(0.0, 1.0) * n;
    let q = ((f * 4.0 + dith(x, y)).floor() / 4.0).min(n);
    let i = (q as usize).min(stops.len() - 2);
    mix(stops[i], stops[i + 1], q - i as f32)
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}
fn hf(x: i32, y: i32) -> f32 { (hash(x, y) & 0xFFFF) as f32 / 65535.0 }
fn noise(x: f32, seed: i32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let f = f * f * (3.0 - 2.0 * f);
    hf(i as i32, seed) * (1.0 - f) + hf(i as i32 + 1, seed) * f
}
fn fbm(x: f32, seed: i32) -> f32 {
    noise(x, seed) * 0.55 + noise(x * 2.1, seed + 1) * 0.28 + noise(x * 4.3, seed + 2) * 0.17
}

impl Img {
    pub fn new(w: i32, h: i32) -> Self { Img { w, h, px: vec![0; (w * h) as usize] } }
    fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { self.px[(y * self.w + x) as usize] = c | OPAQUE }
    }
    fn blend(&mut self, x: i32, y: i32, c: u32, a: f32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let p = &mut self.px[(y * self.w + x) as usize];
            *p = mix(*p, c, a);
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y..y + h { for xx in x..x + w { self.set(xx, yy, c) } }
    }
    fn disc(&mut self, cx: f32, cy: f32, r: f32, c: u32) {
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if dx * dx + dy * dy <= r * r { self.set(x, y, c) }
            }
        }
    }
    fn glow(&mut self, cx: f32, cy: f32, r: f32, c: u32, power: f32) {
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let k = 1.0 - (dx * dx + dy * dy).sqrt() / r;
                if k > 0.0 {
                    let q = (k * k * 8.0 + dith(x, y)).floor() / 8.0;
                    self.blend(x, y, c, q * power);
                }
            }
        }
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0);
        for i in 0..=n as i32 {
            let k = i as f32 / n;
            self.set((x0 + (x1 - x0) * k).round() as i32, (y0 + (y1 - y0) * k).round() as i32, c);
        }
    }
    fn sprite(&mut self, s: &Img, x: i32, y: i32) {
        for sy in 0..s.h {
            for sx in 0..s.w {
                let c = s.px[(sy * s.w + sx) as usize];
                if c >> 24 != 0 { self.set(x + sx, y + sy, c) }
            }
        }
    }
    fn text(&mut self, s: &str, x: i32, y: i32, c: u32) { font::each_pixel(s, |a, b| self.set(x + a, y + b, c)) }
}

struct Cloud { img: Img, x: f32, y: i32, speed: f32 }
struct Dot { x: f32, y: f32, phase: f32, rate: f32, c: u32 }

pub struct Scene {
    kind: usize,
    pub w: i32,
    pub h: i32,
    bg: Img,
    fg: Img,
    clouds: Vec<Cloud>,
    dots: Vec<Dot>,
    lights: Vec<Dot>,
}

fn cloud(w: i32, h: i32, seed: i32, tones: [u32; 3]) -> Img {
    let mut im = Img::new(w, h);
    for x in 0..w {
        let e = (x as f32 / w as f32 * std::f32::consts::PI).sin().sqrt();
        let top = (fbm(x as f32 * 0.11, seed) * 1.25 * e * h as f32) as i32;
        for d in 0..top.min(h) {
            let y = h - top.min(h) + d;
            let k = d as f32 / h as f32 + dith(x, y) * 0.25;
            im.set(x, y, tones[if k < 0.28 { 0 } else if k < 0.62 { 1 } else { 2 }]);
        }
    }
    im
}

impl Scene {
    pub fn new(kind: usize, w: i32, h: i32) -> Self {
        let mut s = Scene {
            kind, w, h, bg: Img::new(w, h), fg: Img::new(w, h),
            clouds: vec![], dots: vec![], lights: vec![],
        };
        match kind { 0 => s.build_sertao(), 1 => s.build_maresia(), 2 => s.build_garoa(), 3 => s.build_vagalumes(), 4 => s.build_aurora(), 5 => s.build_orbita(), 6 => s.build_ipe(), 7 => s.build_recife(), _ => s.build_arraia() }
        s
    }

    pub fn render(&self, t: f32, out: &mut Img) {
        out.px.copy_from_slice(&self.bg.px);
        match self.kind {
            0 => self.sertao(t, out),
            1 => self.maresia(t, out),
            2 => self.garoa(t, out),
            3 => self.vagalumes(t, out),
            4 => self.aurora(t, out),
            5 => self.orbita(t, out),
            6 => self.ipe(t, out),
            7 => self.recife(t, out),
            _ => self.arraia(t, out),
        }
    }

    fn put_fg(&self, out: &mut Img) {
        for (o, f) in out.px.iter_mut().zip(&self.fg.px) { if f >> 24 != 0 { *o = *f } }
    }
    fn stars(&mut self, n: i32, max_y: f32, seed: i32) {
        for i in 0..n {
            let c = [0xFFFFFF, 0xBFD8FF, 0xFFE9C4][(hash(i, seed) % 3) as usize];
            let y = hf(i, seed + 2);
            self.dots.push(Dot { x: hf(i, seed + 1) * self.w as f32, y: y * y.sqrt() * max_y, phase: hf(i, seed + 3) * 6.28, rate: 0.4 + hf(i, seed + 4) * 1.6, c });
        }
    }
    fn draw_stars(&self, t: f32, out: &mut Img) {
        for d in &self.dots {
            let a = 0.55 + 0.45 * (d.phase + t * d.rate).sin();
            let (x, y) = (d.x as i32, d.y as i32);
            out.blend(x, y, d.c, a);
            if d.rate > 1.85 && a > 0.75 {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { out.blend(x + dx, y + dy, d.c, (a - 0.6) * 0.8) }
            }
        }
    }
    fn draw_clouds(&self, t: f32, out: &mut Img) {
        for c in &self.clouds {
            let span = (self.w + c.img.w) as f32;
            out.sprite(&c.img, ((c.x + t * c.speed) % span) as i32 - c.img.w, c.y);
        }
    }

    // ---------------------------------------------------------------- Sertão
    fn build_sertao(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = (hf_ * 0.70) as i32;
        let sky = [0x241546, 0x4A2466, 0x8C3570, 0xD6525C, 0xF58A45, 0xFCC25C, 0xFDE08A];
        for y in 0..h { for x in 0..w { self.bg.set(x, y, ramp(&sky, y as f32 / hy as f32, x, y)) } }
        let (sx, sy, r) = (wf * 0.60, hy as f32 - hf_ * 0.265, hf_ * 0.105);
        self.bg.glow(sx, sy, r * 3.6, 0xFFE39A, 0.75);
        self.bg.disc(sx, sy, r, 0xFFEFB5);
        self.bg.disc(sx, sy, r - 2.0, 0xFFF9DC);
        // chapadas em três distâncias
        let layers = [
            (0.17, 11, 0xC4586A_u32, 0xE0785F_u32, 0.0060_f32),
            (0.115, 23, 0x8A3A62, 0xB9505E, 0.0085),
            (0.06, 37, 0x552650, 0x7D3553, 0.013),
        ];
        for (amp, seed, base, lit, freq) in layers {
            let mut prev = 0;
            for x in 0..w {
                let n = fbm(x as f32 * freq * 456.0 / wf * 3.0, seed);
                let plateau = ((n - 0.38) * 5.0).clamp(0.0, 1.0); // topo achatado, encosta íngreme
                let step = ((n - 0.62) * 9.0).clamp(0.0, 1.0) * 0.35;
                let top = hy - ((0.12 + plateau * 0.75 + step) * amp * hf_) as i32 - (hash(x / 3, seed) % 2) as i32;
                for y in top..hy {
                    let d = y - top;
                    let band = hash(y / 2, seed + 5) % 4 == 0;
                    let gully = hf(x / 2, seed + 9) > 0.72 && d > 3;
                    let mut c = if d < 2 { lit } else if band { mix(base, lit, 0.35) } else { base };
                    if gully { c = mix(c, 0x2A1238, 0.25) }
                    if top < prev && d < 9 { c = mix(c, lit, 0.6) }
                    let haze = (y as f32 - (hy as f32 - hf_ * 0.07)) / (hf_ * 0.07);
                    if haze > dith(x, y) * 1.6 { c = mix(c, 0xF08A55, 0.28) }
                    self.fg.set(x, y, c);
                }
                prev = top;
            }
        }
        // chão
        let ground = [0xC2643F, 0x95453F, 0x66304A, 0x3C1D40, 0x23122F];
        for y in hy..h {
            let k = (y - hy) as f32 / (h - hy) as f32;
            for x in 0..w {
                let wob = fbm(x as f32 * 0.03 + y as f32 * 0.21, 51) * 0.16 - 0.08;
                let mut c = ramp(&ground, k + wob, x, y);
                let near = ((x as f32 - sx) / wf).abs();
                if near < 0.16 && hash(x / 4, y) % 5 == 0 && k < 0.45 { c = mix(c, 0xFFC46B, 0.4) }
                self.fg.set(x, y, c);
            }
        }
        for i in 0..90 {
            let y = hy + 3 + (hf(i, 61) * (h - hy) as f32 * 0.8) as i32;
            let x = (hf(i, 62) * wf) as i32;
            let s = 1 + (y - hy) * 4 / (h - hy);
            for k in -s..=s { self.fg.line(x as f32, y as f32, (x + k) as f32, (y - s - 1 + k.abs() / 2) as f32, 0x4A2440) }
        }
        // estradinha
        for y in hy + 2..h {
            let k = (y - hy) as f32 / (h - hy) as f32;
            let cx = wf * 0.30 + (k * 3.4).sin() * wf * 0.055 + k * wf * 0.14;
            let half = 1.0 + k * k * wf * 0.055;
            for x in (cx - half) as i32..(cx + half) as i32 { self.fg.set(x, y, ramp(&[0xE08A52, 0xB05A48, 0x6B3548], k, x, y)) }
        }
        // casinha
        let (cx, cy) = ((wf * 0.225) as i32, hy + (hf_ * 0.055) as i32);
        self.fg.rect(cx, cy - 14, 34, 14, 0xE8B48A);
        self.fg.rect(cx, cy - 14, 9, 14, 0xB9705F);
        self.fg.rect(cx, cy - 2, 34, 2, 0x4F7C9A);
        for i in 0..8 { self.fg.rect(cx - 3 + i, cy - 15 - i, 40 - i * 2, 1, if i % 2 == 0 { 0x9C3F3A } else { 0x7A2D38 }) }
        self.fg.rect(cx + 13, cy - 10, 6, 10, 0x35557A);
        self.fg.rect(cx + 23, cy - 10, 6, 5, 0xFFE08A);
        self.fg.rect(cx + 3, cy - 10, 4, 5, 0xFFC861);
        // primeiro plano com mandacarus
        for x in 0..w {
            let top = h - (hf_ * (0.045 + fbm(x as f32 * 0.02, 71) * 0.075)) as i32;
            for y in top..h { self.fg.set(x, y, if y == top { 0x5A2A48 } else { 0x170C22 }) }
        }
        let u = hf_ / 256.0;
        self.cactus((wf * 0.875) as i32, h - (6.0 * u) as i32, (112.0 * u) as i32, (8.0 * u) as i32);
        self.cactus((wf * 0.075) as i32, h - (6.0 * u) as i32, (74.0 * u) as i32, (6.0 * u) as i32);
        self.cactus((wf * 0.70) as i32, hy + (22.0 * u) as i32, (27.0 * u) as i32, 3);
        self.cactus((wf * 0.47) as i32, hy + (12.0 * u) as i32, (17.0 * u) as i32, 2);
        for i in 0..5 {
            let cw = 60 + (hash(i, 81) % 80) as i32;
            self.clouds.push(Cloud {
                img: cloud(cw, 9 + (hash(i, 82) % 9) as i32, 83 + i * 7, [0xF9A25C, 0xC9566A, 0x8A3A70]),
                x: hf(i, 84) * (w + cw) as f32, y: (hf_ * (0.08 + 0.075 * i as f32)) as i32, speed: 0.7 + 0.35 * i as f32,
            });
        }
        self.stars(45, hf_ * 0.26, 91);
    }

    fn cactus(&mut self, x: i32, base: i32, ht: i32, th: i32) {
        let th = th.max(2);
        let body = |im: &mut Img, x: i32, top: i32, bot: i32| {
            for y in top..bot {
                for i in 0..th {
                    if y == top && th > 2 && (i == 0 || i == th - 1) { continue }
                    let c = if i == 0 { 0xE0704A } else if i == 1 && th > 3 { 0x7A3A4A } else if th > 4 && i % 3 == 0 { 0x2F2240 } else { 0x1E1630 };
                    im.set(x + i, y, c);
                }
                if th > 4 && y % 5 == 0 { im.set(x - 1, y, 0xF09A5A); im.set(x + th, y, 0x3A2848) }
            }
        };
        body(&mut self.fg, x, base - ht, base);
        for (dir, from, len, reach) in [(-1, 0.42, 0.34, 2.3), (1, 0.52, 0.36, 2.1), (-1, 0.66, 0.16, 3.9), (1, 0.30, 0.22, 3.7)] {
            if th < 4 && reach > 3.0 { continue }
            let y = base - (ht as f32 * from) as i32;
            let ax = x + (dir as f32 * th as f32 * reach) as i32;
            let (a, b) = (ax.min(x), ax.max(x) + th);
            for yy in y..y + th.max(3) - 1 { for xx in a..b { self.fg.set(xx, yy, if yy == y { 0x7A3A4A } else { 0x1E1630 }) } }
            body(&mut self.fg, ax, y - (ht as f32 * len) as i32, y + th.max(3) - 1);
        }
    }

    fn sertao(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        self.draw_stars(t, out);
        self.draw_clouds(t, out);
        for i in 0..6 {
            let x = (hf(i, 7) * 60.0 + i as f32 * 11.0 + t * 7.0) % (wf + 160.0) - 80.0;
            let y = hf_ * 0.34 + hf(i, 8) * 26.0 + (t * 0.5 + i as f32).sin() * 3.0;
            let up = (t * 5.0 + i as f32 * 1.7).sin();
            let wing = if up > 0.3 { -2.0 } else if up < -0.3 { 1.0 } else { 0.0 };
            out.line(x - 3.0, y + wing, x, y, 0x2A1238);
            out.line(x, y, x + 3.0, y + wing, 0x2A1238);
        }
        self.put_fg(out);
        // catavento ao lado da casa
        let hy = hf_ * 0.70;
        let (bx, by) = (wf * 0.225 + 48.0, hy + hf_ * 0.055);
        let top = by - 34.0;
        out.line(bx - 5.0, by, bx, top, 0x3A1C3A);
        out.line(bx + 5.0, by, bx, top, 0x3A1C3A);
        for k in [8.0, 16.0, 24.0] { let s = 5.0 * (34.0 - k) / 34.0; out.line(bx - s, by - k, bx + s, by - k, 0x3A1C3A) }
        for k in 0..6 {
            let a = t * 1.5 + k as f32 * 1.0472;
            out.line(bx, top, bx + a.cos() * 8.0, top + a.sin() * 8.0, if k % 2 == 0 { 0xF6D9A8 } else { 0xC98A6A });
        }
        out.set(bx as i32, top as i32, 0x2A1238);
        // fumaça e luz da janela
        let cx = wf * 0.225;
        for i in 0..9 {
            let k = (t * 0.16 + i as f32 / 9.0).fract();
            let x = cx + 5.0 + (k * 5.0 + i as f32).sin() * 2.0 + k * 12.0;
            out.glow(x, by - 24.0 - k * 34.0, 1.5 + k * 4.0, 0xF3C3A0, 0.55 * (1.0 - k));
        }
        out.glow(cx + 26.0, by - 8.0, 12.0, 0xFFD070, 0.35 + 0.06 * (t * 6.0).sin());
        // poeira no vento
        for i in 0..34 {
            let x = (hf(i, 21) * wf + t * (5.0 + hf(i, 22) * 11.0)) % wf;
            let y = hy + hf(i, 23) * hf_ * 0.28 + (t * 0.8 + i as f32).sin() * 4.0;
            out.blend(x as i32, y as i32, 0xFFD9A0, 0.30 + 0.35 * (t + i as f32 * 2.0).sin().abs());
        }
    }

    // --------------------------------------------------------------- Maresia
    fn build_maresia(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = (hf_ * 0.56) as i32;
        let sky = [0x060A22, 0x0B1740, 0x142F66, 0x245487, 0x3F86A0, 0x7CBDB4];
        for y in 0..h { for x in 0..w { self.bg.set(x, y, ramp(&sky, y as f32 / hy as f32, x, y)) } }
        // via láctea
        for i in 0..1500 {
            let k = hf(i, 5);
            let off = (hf(i, 6) + hf(i, 7) + hf(i, 8) - 1.5) * hf_ * 0.17;
            self.bg.blend((k * wf) as i32, (hf_ * (0.40 - k * 0.36) + off) as i32, 0xA9C6F2, 0.10 + hf(i, 9) * 0.28);
        }
        self.stars(130, hf_ * 0.50, 101);
        let (mx, my, r) = (wf * 0.30, hf_ * 0.215, hf_ * 0.068);
        self.dots.retain(|d| (d.x - mx).hypot(d.y - my) > r + 5.0);
        self.bg.glow(mx, my, r * 4.2, 0xBFE4EA, 0.50);
        self.bg.disc(mx, my, r, 0xE9F2DE);
        self.bg.disc(mx - 1.0, my - 1.0, r - 2.0, 0xFBFCEC);
        for (a, b, s) in [(-0.35, -0.2, 0.22), (0.3, 0.25, 0.28), (0.1, -0.5, 0.14), (-0.2, 0.5, 0.16), (0.5, -0.2, 0.10)] {
            self.bg.disc(mx + a * r, my + b * r, r * s, 0xD3DFCB);
        }
        // morros no horizonte
        for x in 0..w {
            let k = x as f32 / wf;
            let bump = |c: f32, wd: f32, ht: f32| (1.0 - ((k - c) / wd).powi(2)).max(0.0).sqrt() * ht;
            let far = (bump(0.62, 0.09, 0.07).max(bump(0.50, 0.12, 0.045)) + fbm(k * 26.0, 5) * 0.018).max(0.0);
            let near = bump(0.735, 0.034, 0.165).max(bump(0.665, 0.055, 0.075)).max(bump(0.81, 0.09, 0.06));
            for (ht, c, lit) in [(far * hf_, 0x2B5A80, 0x3F7893), (near * hf_ + if near > 0.0 { fbm(k * 60.0, 9) * 3.0 } else { 0.0 }, 0x12304F, 0x2A5A78)] {
                let top = hy - ht as i32;
                for y in top..hy {
                    let shade = y - top < 2 || (hf(x / 2, y / 3) > 0.86 && (y - top) < 14);
                    self.fg.set(x, y, if shade { lit } else { c });
                }
            }
        }
        let sea = [0x4C93A6, 0x256A8C, 0x154A73, 0x0D3059, 0x0A2145];
        for y in hy..h { for x in 0..w { self.fg.set(x, y, ramp(&sea, (y - hy) as f32 / (hf_ * 0.30), x, y)) } }
        for i in 0..3 {
            let cw = 80 + (hash(i, 111) % 70) as i32;
            self.clouds.push(Cloud {
                img: cloud(cw, 8 + i * 3, 113 + i * 5, [0x7FB3C0, 0x3D7391, 0x24507A]),
                x: hf(i, 114) * (w + cw) as f32, y: (hf_ * (0.33 + 0.055 * i as f32)) as i32, speed: 0.6 + 0.3 * i as f32,
            });
        }
    }

    fn maresia(&self, t: f32, out: &mut Img) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = (hf_ * 0.56) as i32;
        self.draw_stars(t, out);
        // estrela cadente de vez em quando
        let k = (t / 17.0).fract() * 17.0;
        if k < 0.7 {
            let s = (t / 17.0) as i32;
            let (x, y) = (wf * (0.35 + hf(s, 3) * 0.5) - k * 90.0, hf_ * 0.06 + k * 45.0);
            for i in 0..16 { out.blend((x + i as f32 * 1.6) as i32, (y - i as f32 * 0.8) as i32, 0xFFFFFF, 0.9 - i as f32 * 0.055) }
        }
        self.draw_clouds(t, out);
        self.put_fg(out);
        let shore = |x: i32| {
            let k = x as f32;
            hf_ * 0.855 + (k * 0.013 + 1.0).sin() * hf_ * 0.022 + (k * 0.041 + t * 0.35).sin() * 1.6 + (t * 0.55).sin() * hf_ * 0.012
        };
        // ondas e reflexo da lua
        let step = (t * 4.0) as i32;
        for y in hy + 1..(hf_ * 0.90) as i32 {
            let d = (y - hy) as f32 / (hf_ * 0.32);
            let cell = 3 + (d * 13.0) as i32;
            let drift = (t * (2.0 + d * 7.0) + (y * 37 % 101) as f32) as i32;
            for x in 0..w {
                let c = (x + drift).div_euclid(cell);
                let v = hash(c, y * 7 + step / 3);
                if y % 2 == 0 && v % 11 == 0 { out.blend(x, y, 0x6FB6C0, 0.28 + 0.18 * d) }
                let half = wf * (0.018 + d * 0.075);
                let off = (x as f32 - wf * 0.30).abs() / half;
                if off < 1.6 && (hash(c, y * 3 + step) % 100) as f32 > off * 62.0 { out.blend(x, y, 0xF3F7DC, 0.85 - off * 0.35) }
            }
        }
        // jangada
        let jx = (t * 1.6 + wf * 0.44) % (wf + 60.0) - 30.0;
        let jy = hf_ * 0.655 + (t * 1.1).sin() * 1.4;
        for i in 0..24 {
            let len = ((24 - i) as f32 * 0.62) as i32;
            for x in 0..=len { out.set(jx as i32 + x - 2, jy as i32 - 3 - i, if x < 2 { 0xFFF4D6 } else if x > len - 2 { 0xB98D86 } else { 0xEBCFAE }) }
        }
        out.line(jx - 3.0, jy, jx - 3.0, jy - 29.0, 0x3A2A3E);
        out.rect(jx as i32 - 12, jy as i32 - 1, 26, 2, 0x7A4A48);
        out.rect(jx as i32 - 10, jy as i32 + 1, 22, 1, 0x2A2038);
        for i in 0..9 {
            let x = jx as i32 - 6 + (hash(i, step / 2) % 13) as i32;
            out.blend(x, jy as i32 + 3 + i, 0xEBCFAE, 0.45 - i as f32 * 0.04);
        }
        // areia e espuma
        let sand = [0x8C8296, 0x6B6286, 0x4A446E, 0x2D2A50];
        for x in 0..w {
            let s = shore(x) as i32;
            for y in s..h {
                let d = y - s;
                let c = if d < 2 { 0xEAF6F0 } else if d < 4 && hash(x / 2, step / 2) % 3 != 0 { 0xA8CFD2 } else if d < 11 { 0x4F5A80 }
                    else { let g = ramp(&sand, (d - 11) as f32 / (hf_ * 0.13), x, y); if hash(x, y) % 37 == 0 { mix(g, 0xD8CCD0, 0.4) } else { g } };
                out.set(x, y, c);
            }
            let s2 = s - 7 - ((x as f32 * 0.03 - t * 0.7).sin() * 2.0) as i32;
            if hash(x / 5, step / 4) % 5 > 1 { out.blend(x, s2, 0xD5EEEC, 0.7) }
        }
        self.palm(out, t, wf * 0.93, h as f32 + 4.0, wf * 0.835, hf_ * 0.30, hf_ / 256.0, 0.0);
        self.palm(out, t, wf * 0.985, h as f32 + 4.0, wf * 0.965, hf_ * 0.47, hf_ / 256.0 * 0.75, 2.0);
    }

    fn palm(&self, out: &mut Img, t: f32, bx: f32, by: f32, tx: f32, ty: f32, u: f32, ph: f32) {
        let sway = (t * 0.7 + ph).sin() * 2.6 * u;
        let (dark, rim) = (0x0A1228, 0x3E7C94);
        let n = (by - ty) as i32;
        for i in 0..=n {
            let k = i as f32 / n as f32;
            let x = bx + (tx + sway - bx) * k.powf(0.62);
            let half = (3.6 - 1.7 * k) * u;
            for xx in (x - half) as i32..=(x + half) as i32 { out.set(xx, by as i32 - i, dark) }
            out.set((x - half) as i32, by as i32 - i, if i % 5 < 3 { rim } else { 0x1D3E5C });
        }
        let (cx, cy) = (tx + sway, ty);
        for f in 0..11 {
            let a = -3.55 + f as f32 * 0.40;
            let len = (50.0 + hf(f, 131) * 16.0) * u;
            let bob = (t * 1.1 + f as f32 * 0.9 + ph).sin() * 2.5 * u;
            let (mut px, mut py) = (cx, cy);
            for i in 1..=24 {
                let k = i as f32 / 24.0;
                let x = cx + a.cos() * len * k + sway * k;
                let y = cy + a.sin() * len * k * 0.62 + k * k * len * 0.62 + bob * k * k;
                let leaf = (k * 3.14).sin().max(0.12) * 13.0 * u;
                out.line(x, y, x - a.cos() * leaf * 0.45 + 1.0, y + leaf, dark);
                out.line(x + 1.0, y, x + a.cos() * leaf * 0.35, y + leaf * 0.85, dark);
                out.line(px, py, x, y, if k < 0.8 { rim } else { 0x1D3E5C });
                px = x; py = y;
            }
        }
        for (a, b) in [(-3.0, 2.0), (2.0, 3.0), (0.0, 5.0)] { out.disc(cx + a * u, cy + b * u, 2.6 * u, 0x2A1E30) }
    }

    // ----------------------------------------------------------------- Garoa
    fn build_garoa(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = (hf_ * 0.80) as i32;
        let sky = [0x100D24, 0x1E1738, 0x37264F, 0x5E3868, 0x8E4F74, 0xB8687A];
        for y in 0..h {
            for x in 0..w {
                let n = fbm(x as f32 * 0.012 + y as f32 * 0.03, 201) * 0.22 - 0.11;
                self.bg.set(x, y, ramp(&sky, y as f32 / hy as f32 + n, x, y));
            }
        }
        let layers = [(0.50_f32, 0x4B315F_u32, 0x5F3D70_u32, 20, 0.16_f32), (0.40, 0x2D2148, 0x44305F, 27, 0.30), (0.29, 0x17122C, 0x2C2347, 38, 0.36)];
        for (li, (tall, base, edge, bw, lit)) in layers.into_iter().enumerate() {
            let li = li as i32;
            let mut x = -((hash(li, 211) % 20) as i32);
            let mut i = 0;
            while x < w {
                let s = 300 + li * 100;
                let ww = bw + (hash(i, s) % (bw as u32)) as i32;
                let ht = (hf_ * tall * (0.55 + hf(i, s + 1) * 0.85)) as i32;
                let top = hy - ht;
                self.bg.rect(x, top, ww, ht, base);
                self.bg.rect(x, top, 1, ht, edge);
                self.bg.rect(x, top, ww, 1, edge);
                match hash(i, s + 2) % 5 {
                    0 => { self.bg.rect(x + ww / 4, top - 6, ww / 2, 6, base); self.bg.rect(x + ww / 4, top - 6, ww / 2, 1, edge) }
                    1 => {
                        self.bg.rect(x + ww / 2, top - 22, 1, 22, base);
                        self.bg.rect(x + ww / 2 - 2, top - 12, 5, 1, base);
                        self.lights.push(Dot { x: (x + ww / 2) as f32, y: (top - 23) as f32, phase: i as f32, rate: 0.0, c: 0xFF4A5A });
                    }
                    2 if li > 0 => { // caixa d'água
                        self.bg.rect(x + 4, top - 9, 9, 7, edge);
                        self.bg.rect(x + 5, top - 2, 1, 2, base);
                        self.bg.rect(x + 11, top - 2, 1, 2, base);
                    }
                    _ => {}
                }
                let (sx, sy, cw, ch) = [(3, 4, 1, 2), (5, 6, 2, 3), (7, 9, 3, 4)][li as usize];
                let mut fy = top + 4;
                while fy + ch < hy - 5 {
                    let mut fx = x + 3;
                    while fx + cw < x + ww - 1 {
                        let r = hf(fx * 3 + li, fy);
                        let warm = [0xFFD27A, 0xFFB061, 0xFFE8B0, 0x86D8E0][(hash(fx, fy + 9) % 4) as usize];
                        let c = if r < lit { mix(base, warm, [0.45, 0.75, 0.95][li as usize]) } else { mix(base, 0x000010, 0.22) };
                        self.bg.rect(fx, fy, cw, ch, c);
                        if li > 0 && r < lit && hash(fy, fx) % 6 == 0 {
                            self.dots.push(Dot { x: fx as f32, y: fy as f32, phase: hf(fx, fy) * 40.0, rate: (cw * 16 + ch) as f32, c: mix(base, 0x000010, 0.22) });
                        }
                        fx += sx;
                    }
                    fy += sy;
                }
                x += ww + (hash(i, s + 3) % 3) as i32 * if li == 2 { 9 } else { 2 };
                i += 1;
            }
            // neblina entre as camadas
            for y in hy - (hf_ * 0.26) as i32..hy {
                let k = 1.0 - (hy - y) as f32 / (hf_ * 0.26);
                for x in 0..w { if li < 2 { let q = (k * 6.0 + dith(x, y)).floor() / 6.0; self.bg.blend(x, y, 0xA05A78, q * 0.30) } }
            }
        }
        // vitrines
        for i in 0..14 {
            let x = (i as f32 / 14.0 * wf) as i32 + (hash(i, 221) % 12) as i32;
            if hash(i, 222) % 4 == 0 { continue }
            let c = [0xFFC56B, 0xFF7FA0, 0x7FE3E0, 0xFFE2A0][(hash(i, 223) % 4) as usize];
            self.bg.rect(x, hy - 13, 20, 13, 0x0E0A1E);
            self.bg.rect(x + 1, hy - 9, 12, 7, mix(c, 0x201830, 0.2));
            self.bg.rect(x + 15, hy - 9, 4, 9, mix(c, 0x201830, 0.55));
            for k in 0..20 { self.bg.rect(x + k, hy - 13, 1, 3, if k / 3 % 2 == 0 { c } else { 0xF4E8E0 }) }
        }
        self.bg.rect(0, hy, w, h - hy, 0x141026);
    }

    fn garoa(&self, t: f32, out: &mut Img) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = (hf_ * 0.80) as i32;
        for d in &self.dots {
            if ((t * 0.05 + d.phase).sin() * 43.0).sin() > 0.55 { let s = d.rate as i32; out.rect(d.x as i32, d.y as i32, s / 16, s % 16, d.c) }
        }
        for l in &self.lights {
            if (t * 0.8 + l.phase).fract() < 0.5 { out.glow(l.x, l.y, 5.0, l.c, 0.7); out.set(l.x as i32, l.y as i32, 0xFFB0A8) }
        }
        // letreiros de neon
        let sign = |out: &mut Img, s: &str, x: f32, y: f32, c: u32, vertical: bool, on: bool| {
            let (x, y) = ((x * wf) as i32, (y * hf_) as i32);
            let n = s.chars().count() as i32;
            let (sw, sh) = if vertical { (11, n * 10 + 3) } else { (n * 6 + 7, 15) };
            out.rect(x, y, sw, sh, 0x0C0918);
            let col = if on { c } else { mix(c, 0x0C0918, 0.75) };
            for i in 0..sw { out.set(x + i, y, col); out.set(x + i, y + sh - 1, col) }
            for i in 0..sh { out.set(x, y + i, col); out.set(x + sw - 1, y + i, col) }
            if vertical { for (i, ch) in s.chars().enumerate() { out.text(&ch.to_string(), x + 3, y + 3 + i as i32 * 10, col) } } else { out.text(s, x + 4, y + 5, col) }
            if on { out.glow((x + sw / 2) as f32, (y + sh / 2) as f32, 34.0, c, 0.30) }
        };
        let flick = |k: f32| { let f = (t * 0.13 + k).fract(); !(f < 0.012 || (0.022..0.034).contains(&f)) };
        sign(out, "HOTEL", 0.155, 0.40, 0xFF5C8A, true, flick(0.1));
        sign(out, "CAFÉ", 0.44, 0.60, 0xFFB347, false, flick(0.45));
        sign(out, "24H", 0.70, 0.52, 0x5FE8E0, false, flick(0.7));
        sign(out, "CINE", 0.875, 0.43, 0xB48CFF, true, flick(0.9));
        // carros
        for i in 0..3 {
            let right = i % 2 == 0;
            let k = (t * (0.045 + 0.012 * i as f32) + i as f32 * 0.37).fract() * (wf + 160.0) - 80.0;
            let x = (if right { k } else { wf - k }) as i32;
            let y = hy + 1 + i * 3;
            out.rect(x - 15, y - 6, 30, 6, 0x0A0818);
            out.rect(x - 9, y - 11, 17, 5, 0x0A0818);
            out.rect(x - 7, y - 10, 6, 4, 0x4A4470);
            out.rect(x + 1, y - 10, 5, 4, 0x4A4470);
            let d = if right { 1 } else { -1 };
            out.rect(x + d * 14 - 1, y - 5, 2, 2, 0xFFF3C4);
            out.rect(x - d * 14 - 1, y - 5, 2, 2, 0xFF3A4A);
            out.glow((x + d * 22) as f32, (y - 3) as f32, 15.0, 0xFFE9B0, 0.55);
            out.glow((x - d * 15) as f32, (y - 4) as f32, 7.0, 0xFF3A4A, 0.5);
        }
        // reflexo no asfalto molhado
        for y in hy + 8..h {
            let d = (y - hy - 8) as f32;
            let sy = (hy as f32 + 6.0 - d * 2.3) as i32;
            if sy < 0 { continue }
            let off = ((y as f32 * 0.9 + t * 2.6).sin() * (0.6 + d * 0.05)) as i32;
            let fade = 0.42 + d / (h - hy) as f32 * 0.30;
            for x in 0..w {
                let sx = (x + off + (hash(x / 6, y) % 3) as i32 - 1).clamp(0, w - 1);
                let c = out.px[(sy * w + sx) as usize];
                out.set(x, y, mix(c, 0x120E26, fade));
            }
        }
        out.rect(0, hy + 7, w, 1, 0x3A2E58);
        for i in 0..26 {
            let life = (t * 1.6 + hf(i, 233)).fract();
            let gen = (t * 1.6 + hf(i, 233)) as i32;
            let (x, y) = ((hf(i, gen) * wf) as i32, hy + 12 + (hf(i + 50, gen) * (h - hy - 14) as f32) as i32);
            let r = 1 + (life * 5.0) as i32;
            out.blend(x - r, y, 0xB8C4F0, 0.6 * (1.0 - life));
            out.blend(x + r, y, 0xB8C4F0, 0.6 * (1.0 - life));
            if r > 2 { for k in -r / 2..=r / 2 { out.blend(x + k, y + 1, 0xB8C4F0, 0.35 * (1.0 - life)) } }
        }
        // chuva fina em duas profundidades
        for i in 0..230 {
            let near = i % 3 == 0;
            let v = if near { 230.0 } else { 150.0 };
            let y = (hf(i, 241) * hf_ + t * v * (0.85 + hf(i, 242) * 0.3)) % (hf_ + 12.0) - 6.0;
            let x = (hf(i, 243) * (wf + 60.0) - y * 0.16 + 40.0) % (wf + 20.0);
            for k in 0..if near { 8 } else { 4 } { out.blend((x + k as f32 * 0.16) as i32, y as i32 - k, 0xB4C2F2, if near { 0.36 } else { 0.20 }) }
        }
    }

    // ------------------------------------------------------------ Vaga-lumes
    fn build_vagalumes(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let sky = [0x07202A, 0x0E3A40, 0x1C5A54, 0x3A8068, 0x74AC7C, 0x9CC48A];
        for y in 0..h { for x in 0..w { self.bg.set(x, y, ramp(&sky, y as f32 / (hf_ * 0.72), x, y)) } }
        self.bg.glow(wf * 0.52, hf_ * 0.46, hf_ * 0.52, 0xD6F0B0, 0.60);
        let layers = [(0x3F8268_u32, 0x5C9C78_u32, 30, 2.0_f32, 0.66_f32), (0x245C52, 0x3A7A64, 22, 4.0, 0.71), (0x123A3C, 0x205450, 14, 7.0, 0.78), (0x081E26, 0x123640, 7, 13.0, 0.88)];
        for (li, (c, lit, n, tw, gy)) in layers.into_iter().enumerate() {
            let li = li as i32;
            let s = 400 + li * 20;
            let u = hf_ / 256.0;
            for i in 0..n {
                let x0 = (i as f32 + 0.15 + hf(i, s) * 0.7) / n as f32 * wf;
                if li >= 2 && (x0 / wf - 0.52).abs() < 0.10 + 0.05 * li as f32 { continue } // clareira
                let half = tw * u * (0.6 + hf(i, s + 1) * 0.7) / 2.0;
                let lean = (hf(i, s + 2) - 0.5) * 18.0 * u;
                let bot = (gy * hf_ + 8.0) as i32;
                for y in 0..bot {
                    let k = y as f32 / bot as f32;
                    let flare = if k > 0.88 { (k - 0.88) * 8.0 * half } else { 0.0 };
                    let x = x0 + lean * (1.0 - k) + (y as f32 * 0.045 + i as f32).sin() * half * 0.25;
                    let (a, b) = ((x - half - flare) as i32, (x + half + flare) as i32);
                    let side = x0 < wf * 0.52;
                    for xx in a..=b {
                        let edge = if side { b - xx } else { xx - a };
                        let bark = li > 1 && hash(xx, y / 5 + i) % 6 == 0;
                        self.bg.set(xx, y, if edge < 1 + li / 2 { lit } else if bark { mix(c, 0x000008, 0.28) } else { c });
                    }
                }
                for b in 0..3 {
                    let by = hf_ * (0.22 + hf(i * 3 + b, s + 3) * 0.28);
                    let dir = if hash(i * 3 + b, s + 4) % 2 == 0 { 1.0 } else { -1.0 };
                    let len = (14.0 + 10.0 * li as f32) * u;
                    for q in 0..=li { self.bg.line(x0 + lean * 0.6, by + q as f32, x0 + dir * len, by - len * 0.55 + q as f32 * 0.4, c) }
                }
            }
            // copas
            for x in 0..w {
                let d = ((x as f32 / wf - 0.52).abs() * 1.7).min(1.0);
                let deep = hf_ * (0.36 - 0.07 * li as f32 + d * 0.10) * (0.55 + fbm(x as f32 * 0.045, s + 7) * 0.9);
                for y in 0..deep as i32 {
                    let e = (deep - y as f32) / (12.0 * u);
                    let clump = hf(x / 3 + (y / 3 % 2), y / 3 + s);
                    if e > clump * 1.5 { self.bg.set(x, y, if clump > 0.80 { lit } else { c }) }
                }
            }
            // chão e capim
            for x in 0..w {
                let top = (gy * hf_ - fbm(x as f32 * 0.02, s + 9) * 12.0 * u - hf(x, s + 10) * (2.0 + li as f32 * 2.2) * u) as i32;
                for y in top..h { self.bg.set(x, y, if y < top + 2 { lit } else if hash(x, y / 2) % 9 == 0 { mix(c, lit, 0.35) } else { c }) }
            }
            // bruma
            if li < 3 {
                let my = gy * hf_;
                for y in (my - 26.0 * u) as i32..(my + 5.0 * u) as i32 {
                    let k = 1.0 - ((y as f32 - my + 8.0 * u) / (18.0 * u)).abs();
                    for x in 0..w { let q = (k.max(0.0) * 5.0 + dith(x, y) - 0.3).floor() / 5.0; self.bg.blend(x, y, 0xB8DCA8, q * (0.42 - 0.10 * li as f32)) }
                }
            }
        }
        // riacho
        for y in (hf_ * 0.76) as i32..h {
            let k = (y as f32 / hf_ - 0.76) / 0.24;
            let (cx, half) = self.stream(k);
            for x in (cx - half) as i32..=(cx + half) as i32 {
                let e = 1.0 - (x as f32 - cx).abs() / half.max(1.0);
                self.bg.set(x, y, if e < 0.06 { 0x0A2A30 } else { ramp(&[0x9CCB98, 0x4C937E, 0x1E5A5C, 0x0E3540], k * 0.9 + (1.0 - e) * 0.25, x, y) });
            }
        }
        // pedras e cogumelos
        for i in 0..12 {
            let k = 0.15 + i as f32 / 13.0;
            let (cx, half) = self.stream(k);
            let y = hf_ * (0.76 + 0.24 * k);
            let x = if i % 2 == 0 { cx - half } else { cx + half };
            let r = 2.0 + k * 6.0;
            self.bg.disc(x, y, r, 0x17383E);
            self.bg.disc(x, y - r * 0.35, r * 0.65, 0x2F5F58);
        }
        for (x, y, s) in [(0.20, 0.93, 1.3), (0.235, 0.955, 0.9), (0.80, 0.94, 1.2), (0.765, 0.965, 0.8), (0.33, 0.90, 0.7)] {
            let (x, y, s) = (x * wf, y * hf_, s * hf_ / 256.0);
            self.bg.rect((x - s) as i32, (y - 8.0 * s) as i32, (3.0 * s) as i32, (10.0 * s) as i32, 0xCFE3C4);
            for i in 0..(6.0 * s) as i32 {
                let ww = ((i as f32 + 1.0) / (6.0 * s)).sqrt() * 8.0 * s;
                for xx in (x - ww) as i32..=(x + ww) as i32 { self.bg.set(xx, (y - 13.0 * s) as i32 + i, if hash(xx / 2, i / 2) % 5 == 0 { 0xF2F6D0 } else if i < 2 { 0xF09A6A } else { 0xC9574E }) }
            }
            self.lights.push(Dot { x, y: y - 9.0 * s, phase: x, rate: 0.0, c: 0xFFA070 });
        }
        for i in 0..46 {
            self.dots.push(Dot { x: hf(i, 451) * wf, y: hf_ * (0.36 + hf(i, 452) * 0.58), phase: hf(i, 453) * 40.0, rate: 0.5 + hf(i, 454) * 0.8, c: if i % 4 == 0 { 0xFFE27A } else { 0xE4FF7A } });
        }
    }

    fn stream(&self, k: f32) -> (f32, f32) {
        let wf = self.w as f32;
        (wf * (0.52 + (k * 4.2).sin() * 0.045 * (1.0 - k * 0.3)), wf * (0.010 + k * k * 0.15))
    }

    fn vagalumes(&self, t: f32, out: &mut Img) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        // brilhos correndo no riacho
        for y in (hf_ * 0.76) as i32..h {
            let k = (y as f32 / hf_ - 0.76) / 0.24;
            let (cx, half) = self.stream(k);
            let cell = 2 + (k * 9.0) as i32;
            let row = y - (t * (3.0 + k * 9.0)) as i32;
            for x in (cx - half + 2.0) as i32..(cx + half - 1.0) as i32 {
                if hash(x / cell, row) % 13 == 0 { out.blend(x, y, 0xD8F5C0, 0.50) }
            }
        }
        // bruma que se move
        for y in (hf_ * 0.60) as i32..(hf_ * 0.80) as i32 {
            let k = 1.0 - ((y as f32 / hf_ - 0.70) / 0.10).abs();
            let mut x = 0;
            while x < w {
                let n = noise(x as f32 * 0.016 + t * 0.10 + (y / 6) as f32 * 0.37, 461) * k;
                let a = (n * 6.0).floor() / 6.0 * 0.34;
                if a > 0.0 { for i in 0..2 { out.blend(x + i, y, 0xC4E6B4, a) } }
                x += 2;
            }
        }
        for l in &self.lights { out.glow(l.x, l.y, 17.0, l.c, 0.28 + 0.10 * (t * 0.9 + l.phase).sin()) }
        for d in &self.dots {
            let x = d.x + (t * 0.23 * d.rate + d.phase).sin() * 26.0 + (t * 0.61 + d.phase * 2.0).sin() * 7.0;
            let y = d.y + (t * 0.31 * d.rate + d.phase * 1.7).cos() * 15.0;
            let b = ((t * d.rate * 1.3 + d.phase).sin() * 1.6).clamp(0.0, 1.0);
            if b > 0.02 {
                out.glow(x, y, 9.0, d.c, 0.75 * b);
                out.blend(x as i32, y as i32, 0xFFFFE0, b);
                out.blend(x as i32 + 1, y as i32, d.c, b);
            }
        }
        // folhas caindo
        for i in 0..9 {
            let k = (t * 0.045 + hf(i, 471)).fract();
            let x = hf(i, 472) * wf + (t * 0.9 + i as f32).sin() * 13.0;
            out.rect(x as i32, (k * hf_) as i32, 2, 1, if i % 2 == 0 { 0x8CBF72 } else { 0xC9B45A });
        }
    }
}
