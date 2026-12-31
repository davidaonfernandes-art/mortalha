//! Pixel art procedural: sprites 16x16 dos tiles, personagens, inimigos e ícones.
//! Tudo é gerado em código (sem arquivos de imagem) e empacotado num único atlas.

use crate::data::Data;
use crate::world::*;
use eframe::egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

// Helpers de cor -----------------------------------------------------------------

#[inline]
pub const fn op(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

#[inline]
pub const fn oa(hex: u32, a: u8) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, a]
}

// Sprite -------------------------------------------------------------------------

#[derive(Clone)]
pub struct Sprite {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[u8; 4]>,
}

impl Sprite {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![[0, 0, 0, 0]; (w * h) as usize],
        }
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            self.px[(y as u32 * self.w + x as u32) as usize] = col;
        }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x >= 0 && y >= 0 && (x as u32) < self.w && (y as u32) < self.h {
            self.px[(y as u32 * self.w + x as u32) as usize]
        } else {
            [0, 0, 0, 0]
        }
    }

    pub fn fill(&mut self, col: [u8; 4]) {
        for p in self.px.iter_mut() {
            *p = col;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, col);
            }
        }
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, col: [u8; 4]) {
        for xx in x..x + w {
            self.set(xx, y, col);
        }
    }

    pub fn vline(&mut self, x: i32, y: i32, h: i32, col: [u8; 4]) {
        for yy in y..y + h {
            self.set(x, yy, col);
        }
    }

    /// Constrói um sprite a partir de linhas de texto. Caracteres fora da
    /// paleta (ou '.') ficam transparentes; linhas podem ter tamanhos diferentes.
    pub fn from_ascii(rows: &[&str], pal: &[(char, [u8; 4])]) -> Sprite {
        let h = rows.len() as u32;
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as u32;
        let mut s = Sprite::new(w, h);
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if let Some(&(_, col)) = pal.iter().find(|(c, _)| *c == ch) {
                    s.set(x as i32, y as i32, col);
                }
            }
        }
        s
    }

    /// Cópia espelhada horizontalmente.
    pub fn flipped(&self) -> Sprite {
        let mut s = Sprite::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                s.px[(y * self.w + (self.w - 1 - x)) as usize] = self.px[(y * self.w + x) as usize];
            }
        }
        s
    }
}

fn speckle(s: &mut Sprite, rng: &mut Rng, n: usize, cols: &[[u8; 4]]) {
    for _ in 0..n {
        let x = rng.range(0, s.w as i32);
        let y = rng.range(0, s.h as i32);
        let c = cols[rng.range(0, cols.len() as i32) as usize];
        s.set(x, y, c);
    }
}

fn blobs(s: &mut Sprite, rng: &mut Rng, n: usize, size: i32, cols: &[[u8; 4]]) {
    for _ in 0..n {
        let cx = rng.range(1, s.w as i32 - 1);
        let cy = rng.range(1, s.h as i32 - 1);
        let c = cols[rng.range(0, cols.len() as i32) as usize];
        for _ in 0..size {
            let x = cx + rng.range(-1, 2);
            let y = cy + rng.range(-1, 2);
            s.set(x, y, c);
        }
    }
}

fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let t = (((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy).max(1e-6)).clamp(0.0, 1.0);
    let cx = ax + vx * t;
    let cy = ay + vy * t;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn bez(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
        u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
    )
}

fn dist_bez(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let mut best = f32::MAX;
    let mut prev = p0;
    for i in 1..=20 {
        let cur = bez(p0, p1, p2, i as f32 / 20.0);
        best = best.min(dist_seg(px, py, prev.0, prev.1, cur.0, cur.1));
        prev = cur;
    }
    best
}

// Tiles --------------------------------------------------------------------------

const DIRT_C: [u8; 4] = op(0x7b4a2e);
const DIRT_D: [u8; 4] = op(0x67402a);
const DIRT_L: [u8; 4] = op(0x8c5a3a);
const DIRT_P: [u8; 4] = op(0x9c8f82);
const STONE_C: [u8; 4] = op(0x787b85);
const STONE_D: [u8; 4] = op(0x63666f);
const STONE_L: [u8; 4] = op(0x8d9099);

fn dirt_base(s: &mut Sprite, rng: &mut Rng) {
    s.fill(DIRT_C);
    speckle(s, rng, 28, &[DIRT_D, DIRT_L, DIRT_D, DIRT_L, DIRT_P]);
}

fn stone_base(s: &mut Sprite, rng: &mut Rng) {
    s.fill(STONE_C);
    blobs(s, rng, 4, 4, &[STONE_D]);
    blobs(s, rng, 3, 3, &[STONE_L]);
    speckle(s, rng, 14, &[STONE_D, STONE_L]);
}

fn ore_base(s: &mut Sprite, rng: &mut Rng, main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) {
    stone_base(s, rng);
    for _ in 0..7 {
        let cx = rng.range(2, 14);
        let cy = rng.range(2, 14);
        let n = 2 + rng.range(0, 3);
        for _ in 0..n {
            let x = (cx + rng.range(-1, 2)).clamp(0, 15);
            let y = (cy + rng.range(-1, 2)).clamp(0, 15);
            s.set(x, y, dark);
        }
        for _ in 0..n {
            let x = (cx + rng.range(-1, 2)).clamp(0, 15);
            let y = (cy + rng.range(-1, 2)).clamp(0, 15);
            s.set(x, y, main);
        }
        if cx > 0 && cy > 0 && cx < 15 && cy < 15 {
            s.set(cx, cy, hi);
            if rng.chance(0.5) {
                s.set(cx - 1, cy, hi);
            }
        }
    }
}

