//! Mais cenas: Aurora, Órbita, Ipê, Recife e Arraiá.
use super::*;
use std::f32::consts::TAU;

impl Scene {
    fn sky(&mut self, stops: &[u32], to: f32) { for y in 0..self.h { for x in 0..self.w { self.bg.set(x, y, ramp(stops, y as f32 / to, x, y)) } } }

    // ---------------------------------------------------------------- Aurora
    pub(super) fn build_aurora(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = hf_ * 0.72;
        self.sky(&[0x040818, 0x081531, 0x0E2A4C, 0x1A4A66, 0x3B7C86], hy);
        self.stars(150, hf_ * 0.55, 301);
        // cordilheira nevada: pedra na sombra, neve do lado da luz
        for (low, seed, n, amp, rock, snow, dim) in [(0.0, 311, 7, 0.31, 0x27486A_u32, 0x7FA9C4_u32, 0x44698C_u32), (0.03, 331, 6, 0.20, 0x142F4E, 0xC3DDEA, 0x5F8AAA)] {
            for x in 0..w {
                let (mut t, mut c, mut p, mut ht) = (h as f32, 0.0, 0.0, 1.0);
                for i in 0..n {
                    let pc = (i as f32 + 0.5 + (hf(i, seed) - 0.5) * 0.8) / n as f32 * wf;
                    let ph = amp * hf_ * (0.50 + hf(i, seed + 1) * 0.50);
                    let py = hy + low * hf_ - ph;
                    let y = py + (x as f32 - pc).abs() * (0.72 + hf(i, seed + 2) * 0.38) + (fbm(x as f32 * 0.22, seed + 3) - 0.5) * 7.0;
                    if y < t { (t, c, p, ht) = (y, pc, py, ph) }
                }
                for y in t as i32..h {
                    let ridge = c + (noise(y as f32 * 0.13, seed + 5) - 0.5) * 13.0 + (y as f32 - p) * 0.16;
                    let lit = (x as f32) < ridge;
                    let line = p + ht * (0.34 + noise(x as f32 * 0.30, seed + 6) * 0.42);
                    self.fg.set(x, y, if (y as f32) < line { if lit { snow } else { dim } } else if lit { mix(rock, dim, 0.45) } else { rock });
                }
            }
        }
        // campo de neve
        for x in 0..w {
            let t = hy + hf_ * 0.055 + (x as f32 / wf * 7.0).sin() * hf_ * 0.012 + fbm(x as f32 * 0.02, 351) * hf_ * 0.03;
            for y in t as i32..h { self.fg.set(x, y, ramp(&[0xDDEFF4, 0xA9CBDD, 0x6F9CBC, 0x3E6A92], (y as f32 - t) / (hf_ * 0.24), x, y)) }
        }
        let u = hf_ / 256.0;
        for i in 0..46 {
            let k = hf(i, 361);
            let near = i as f32 / 46.0;
            let x = k * wf;
            // clareira no meio para a cabana
            if (x / wf - 0.40).abs() < 0.12 && near > 0.25 { continue }
            self.pine(x, hy + hf_ * (0.075 + near * 0.17), (15.0 + near * 44.0 + hf(i, 362) * 9.0) * u, near);
        }
        let (cx, cy) = ((wf * 0.36) as i32, (hy + hf_ * 0.125) as i32);
        self.fg.rect(cx, cy - 15, 40, 15, 0x5A3428);
        for i in 0..4 { self.fg.rect(cx, cy - 13 + i * 4, 40, 1, 0x3E2320) }
        for i in 0..11 { self.fg.rect(cx - 4 + i * 2, cy - 15 - i, 48 - i * 4, 1, if i < 2 { 0xB5D0E0 } else { 0xEFF8FB }) }
        self.fg.rect(cx + 29, cy - 29, 5, 9, 0x4A3038);
        self.fg.rect(cx + 28, cy - 30, 7, 2, 0xEFF8FB);
        self.fg.rect(cx + 7, cy - 11, 8, 7, 0xFFD678);
        self.fg.rect(cx + 10, cy - 11, 1, 7, 0x5A3428);
        self.fg.rect(cx + 24, cy - 12, 8, 12, 0x3A1F1E);
    }
    fn pine(&mut self, x: f32, base: f32, ht: f32, near: f32) {
        let (dark, body) = (mix(0x2B5673, 0x071A2C, near), mix(0x3E6F88, 0x123449, near));
        self.fg.rect(x as i32 - 1, base as i32 - 3, 2 + near as i32, 4, 0x1C1820);
        let n = (ht / 7.0).max(3.0) as i32;
        for y in 0..ht as i32 {
            let k = y as f32 / ht;
            let tier = (k * n as f32).fract();
            let half = ht * 0.27 * (k * 0.75 + 0.10) * (0.55 + 0.45 * tier) + 0.6;
            for i in -(half as i32)..=half as i32 {
                let c = if tier < 0.38 && (i as f32) < half * 0.45 && hash(x as i32 + i, y) % 4 != 0 { mix(0xE6F4F8, 0x9CC4D8, near * 0.5) } else if i > 0 { dark } else { body };
                self.fg.set(x as i32 + i, (base - ht) as i32 + y, c);
            }
        }
    }
    pub(super) fn aurora(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        self.draw_stars(t, out);
        for (n, base, tall, a, low, high) in [(0, 0.40, 0.30, 0.62, 0x4DF5B0_u32, 0x3B7BE0_u32), (1, 0.30, 0.22, 0.48, 0x7BF0D0, 0x9A5BE6)] {
            for x in 0..self.w {
                let k = x as f32 / wf;
                let q = n as f32 * 2.3;
                let y0 = (base + 0.07 * (k * 5.0 + t * 0.13 + q).sin() + 0.03 * (k * 13.0 - t * 0.21 + q).sin()) * hf_;
                let fold = 0.45 + 0.55 * (k * 34.0 + (k * 7.0 + t * 0.3).sin() * 3.0 + t * 0.5 + q).sin().abs();
                let on = noise(k * 5.0 + t * 0.05, 371 + n).powf(1.3);
                if fold * on * a < 0.09 { continue }
                let len = (tall * hf_ * (0.55 + 0.45 * fold)) as i32;
                for d in 0..len {
                    let v = d as f32 / len as f32;
                    let p = (1.0 - v) * (1.0 - v).sqrt() * (v * 9.0).min(1.0) * fold * on * a;
                    let y = y0 as i32 - d;
                    let p = (p * 9.0 + dith(x, y)) as i32 as f32 / 9.0;
                    if p > 0.0 { out.blend(x, y, mix(low, high, v * 1.2), p) }
                }
            }
        }
        self.put_fg(out);
        let (cx, cy) = (wf * 0.36, hf_ * 0.845);
        out.glow(cx + 11.0, cy - 7.0, 15.0, 0xFFC860, 0.42 + 0.05 * (t * 5.0).sin());
        for i in 0..8 {
            let k = (t * 0.11 + i as f32 / 8.0).fract();
            out.glow(cx + 31.0 + k * 15.0 + (k * 6.0 + i as f32).sin() * 2.0, cy - 32.0 - k * 36.0, 1.6 + k * 4.0, 0xC9DCE8, 0.5 * (1.0 - k));
        }
        for i in 0..110 {
            let z = 0.35 + hf(i, 381) * 0.65;
            let y = (hf(i, 382) * hf_ + t * 17.0 * z) % hf_;
            let x = (hf(i, 383) * wf + (t * 0.6 + i as f32).sin() * 7.0 * z + t * 5.0 * z) % wf;
            out.blend(x as i32, y as i32, 0xFFFFFF, 0.25 + z * 0.65);
            if z > 0.9 { out.blend(x as i32 + 1, y as i32, 0xFFFFFF, 0.5) }
        }
    }