/// Sprite 16x16 de um tile. `v` é a variante (0..3).
pub fn tile_sprite(tile: u8, v: u32) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let mut rng = Rng::new(0x51D3_0000u64 ^ ((tile as u64) << 8) ^ (v as u64).wrapping_mul(0x9E37_79B9));
    let v = v % 3;
    match tile {
        DIRT => dirt_base(&mut s, &mut rng),
        GRASS => {
            dirt_base(&mut s, &mut rng);
            for x in 0..16 {
                let depth = 2 + rng.range(0, 2) as i32;
                for y in 0..depth {
                    s.set(x, y, if y == 0 { op(0x7cc35f) } else if y == depth - 1 { op(0x3f7d3a) } else { op(0x5fa64b) });
                }
                if rng.chance(0.35) {
                    s.set(x, depth, op(0x3f7d3a));
                }
            }
        }
        STONE => stone_base(&mut s, &mut rng),
        SAND => {
            s.fill(op(0xd9bf7c));
            speckle(&mut s, &mut rng, 34, &[op(0xc4a55e), op(0xe9d391), op(0xb89954), op(0xe9d391)]);
        }
        SANDSTONE => {
            s.fill(op(0xb8935c));
            for y in [2i32, 7, 12] {
                let off = rng.range(-1, 2);
                for x in 0..16 {
                    let wob = if (x + off).rem_euclid(5) == 0 { 1 } else { 0 };
                    s.set(x, y + wob, op(0x9a7643));
                    if rng.chance(0.4) {
                        s.set(x, y + wob - 1, op(0xcaa66c));
                    }
                }
            }
            speckle(&mut s, &mut rng, 12, &[op(0xa5814c), op(0xc7a36a)]);
        }
        SNOW => {
            s.fill(op(0xe6eef7));
            speckle(&mut s, &mut rng, 22, &[op(0xcbd9e8), op(0xffffff), op(0xb9c9dc)]);
            for x in 0..16 {
                if rng.chance(0.5) {
                    s.set(x, 15, op(0xcbdcEC));
                }
            }
        }
        WOOD => {
            s.fill(op(0x79522f));
            for x in 0..16 {
                for y in 0..16 {
                    if rng.chance(0.24) {
                        s.set(x, y, if rng.chance(0.5) { op(0x5d3f22) } else { op(0x8f6540) });
                    }
                }
            }
            for y in 0..16 {
                s.set(0, y, op(0x5a3c20));
                s.set(1, y, op(0x8c623d));
                s.set(15, y, op(0x5a3c20));
            }
        }
        TRUNK => {
            // tronco fino (10 px de largura, com laterais transparentes) e casca
            // em sulcos verticais — dá para passar na frente, como no Terraria.
            for y in 0..16 {
                for x in 3..13 {
                    let groove = (x + (v as i32) * 2 + (y / 5)) % 4;
                    let col = match groove {
                        0 => op(0x5c3c20),
                        1 => op(0x7a5230),
                        2 => op(0x8b6239),
                        _ => op(0x4d3119),
                    };
                    s.set(x, y, col);
                }
                s.set(3, y, op(0x3f2814));
                s.set(12, y, op(0x3f2814));
            }
            // nós e lascas na casca
            for _ in 0..3 {
                let kx = 5 + rng.range(0, 6) as i32;
                let ky = rng.range(1, 13) as i32;
                s.set(kx, ky, op(0x3f2814));
                s.set(kx + 1, ky, op(0x9a7044));
            }
            // raízes na base (variação 0) para assentar no chão
            if v == 0 {
                for x in [2, 13] {
                    s.set(x, 14, op(0x5c3c20));
                    s.set(x, 15, op(0x4d3119));
                }
            }
        }
        LEAVES => {
            for y in 0..16 {
                for x in 0..16 {
                    if rng.chance(0.86) {
                        let n = noise2(x as f32 * 0.45, y as f32 * 0.45, 0x1EAF ^ v as u64 * 13);
                        let col = if n > 0.60 {
                            op(0x5aa04a)
                        } else if n < 0.38 {
                            op(0x2c5e2f)
                        } else {
                            op(0x3f7d3a)
                        };
                        s.set(x, y, col);
                    }
                }
            }
        }
        COPPER => ore_base(&mut s, &mut rng, op(0xc9733a), op(0xe89858), op(0x8a4a22)),
        IRON => ore_base(&mut s, &mut rng, op(0xd9c4ae), op(0xf0e2d0), op(0x9a8672)),
        GOLD => ore_base(&mut s, &mut rng, op(0xe8c34a), op(0xffe58a), op(0xa8852a)),
        HELLSTONE => {
            s.fill(op(0x3a1f26));
            speckle(&mut s, &mut rng, 24, &[op(0x2c151b), op(0x4a2830)]);
            for _ in 0..7 {
                let mut x = rng.range(2, 14);
                let mut y = rng.range(2, 14);
                for i in 0..5 {
                    s.set(x, y, if i % 2 == 0 { op(0xff7a24) } else { op(0xffb347) });
                    if i == 2 {
                        s.set(x, y, op(0xffe08a));
                    }
                    x += rng.range(-1, 2);
                    y += rng.range(-1, 2);
                }
            }
        }
        ASH => {
            s.fill(op(0x3d3340));
            speckle(&mut s, &mut rng, 36, &[op(0x4c4054), op(0x2e2733), op(0x574a60), op(0x322a38)]);
            speckle(&mut s, &mut rng, 3, &[op(0xc25a2a), op(0xff8a3c)]);
        }
        PLANKS => {
            s.fill(op(0xb98a55));
            for y in 0..16 {
                if y == 0 || y == 5 || y == 11 {
                    s.hline(0, y, 16, op(0x88613a));
                } else if y == 1 || y == 6 || y == 12 {
                    for x in 0..16 {
                        if x % 3 != 0 && rng.chance(0.7) {
                            s.set(x, y, op(0xcf9f68));
                        }
                    }
                }
            }
            s.vline(4, 1, 4, op(0x8f6840));
            s.vline(11, 6, 5, op(0x8f6840));
            s.vline(7, 12, 4, op(0x8f6840));
            speckle(&mut s, &mut rng, 10, &[op(0xa97d4b), op(0xc79a63)]);
        }
        BRICKS => {
            s.fill(op(0x8b8e97));
            for y in 0..16 {
                if y == 0 || y == 8 {
                    s.hline(0, y, 16, op(0x5c5f6a));
                }
            }
            s.vline(0, 0, 8, op(0x5c5f6a));
            s.vline(8, 0, 8, op(0x5c5f6a));
            s.vline(4, 8, 8, op(0x5c5f6a));
            s.vline(12, 8, 8, op(0x5c5f6a));
            for &(bx, by) in &[(1i32, 1i32), (9, 1), (5, 9), (13, 9)] {
                s.hline(bx, by, 6, op(0xa4a7b1));
            }
            for &(bx, by) in &[(1i32, 2i32), (9, 2), (5, 10), (13, 10)] {
                s.set(bx, by, op(0x9a9da7));
                s.set(bx + 5, by + 4, op(0x787b85));
            }
            speckle(&mut s, &mut rng, 10, &[op(0x7f828c), op(0x979aa4)]);
        }
        TORCH => {
            s.vline(7, 8, 8, op(0x6a4526));
            s.vline(8, 8, 8, op(0x8c623d));
            s.set(7, 8, op(0x3f2a18));
            match v {
                0 => {
                    s.rect(7, 5, 2, 3, op(0xffb347));
                    s.rect(7, 6, 2, 1, op(0xffe08a));
                    s.set(6, 6, op(0xff7a1f));
                    s.set(9, 6, op(0xff7a1f));
                    s.rect(7, 4, 2, 1, op(0xff7a1f));
                }
                1 => {
                    s.rect(6, 5, 4, 2, op(0xff9a2e));
                    s.rect(7, 4, 2, 2, op(0xffd75e));
                    s.set(7, 3, op(0xff7a1f));
                    s.set(6, 7, op(0xff7a1f));
                    s.set(9, 7, op(0xd9571a));
                }
                _ => {
                    s.rect(7, 5, 2, 2, op(0xffc95a));
                    s.set(6, 6, op(0xff9a2e));
                    s.set(9, 6, op(0xff9a2e));
                    s.set(7, 4, op(0xff7a1f));
                    s.set(8, 7, op(0xffe08a));
                }
            }
        }
        WORKBENCH => {
            s.rect(1, 4, 14, 3, op(0x8e653a));
            s.hline(1, 4, 14, op(0xd8a76a));
            s.hline(1, 5, 14, op(0xb98550));
            s.hline(1, 6, 14, op(0xc9955c));
            s.rect(2, 7, 2, 9, op(0x7a5230));
            s.rect(12, 7, 2, 9, op(0x7a5230));
            s.vline(3, 7, 9, op(0x5e3f22));
            s.vline(13, 7, 9, op(0x5e3f22));
            s.hline(3, 11, 10, op(0x8e653a));
            s.set(6, 3, op(0x8a8f99));
            s.set(7, 3, op(0xb0b5bf));
            s.set(8, 3, op(0x8a8f99));
            s.set(9, 2, op(0x8a8f99));
            s.set(9, 3, op(0x6a6e78));
        }
        FURNACE => {
            s.rect(2, 3, 12, 13, op(0x6e7079));
            s.rect(5, 1, 6, 2, op(0x5a5c66));
            s.vline(2, 3, 13, op(0x8a8d96));
            s.hline(2, 15, 12, op(0x3c3e46));
            s.vline(13, 3, 13, op(0x3c3e46));
            s.hline(2, 6, 12, op(0x4e505a));
            s.rect(5, 8, 6, 6, op(0x1a1114));
            s.rect(6, 12, 4, 2, op(0xff7a1f));
            s.rect(7, 11, 2, 3, op(0xffd75e));
            s.set(6, 10, op(0xff9a2e));
            s.set(9, 10, op(0xff9a2e));
            s.rect(4, 7, 8, 1, op(0x4e505a));
        }
        ANVIL => {
            s.rect(2, 6, 12, 3, op(0x4a4e59));
            s.hline(2, 6, 12, op(0x7a7f8c));
            s.hline(3, 8, 10, op(0x34363e));
            s.set(1, 7, op(0x4a4e59));
            s.set(0, 7, op(0x34363e));
            s.rect(6, 9, 4, 3, op(0x4a4e59));
            s.rect(4, 12, 8, 2, op(0x4a4e59));
            s.hline(4, 12, 8, op(0x6a6e7a));
            s.hline(3, 14, 10, op(0x34363e));
            s.vline(9, 9, 3, op(0x34363e));
        }
        CHEST => {
            s.rect(1, 5, 14, 11, op(0x3a2412));
            s.rect(2, 6, 12, 9, op(0x8a5a2e));
            s.rect(2, 4, 12, 5, op(0xa06a36));
            s.hline(2, 4, 12, op(0xc08a52));
            s.hline(2, 8, 12, op(0x4c2e16));
            s.rect(2, 9, 12, 1, op(0x3a2412));
            s.rect(3, 5, 2, 10, op(0x6a4423));
            s.rect(11, 5, 2, 10, op(0x6a4423));
            s.rect(7, 7, 2, 4, op(0xe8c34a));
            s.set(7, 8, op(0xffe58a));
            s.set(8, 10, op(0x9a7420));
            s.set(2, 14, op(0x6a4423));
            s.set(13, 14, op(0x6a4423));
        }
        LIFE_CRYSTAL => {
            for y in 0..16i32 {
                for x in 0..16i32 {
                    let nx = (x as f32 + 0.5 - 8.0) / 6.8;
                    let ny = -(y as f32 + 0.5 - 8.2) / 6.8;
                    let a = nx * nx + ny * ny - 1.0;
                    let f = a * a * a - nx * nx * ny * ny * ny;
                    if f < 0.0 {
                        let edge = {
                            let mut e = false;
                            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                                let mx = nx + dx as f32 / 6.8;
                                let my = ny - dy as f32 / 6.8;
                                let ma = mx * mx + my * my - 1.0;
                                if ma * ma * ma - mx * mx * my * my * my >= 0.0 {
                                    e = true;
                                }
                            }
                            e
                        };
                        let col = if edge {
                            op(0x8a2040)
                        } else if nx < -0.25 && ny > 0.15 {
                            op(0xff9ab6)
                        } else if nx + ny < -0.6 {
                            op(0xffc2d4)
                        } else if ny < -0.35 {
                            op(0xc42a58)
                        } else {
                            op(0xff4f7a)
                        };
                        s.set(x, y, col);
                    }
                }
            }
            s.set(6, 5, op(0xffffff));
            s.set(5, 6, op(0xffe0ea));
        }
        WATER => {
            let base = if v == 0 { 0x3a7bd5 } else if v == 1 { 0x4082dc } else { 0x3674cc };
            s.fill(oa(base, 200));
            for x in 0..16 {
                let wave = ((x + v as i32 * 5).rem_euclid(8) < 3) as i32;
                s.set(x, 1 + wave, oa(0x8fc0f5, 210));
                if (x + v as i32 * 3) % 5 == 0 {
                    s.set(x, 6 + (v as i32 % 2) * 3, oa(0x6aa5f0, 190));
                }
            }
            s.hline(0, 15, 16, oa(0x2a5fab, 230));
        }
        LAVA => {
            for y in 0..16i32 {
                for x in 0..16i32 {
                    let n = noise2(x as f32 * 0.26, y as f32 * 0.26, 0x1A7A ^ (v as u64) * 71);
                    let n2 = noise2(x as f32 * 0.5 + 9.0, y as f32 * 0.5, 0x1A7A ^ (v as u64) * 71);
                    let col = if n2 > 0.70 {
                        op(0xffe08a)
                    } else if n > 0.56 {
                        op(0xffb347)
                    } else if n > 0.42 {
                        op(0xff8a2e)
                    } else if n < 0.27 {
                        op(0xa8321a)
                    } else {
                        op(0xe2521f)
                    };
                    s.set(x, y, col);
                }
            }
        }
        OBSIDIAN_BRICKS => {
            s.fill(op(0x2c2140));
            for y in 0..16 {
                if y == 0 || y == 8 {
                    s.hline(0, y, 16, op(0x120d1b));
                }
            }
            s.vline(0, 0, 8, op(0x120d1b));
            s.vline(8, 0, 8, op(0x120d1b));
            s.vline(4, 8, 8, op(0x120d1b));
            s.vline(12, 8, 8, op(0x120d1b));
            for &(bx, by) in &[(1i32, 1i32), (9, 1), (5, 9), (13, 9)] {
                s.hline(bx, by, 6, op(0x463665));
            }
            speckle(&mut s, &mut rng, 10, &[op(0x3a2d55), op(0x5a4680), op(0x211834)]);
        }
        MUSHROOM => {
            s.rect(7, 9, 2, 6, op(0xe6d9c4));
            s.vline(8, 9, 6, op(0xc2b29b));
            s.rect(6, 8, 4, 1, op(0xd8c9b2));
            s.rect(4, 6, 8, 2, op(0xc2383e));
            s.rect(5, 5, 6, 1, op(0xe9585c));
            s.rect(6, 4, 4, 1, op(0xd94a50));
            s.rect(5, 8, 6, 1, op(0x8f2830));
            s.set(5, 6, op(0xf5eee2));
            s.set(9, 6, op(0xf5eee2));
            s.set(7, 5, op(0xf5eee2));
            s.set(10, 7, op(0xf5eee2));
            s.set(4, 7, op(0xf5eee2));
        }
        HERB => {
            for y in 7..16 {
                s.set(7, y, op(0x4f9a47));
                if y > 10 {
                    s.set(8, y, op(0x3a7a38));
                }
            }
            let leaves = [(6, 9), (5, 8), (6, 11), (5, 12), (9, 8), (10, 7), (8, 11), (10, 11), (9, 13), (10, 14)];
            for (i, (x, y)) in leaves.iter().enumerate() {
                s.set(*x, *y, if i % 2 == 0 { op(0x74c063) } else { op(0x4f9a47) });
            }
            s.rect(6, 5, 3, 2, op(0xf0c94a));
            s.set(7, 6, op(0xfff1a8));
            s.set(6, 5, op(0xffe08a));
        }
        DEAD_WOOD => {
            // madeira corrompida: fibras retorcidas escuras com veias vermelhas
            let vu = v as i32;
            for y in 0..16i32 {
                for x in 0..16i32 {
                    let band = ((x + vu * 2 + ((y + vu) / 5) * 2) / 1).rem_euclid(5);
                    let col = match band {
                        0 => op(0x1c1116),
                        1 => op(0x352025),
                        2 => op(0x4a2a2c),
                        3 => op(0x593230),
                        _ => op(0x2a1a20),
                    };
                    s.set(x, y, col);
                }
            }
            for _ in 0..3 {
                let mut x = rng.range(3, 13);
                let mut y = rng.range(1, 14);
                for i in 0..4 {
                    s.set(x, y, if i % 2 == 0 { op(0x8a3038) } else { op(0xb84040) });
                    x += rng.range(-1, 2);
                    y += 1;
                }
            }
            // nós e um ou outro espinho dourado
            if rng.chance(0.6) {
                let gx = rng.range(4, 12);
                let gy = rng.range(4, 12);
                s.set(gx, gy, op(0xe8c34a));
                s.set(gx + 1, gy, op(0x9a7420));
            }
        }
        ROOT => {
            // raiz retorcida (não sólida): ocupa o miolo e deixa as bordas transparentes
            let vu = v as i32;
            for y in 0..16i32 {
                let bend = (((y + vu * 3) / 4) % 3) as i32 - 1;
                for x in 0..16i32 {
                    let lx = x - bend;
                    if lx < 3 || lx > 12 {
                        continue;
                    }
                    let edge = lx == 3 || lx == 12;
                    let col = if edge {
                        op(0x180e12)
                    } else {
                        match lx.rem_euclid(4) {
                            0 => op(0x241419),
                            1 => op(0x3e2326),
                            2 => op(0x56302c),
                            _ => op(0x7a3a32),
                        }
                    };
                    s.set(x, y, col);
                }
            }
            // veias corrompidas
            for k in 0..3 {
                let vx = 5 + rng.range(0, 6) as i32;
                let vy = rng.range(1, 12) as i32;
                for i in 0..4 {
                    s.set(vx, vy + i, if i % 2 == 0 { op(0x8a2f36) } else { op(0x5e2430) });
                }
                let _ = k;
            }
            // pequenos espinhos dourados
            if v == 0 || v == 2 {
                let gx = rng.range(5, 11);
                let gy = rng.range(3, 12);
                s.set(gx, gy, op(0xe8c34a));
                s.set(gx, gy - 1, op(0xffe58a));
            }
        }
        ALTAR => {
            // altar antigo de pedra e raiz: pedestal com sigilo vermelho pulsante
            s.rect(1, 12, 14, 4, op(0x241c26));
            s.hline(1, 12, 14, op(0x4a3a4a));
            s.rect(3, 9, 10, 3, op(0x33283a));
            s.hline(3, 9, 10, op(0x5a4658));
            s.rect(4, 4, 8, 5, op(0x2c2230));
            s.hline(4, 4, 8, op(0x6a4a58));
            s.vline(4, 4, 5, op(0x4e3a4a));
            s.vline(11, 4, 5, op(0x1e1622));
            // raízes abraçando o pedestal
            for (rx, ry0, ry1) in [(2i32, 0i32, 3i32), (13, 0, 3), (2, 10, 15), (13, 10, 15)] {
                for y in ry0..=ry1 {
                    s.set(rx + (y % 2), y, op(0x3e2326));
                    s.set(rx + (y % 2) + 1, y, op(0x241419));
                }
            }
            // olho/sigilo vermelho no centro (pulsa com a variação)
            let glow = match v {
                0 => (op(0xff3b30), op(0xff8a5a), op(0xa02028)),
                1 => (op(0xff5a3a), op(0xffc07a), op(0xc02a2a)),
                _ => (op(0xe02a2a), op(0xff6a4a), op(0x7a1820)),
            };
            s.rect(6, 5, 4, 3, glow.2);
            s.rect(7, 5, 2, 3, glow.0);
            s.set(7, 6, glow.1);
            s.set(8, 5, glow.1);
            for (tx, ty) in [(6i32, 3i32), (9, 3), (4, 6), (11, 6)] {
                s.set(tx, ty, op(0xe8c34a));
                s.set(tx, ty - 1, op(0xffe58a));
            }
        }
        GLASS => {
            // painel de vidro translúcido: moldura clara e reflexos diagonais
            let body = oa(0xb8e2f0, 145);
            let edge = oa(0x5e8ea6, 215);
            let hi = oa(0xf0fcff, 225);
            s.fill(body);
            s.hline(0, 0, 16, hi);
            s.vline(0, 0, 16, oa(0xd8f4ff, 205));
            s.hline(0, 15, 16, edge);
            s.vline(15, 0, 16, edge);
            let off = v as i32 * 4;
            for y in 1..15i32 {
                for x in 1..15i32 {
                    if (x + y + off) % 9 == 0 {
                        s.set(x, y, oa(0xffffff, 190));
                    } else if (x + y + off) % 9 == 1 && (3..11).contains(&y) {
                        s.set(x, y, oa(0xdcf6ff, 150));
                    }
                }
            }
        }
        _ => {}
    }
    s
}

// Personagens --------------------------------------------------------------------

const BODY_TOP: [&str; 17] = [
    "....hhhhhhhh....",
    "...hhhhhhhhhh...",
    "..hhhHHhhhhhhh..",
    "..hhhhhhhhhhhh..",
    "..hhsssssssshh..",
    "..hssssssssssh..",
    "..hsssesssessh..",
    "..hssssssssssh..",
    "....ssssssss....",
    "...TttttttttT...",
    "..sTttttttttTs..",
    "..sTttttttttTs..",
    "..sTttttttttTs..",
    "..sTttttttttTs..",
    "..sdbbbBBbbbds..",
    "...pppppppppp...",
    "...pppppppppp...",
];

const LEGS_IDLE: [&str; 8] = [
    "...pppp..pppp...",
    "...pppp..pppp...",
    "...pppp..pppp...",
    "...pppp..pppp...",
    "...pppp..pppp...",
    "..ooooo..ooooo..",
    "..ooooo..ooooo..",
    "..ooooo..ooooo..",
];
const LEGS_WALK_A: [&str; 8] = [
    "..ppppp..pppp...",
    "..ppppp..pppp...",
    "..ppppp..pppp...",
    "..ppppp..pppp...",
    "..ppppp..pppp...",
    ".oooooo..ooooo..",
    ".oooooo..ooooo..",
    ".oooooo..ooooo..",
];
const LEGS_WALK_B: [&str; 8] = [
    "...pppp..ppppp..",
    "...pppp..ppppp..",
    "...pppp..ppppp..",
    "...pppp..ppppp..",
    "...pppp..ppppp..",
    "..ooooo..oooooo.",
    "..ooooo..oooooo.",
    "..ooooo..oooooo.",
];
const LEGS_JUMP: [&str; 8] = [
    "...pppppppppp...",
    "..ppppp..ppppp..",
    "..pppp....pppp..",
    "..oooo....oooo..",
    "..oooo....oooo..",
    "................",
    "................",
    "................",
];

fn humanoid_pal(hair: [u8; 4], hair_hi: [u8; 4], skin: [u8; 4], shirt: [u8; 4], shirt_hi: [u8; 4], shirt_d: [u8; 4], pants: [u8; 4], pants_hi: [u8; 4], boots: [u8; 4], belt: [u8; 4]) -> Vec<(char, [u8; 4])> {
    vec![
        ('h', hair),
        ('H', hair_hi),
        ('s', skin),
        ('S', [skin[0].saturating_sub(24), skin[1].saturating_sub(28), skin[2].saturating_sub(24), 255]),
        ('e', op(0x1c1418)),
        ('t', shirt),
        ('T', shirt_hi),
        ('d', shirt_d),
        ('p', pants),
        ('P', pants_hi),
        ('o', boots),
        ('b', belt),
        ('B', op(0xe8c34a)),
    ]
}

// Jogador: esqueleto encapuzado em perfil, estilo Terraria (sempre virado para
// a direita; o render espelha para a esquerda). 12 quadros de 18x26:
// 0/1 parado (piscada + capa), 2-5 andando (4), 6 pulando, 7 caindo,
// 8/9 ataque de espada (2) e 10/11 mineracao com picareta (2).
// Os quadros finais ficam como arte ASCII (gerados a partir das pecas: capuz
// com rosto de osso e olho vermelho, manto com capa e contorno escuro, bracos
// e pernas em poses de perfil) para manter o pixel art exato.

const SKEL_PAL: [(char, [u8; 4]); 14] = [
    ('h', op(0x4b2e6e)),
    ('H', op(0x7d57b0)),
    ('d', op(0x2a1842)),
    ('s', op(0xf0e7d6)),
    ('S', op(0xc9b99f)),
    ('e', op(0x140d1a)),
    ('r', op(0xff4c3a)),
    ('R', op(0xffa080)),
    ('c', op(0x442a6b)),
    ('C', op(0x6d4a9e)),
    ('b', op(0x2c1945)),
    ('g', op(0xc9a14a)),
    ('G', op(0xf0cc6a)),
    ('o', op(0x180f22)),
];

/// Chaves do atlas para os quadros do jogador (indice = quadro em `player_sprite`).
pub const PLAYER_KEYS: [&str; 12] = [
    "player:idle0",
    "player:idle1",
    "player:walk0",
    "player:walk1",
    "player:walk2",
    "player:walk3",
    "player:jump",
    "player:fall",
    "player:attack0",
    "player:attack1",
    "player:mine0",
    "player:mine1",
];

const PLAYER_FRAMES: [[&str; 26]; 12] = [
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCcCCcd...",
        "...dcdcccCcCCccd..",
        "...dcdcccCcosocd..",
        "...dcdcccCcosscd..",
        "...dcbdcccCoSsccb.",
        "....dbbcccCGGgcb..",
        ".........cCc......",
        ".........bcC......",
        ".........bcC......",
        ".........bcC......",
        "........ooboc.....",
        "........oooooo....",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhssssseess",
        "...hHHHhhsssseeess",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCcCCcd...",
        "..dccdcccCcCCccd..",
        "..dccdcccCcosocd..",
        "..dccdcccCcosscd..",
        "..dcbbdcccCoSsccb.",
        "...db.bcccCGGgcb..",
        ".........cCc......",
        ".........bcC......",
        ".........bcC......",
        ".........bcC......",
        "........ooboc.....",
        "........oooooo....",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCcCCcd...",
        ".dcccdcccCCcCccd..",
        ".dcccdccCCccCccd..",
        ".dccosoCcCccCccd..",
        "..dcosscccCccCccb.",
        "...doSscccCGGgcb..",
        ".........bcC......",
        ".......bcc.ccC....",
        "......bc.....cC...",
        ".....bc.......cC..",
        "...oob.......boc..",
        "...oooo......oooo.",
        "..................",
    ],
    [
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        ".....dcccCCCCcd...",
        "....ddcccCcCCccd..",
        "....ddcccCcCCccd..",
        "....ddccccCcCccd..",
        "....dbdcosoccCccb.",
        ".....dbcossGGgcb..",
        "........oSsc......",
        ".........cCc......",
        ".........bcC......",
        "........oocC......",
        "........oocC......",
        ".........boc......",
        ".........oooo.....",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCcCCcd...",
        "..dccdcccCcccCcd..",
        "..dccdcccCccCcCd..",
        "..dccdcccCccCoso..",
        "..dcbbdcccCccossb.",
        "...db.bcccCGGoSs..",
        "........cC.bc.....",
        ".......cC...bc....",
        "......cC.....bc...",
        ".....cC.......bc..",
        "...boc.......oob..",
        "...oooo......oooo.",
        "..................",
    ],
    [
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        ".....dcccCCCCcd...",
        "....ddcccCcCCccd..",
        "....ddcccCcCCccd..",
        "....ddcccCcCCccd..",
        "....dbdccosocCccb.",
        ".....dbccossGgcb..",
        ".........oSs......",
        ".........cCc......",
        ".........cCbc.....",
        ".........cCob.....",
        ".........cCooo....",
        "........boc.......",
        "........oooo......",
        "..................",
    ],
    [
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "....dcdccCCCCd....",
        "..dccdcccCCCCcdoso",
        ".dcccdcccCcccccoss",
        "dccccdcccCccCccoSs",
        "dcccbdcccCccCccd..",
        ".dccbbdcccCccCccb.",
        "..db..bccgGGGgcb..",
        ".........ccC......",
        ".........bccC.....",
        ".........bc.ccC...",
        "......oobc.boc....",
        "......oooo.oooo...",
        "..................",
        "..................",
        "..................",
    ],
    [
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        "..dc.hdhSSSsssSSS.",
        "dcccc.dccCCCCd....",
        "dccccdcCCCCCCcd...",
        ".dcosoCccCCcCccd..",
        "..dosscccCccCccd..",
        "...oSscccCccCccd..",
        ".....bdcccCccCccb.",
        "......bccgGGGgcb..",
        ".........cCc......",
        ".........bcC......",
        "........bc.cC.....",
        ".......bc...cC....",
        ".......oob..boc...",
        ".......oooo.oooo..",
        "..................",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHosohhhhdhh.",
        "...hHHHosssssssss.",
        "...hHHHoSsssssRess",
        "...hHHHhcCssseress",
        "....hHHcCSssssssss",
        "....hhhcCseeeessss",
        ".....hdhcCSsssSSS.",
        "....dcdccCCCCd....",
        "..dccdccccCCCcd...",
        ".dcccdcccCccCccd..",
        "dccccdcccCccCccd..",
        "dcccbdcccCccCccd..",
        ".dccbbdcccCccCccb.",
        "..db..bcccCGGgcb..",
        ".........bcC......",
        "........bc.cC.....",
        ".......bc...cC....",
        "......bc....cC....",
        "....oob....boc....",
        "....oooo...oooo...",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCccccC...",
        ".dcccdcccCccCcoso.",
        ".dcccdcccCccCcoss.",
        ".dcccdcccCccCcoSs.",
        "..dccbdcccCccCccb.",
        "...db.bcccCGGgcb..",
        ".........bcC......",
        ".......bcc.ccC....",
        "......bc.....cC...",
        "....bcc.......cC..",
        "..oob........boc..",
        "..oooo.......oooo.",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHosoHHhhhhdhh.",
        "...hHossHhsssssss.",
        "...hHoSshsssssRess",
        "...hHHcChsssseress",
        "....hHcChSssssssss",
        "....hhhcCseeeessss",
        ".....hdhcCSsssSSS.",
        "......dccCCCCd....",
        "....ddccccCCCcd...",
        "...dcdcccCccCccd..",
        "...dcdcccCccCccd..",
        "...dcdcccCccCccd..",
        "...dcbdcccCccCccb.",
        "....dbbcccCGGgcb..",
        ".........bcC......",
        "........bccC......",
        "........bc.cC.....",
        ".......bc..cC.....",
        ".....oob..boc.....",
        ".....oooo.oooo....",
        "..................",
    ],
    [
        "..................",
        ".......hhhhh......",
        ".....hhHHHHHhh....",
        "....hHHHHHHHHHhh..",
        "...hHHHHHHHHHHHHd.",
        "...hHHHHHHhhhhdhh.",
        "...hHHHHHhsssssss.",
        "...hHHHHhsssssRess",
        "...hHHHhhsssseress",
        "....hHHhhSssssssss",
        "....hhhssseeeessss",
        ".....hdhSSSsssSSS.",
        "......dccCCCCd....",
        "....ddcccCccCcd...",
        "..dccdcccCccccCd..",
        "..dccdcccCccCoso..",
        "..dccdcccCccCoss..",
        "..dcbbdcccCccoSsb.",
        "...db.bcccCGGgcb..",
        ".........bcC......",
        ".......bcc.ccC....",
        "......bc.....cC...",
        ".....bc.......cC..",
        "...oob.......boc..",
        "...oooo......oooo.",
        "..................",
    ],
];