    // ---------------------------------------------------------------- Órbita
    pub(super) fn build_orbita(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        self.sky(&[0x04030C, 0x0A0820, 0x140D36, 0x241348], hf_);
        // nebulosa em duas cores
        for y in 0..h { for x in 0..w {
            let (a, b) = (x as f32 / hf_, y as f32 / hf_);
            let n = fbm(a * 2.4 + b * 1.7, 401) * fbm(b * 3.0 - a * 0.9 + 9.0, 411) * 2.6;
            let band = (1.0 - ((b - 0.62 + a * 0.24) * 2.3).abs()).max(0.0);
            let q = ((n * band * 7.0 + dith(x, y)).floor() / 7.0).clamp(0.0, 0.8);
            if q > 0.0 { self.bg.blend(x, y, mix(0xC23A8C, 0x3E7BE8, fbm(a * 3.0 + b, 421)), q * 0.62) }
        } }
        self.stars(240, hf_ * 0.95, 431);
        // planeta com faixas e anel inclinado
        let (px, py, r) = (wf * 0.70, hf_ * 0.36, hf_ * 0.185);
        self.dots.retain(|d| (d.x - px).hypot(d.y - py) > r * 1.1);
        self.bg.glow(px, py, r * 1.9, 0xF2A36B, 0.32);
        let ring = |im: &mut Img, front: bool| for y in (py - r * 1.2) as i32..(py + r * 1.2) as i32 { for x in (px - r * 2.4) as i32..(px + r * 2.4) as i32 {
            let (dx, dy) = (x as f32 - px, y as f32 - py);
            let (a, b) = (dx * 0.956 - dy * 0.292, (dx * 0.292 + dy * 0.956) / 0.24);
            let q = a.hypot(b) / r;
            if (b > 0.0) != front || !(1.32..2.15).contains(&q) || (1.70..1.77).contains(&q) { continue }
            let c = ramp(&[0x8A5A78, 0xF0C79A, 0xB97F86, 0xFFE3B8, 0x7A4C74], (q - 1.32) / 0.83, x, y);
            im.blend(x, y, c, if hash((q * 60.0) as i32, 441) % 5 == 0 { 0.35 } else { 0.9 });
        } };
        ring(&mut self.bg, false);
        for y in (py - r) as i32..=(py + r) as i32 { for x in (px - r) as i32..=(px + r) as i32 {
            let (dx, dy) = ((x as f32 - px) / r, (y as f32 - py) / r);
            if dx * dx + dy * dy > 1.0 { continue }
            let lat = dy * 0.956 + dx * 0.292;
            let band = (lat * 9.0 + (dx * 5.0 + lat * 11.0).sin() * 0.35).sin() * 0.5 + 0.5;
            let base = ramp(&[0xE88A5A, 0xF9C98A, 0xC9606A, 0xF6E0B0], band, x, y);
            let z = (1.0 - dx * dx - dy * dy).sqrt();
            let sun = -dx * 0.62 - dy * 0.42 + z * 0.66;
            let s = ((sun * 5.0 + dith(x, y)).floor() / 5.0).clamp(0.0, 1.0);
            self.bg.set(x, y, mix(0x1B0F33, base, 0.12 + s * 0.95));
        } }
        ring(&mut self.bg, true);
        // superfície da lua
        for x in 0..w {
            let t = hf_ * 0.80 - (x as f32 / wf * 3.1).sin() * hf_ * 0.045 - fbm(x as f32 * 0.03, 451) * hf_ * 0.05;
            for y in t as i32..h { self.fg.set(x, y, if (y as f32) < t + 2.0 { 0xD9D3E8 } else { ramp(&[0xA39BBE, 0x776E99, 0x4C4570, 0x2A2547], (y as f32 - t) / (hf_ * 0.22), x, y) }) }
        }
        for i in 0..20 {
            let k = hf(i, 461);
            let (cx, cy, rx) = (hf(i, 462) * wf, hf_ * (0.845 + k * 0.14), 4.0 + k * 13.0);
            for y in -(rx * 0.32) as i32..=(rx * 0.32) as i32 { for x in -rx as i32..=rx as i32 {
                let q = (x as f32 / rx).hypot(y as f32 / (rx * 0.32));
                if q > 1.0 { continue }
                self.fg.set(cx as i32 + x, cy as i32 + y, if q > 0.78 { if y > 0 { 0xC4BCD8 } else { 0x5C547F } } else { 0x3D3660 });
            } }
        }
        // base com cúpulas
        let (bx, by) = ((wf * 0.20) as i32, (hf_ * 0.845) as i32);
        for (ox, rr) in [(0, 15.0_f32), (33, 10.0)] {
            for y in 0..=rr as i32 { for x in -rr as i32..=rr as i32 {
                if (x as f32).hypot(y as f32) > rr { continue }
                let edge = (x as f32).hypot(y as f32) > rr - 1.6;
                self.fg.set(bx + ox + x, by - y, if edge { 0xE8F2FA } else if x % 6 == 0 || y == (rr * 0.5) as i32 { 0x8FB4CC } else if y < 6 { 0x4F9A74 } else { 0x2F5F86 });
            } }
        }
        self.fg.rect(bx + 13, by - 4, 12, 4, 0xB9C6D8);
        self.fg.rect(bx - 24, by - 26, 1, 26, 0xB9C6D8);
        self.fg.rect(bx - 28, by - 27, 9, 2, 0xE8F2FA);
    }
    pub(super) fn orbita(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        self.draw_stars(t, out);
        // estrela cadente
        let n = (t / 6.5).floor();
        let k = (t / 6.5).fract() * 7.0;
        if k < 1.0 {
            let (sx, sy) = (hf(n as i32, 471) * wf * 0.6 + wf * 0.1, hf(n as i32, 472) * hf_ * 0.25);
            for i in 0..26 { let q = k * 95.0 - i as f32 * 1.4; if q > 0.0 { out.blend((sx + q) as i32, (sy + q * 0.45) as i32, 0xEAF4FF, (1.0 - i as f32 / 26.0) * (1.0 - k * 0.6)) } }
        }
        // luazinha dando a volta no planeta
        let (px, py, r) = (wf * 0.70, hf_ * 0.36, hf_ * 0.185);
        let a = t * 0.22;
        let (mx, my) = (px + a.cos() * r * 2.5, py + a.sin() * r * 0.55);
        if a.sin() > 0.0 || (mx - px).hypot(my - py) > r * 1.02 { out.disc(mx, my, hf_ * 0.017, 0x8E86A8); out.disc(mx - 1.0, my - 1.0, hf_ * 0.012, 0xDCD6EA) }
        // satélite
        let sx = (t * 9.0) % (wf + 60.0) - 30.0;
        let sy = hf_ * 0.16 + (sx * 0.012).sin() * 10.0;
        out.rect(sx as i32 - 2, sy as i32 - 1, 5, 4, 0xD9E2EC);
        for q in [-9, 4] { out.rect(sx as i32 + q, sy as i32 - 1, 6, 3, 0x3F78C8) }
        if (t * 1.4).fract() < 0.18 { out.glow(sx, sy, 6.0, 0xFF6A5A, 0.9) }
        self.put_fg(out);
        let (bx, by) = (wf * 0.20, hf_ * 0.845);
        out.glow(bx, by - 5.0, 21.0, 0x7FE0B0, 0.20 + 0.04 * (t * 2.0).sin());
        if (t * 0.8).fract() < 0.5 { out.glow(bx - 24.0, by - 28.0, 6.0, 0xFF5A5A, 0.85) }
        // astronauta flutuando preso por um cabo
        let (ax, ay) = (bx + 74.0 + (t * 0.35).sin() * 9.0, by - 42.0 + (t * 0.5).cos() * 6.0);
        for i in 0..=24 { let q = i as f32 / 24.0; out.blend((bx + 33.0 + (ax - bx - 33.0) * q) as i32, (by - 9.0 + (ay - by + 9.0) * q + (q * 3.14).sin() * 11.0) as i32, 0xD8D2E6, 0.7) }
        let (ix, iy) = (ax as i32, ay as i32);
        out.rect(ix - 4, iy, 8, 8, 0xE9EDF4);
        out.rect(ix - 6, iy + 1, 2, 6, 0xB4BCCB);
        out.disc(ax, ay - 3.0, 4.4, 0xF7F9FC);
        out.rect(ix - 1, iy - 5, 5, 4, 0xF2A24A);
        let sw = ((t * 1.1).sin() * 2.0) as i32;
        out.rect(ix + 4, iy + 1 - sw, 4, 2, 0xD3DAE6);
        out.rect(ix - 3, iy + 8, 2, 4, 0xD3DAE6);
        out.rect(ix + 1 + sw.signum(), iy + 8, 2, 4, 0xD3DAE6);
    }