/// Quadro do jogador: 0/1 parado (piscada), 2-5 andando, 6 pulando, 7 caindo,
/// 8/9 ataque de espada, 10/11 mineracao com picareta (sempre em perfil,
/// virado para a direita; o render espelha para a esquerda).
pub fn player_sprite(frame: usize) -> Sprite {
    let rows = &PLAYER_FRAMES[frame.min(PLAYER_FRAMES.len() - 1)];
    Sprite::from_ascii(rows, &SKEL_PAL)
}

fn guide_sprite() -> Sprite {
    let pal = humanoid_pal(
        op(0x7a4a2a),
        op(0x9c6a3c),
        op(0xe8b58a),
        op(0x4a7a3a),
        op(0x6a9c52),
        op(0x35592b),
        op(0x5a4a3a),
        op(0x6f5c49),
        op(0x3a2a1c),
        op(0x7a5a36),
    );
    let rows: Vec<&str> = BODY_TOP.iter().chain(LEGS_IDLE.iter()).copied().collect();
    Sprite::from_ascii(&rows, &pal)
}

fn merchant_sprite() -> Sprite {
    let rows = [
        "....uuuuuuuu....",
        "...uUUuuuuuuu...",
        "..uuUUuuuugguu..",
        "..uuuuuuuuuuuu..",
        "..hhsssssssshh..",
        "..hssssssssssh..",
        "..hsssesssessh..",
        "..hssssssssssh..",
        "....ssssssss....",
        "...tttttttttt...",
        "..tTttttttttTt..",
        "..tTttttttttTt..",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "..tbbbBBbbbbts..",
        "..tttttttttttt..",
        "..ttttTTTTtttt..",
        "..ttttTttTtttt..",
        "..ttttTttTtttt..",
        "..ttttTttTtttt..",
        "..ttttTttTtttt..",
        "..tttttttttttt..",
        "..tttttttttttt..",
        "..ooooo..ooooo..",
        "..ooooo..ooooo..",
    ];
    let pal = vec![
        ('u', op(0x7a3f9a)),
        ('U', op(0xa15cc4)),
        ('g', op(0xe8c34a)),
        ('h', op(0x8a8f99)),
        ('s', op(0xe3ad82)),
        ('e', op(0x1c1418)),
        ('t', op(0x5a2f7a)),
        ('T', op(0xd9a441)),
        ('b', op(0x3a1f52)),
        ('B', op(0xe8c34a)),
        ('o', op(0x2b211c)),
    ];
    Sprite::from_ascii(&rows, &pal)
}

fn blacksmith_sprite() -> Sprite {
    let rows = [
        "....ssssssss....",
        "...ssssssssss...",
        "..ssssssssssss..",
        "..ssssssssssss..",
        "..ssssssssssss..",
        "..ssssssssssss..",
        "..ssssesssesss..",
        "..ssffssssffss..",
        "...sffffffffs...",
        "....ffffffff....",
        "...TttttttttT...",
        "..sTllllllllTs..",
        "..sTllllllllTs..",
        "..sTllllllllTs..",
        "..sTllllllllTs..",
        "...bbbbbbbbbb...",
        "...llllllllll...",
        "...llllllllll...",
        "...ppllllllpp...",
        "...ppllllllpp...",
        "...ppllllllpp...",
        "..oooo....oooo..",
        "..ooooo..ooooo..",
        "..ooooo..ooooo..",
        "................",
    ];
    let pal = vec![
        ('s', op(0xd99e73)),
        ('e', op(0x1c1418)),
        ('f', op(0x4a3324)),
        ('t', op(0x6a4030)),
        ('T', op(0x8a5a3c)),
        ('l', op(0x4a3020)),
        ('b', op(0x2a1a12)),
        ('p', op(0x3c3f52)),
        ('o', op(0x231a16)),
    ];
    Sprite::from_ascii(&rows, &pal)
}

fn cleric_sprite() -> Sprite {
    let rows = [
        "....uuuuuuuu....",
        "...uuUUuuuuuu...",
        "..uuUUuuuuuuuu..",
        "..uuuuuuuuuuuu..",
        "..uuhhhhhhhhuu..",
        "..uhsssssssshu..",
        "..uhssessesshu..",
        "..uhsssssssshu..",
        "....ssssssss....",
        "...TttttttttT...",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "..sdbbbbbbbbds..",
        "...tttttttttt...",
        "...tttttttttt...",
        "..dttttTTttttd..",
        "..dttttTTttttd..",
        "..dttttTTttttd..",
        "..dttttttttttd..",
        "..dttttttttttd..",
        "..dddddddddddd..",
        "...oooo..oooo...",
        "................",
    ];
    let pal = vec![
        ('u', op(0x3f6fb5)),
        ('U', op(0x6a9fd8)),
        ('h', op(0xe0c070)),
        ('s', op(0xf0c8a0)),
        ('e', op(0x1c1418)),
        ('t', op(0xe8e4dc)),
        ('T', op(0x6a9fd8)),
        ('d', op(0xb9c2d4)),
        ('b', op(0x3f6fb5)),
        ('o', op(0x3a2f28)),
    ];
    Sprite::from_ascii(&rows, &pal)
}

// Inimigos -----------------------------------------------------------------------

fn slime_sprite() -> Sprite {
    let rows = [
        "................",
        ".....oooooo.....",
        "...oobbbbbboo...",
        "..obBBbbbbbbbo..",
        ".obBBBbbbbbbbbo.",
        ".obBbbbbbbbbbbbo",
        ".obwwkbbbbwwkbbo",
        ".obwwkbbbbwwkbbo",
        ".obbbbbbbbbbbddo",
        "..obbbbbbbbbddo.",
        "...oobddddddoo..",
        ".....oooooo.....",
    ];
    let pal = vec![
        ('o', op(0x1d3f6e)),
        ('b', op(0x3f8fe0)),
        ('B', op(0x78b8f4)),
        ('d', op(0x2a63a8)),
        ('w', op(0xe8f4ff)),
        ('k', op(0x101820)),
    ];
    Sprite::from_ascii(&rows, &pal)
}

fn zombie_sprite() -> Sprite {
    let rows = [
        "....hhhhhhhh....",
        "...hhhhhhhhhh...",
        "..hhhhhhhhhhhh..",
        "..hhsssssssshh..",
        "..hssssssssssh..",
        "..hsrssssssrsh..",
        "..hssssssssssh..",
        "..hssskkkksssh..",
        "....ssssssss....",
        "...TttttttttT...",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "..sTttttTTttTs..",
        "..sTttttttttTs..",
        "..sTttttttttTs..",
        "...tttttttttt...",
        "...pppppppppp...",
        "...pppp..pppp...",
        "...pppp..pppp...",
        "...pppp..pppp...",
        "...pppp..pppp...",
        "...pppp..pppp...",
        "..ooooo..ooooo..",
        "..ooooo..ooooo..",
        "..ooooo..ooooo..",
    ];
    let pal = vec![
        ('h', op(0x2f2a33)),
        ('s', op(0x7fae5a)),
        ('r', op(0xe23c3c)),
        ('k', op(0x1a2320)),
        ('t', op(0x5a3f6a)),
        ('T', op(0x7a5a8e)),
        ('p', op(0x4a3a34)),
        ('o', op(0x2a1f1c)),
    ];
    Sprite::from_ascii(&rows, &pal)
}

fn bat_sprite() -> Sprite {
    let mut s = Sprite::new(16, 10);
    let wing = op(0x6a3f8a);
    let wing_hi = op(0x9a6cc0);
    let wing_d = op(0x3f2456);
    let outline = op(0x241530);
    // asas: polígonos por linha (esquerda e espelhada à direita)
    let spans: [(i32, i32, i32); 6] = [(0, 0, 0), (1, 0, 2), (2, 0, 4), (3, 1, 5), (4, 2, 5), (5, 3, 5)];
    for (y, l, r) in spans {
        for x in l..=r {
            let c = if y <= 2 { wing_hi } else if y >= 4 { wing_d } else { wing };
            s.set(x, y, c);
            s.set(15 - x, y, c);
        }
    }
    // borda inferior recortada da asa
    for (y, l, _r) in spans {
        s.set(l, y + 1, outline);
        s.set(15 - l, y + 1, outline);
    }
    for x in 0..16 {
        if s.get(x, 0)[3] > 0 {
            s.set(x, 5, wing_d);
        }
    }
    // corpo
    s.px.iter_mut().for_each(|p| {
        if *p == wing && false {
            *p = wing;
        }
    });
    for y in 1..9 {
        for x in 6..10 {
            let edge = x == 6 || x == 9 || y == 1 || y == 8;
            let c = if edge { outline } else if y <= 3 { wing_hi } else { wing };
            s.set(x, y, c);
        }
    }
    // orelhas
    s.set(6, 0, wing);
    s.set(9, 0, wing);
    // olhos
    s.set(7, 4, op(0xff5a4a));
    s.set(9, 4, op(0xff5a4a));
    s.set(8, 5, op(0x241530));
    let _ = outline;
    s
}