    // ------------------------------------------------------------------- Ipê
    fn tree(&mut self, x: f32, base: f32, s: f32, tones: [u32; 4], seed: i32) {
        // tronco e galhos
        for y in 0..(s * 0.62) as i32 {
            let k = y as f32 / (s * 0.62);
            let cx = x + (k * 2.6).sin() * s * 0.045;
            let half = s * (0.050 - k * 0.026) + (1.0 - k).powi(7) * s * 0.05;
            for i in -(half as i32) - 1..=half as i32 { self.fg.set((cx + i as f32) as i32, base as i32 - y, if (i as f32) < -half * 0.2 { 0x8A5E44 } else { 0x4E3230 }) }
        }
        for (a, b) in [(-0.36, 0.72), (0.34, 0.74), (-0.16, 0.90), (0.18, 0.92)] {
            for o in 0..(s * 0.03).max(1.0) as i32 { self.fg.line(x + o as f32, base - s * 0.42, x + a * s + o as f32, base - s * b, 0x4E3230) }
        }
        // copa em tufos: sombra, corpo e luz
        for pass in 0..3 {
            for i in 0..46 {
                let (a, q) = (hf(i, seed) * TAU, hf(i, seed + 1).sqrt());
                let (cx, cy) = (x + a.cos() * q * s * 0.46, base - s * 0.83 + a.sin() * q * s * 0.25);
                let r = s * (0.060 + hf(i, seed + 2) * 0.055);
                let o = pass as f32 * r * 0.34;
                let rr = r * [1.0, 0.82, 0.46][pass];
                for yy in -rr as i32..=rr as i32 { for xx in -rr as i32..=rr as i32 {
                    let d = (xx as f32).hypot(yy as f32) / rr;
                    if d > 1.0 || (d > 0.68 && hash(xx + cx as i32, yy + cy as i32) % 3 == 0) { continue }
                    self.fg.set((cx - o * 0.7) as i32 + xx, (cy - o) as i32 + yy, if pass == 2 && hash(xx, yy + i) % 6 == 0 { tones[3] } else { tones[pass] });
                } }
            }
        }
    }
    pub(super) fn build_ipe(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = hf_ * 0.64;
        self.sky(&[0x2F7FC8, 0x5AA8DF, 0x93CDE9, 0xCFE6E4, 0xFBE9C2], hy);
        self.bg.glow(wf * 0.24, hf_ * 0.20, hf_ * 0.30, 0xFFF7D2, 0.55);
        self.bg.disc(wf * 0.24, hf_ * 0.20, hf_ * 0.05, 0xFFFBE6);
        for i in 0..6 {
            let cw = 64 + (hash(i, 501) % 90) as i32;
            self.clouds.push(Cloud { img: cloud(cw, 15 + (hash(i, 502) % 14) as i32, 503 + i * 9, [0xFFFFFF, 0xE8F2F8, 0xBCD6E8]), x: hf(i, 504) * (w + cw) as f32, y: (hf_ * (0.05 + 0.072 * i as f32)) as i32, speed: 1.0 + 0.5 * i as f32 });
        }
        for (low, amp, seed, c, lit) in [(0.0, 0.12, 511, 0x6FA9B4_u32, 0x8DC0BE_u32), (0.035, 0.09, 521, 0x4E9279, 0x74B48A), (0.09, 0.07, 531, 0x3B7E4C, 0x67A85A)] {
            for x in 0..w {
                let t = hy + low * hf_ - fbm(x as f32 / wf * 3.2, seed) * amp * hf_;
                for y in t as i32..h {
                    let d = y as f32 - t;
                    let tuft = hf(x / 2, y / 2 + seed) > 0.80 && d < hf_ * 0.09;
                    self.fg.set(x, y, if d < 2.0 || tuft { lit } else { c });
                }
            }
        }
        // lagoa refletindo o céu
        for y in 0..(hf_ * 0.075) as i32 {
            let k = y as f32 / (hf_ * 0.075);
            let half = (k * 3.14).sin().max(0.0).sqrt() * wf * 0.19;
            for x in -half as i32..half as i32 { self.fg.set((wf * 0.27) as i32 + x, (hf_ * 0.735) as i32 + y, if (x as f32).abs() > half - 3.0 { 0xD8C68A } else { ramp(&[0xBFE3E8, 0x6DB6DA, 0x3F86BE], k, x, y) }) }
        }
        // gramado
        for x in 0..w {
            let t = hf_ * 0.83 - (x as f32 / wf * 2.6 + 0.4).sin() * hf_ * 0.035;
            for y in t as i32..h {
                let k = (y as f32 - t) / (hf_ * 0.2);
                let c = ramp(&[0x9CCB55, 0x6FAE48, 0x44863F, 0x265C36], k, x, y);
                self.fg.set(x, y, if hash(x, y / 2) % 9 == 0 { mix(c, 0xD8EE88, 0.35) } else { c });
            }
        }
        self.tree(wf * 0.075, hf_ * 0.80, hf_ * 0.27, [0x7A3F9A, 0xB565C4, 0xE09AE0, 0xF6CCF2], 541);
        self.tree(wf * 0.52, hf_ * 0.775, hf_ * 0.19, [0xB8478A, 0xE87AB0, 0xF9AECB, 0xFFE0EA], 551);
        self.tree(wf * 0.79, hf_ * 0.93, hf_ * 0.74, [0xC98612, 0xF4BC1C, 0xFFDC4E, 0xFFF6B0], 561);
        // tapete de flores
        for i in 0..520 {
            let a = hf(i, 571) * TAU;
            let q = hf(i, 572).sqrt();
            self.fg.set((wf * 0.79 + a.cos() * q * wf * 0.21) as i32, (hf_ * 0.935 + a.sin() * q * hf_ * 0.045) as i32, [0xFFDC4E, 0xF4BC1C, 0xFFF2A0][(hash(i, 573) % 3) as usize]);
        }
    }
    pub(super) fn ipe(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        self.draw_clouds(t, out);
        for i in 0..5 {
            let x = (t * 10.0 + i as f32 * 13.0) % (wf + 200.0) - 100.0;
            let y = hf_ * 0.27 + (i as f32 - 2.0).abs() * 5.0 + (t * 0.7 + i as f32).sin() * 2.0;
            let up = if (t * 6.0 + i as f32).sin() > 0.0 { -2.0 } else { 1.0 };
            out.line(x - 3.0, y + up, x, y, 0xF8FCFF);
            out.line(x, y, x + 3.0, y + up, 0xF8FCFF);
        }
        self.put_fg(out);
        for i in 0..16 {
            let y = hf_ * (0.745 + hf(i, 581) * 0.055);
            let x = wf * (0.13 + hf(i, 582) * 0.26) + (t * 0.7 + i as f32).sin() * 4.0;
            let n = 2 + (hash(i, 583) % 6) as i32;
            for q in 0..n { out.blend(x as i32 + q, y as i32, 0xF4FCFF, 0.45 * (t * 1.6 + i as f32 * 1.9).sin().max(0.0)) }
        }
        // flores caindo e levadas pelo vento
        for i in 0..75 {
            let life = 7.0 + hf(i, 591) * 6.0;
            let k = ((t + hf(i, 592) * 20.0) / life).fract();
            let x = wf * (0.62 + hf(i, 593) * 0.34) - k * k * wf * 0.20 + (t * 1.4 + i as f32).sin() * 5.0;
            let y = hf_ * (0.22 + hf(i, 594) * 0.28) + k * hf_ * 0.68;
            if y > hf_ * 0.97 { continue }
            let c = [0xFFDC4E, 0xF4BC1C, 0xFFF2A0][(hash(i, 595) % 3) as usize];
            out.set(x as i32, y as i32, c);
            if (t * 3.0 + i as f32).sin() > 0.0 { out.set(x as i32 + 1, y as i32, c) } else { out.set(x as i32, y as i32 + 1, c) }
        }
    }

    // ---------------------------------------------------------------- Recife
    pub(super) fn build_recife(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        self.sky(&[0x8BE8E0, 0x3DB8D0, 0x1E86B8, 0x125A94, 0x0C3A70, 0x08224C], hf_ * 0.95);
        for (low, amp, seed, c, lit) in [(0.74, 0.20, 601, 0x14598A_u32, 0x1E72A0_u32), (0.84, 0.17, 611, 0x0E4272, 0x1B6390)] {
            for x in 0..w {
                let t = hf_ * low - fbm(x as f32 / wf * 4.4, seed).powf(1.4) * amp * hf_ * 1.6;
                for y in t as i32..h { self.fg.set(x, y, if (y as f32) < t + 2.0 || hf(x / 3, y / 2 + seed) > 0.90 { lit } else { c }) }
            }
        }
        // areia
        let sand = |x: f32| hf_ * 0.885 + (x / wf * 6.0).sin() * hf_ * 0.014 - fbm(x * 0.02, 621) * hf_ * 0.035;
        for x in 0..w { let t = sand(x as f32); for y in t as i32..h { self.fg.set(x, y, if (x + (y as f32 * 2.2 + (x as f32 * 0.05).sin() * 9.0) as i32) % 17 < 3 { 0xCDB98A } else { ramp(&[0xF0DFAC, 0xBFB08C, 0x6F8290], (y as f32 - t) / (hf_ * 0.14), x, y) }) } }
        // corais: leques, ramos e bolas
        let u = hf_ / 256.0;
        for i in 0..30 {
            let k = hf(i, 631);
            // agrupados nos lados, meio livre
            let x = wf * if i % 2 == 0 { k * k * 0.36 } else { 1.0 - k * k * 0.42 };
            let y = sand(x) + 3.0 + hf(i, 632) * 12.0 * u;
            let c = [0xFF6F7D, 0xFF9A4D, 0xE05AB0, 0xFFD166, 0x9A6BE0, 0x4DD6B0][(hash(i, 633) % 6) as usize];
            let dark = mix(c, 0x0C2A58, 0.45);
            let s = (15.0 + hf(i, 634) * 25.0) * u;
            match hash(i, 635) % 3 {
                0 => for b in 0..11 {
                    let a = -0.5 * 3.14 + (b as f32 - 5.0) * 0.21;
                    let len = s * (0.8 + 0.2 * hf(b, i));
                    for q in 0..len as i32 { let q = q as f32; let wob = (q * 0.3 + b as f32).sin(); let (xx, yy) = (x + a.cos() * q + wob, y + a.sin() * q); self.fg.set(xx as i32, yy as i32, if q > len * 0.6 { c } else { dark }); if b % 2 == 0 { self.fg.set(xx as i32 + 1, yy as i32, c) } }
                },
                1 => for b in 0..5 {
                    let bx = x + (b as f32 - 2.0) * s * 0.17;
                    let top = s * (0.55 + 0.5 * hf(b, i + 9));
                    for q in 0..top as i32 { for o in 0..(4.0 * u) as i32 { self.fg.set(bx as i32 + o, y as i32 - q, if o == 0 || q > top as i32 - 3 { mix(c, 0xFFFFFF, 0.25) } else if o == (4.0 * u) as i32 - 1 { dark } else { c }) } }
                },
                _ => { let r = s * 0.42; self.fg.disc(x, y - r * 0.5, r, dark); self.fg.disc(x - 1.0, y - r * 0.5 - 1.0, r - 1.5, c); for q in 0..(r * 3.0) as i32 { let (a, z) = (hf(q, i) * TAU, hf(q, i + 1).sqrt() * r * 0.8); self.fg.set((x + a.cos() * z) as i32, (y - r * 0.5 + a.sin() * z) as i32, if q % 2 == 0 { dark } else { mix(c, 0xFFFFFF, 0.4) }) } }
            }
        }
    }
    pub(super) fn recife(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        // raios de luz vindos da superfície
        let deep = (hf_ * 0.72) as i32;
        let lean = (deep as f32 * 0.42) as i32 + 1;
        let rays: Vec<f32> = (0..self.w + lean).map(|i| { let q = (i - lean) as f32 / wf; (q * 23.0 + t * 0.22).sin() * 0.5 + (q * 41.0 - t * 0.31).sin() * 0.35 }).collect();
        for y in 0..deep {
            let off = lean - (y as f32 * 0.42) as i32;
            let fade = 1.0 - y as f32 / (hf_ * 0.72);
            for x in 0..self.w {
                let v = rays[(x + off) as usize];
                if v <= 0.0 { continue }
                let p = (v * fade * 4.0 + dith(x, y)) as i32 as f32 / 4.0;
                if p > 0.0 { out.blend(x, y, 0xD8FFF4, p * 0.34) }
            }
        }
        // cardume ao fundo
        for i in 0..26 {
            let x = (t * 13.0 + hf(i, 641) * 95.0) % (wf + 160.0) - 110.0 + hf(i, 642) * 20.0;
            let y = hf_ * (0.30 + hf(i, 643) * 0.15) + (t * 0.8 + i as f32 * 0.4).sin() * 4.0;
            out.rect(x as i32, y as i32, 4, 2, 0x1C6C9C);
            out.set(x as i32 - 1, y as i32 + ((t * 7.0 + i as f32).sin() > 0.0) as i32, 0x1C6C9C);
        }
        self.put_fg(out);
        // algas balançando
        for i in 0..22 {
            let x = wf * if i % 2 == 0 { hf(i, 651) * 0.30 } else { 0.66 + hf(i, 651) * 0.34 };
            let len = hf_ * (0.09 + hf(i, 652) * 0.15);
            let c = [0x2FA36B, 0x1F7E5E, 0x67C06A][(hash(i, 653) % 3) as usize];
            for q in 0..len as i32 {
                let k = q as f32 / len;
                let sx = (t * 0.9 + i as f32 + k * 3.0).sin() * k * 7.0;
                out.set((x + sx) as i32, (hf_ * 0.92 - q as f32) as i32, c);
                out.set((x + sx) as i32 + if q % 6 < 3 { 1 } else { -1 }, (hf_ * 0.92 - q as f32) as i32, mix(c, 0xE8FFB0, 0.25 * k));
            }
        }
        // peixes
        for i in 0..11 {
            let dir = if i % 3 == 0 { -1.0 } else { 1.0 };
            let sp = 8.0 + hf(i, 661) * 13.0;
            let span = wf + 60.0;
            let k = (hf(i, 662) * span + t * sp) % span - 30.0;
            let x = if dir > 0.0 { k } else { wf - k };
            let y = hf_ * (0.40 + hf(i, 663) * 0.42) + (t * 0.9 + i as f32 * 2.0).sin() * 5.0;
            let (a, b) = [(0xFF8A3C, 0xFFFFFF), (0xFFD84D, 0x2B4C9A), (0x6FE0F0, 0xF25F8A), (0xF26FA0, 0xFFE08A)][(hash(i, 664) % 4) as usize];
            let (hx, hy) = (5.0 + hf(i, 665) * 4.0, 3.0 + hf(i, 665) * 2.0);
            for yy in -hy as i32..=hy as i32 { for xx in -hx as i32..=hx as i32 {
                if (xx as f32 / hx).powi(2) + (yy as f32 / hy).powi(2) > 1.0 { continue }
                let c = if (xx + 20) % 5 == 0 { b } else if yy < 0 { a } else { mix(a, 0x0C3A70, 0.18) };
                out.set((x + xx as f32 * dir) as i32, y as i32 + yy, c);
            } }
            let flap = (t * 6.0 + i as f32).sin();
            for q in 1..=4 { for v in -q..=q { out.set((x - dir * (hx + q as f32 - 1.0)) as i32, (y + v as f32 * 0.8 + flap * q as f32 * 0.3) as i32, a) } }
            out.set((x + dir * hx * 0.55) as i32, y as i32 - 1, 0x0A1230);
        }
        // água-viva
        let (jx, jy) = (wf * 0.47 + (t * 0.17).sin() * wf * 0.05, hf_ * 0.34 + (t * 0.45).sin() * hf_ * 0.05);
        let r = 10.0 + (t * 1.8).sin();
        out.glow(jx, jy, 25.0, 0xF3A6F0, 0.38);
        for q in 0..5 { for v in 0..22 { let k = v as f32; out.blend((jx - 7.0 + q as f32 * 3.5 + (t * 1.7 + k * 0.32 + q as f32).sin() * k * 0.14) as i32, (jy + k) as i32, 0xF9C8F6, 0.75 * (1.0 - k / 24.0)) } }
        for y in -(r as i32)..=1 { for x in -(r as i32)..=r as i32 { let d = (x as f32).hypot(y as f32 * 1.25); if d <= r { out.blend(jx as i32 + x, jy as i32 + y, if d > r - 2.0 { 0xFFE4FC } else { 0xE68AE0 }, 0.82) } } }
        // bolhas
        for i in 0..38 {
            let k = (t * (0.05 + hf(i, 671) * 0.06) + hf(i, 672)).fract();
            let x = wf * hf(i % 7, 673) + (t * 1.3 + i as f32).sin() * 3.0 + hf(i, 674) * 14.0;
            let y = hf_ * (0.92 - k * 0.92);
            out.blend(x as i32, y as i32, 0xE8FFFF, 0.75);
            if i % 3 == 0 { for (a, b) in [(1, -1), (2, 0), (1, 1)] { out.blend(x as i32 + a, y as i32 + b, 0xBFF4F8, 0.6) } }
        }
    }