fn demon_sprite() -> Sprite {
    let mut s = Sprite::new(20, 20);
    let body = op(0xb8302a);
    let body_hi = op(0xe2523c);
    let body_d = op(0x7a1f22);
    let dark = op(0x2a0f14);
    let horn = op(0xe8d6b8);
    let eye = op(0xffd75e);
    for y in 0..20i32 {
        for x in 0..20i32 {
            let dx = x as f32 + 0.5 - 10.0;
            let dy = y as f32 + 0.5 - 10.0;
            // asas atrás
            let wing = dx.abs() > 4.5 && dx.abs() < 9.5 && dy > -5.0 && dy < 3.5 && dy > -5.0 + (dx.abs() - 4.5) * 0.6;
            if wing {
                let c = if dy < -2.5 { body_d } else { dark };
                s.set(x, y, c);
                continue;
            }
            let body_in = (dx / 4.6).powi(2) + ((dy - 1.5) / 6.0).powi(2) < 1.0;
            if body_in {
                let c = if dx > 1.2 || dy > 3.0 { body_d } else if dx < -0.8 && dy < -1.0 { body_hi } else { body };
                s.set(x, y, c);
            }
        }
    }
    // cabeça
    for y in 0..10i32 {
        for x in 3..17i32 {
            let dx = x as f32 + 0.5 - 10.0;
            let dy = y as f32 + 0.5 - 6.5;
            if (dx / 4.2).powi(2) + (dy / 3.8).powi(2) < 1.0 {
                let c = if dy < -1.2 && dx < 0.5 { body_hi } else if dx > 1.5 { body_d } else { body };
                s.set(x, y, c);
            }
        }
    }
    // chifres
    for i in 0..4i32 {
        s.set(6 - i / 2, 3 - i, horn);
        s.set(13 + i / 2, 3 - i, horn);
        s.set(6 - i / 2 + 1, 3 - i, horn);
        s.set(13 + i / 2 - 1, 3 - i, horn);
    }
    // olhos e boca
    s.rect(7, 6, 2, 2, eye);
    s.rect(11, 6, 2, 2, eye);
    s.set(8, 6, dark);
    s.set(12, 6, dark);
    s.rect(8, 9, 4, 1, dark);
    s.set(9, 10, dark);
    s.set(10, 10, dark);
    // contorno dos pés
    s.rect(6, 17, 3, 2, body_d);
    s.rect(11, 17, 3, 2, body_d);
    s
}


/// O Arauto das Raízes: criatura grande (mas não gigantesca), corpo de raízes
/// retorcidas, um olho vermelho no centro da cabeça, espinhos dourados e a
/// parte de baixo enterrada no chão. Olha para a direita (o renderer espelha).
fn herald_sprite() -> Sprite {
    let mut s = Sprite::new(44, 48);
    let (w, h) = (44i32, 48i32);
    let root_edge = op(0x140c10);
    let root_d = op(0x241419);
    let root = op(0x3a2226);
    let root_m = op(0x4e2c2c);
    let root_hi = op(0x6a3a34);
    let vein = op(0x8a2f36);
    let vein_hi = op(0xc04a44);
    let gold = op(0xe8c34a);
    let gold_hi = op(0xffe58a);
    let gold_d = op(0x9a7420);
    let socket = op(0x120a0e);
    let eye_dark = op(0x6a1418);
    let eye = op(0xf02a2a);
    let eye_hi = op(0xff7a4a);
    let eye_core = op(0xffd9a8);
    let pupil = op(0x2a0608);

    // 1) raízes da base (parte enterrada): leques saindo do tronco para os lados/baixo
    let bases: [((f32, f32), (f32, f32), (f32, f32), f32); 8] = [
        ((17.0, 37.0), (11.0, 52.0), (4.0, 45.0), 3.4),
        ((19.0, 39.0), (16.0, 53.0), (9.0, 49.0), 2.8),
        ((25.0, 37.0), (32.0, 52.0), (40.0, 44.0), 3.4),
        ((27.0, 39.0), (31.0, 53.0), (38.0, 49.0), 2.8),
        ((21.0, 40.0), (20.0, 54.0), (16.0, 51.0), 2.4),
        ((24.0, 40.0), (26.0, 54.0), (30.0, 50.0), 2.4),
        ((22.0, 40.0), (21.0, 52.0), (22.0, 48.0), 2.6),
        ((23.0, 40.0), (24.0, 52.0), (23.0, 48.0), 2.6),
    ];
    for &(p0, p1, p2, r) in &bases {
        for y in 30..h {
            for x in 0..w {
                let d = dist_bez(x as f32 + 0.5, y as f32 + 0.5, p0, p1, p2);
                if d < r {
                    let col = if d > r - 0.9 { root_edge } else if y > 46 { root_d } else if d > r * 0.45 { root } else { root_m };
                    s.set(x, y, col);
                }
            }
        }
    }
    // 2) braços/raízes laterais erguidos (espécie de galhos- braços)
    let arms: [((f32, f32), (f32, f32), (f32, f32), f32); 4] = [
        ((14.0, 24.0), (3.0, 25.0), (5.0, 12.0), 3.0),
        ((15.0, 22.0), (7.0, 15.0), (10.0, 7.0), 2.0),
        ((31.0, 24.0), (42.0, 26.0), (39.0, 10.0), 3.0),
        ((30.0, 22.0), (38.0, 14.0), (34.0, 6.0), 2.0),
    ];
    for &(p0, p1, p2, r) in &arms {
        for y in 2..34 {
            for x in 0..w {
                let d = dist_bez(x as f32 + 0.5, y as f32 + 0.5, p0, p1, p2);
                if d < r {
                    let col = if d > r - 0.9 { root_edge } else if d > r * 0.5 { root } else { root_hi };
                    s.set(x, y, col);
                }
            }
        }
    }
    // 3) tronco/corpo: massa de raízes entrelaçadas (elipse vertical)
    for y in 10..43i32 {
        for x in 7..38i32 {
            let dx = x as f32 + 0.5 - 22.0;
            let dy = y as f32 + 0.5 - 26.5;
            if (dx / 12.2).powi(2) + (dy / 16.0).powi(2) <= 1.0 {
                let strand = ((dx * 0.42 + (dy * 0.16).sin() * 2.2).sin() * 0.5 + 0.5);
                let col = if strand > 0.72 {
                    root_hi
                } else if strand > 0.48 {
                    root_m
                } else if strand > 0.24 {
                    root
                } else {
                    root_d
                };
                s.set(x, y, col);
            }
        }
    }
    // contorno/veios no corpo
    for y in 12..42i32 {
        for x in 8..37i32 {
            let dx = x as f32 + 0.5 - 22.0;
            let dy = y as f32 + 0.5 - 26.5;
            let e = (dx / 12.2).powi(2) + (dy / 16.0).powi(2);
            if e > 0.86 && e <= 1.0 && dx > -3.0 {
                s.set(x, y, root_edge);
            }
        }
    }
    // veios vermelhos subindo pelo tronco
    for (x0, y0, len) in [(15i32, 30i32, 9i32), (24, 32, 8), (29, 27, 9), (19, 19, 7), (27, 18, 6)] {
        let mut x = x0;
        for i in 0..len {
            let y = y0 + i;
            s.set(x, y, if i % 3 == 0 { vein_hi } else { vein });
            if i % 2 == 0 && i > 0 {
                x += if x < 22 { 1 } else { -1 };
                s.set(x, y, vein);
            }
        }
    }
    // 4) cabeça: elipse de madeira retorcida
    for y in 1..24i32 {
        for x in 8..37i32 {
            let dx = x as f32 + 0.5 - 22.0;
            let dy = y as f32 + 0.5 - 12.5;
            if (dx / 10.7).powi(2) + (dy / 10.2).powi(2) <= 1.0 {
                let e = (dx / 10.7).powi(2) + (dy / 10.2).powi(2);
                let strand = ((dx * 0.5 + dy * 0.22).sin() * 0.5 + 0.5);
                let col = if e > 0.86 {
                    root_edge
                } else if dy < -4.0 && dx < 2.0 {
                    root_hi
                } else if strand > 0.55 {
                    root_m
                } else {
                    root
                };
                s.set(x, y, col);
            }
        }
    }
    // galhos/chifres no topo da cabeça
    for &(sx, sy, ex, ey) in &[(15i32, 4i32, 10i32, 0i32), (17, 3, 15, 0), (27, 3, 30, 0), (29, 4, 34, 1)] {
        let steps = 6;
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let x = sx as f32 + (ex - sx) as f32 * f;
            let y = sy as f32 + (ey - sy) as f32 * f;
            s.set(x.round() as i32, y.round() as i32, root);
            s.set(x.round() as i32, y.round() as i32 + 1, root_d);
        }
    }
    // 5) o olho vermelho único no centro da cabeça
    for y in 4..22i32 {
        for x in 11..34i32 {
            let dx = x as f32 + 0.5 - 22.0;
            let dy = y as f32 + 0.5 - 12.5;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 6.6 {
                s.set(x, y, socket);
            }
        }
    }
    for y in 5..21i32 {
        for x in 12..33i32 {
            let dx = x as f32 + 0.5 - 22.0;
            let dy = y as f32 + 0.5 - 12.5;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 5.0 {
                let col = if d > 4.3 {
                    eye_dark
                } else if dx + dy < -2.2 {
                    eye_hi
                } else if dx + dy > 2.4 {
                    eye_dark
                } else {
                    eye
                };
                s.set(x, y, col);
            }
        }
    }
    // pupila vertical e brilho
    s.rect(21, 9, 2, 7, pupil);
    s.set(21, 12, eye_core);
    s.set(22, 12, eye_hi);
    s.set(20, 10, eye_core);
    s.set(24, 14, eye_hi);
    // pálpebra de raiz por cima do olho
    for x in 15..30i32 {
        let t = (x as f32 - 15.0) / 14.0;
        let yy = 7.0 - (t * std::f32::consts::PI).sin() * 2.0;
        s.set(x, yy.round() as i32, root_m);
        s.set(x, yy.round() as i32 - 1, root_hi);
    }
    // 6) espinhos dourados pequenos: ombros, corpo e laterais da cabeça
    let thorns: &[(i32, i32, i32)] = &[
        // (x, y, orientação: 0=cima, 1=baixo, 2=esq, 3=dir)
        (11, 19, 2), (8, 20, 2), (33, 19, 3), (36, 20, 3),
        (10, 28, 2), (9, 29, 2), (34, 28, 3), (35, 29, 3),
        (13, 35, 2), (31, 35, 3), (20, 4, 0), (24, 4, 0),
        (13, 11, 2), (31, 11, 3), (22, 0, 0),
    ];
    for &(x, y, dir) in thorns {
        match dir {
            0 => {
                s.set(x, y, gold_hi);
                s.set(x, y + 1, gold);
                s.set(x, y + 2, gold_d);
                s.set(x - 1, y + 2, gold_d);
                s.set(x + 1, y + 2, gold_d);
            }
            2 => {
                s.set(x, y, gold_hi);
                s.set(x - 1, y, gold);
                s.set(x - 2, y, gold_d);
                s.set(x - 2, y - 1, gold_d);
                s.set(x - 2, y + 1, gold_d);
            }
            3 => {
                s.set(x, y, gold_hi);
                s.set(x + 1, y, gold);
                s.set(x + 2, y, gold_d);
                s.set(x + 2, y - 1, gold_d);
                s.set(x + 2, y + 1, gold_d);
            }
            _ => {
                s.set(x, y, gold_d);
                s.set(x, y - 1, gold);
                s.set(x, y - 2, gold_hi);
            }
        }
    }
    s
}

/// Raiz que irrompe do chão (projétil ativo do ataque "Raízes").
fn root_spike_sprite() -> Sprite {
    let mut s = Sprite::new(14, 36);
    let edge = op(0x140c10);
    let dark = op(0x241419);
    let body = op(0x3e2326);
    let mid = op(0x56302c);
    let hi = op(0x7a3a32);
    let vein = op(0xb83a3a);
    let gold = op(0xe8c34a);
    let gold_hi = op(0xffe58a);
    for y in 0..36i32 {
        let t = 1.0 - y as f32 / 35.0; // 0 na base, 1 na ponta
        let cx = 7.0 + (t * 7.5 + 0.6).sin() * 1.9 * (1.0 - t * 0.4);
        let half = 1.2 + (1.0 - t) * 3.0;
        for x in 0..14i32 {
            let d = ((x as f32 + 0.5) - cx).abs();
            if d <= half {
                let col = if d > half - 0.9 {
                    edge
                } else if (x as f32 + 0.5) < cx - half * 0.3 {
                    hi
                } else if (x as f32 + 0.5) > cx + half * 0.2 {
                    dark
                } else {
                    if y % 5 == 2 && d < half * 0.5 { vein } else { body }
                };
                s.set(x, y, col);
            }
        }
    }
    // ponta afiada vermelha
    for i in 0..6 {
        s.set(7 + (i / 4), i, if i < 3 { vein } else { mid });
        s.set(6 + (i / 4), i, hi);
    }
    // espinhos dourados laterais
    for (x, y) in [(2i32, 22i32), (11, 26), (3, 29), (10, 16)] {
        s.set(x, y, gold_hi);
        s.set(x + if x < 7 { -1 } else { 1 }, y, gold);
    }
    s
}