    // ---------------------------------------------------------------- Arraiá
    pub(super) fn build_arraia(&mut self) {
        let (w, h) = (self.w, self.h);
        let (wf, hf_) = (w as f32, h as f32);
        let hy = hf_ * 0.70;
        self.sky(&[0x080722, 0x130F40, 0x2A1860, 0x552872, 0x94406F], hy);
        self.stars(130, hf_ * 0.48, 701);
        let (mx, my, r) = (wf * 0.84, hf_ * 0.17, hf_ * 0.055);
        self.dots.retain(|d| (d.x - mx).hypot(d.y - my) > r + 4.0);
        self.bg.glow(mx, my, r * 3.6, 0xFFE7B8, 0.4);
        self.bg.disc(mx, my, r, 0xFFF3D2);
        self.bg.disc(mx + r * 0.3, my - r * 0.2, r * 0.22, 0xEBD9B0);
        self.bg.disc(mx - r * 0.35, my + r * 0.3, r * 0.16, 0xEBD9B0);
        for x in 0..w { let t = hy - fbm(x as f32 / wf * 4.0, 711) * hf_ * 0.17; for y in t as i32..h { self.fg.set(x, y, if y as f32 - t < 2.0 { 0x4A2A6E } else { 0x2A1A50 }) } }
        for y in hy as i32..h { for x in 0..w { self.fg.set(x, y, ramp(&[0xB0643E, 0x8A4838, 0x5A2C38, 0x321A30], (y as f32 - hy) / (hf_ * 0.30) + fbm(x as f32 * 0.03 + y as f32 * 0.2, 721) * 0.14 - 0.07, x, y)) } }
        // casario
        let u = hf_ / 256.0;
        let mut x = -6.0 * u;
        let mut i = 0;
        while x < wf {
            let cw = (30.0 + hf(i, 731) * 17.0) * u;
            let ch = (29.0 + hf(i, 732) * 13.0) * u;
            let mid = x + cw / 2.0;
            if (mid / wf - 0.50).abs() < 0.075 { x += cw; i += 1; continue } // espaço da igreja
            let c = [0xE86A5A, 0x4FA8C0, 0xF2B84A, 0x7FB860, 0xD070A8, 0xF0E0C0, 0x6A78D0][(hash(i, 733) % 7) as usize];
            let c = mix(c, 0x2A1650, 0.30);
            let (xi, yi, wi, hi) = (x as i32, (hy + 5.0 * u - ch) as i32, cw as i32, ch as i32);
            self.fg.rect(xi, yi, wi, hi, c);
            self.fg.rect(xi + wi - 2, yi, 2, hi, mix(c, 0x100828, 0.4));
            self.fg.rect(xi, yi + hi - 3, wi, 3, mix(c, 0x100828, 0.45));
            for q in 0..(7.0 * u) as i32 { self.fg.rect(xi - 2 + q / 2, yi - q, wi + 3 - q, 1, if q % 2 == 0 { 0x8A3A34 } else { 0x662A34 }) }
            let (dw, dh) = ((8.0 * u) as i32, (16.0 * u) as i32);
            self.fg.rect(xi + wi / 6, yi + hi - dh, dw, dh, mix(0x3A5A8A, 0x20143C, 0.3));
            let win = [xi + wi - (15.0 * u) as i32, yi + hi / 3, (9.0 * u) as i32, (9.0 * u) as i32];
            self.fg.rect(win[0] - 1, win[1] - 1, win[2] + 2, win[3] + 2, 0xF6EAD0);
            self.fg.rect(win[0], win[1], win[2], win[3], 0xFFCF6A);
            self.fg.rect(win[0] + win[2] / 2, win[1], 1, win[3], 0xB07038);
            self.lights.push(Dot { x: (win[0] + win[2] / 2) as f32, y: (win[1] + win[3] / 2) as f32, phase: hf(i, 734) * 6.0, rate: 1.0, c: 0xFFC060 });
            x += cw;
            i += 1;
        }
        // igrejinha
        let (cx, cy) = ((wf * 0.50) as i32, (hy + 5.0 * u) as i32);
        let (bw, bh) = ((44.0 * u) as i32, (44.0 * u) as i32);
        self.fg.rect(cx - bw / 2, cy - bh, bw, bh, 0xD8CDE0);
        self.fg.rect(cx + bw / 2 - 4, cy - bh, 4, bh, 0xA294BC);
        for q in 0..bw / 2 { self.fg.rect(cx - bw / 2 + q, cy - bh - q * 2 / 3, bw - q * 2, 1, 0xD8CDE0); self.fg.rect(cx - bw / 2 + q, cy - bh - q * 2 / 3, 2, 2, 0x5A86C8); self.fg.rect(cx + bw / 2 - q - 2, cy - bh - q * 2 / 3, 2, 2, 0x5A86C8) }
        let top = cy - bh - bw / 3;
        self.fg.rect(cx - 1, top - 11, 2, 11, 0xF8ECC0);
        self.fg.rect(cx - 4, top - 8, 8, 2, 0xF8ECC0);
        self.fg.rect(cx - (6.0 * u) as i32, cy - (22.0 * u) as i32, (12.0 * u) as i32, (22.0 * u) as i32, 0x3E5E9E);
        self.fg.disc(cx as f32, cy as f32 - 22.0 * u, 6.0 * u, 0x3E5E9E);
        self.fg.disc(cx as f32, cy as f32 - 40.0 * u, 5.0 * u, 0xFFCF6A);
        // mastros
        for k in [0.02, 0.30, 0.70, 0.98] { self.fg.rect((wf * k) as i32 - 1, (hf_ * 0.33) as i32, 3, (hf_ * 0.52) as i32, 0x4A2C30) }
        // lenha
        let (fx, fy) = ((wf * 0.50) as i32, (hf_ * 0.935) as i32);
        for q in 0..5 { let y = fy - q * (5.0 * u) as i32; let half = ((17 - q * 2) as f32 * u) as i32; self.fg.rect(fx - half, y - 3, half * 2, 4, if q % 2 == 0 { 0x6A3A28 } else { 0x4E2822 }); for e in [-half, half - 2] { self.fg.rect(fx + e, y - 3, 3, 4, 0xC08050) } }
    }
    pub(super) fn arraia(&self, t: f32, out: &mut Img) {
        let (wf, hf_) = (self.w as f32, self.h as f32);
        let u = hf_ / 256.0;
        self.draw_stars(t, out);
        self.put_fg(out);
        for l in &self.lights { out.glow(l.x, l.y, 13.0 * u, l.c, 0.30 + 0.05 * (t * 3.0 + l.phase).sin()) }
        // lanternas de papel subindo
        for i in 0..7 {
            let k = (t * 0.014 + hf(i, 741)).fract();
            let x = wf * (0.08 + 0.84 * hf(i, 742)) + (t * 0.3 + i as f32).sin() * 8.0;
            let y = hf_ * (0.62 - k * 0.66);
            let a = (k * 8.0).min(1.0);
            out.glow(x, y, 15.0 * u, 0xFFA94D, 0.5 * a);
            for q in -4..=4i32 { let half = 4 - (q.abs() - 2).max(0); for v in -half..=half { out.blend(x as i32 + v, y as i32 + q, if q > 2 { 0xFFF0A0 } else if v.abs() == half { 0xD8553A } else { 0xFF9A45 }, a) } }
        }
        // bandeirinhas ao vento
        let cols = [0xFF5F6A, 0xFFD24D, 0x4DC8E8, 0x7FE07A, 0xF58AD0, 0xFFFFFF];
        for (n, (x0, x1, y0, sag)) in [(0.02, 0.30, 0.335, 0.075), (0.30, 0.70, 0.335, 0.115), (0.70, 0.98, 0.335, 0.075), (0.02, 0.30, 0.43, 0.07), (0.70, 0.98, 0.43, 0.07)].into_iter().enumerate() {
            let len = ((x1 - x0) * wf) as i32;
            for i in 0..len {
                let k = i as f32 / len as f32;
                let y = (y0 + sag * 4.0 * k * (1.0 - k)) * hf_ + (t * 1.1 + k * 5.0 + n as f32).sin() * 1.6 * (k * 3.14).sin();
                let x = (x0 * wf) as i32 + i;
                out.set(x, y as i32, 0xE8D8C0);
                let step = (12.0 * u) as i32;
                let fw = (8.0 * u) as i32;
                let (cell, off) = (i / step, i % step);
                if off >= fw || i > len - step { continue }
                let lean = ((t * 2.3 + cell as f32 * 0.8 + n as f32).sin() * 1.5) as i32;
                let notch = (off - fw / 2).abs();
                for q in 1..(6.0 * u) as i32 + notch { out.set(x + lean * q / 7, y as i32 + q, mix(cols[(cell as usize + n) % 6], 0x2A1650, if off == 0 { 0.30 } else { 0.06 })) }
            }
        }
        // fogueira
        let (fx, fy) = (wf * 0.50, hf_ * 0.905);
        out.glow(fx, fy, 72.0 * u, 0xFF8A3A, 0.34 + 0.05 * (t * 7.0).sin() + 0.03 * (t * 13.0).sin());
        for x in -(15.0 * u) as i32..=(15.0 * u) as i32 {
            let k = 1.0 - (x as f32 / (15.0 * u)).abs();
            let ht = k.powf(0.8) * 45.0 * u * (0.55 + 0.45 * noise(x as f32 * 0.22 + 40.0, (t * 9.0) as i32 % 997) + 0.12 * (t * 8.0 + x as f32 * 0.4).sin());
            for y in 0..ht.max(0.0) as i32 {
                let v = y as f32 / ht;
                let heat = (1.0 - v) * (0.45 + k * 0.75);
                let c = if heat > 0.80 { 0xFFF6C0 } else if heat > 0.52 { 0xFFD24A } else if heat > 0.26 { 0xFF8F2E } else { 0xE0452A };
                out.set((fx + x as f32 + (t * 6.0 + y as f32 * 0.17).sin() * v * 2.4) as i32, fy as i32 - y, c);
            }
        }
        for i in 0..30 {
            let k = (t * (0.24 + hf(i, 751) * 0.22) + hf(i, 752)).fract();
            let x = fx + (hf(i, 753) - 0.5) * 22.0 * u + (t * 2.0 + i as f32).sin() * 8.0 * k;
            out.blend(x as i32, (fy - 26.0 * u - k * 88.0 * u) as i32, if k < 0.5 { 0xFFE08A } else { 0xFF8A4A }, 1.0 - k);
        }
    }
}