/// Marca no chão antes da raiz sair (aviso do ataque).
fn root_mark_sprite() -> Sprite {
    let mut s = Sprite::new(16, 8);
    let crack = op(0x1a1014);
    let glow = op(0xd84038);
    let glow_hi = op(0xff7a4a);
    let dirt = op(0x3e2326);
    for y in 1..8i32 {
        for x in 0..16i32 {
            let dx = (x as f32 + 0.5 - 8.0) / 7.0;
            let dy = (y as f32 + 0.5 - 6.0) / 3.2;
            if dx * dx + dy * dy < 1.0 {
                s.set(x, y, if dx * dx + dy * dy > 0.62 { crack } else { dirt });
            }
        }
    }
    for (x, y) in [(4i32, 5i32), (5, 4), (6, 5), (7, 4), (8, 5), (9, 4), (10, 5), (11, 6), (7, 6), (8, 4)] {
        s.set(x, y, if x % 3 == 0 { glow_hi } else { glow });
    }
    s
}

/// Semente-projétil do ataque "Sementes" (dourada, com brilho vermelho).
fn seed_proj_sprite() -> Sprite {
    let mut s = Sprite::new(10, 10);
    let edge = op(0x3a2410);
    let body = op(0x8a5a2a);
    let hi = op(0xe8c34a);
    let red = op(0xff5a3a);
    for y in 0..10i32 {
        for x in 0..10i32 {
            let dx = x as f32 + 0.5 - 5.0;
            let dy = y as f32 + 0.5 - 5.0;
            // semente oval inclinada
            let rx = dx * 0.82 + dy * 0.57;
            let ry = -dx * 0.57 + dy * 0.82;
            let e = (rx / 3.4).powi(2) + (ry / 2.2).powi(2);
            if e <= 1.0 {
                let col = if e > 0.72 {
                    edge
                } else if dx + dy < -1.6 {
                    hi
                } else if dx + dy > 1.2 {
                    op(0x6a4423)
                } else {
                    body
                };
                s.set(x, y, col);
            }
        }
    }
    s.set(4, 5, red);
    s.set(5, 4, red);
    s.set(3, 4, hi);
    s
}


fn helmet_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x1a1418);
    // cúpula do capacete
    for y in 1..12i32 {
        for x in 2..14i32 {
            let dx = (x as f32 + 0.5 - 8.0) / 6.0;
            let dy = (y as f32 + 0.5 - 7.0) / 6.2;
            if dx * dx + dy * dy <= 1.0 && y < 10 {
                let col = if dx * dx + dy * dy > 0.78 {
                    edge
                } else if dx < -0.25 && dy < -0.1 {
                    hi
                } else if dx > 0.3 {
                    dark
                } else {
                    main
                };
                s.set(x, y, col);
            }
        }
    }
    // abertura do rosto (vazada) e protetores laterais
    for y in 8..13i32 {
        for x in 4..12i32 {
            s.px[(y as u32 * 16 + x as u32) as usize] = [0, 0, 0, 0];
        }
    }
    for y in 8..14i32 {
        s.set(3, y, main);
        s.set(2, y, edge);
        s.set(12, y, dark);
        s.set(13, y, edge);
    }
    // protetor nasal e crista
    s.rect(7, 8, 2, 6, main);
    s.vline(8, 8, 6, dark);
    s.set(7, 8, hi);
    s.set(7, 12, hi);
    s.hline(6, 1, 4, hi);
    s.set(7, 0, hi);
    s.set(8, 0, main);
    s.hline(3, 13, 2, dark);
    s.hline(11, 13, 2, dark);
    // detalhe no topo
    s.set(9, 2, dark);
    s.set(10, 3, dark);
    s
}

fn chestplate_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x1a1418);
    // ombros e tronco (mais largo no topo, afunilando na cintura)
    for y in 2..15i32 {
        let half = if y < 5 { 6.4 } else if y < 11 { 5.2 } else { 4.2 };
        for x in 0..16i32 {
            let dx = (x as f32 + 0.5 - 8.0).abs();
            if dx <= half {
                let col = if dx > half - 1.0 || y == 2 || y == 14 {
                    edge
                } else if dx < 1.6 && y < 6 {
                    // gola em V
                    [0, 0, 0, 0]
                } else if dx < 1.0 && x < 8 {
                    dark
                } else if dx > half - 2.6 && x < 8 {
                    hi
                } else if dx > half - 2.2 {
                    dark
                } else {
                    main
                };
                s.set(x, y, col);
            }
        }
    }
    // placas do peito e cinto
    s.rect(2, 6, 5, 6, main);
    s.rect(9, 6, 5, 6, dark);
    s.vline(8, 5, 7, dark);
    s.vline(2, 6, 6, edge);
    s.vline(13, 6, 6, edge);
    s.hline(3, 7, 3, hi);
    s.hline(3, 9, 2, hi);
    s.hline(4, 13, 8, dark);
    s.set(7, 13, hi);
    s.set(8, 13, hi);
    // rebites
    for (x, y) in [(4i32, 8i32), (11, 8), (4, 11), (11, 11)] {
        s.set(x, y, hi);
    }
    s
}

fn leggings_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x1a1418);
    // cintura
    s.rect(3, 1, 10, 3, main);
    s.hline(3, 1, 10, hi);
    s.hline(3, 3, 10, dark);
    s.vline(3, 1, 3, edge);
    s.vline(12, 1, 3, edge);
    s.set(7, 2, hi);
    s.set(8, 2, hi);
    // pernas
    for y in 4..15i32 {
        for x in 0..16i32 {
            let left = (3..8).contains(&x);
            let right = (8..13).contains(&x);
            if !(left || right) {
                continue;
            }
            // pequeno vão entre as pernas a partir da metade
            if y >= 8 && (x == 7 || x == 8) {
                continue;
            }
            let col = if x == 3 || x == 12 || (y >= 12 && (x == 7 || x == 8)) {
                edge
            } else if y >= 12 {
                // botas
                if x < 8 { hi } else { dark }
            } else if x == 4 || (x == 9 && y < 11) {
                hi
            } else if x == 6 || x == 11 {
                dark
            } else {
                main
            };
            s.set(x, y, col);
        }
    }
    // joelheiras
    s.set(5, 9, hi);
    s.set(6, 9, hi);
    s.set(9, 9, main);
    s.set(10, 9, main);
    s.set(5, 10, main);
    s.set(10, 10, dark);
    // sola das botas
    s.hline(2, 15, 5, edge);
    s.hline(9, 15, 5, edge);
    s.set(2, 13, edge);
    s.set(13, 13, edge);
    s
}


// Itens --------------------------------------------------------------------------

fn pickaxe_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let handle = op(0x7a5230);
    let handle_hi = op(0x9a6e44);
    let handle_d = op(0x3f2a18);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dh = dist_seg(px, py, 8.2, 3.6, 3.6, 13.2);
            if dh >= 1.1 && dh < 1.7 {
                s.set(x, y, handle_d);
            }
        }
    }
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dh = dist_seg(px, py, 8.2, 3.6, 3.6, 13.2);
            if dh < 1.1 {
                s.set(x, y, if (x as f32 - y as f32) < 0.5 { handle_hi } else { handle });
            }
        }
    }
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let d = dist_bez(px, py, (2.0, 6.5), (8.0, -0.5), (14.0, 6.5));
            if d < 2.35 {
                let col = if d < 0.85 {
                    hi
                } else if d < 1.75 {
                    main
                } else {
                    dark
                };
                s.set(x, y, col);
            }
        }
    }
    s
}

fn sword_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4], guard: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    let handle = op(0x7a5230);
    let handle_hi = op(0x9a6e44);
    let handle_d = op(0x3f2a18);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dh = dist_seg(px, py, 5.0, 10.4, 2.0, 13.4);
            if dh < 1.6 {
                s.set(x, y, if dh < 1.0 { if x + y > 17 { handle_hi } else { handle } } else { handle_d });
            }
            let d = dist_seg(px, py, 5.2, 9.8, 13.4, 1.6);
            if d < 2.1 {
                let side = (px - 5.2) * -0.7071 + (py - 9.8) * -0.7071;
                let col = if d < 1.5 {
                    if side > 0.3 {
                        hi
                    } else {
                        main
                    }
                } else {
                    dark
                };
                s.set(x, y, col);
            }
        }
    }
    // guarda e pomo
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dg = dist_seg(px, py, 3.2, 8.0, 8.2, 13.0);
            if dg < 1.9 {
                s.set(x, y, if dg < 1.15 { guard } else { dark });
            }
            let dp = ((px - 2.0).powi(2) + (py - 13.4).powi(2)).sqrt();
            if dp < 1.9 {
                s.set(x, y, if dp < 1.1 { guard } else { dark });
            }
        }
    }
    s
}

fn bar_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    for y in 4..12i32 {
        let l = (6 - (y - 4)).max(2);
        let r = (10 + (y - 4)).min(13);
        for x in l..=r {
            let edge = y == 4 || y == 11 || x == l || x == r;
            let c = if edge {
                dark
            } else if y <= 6 {
                if x < 8 {
                    hi
                } else {
                    main
                }
            } else if y >= 9 {
                if y == 9 && x < 9 {
                    main
                } else {
                    dark
                }
            } else {
                main
            };
            s.set(x, y, c);
        }
    }
    s.hline(5, 5, 3, hi);
    s
}

fn coin_sprite(main: [u8; 4], hi: [u8; 4], dark: [u8; 4]) -> Sprite {
    let mut s = Sprite::new(16, 16);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 8.0;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 5.6 {
                let c = if d > 4.6 {
                    dark
                } else if (dx + 1.9).powi(2) + (dy + 1.9).powi(2) < 3.4 {
                    hi
                } else if dx + dy > 2.4 {
                    dark
                } else {
                    main
                };
                s.set(x, y, c);
            }
        }
    }
    // símbolo central
    s.vline(8, 6, 4, dark);
    s.hline(6, 8, 4, dark);
    s.hline(7, 9, 3, dark);
    s
}

fn gel_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 9.0;
            let d = ((dx / 5.4).powi(2) + (dy / 4.8).powi(2)).sqrt();
            if d < 1.0 {
                let c = if d > 0.86 {
                    op(0x1c4070)
                } else if dx + dy < -2.6 {
                    op(0xa8dcff)
                } else if dx + dy < -0.8 {
                    op(0x78b8f4)
                } else if dy > 2.0 {
                    op(0x2a6fb5)
                } else {
                    op(0x4a9fe8)
                };
                s.set(x, y, c);
            }
        }
    }
    s.set(6, 7, op(0xffffff));
    s.set(5, 8, op(0xe0f2ff));
    s
}


fn mirror_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let gold = op(0xe8c34a);
    let gold_hi = op(0xffe58a);
    let gold_d = op(0x8a6a1c);
    let frame_d = op(0x4a2f14);
    // cabo/aro embaixo
    s.rect(7, 12, 2, 4, gold_d);
    s.set(8, 12, gold);
    s.set(7, 13, gold);
    s.set(7, 15, frame_d);
    s.set(8, 15, frame_d);
    s.set(6, 12, gold_d);
    s.set(9, 12, gold_d);
    // aro ovalado + vidro espelhado
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = (x as f32 + 0.5 - 8.0) / 5.9;
            let dy = (y as f32 + 0.5 - 6.8) / 6.3;
            let d = dx * dx + dy * dy;
            if d < 1.0 {
                if d > 0.72 {
                    let c = if d > 0.94 {
                        frame_d
                    } else if dx + dy < -0.45 {
                        gold_hi
                    } else if dx + dy > 0.45 {
                        gold_d
                    } else {
                        gold
                    };
                    s.set(x, y, c);
                } else {
                    let g = if dx + dy < -0.55 {
                        op(0xf4feff)
                    } else if dx + dy < -0.15 {
                        op(0xcdf0fa)
                    } else if dx + dy > 0.45 {
                        op(0x74b4d4)
                    } else {
                        op(0xa4dcef)
                    };
                    s.set(x, y, g);
                }
            }
        }
    }
    // gema no topo e brilho mágico
    s.set(8, 0, gold_hi);
    s.rect(7, 1, 3, 1, gold);
    s.set(8, 1, gold_hi);
    s.set(5, 4, op(0xffffff));
    s.set(6, 4, op(0xffffff));
    s.set(5, 5, op(0xffffff));
    s.set(10, 9, op(0xdaf8ff));
    s.set(11, 8, op(0xdaf8ff));
    s
}


/// Semente Antiga: item das cavernas usado no Altar das Raízes.
fn ancient_seed_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x3a2410);
    let body = op(0x8a5a2a);
    let dark = op(0x5a3a1c);
    let hi = op(0xe8c34a);
    let red = op(0xe83a3a);
    let red_hi = op(0xff9a6a);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 8.5;
            let rx = dx * 0.78 + dy * 0.62;
            let ry = -dx * 0.62 + dy * 0.78;
            let e = (rx / 5.4).powi(2) + (ry / 3.6).powi(2);
            if e <= 1.0 {
                let col = if e > 0.78 {
                    edge
                } else if dx + dy < -2.2 {
                    hi
                } else if dx + dy > 2.0 {
                    dark
                } else {
                    body
                };
                s.set(x, y, col);
            }
        }
    }
    // fenda vermelha pulsante no centro
    s.rect(7, 6, 2, 5, red);
    s.set(7, 7, red_hi);
    s.set(8, 8, edge);
    s.set(6, 9, red);
    s.set(9, 8, red);
    // broto/raizinha no topo
    s.set(9, 2, hi);
    s.set(10, 1, op(0xffe58a));
    s.set(11, 2, hi);
    s.set(10, 3, body);
    s
}

/// Núcleo de Raiz: orbe escuro com núcleo vermelho e raízes ao redor.
fn root_core_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x140c10);
    let root = op(0x3a2226);
    let root_hi = op(0x6a3a34);
    let red_d = op(0x7a1820);
    let red = op(0xf02a2a);
    let red_hi = op(0xff8a5a);
    let core = op(0xffd9a8);
    // raízes saindo do orbe
    for &(x, y) in &[(2i32, 3i32), (3, 4), (13, 12), (12, 13), (13, 3), (2, 12)] {
        s.set(x, y, root);
        s.set(x + if x < 8 { 1 } else { -1 }, y + if y < 8 { 1 } else { -1 }, root_hi);
    }
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 8.0;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 5.8 {
                let col = if d > 5.0 {
                    edge
                } else if d > 4.0 {
                    if dx + dy < -1.2 { root_hi } else { root }
                } else if d > 2.2 {
                    if dx + dy < -0.8 { red } else { red_d }
                } else {
                    if dx < -0.5 && dy < -0.5 { core } else { red_hi }
                };
                s.set(x, y, col);
            }
        }
    }
    s.set(8, 8, edge);
    s.set(7, 8, red_hi);
    s.set(6, 4, op(0xffffff));
    s
}

/// Coração de Raiz (acessório): coração vermelho de raiz com espinhos dourados.
fn root_heart_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let edge = op(0x2a0c10);
    let dark = op(0x6a141c);
    let body = op(0xc02a2a);
    let hi = op(0xff6a5a);
    let core = op(0xffc2a0);
    let root = op(0x3a2226);
    let gold = op(0xe8c34a);
    let gold_hi = op(0xffe58a);
    for y in 0..16i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            // formato de coração (dois lobos em cima, ponta embaixo)
            let yy = y as f32 + 0.5;
            let lobe = ((dx.abs() - 2.7).powi(2) + (yy - 5.2).powi(2)).sqrt();
            let in_lobe = lobe < 3.1;
            let in_tip = yy >= 6.0 && yy < 14.0 && dx.abs() < (14.0 - yy) * 0.78;
            if in_lobe || in_tip {
                let col = if dx < -1.5 && yy < 7.5 {
                    hi
                } else if dx > 1.5 && yy > 8.0 {
                    dark
                } else if yy < 5.0 || (yy < 6.5 && dx.abs() < 2.0) {
                    edge
                } else {
                    body
                };
                s.set(x, y, col);
            }
        }
    }
    s.set(6, 5, core);
    s.set(7, 4, core);
    s.set(6, 4, op(0xffe0d0));
    // raízes na ponta e espinhos dourados dos lados
    s.set(8, 14, root);
    s.set(7, 13, root);
    s.set(9, 13, root);
    for &(x, y) in &[(3i32, 7i32), (12, 7), (5, 11), (10, 11), (7, 1), (9, 1)] {
        s.set(x, y, gold_hi);
        s.set(x + 1, y, gold);
    }
    s
}

/// Essência de Raiz: frasco com seiva brilhante (material da Lâmina das Raízes).
fn root_essence_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let glass = oa(0xcfe8d8, 170);
    let glass_d = oa(0x7a9a86, 200);
    let cork = op(0x8a6a3a);
    let cork_hi = op(0xc09a5a);
    let sap_d = op(0x6a3a1a);
    let sap = op(0xd88a2a);
    let sap_hi = op(0xffe08a);
    let glow = op(0x9ad04a);
    // gargalo e rolha
    s.rect(6, 1, 4, 2, cork);
    s.set(6, 1, cork_hi);
    s.set(8, 2, cork_hi);
    s.rect(6, 3, 4, 2, glass);
    // corpo do frasco
    for y in 5..15i32 {
        for x in 0..16i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 10.0;
            if (dx / 5.0).powi(2) + (dy / 4.6).powi(2) <= 1.0 {
                let col = if (dx / 4.4).powi(2) + (dy / 4.0).powi(2) > 1.0 {
                    if dx < -1.0 { glass } else { glass_d }
                } else if y >= 8 {
                    if dx < -1.4 && dy < 0.5 { sap_hi } else if dx > 1.6 { sap_d } else { sap }
                } else {
                    glass
                };
                s.set(x, y, col);
            }
        }
    }
    // brilho e faísca verde-dourada
    s.set(6, 6, op(0xffffff));
    s.set(7, 6, op(0xffffff));
    s.set(5, 7, glass);
    s.set(11, 11, glow);
    s.set(10, 9, sap_hi);
    s.set(8, 12, sap_hi);
    s
}

fn potion_sprite() -> Sprite {
    let mut s = Sprite::new(16, 16);
    let glass = op(0xb8dcec);
    let glass_d = op(0x6f9ab0);
    let red = op(0xe0405a);
    let red_hi = op(0xff8a9a);
    let red_d = op(0xa82a44);
    // gargalo e cortiça
    s.rect(6, 1, 4, 2, op(0x9a6e44));
    s.rect(7, 3, 2, 2, glass);
    s.vline(8, 3, 2, glass_d);
    // corpo
    for y in 5..15i32 {
        for x in 2..14i32 {
            let dx = x as f32 + 0.5 - 8.0;
            let dy = y as f32 + 0.5 - 10.0;
            let d = ((dx / 5.4).powi(2) + (dy / 4.8).powi(2)).sqrt();
            if d < 1.0 {
                let c = if d > 0.86 {
                    glass_d
                } else if y >= 8 {
                    if dx < -1.8 && dy < 1.0 {
                        red_hi
                    } else if dx > 2.2 || dy > 3.0 {
                        red_d
                    } else {
                        red
                    }
                } else {
                    glass
                };
                s.set(x, y, c);
            }
        }
    }
    s.set(5, 7, op(0xffffff));
    s.set(6, 6, op(0xffffff));
    s
}

pub fn item_key(data: &Data, item: &str) -> String {
    if let Some(def) = data.item(item) {
        if def.is_placeable() {
            if let Some(t) = &def.tile {
                if let Some(id) = tile_by_name(t) {
                    return format!("tile:{id}");
                }
            }
        }
    }
    format!("item:{item}")
}

pub fn enemy_key(kind: crate::game::EnemyKind) -> &'static str {
    use crate::game::EnemyKind::*;
    match kind {
        Slime => "enemy:slime",
        Zombie => "enemy:zombie",
        Bat => "enemy:bat",
        Demon => "enemy:demon",
    }
}

/// Cor representativa de um tile para partículas.
pub fn tile_particle_color(tile: u8) -> [f32; 3] {
    let hex: u32 = match tile {
        DIRT => 0x7b4a2e,
        GRASS => 0x4f9a47,
        STONE => 0x787b85,
        SAND => 0xd9bf7c,
        SANDSTONE => 0xb8935c,
        SNOW => 0xe6eef7,
        WOOD => 0x79522f,
        TRUNK => 0x6b4a2a,
        LEAVES => 0x3f7d3a,
        COPPER => 0xc9733a,
        IRON => 0xd9c4ae,
        GOLD => 0xe8c34a,
        HELLSTONE => 0xff7a24,
        ASH => 0x4c4054,
        PLANKS => 0xb98a55,
        BRICKS => 0x8b8e97,
        TORCH => 0xffb347,
        WORKBENCH | ANVIL | CHEST => 0x8e653a,
        FURNACE => 0x6e7079,
        LIFE_CRYSTAL => 0xff4f7a,
        WATER => 0x3a7bd5,
        LAVA => 0xff7a1f,
        OBSIDIAN_BRICKS => 0x463665,
        MUSHROOM => 0xc2383e,
        HERB => 0x4f9a47,
        GLASS => 0xb8e2f0,
        DEAD_WOOD => 0x4a2a2c,
        ROOT => 0x5a3030,
        ALTAR => 0xd84038,
        _ => 0x888888,
    };
    [((hex >> 16) & 0xff) as f32 / 255.0, ((hex >> 8) & 0xff) as f32 / 255.0, (hex & 0xff) as f32 / 255.0]
}

/// Lista completa de sprites que compõem o atlas.
pub fn sprite_list() -> Vec<(String, Sprite)> {
    let mut list: Vec<(String, Sprite)> = Vec::new();
    for t in 0..NB_TILES {
        for v in 0..3u32 {
            list.push((format!("tile:{t}:{v}"), tile_sprite(t, v)));
        }
        if t != AIR {
            list.push((format!("tile:{t}"), tile_sprite(t, 0)));
        }
    }
    for (i, k) in PLAYER_KEYS.iter().enumerate() {
        list.push((k.to_string(), player_sprite(i)));
    }
    list.push(("npc:guide".into(), guide_sprite()));
    list.push(("npc:merchant".into(), merchant_sprite()));
    list.push(("npc:blacksmith".into(), blacksmith_sprite()));
    list.push(("npc:cleric".into(), cleric_sprite()));
    list.push(("enemy:slime".into(), slime_sprite()));
    list.push(("enemy:zombie".into(), zombie_sprite()));
    list.push(("enemy:bat".into(), bat_sprite()));
    list.push(("enemy:demon".into(), demon_sprite()));
    list.push(("boss:root_herald".into(), herald_sprite()));
    list.push(("boss:root".into(), root_spike_sprite()));
    list.push(("boss:root_mark".into(), root_mark_sprite()));
    list.push(("boss:seed".into(), seed_proj_sprite()));

    let copper = (op(0xd07a3e), op(0xf0a060), op(0x7a3f1c));
    let iron = (op(0xc9ccd6), op(0xeff2fa), op(0x6f7480));
    let gold = (op(0xe8c34a), op(0xffe58a), op(0x8a6a1c));
    let molten = (op(0xff7a24), op(0xffd75e), op(0x8a2a12));
    let wood = (op(0xa8763f), op(0xd0a06a), op(0x4c2e16));
    list.push(("item:copper_pickaxe".into(), pickaxe_sprite(copper.0, copper.1, copper.2)));
    list.push(("item:iron_pickaxe".into(), pickaxe_sprite(iron.0, iron.1, iron.2)));
    list.push(("item:gold_pickaxe".into(), pickaxe_sprite(gold.0, gold.1, gold.2)));
    list.push(("item:molten_pickaxe".into(), pickaxe_sprite(molten.0, molten.1, molten.2)));
    list.push(("item:wood_sword".into(), sword_sprite(wood.0, wood.1, wood.2, op(0x6a4423))));
    list.push(("item:copper_sword".into(), sword_sprite(copper.0, copper.1, copper.2, op(0x8a5a2e))));
    list.push(("item:iron_sword".into(), sword_sprite(iron.0, iron.1, iron.2, op(0x8a8f99))));
    list.push(("item:gold_sword".into(), sword_sprite(gold.0, gold.1, gold.2, op(0xa8852a))));
    list.push(("item:molten_sword".into(), sword_sprite(molten.0, molten.1, molten.2, op(0xb8302a))));
    list.push(("item:copper_bar".into(), bar_sprite(copper.0, copper.1, copper.2)));
    list.push(("item:iron_bar".into(), bar_sprite(iron.0, iron.1, iron.2)));
    list.push(("item:gold_bar".into(), bar_sprite(gold.0, gold.1, gold.2)));
    list.push(("item:hellstone_bar".into(), bar_sprite(molten.0, molten.1, molten.2)));
    list.push(("item:gel".into(), gel_sprite()));
    list.push(("item:mushroom".into(), tile_sprite(MUSHROOM, 0)));
    list.push(("item:herb".into(), tile_sprite(HERB, 0)));
    list.push(("item:copper_coin".into(), coin_sprite(op(0xc9733a), op(0xf0a868), op(0x7a3f1c))));
    list.push(("item:silver_coin".into(), coin_sprite(op(0xc9ccd6), op(0xf0f3fa), op(0x6f7480))));
    list.push(("item:gold_coin".into(), coin_sprite(op(0xe8c34a), op(0xffe58a), op(0x8a6a1c))));
    list.push(("item:life_crystal".into(), tile_sprite(LIFE_CRYSTAL, 0)));
    list.push(("item:healing_potion".into(), potion_sprite()));
    list.push(("item:magic_mirror".into(), mirror_sprite()));
    list.push(("item:ancient_seed".into(), ancient_seed_sprite()));
    list.push(("item:root_core".into(), root_core_sprite()));
    list.push(("item:root_heart".into(), root_heart_sprite()));
    list.push(("item:root_essence".into(), root_essence_sprite()));
    list.push(("item:root_blade".into(), sword_sprite(op(0x6a3a3a), op(0xe86a4a), op(0x2e181a), op(0xc9a23a))));
    for (name, (main, hi, dark)) in [("copper", copper), ("iron", iron), ("gold", gold)] {
        list.push((format!("item:{name}_helmet"), helmet_sprite(main, hi, dark)));
        list.push((format!("item:{name}_chestplate"), chestplate_sprite(main, hi, dark)));
        list.push((format!("item:{name}_leggings"), leggings_sprite(main, hi, dark)));
    }
    list
}

// Atlas --------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct UvRect {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

impl UvRect {
    pub fn rect(&self) -> Rect {
        Rect::from_min_max(eframe::egui::pos2(self.u0, self.v0), eframe::egui::pos2(self.u1, self.v1))
    }
    pub fn flip_x(&self) -> UvRect {
        UvRect { u0: self.u1, v0: self.v0, u1: self.u0, v1: self.v1 }
    }
    pub fn flip_y(&self) -> UvRect {
        UvRect { u0: self.u0, v0: self.v1, u1: self.u1, v1: self.v0 }
    }
}

pub struct Atlas {
    pub tex: TextureHandle,
    pub map: HashMap<String, UvRect>,
    pub sizes: HashMap<String, (f32, f32)>,
    pub fallback: UvRect,
    pub w: usize,
    pub h: usize,
}

impl Atlas {
    pub fn build(ctx: &Context) -> Atlas {
        Self::build_with(ctx, &[])
    }

    /// Monta o atlas com os sprites do jogo mais sprites extras (ex.: skins
    /// importadas, com chave `skin:<id>`).
    pub fn build_with(ctx: &Context, extra: &[(String, Sprite)]) -> Atlas {
        let mut list = sprite_list();
        list.extend(extra.iter().cloned());
        let width = 256usize;
        let pad = 1usize;
        let mut pos: Vec<(usize, usize)> = Vec::with_capacity(list.len());
        let (mut cx, mut cy, mut row_h) = (pad, pad, 0usize);
        for (_, sp) in &list {
            let w = sp.w as usize;
            let h = sp.h as usize;
            if cx + w + pad > width {
                cx = pad;
                cy += row_h + pad;
                row_h = 0;
            }
            pos.push((cx, cy));
            cx += w + pad;
            row_h = row_h.max(h);
        }
        let height = (cy + row_h + pad).next_power_of_two().max(64);
        let mut pixels = vec![[0u8; 4]; width * height];
        let mut map = HashMap::new();
        let mut sizes: HashMap<String, (f32, f32)> = HashMap::new();
        for ((name, sp), (x0, y0)) in list.iter().zip(pos.iter()) {
            sizes.insert(name.clone(), (sp.w as f32, sp.h as f32));
            for y in 0..sp.h as usize {
                for x in 0..sp.w as usize {
                    pixels[(y0 + y) * width + (x0 + x)] = sp.px[y * sp.w as usize + x];
                }
            }
            let eps = 0.0005;
            let u0 = (*x0 as f32 + eps) / width as f32;
            let v0 = (*y0 as f32 + eps) / height as f32;
            let u1 = ((*x0 + sp.w as usize) as f32 - eps) / width as f32;
            let v1 = ((*y0 + sp.h as usize) as f32 - eps) / height as f32;
            map.insert(name.clone(), UvRect { u0, v0, u1, v1 });
        }
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| *p).collect();
        let img = ColorImage::from_rgba_unmultiplied([width, height], &bytes);
        let tex = ctx.load_texture("mortalha-atlas", img, TextureOptions::NEAREST);
        let fallback = *map.get("tile:3").expect("pedra no atlas");
        Atlas {
            tex,
            map,
            sizes,
            fallback,
            w: width,
            h: height,
        }
    }

    pub fn get(&self, name: &str) -> UvRect {
        self.map.get(name).copied().unwrap_or(self.fallback)
    }

    pub fn tile(&self, tile: u8, variant: u32) -> UvRect {
        let v = variant % 3;
        self.map
            .get(&format!("tile:{tile}:{v}"))
            .copied()
            .unwrap_or(self.fallback)
    }

    /// Tamanho em pixels de arte (mundo) do sprite.
    pub fn size_of(&self, name: &str) -> (f32, f32) {
        self.sizes.get(name).copied().unwrap_or((16.0, 16.0))
    }

    pub fn tex_id(&self) -> eframe::egui::TextureId {
        self.tex.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_esperados_existem_e_tem_tamanho_valido() {
        let list = sprite_list();
        let map: HashMap<&str, &Sprite> = list.iter().map(|(n, s)| (n.as_str(), s)).collect();
        for t in 0..NB_TILES {
            for v in 0..3u32 {
                let n = format!("tile:{t}:{v}");
                let s = map.get(n.as_str()).unwrap_or_else(|| panic!("faltou {n}"));
                assert_eq!((s.w, s.h), (16, 16), "{n}");
            }
        }
        for n in PLAYER_KEYS {
            let s = map.get(n).unwrap_or_else(|| panic!("faltou {n}"));
            assert_eq!((s.w, s.h), (18, 26), "{n}");
            let opaque = s.px.iter().filter(|p| p[3] > 0).count();
            assert!(opaque > 120, "{n} tem poucos pixels: {opaque}");
        }
        // todos os quadros precisam ser diferentes entre si (exceto par caindo/pulando
        // não: até esses diferem pelas pernas)
        let frames: Vec<Vec<[u8; 4]>> = PLAYER_KEYS.iter().map(|n| map[*n].px.clone()).collect();
        for a in 0..frames.len() {
            for b in a + 1..frames.len() {
                assert_ne!(frames[a], frames[b], "quadros {} e {} iguais", PLAYER_KEYS[a], PLAYER_KEYS[b]);
            }
        }
        let d = Data::load().unwrap();
        for it in &d.items {
            let key = item_key(&d, &it.id);
            assert!(map.contains_key(key.as_str()), "sem sprite para {} ({key})", it.id);
        }
        for n in ["npc:guide", "npc:merchant", "npc:blacksmith", "npc:cleric", "enemy:slime", "enemy:zombie", "enemy:bat", "enemy:demon"] {
            let s = map.get(n).unwrap_or_else(|| panic!("faltou {n}"));
            let opaque = s.px.iter().filter(|p| p[3] > 0).count();
            assert!(opaque > 40, "{n} tem poucos pixels: {opaque}");
        }
        // chefe e seus projéteis
        let herald = map.get("boss:root_herald").expect("sprite do Arauto das Raízes");
        assert_eq!((herald.w, herald.h), (44, 48), "Arauto 44x48");
        let opaque = herald.px.iter().filter(|p| p[3] > 0).count();
        assert!(opaque > 900, "Arauto com poucos pixels: {opaque}");
        for n in ["boss:root", "boss:root_mark", "boss:seed"] {
            let s = map.get(n).unwrap_or_else(|| panic!("faltou {n}"));
            assert!(s.px.iter().filter(|p| p[3] > 0).count() > 20, "{n} vazio");
        }
        for n in ["item:copper_helmet", "item:copper_chestplate", "item:copper_leggings", "item:iron_helmet", "item:iron_chestplate", "item:iron_leggings", "item:gold_helmet", "item:gold_chestplate", "item:gold_leggings"] {
            let s = map.get(n).unwrap_or_else(|| panic!("faltou {n}"));
            let opaque = s.px.iter().filter(|p| p[3] > 0).count();
            assert!(opaque > 55, "{n} tem poucos pixels: {opaque}");
        }
        for n in ["item:ancient_seed", "item:root_core", "item:root_heart", "item:root_essence", "item:root_blade"] {
            let s = map.get(n).unwrap_or_else(|| panic!("faltou {n}"));
            let opaque = s.px.iter().filter(|p| p[3] > 0).count();
            assert!(opaque > 25, "{n} tem poucos pixels: {opaque}");
        }
        // personagens com 16 colunas
        for n in ["npc:guide", "npc:merchant", "npc:blacksmith", "npc:cleric", "enemy:slime", "enemy:zombie"] {
            assert_eq!(map[n].w, 16, "{n}");
        }
        // o esqueleto em perfil tem 18 colunas
        for (i, rows) in PLAYER_FRAMES.iter().enumerate() {
            for (y, r) in rows.iter().enumerate() {
                assert_eq!(r.chars().count(), 18, "player quadro {i} linha {y}: {r:?}");
            }
        }
        assert_eq!(map["npc:merchant"].h, 25, "mercador com 25 linhas");
        assert_eq!(map["npc:blacksmith"].h, 25, "ferreiro com 25 linhas");
        assert_eq!(map["npc:cleric"].h, 25, "curandeira com 25 linhas");
        assert_eq!(map["enemy:zombie"].h, 25, "zumbi com 25 linhas");
        assert_eq!(map["enemy:slime"].h, 12, "slime com 12 linhas");
        // cada linha das ascii arts dos personagens precisa ter 16 colunas
        for (label, rows) in [
            ("player", BODY_TOP.iter().chain(LEGS_IDLE.iter()).copied().collect::<Vec<_>>()),
            ("walkA", LEGS_WALK_A.to_vec()),
        ] {
            for (i, r) in rows.iter().enumerate() {
                assert_eq!(r.chars().count(), 16, "{label} linha {i}: {r:?}");
            }
        }
        let s = map["item:copper_pickaxe"];
        assert_eq!((s.w, s.h), (16, 16));
        let s = map["enemy:demon"];
        assert_eq!((s.w, s.h), (20, 20));
        let s = map["item:life_crystal"];
        assert!(s.px.iter().filter(|p| p[3] > 0).count() > 40);
    }
}
