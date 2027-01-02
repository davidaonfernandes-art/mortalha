//! Renderização do mundo: cenário (céu, sol/lua, montanhas), tiles, entidades,
//! iluminação suave por vértices e efeitos.

use crate::game::{BossProjKind, BossState, Game};
use crate::sprites::{enemy_key, item_key, tile_particle_color, Atlas, UvRect};
use crate::theme;
use crate::world::*;
use eframe::egui::epaint::Vertex;
use eframe::egui::{self, pos2, Color32, Mesh, Painter, Pos2, Rect, Shape, TextureId};

/// Pixels de tela por pixel do mundo (1 tile = 16 px de mundo = 40 px na tela).
pub const SCALE: f32 = 2.5;

pub fn mixc(a: Color32, b: Color32, t: f32) -> Color32 {
    theme::mix(a, b, t)
}

pub fn rgba(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

// Câmera -------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Camera {
    pub fn new(g: &Game, rect: Rect) -> Self {
        let mut c = Camera {
            x: g.player.cx(),
            y: g.player.cy() - 8.0,
            zoom: 1.0,
        };
        c.clamp(g, rect);
        c
    }

    pub fn scale(&self) -> f32 {
        SCALE * self.zoom
    }

    pub fn clamp(&mut self, g: &Game, rect: Rect) {
        let s = self.scale();
        let half_w = rect.width() * 0.5 / s;
        let half_h = rect.height() * 0.5 / s;
        let ww = g.world.w as f32 * TILE;
        let wh = g.world.h as f32 * TILE;
        if ww > half_w * 2.0 {
            self.x = self.x.clamp(half_w, ww - half_w);
        } else {
            self.x = ww * 0.5;
        }
        if wh > half_h * 2.0 {
            self.y = self.y.clamp(half_h, wh - half_h);
        } else {
            self.y = wh * 0.5;
        }
    }

    pub fn follow(&mut self, g: &Game, rect: Rect, dt: f32) {
        let tx = g.player.cx();
        let ty = g.player.cy() - 8.0;
        let k = 1.0 - (-9.0 * dt).exp();
        self.x += (tx - self.x) * k;
        self.y += (ty - self.y) * k;
        self.clamp(g, rect);
    }

    #[inline]
    pub fn to_screen(&self, rect: Rect, wx: f32, wy: f32) -> Pos2 {
        let s = self.scale();
        pos2(rect.center().x + (wx - self.x) * s, rect.center().y + (wy - self.y) * s)
    }

    #[inline]
    pub fn to_world(&self, rect: Rect, sp: Pos2) -> (f32, f32) {
        let s = self.scale();
        (self.x + (sp.x - rect.center().x) / s, self.y + (sp.y - rect.center().y) / s)
    }

    /// (tx0, ty0, tx1, ty1) inclusivos, com 1 tile de folga em cada lado.
    pub fn visible_tiles(&self, rect: Rect) -> (i32, i32, i32, i32) {
        let s = self.scale();
        let hw = rect.width() * 0.5 / s;
        let hh = rect.height() * 0.5 / s;
        (
            ((self.x - hw) / TILE).floor() as i32 - 1,
            ((self.y - hh) / TILE).floor() as i32 - 1,
            ((self.x + hw) / TILE).ceil() as i32 + 1,
            ((self.y + hh) / TILE).ceil() as i32 + 1,
        )
    }

    /// Retângulo na tela ocupado por um tile (com pequena sobreposição anti-fresta).
    pub fn tile_rect(&self, rect: Rect, tx: i32, ty: i32) -> Rect {
        let s = self.scale();
        let p = self.to_screen(rect, tx as f32 * TILE, ty as f32 * TILE);
        let size = TILE * s;
        Rect::from_min_size(p, egui::vec2(size + 0.45, size + 0.45))
    }
}

// Utilitários de desenho ---------------------------------------------------------

#[inline]
pub fn draw_uv(painter: &Painter, atlas: &Atlas, uv: UvRect, rect: Rect, tint: Color32, flip_x: bool) {
    let uvr = if flip_x { uv.flip_x() } else { uv };
    painter.image(atlas.tex_id(), rect, uvr.rect(), tint);
}

/// Desenha um quadrilátero texturizado rotacionado (usado para balançar a arma).
pub fn quad_rot(painter: &Painter, tex: TextureId, uv: Rect, center: Pos2, size: egui::Vec2, angle: f32, tint: Color32) {
    let (s, c) = angle.sin_cos();
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let corner = |dx: f32, dy: f32| Pos2::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c);
    let p = [corner(-hx, -hy), corner(hx, -hy), corner(hx, hy), corner(-hx, hy)];
    let u = [
        pos2(uv.left(), uv.top()),
        pos2(uv.right(), uv.top()),
        pos2(uv.right(), uv.bottom()),
        pos2(uv.left(), uv.bottom()),
    ];
    let mut mesh = Mesh::with_texture(tex);
    for i in 0..4 {
        mesh.vertices.push(Vertex {
            pos: p[i],
            uv: u[i],
            color: tint,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

fn tile_variant(tx: i32, ty: i32) -> u32 {
    let h = (tx as u32).wrapping_mul(73_856_093) ^ (ty as u32).wrapping_mul(19_349_663);
    (h >> 8) % 3
}

fn hash_f(i: u32) -> f32 {
    let mut r = Rng::new(i as u64 * 0x9E37_79B9 + 7);
    r.f32()
}

// Cenário ------------------------------------------------------------------------

pub fn sky_colors(daylight: f32, time: f32, day_len: f32) -> (Color32, Color32, f32) {
    let day_f = ((daylight - 0.14) / 0.86).clamp(0.0, 1.0);
    let mut top = mixc(Color32::from_rgb(0x07, 0x0b, 0x1c), Color32::from_rgb(0x2f, 0x6f, 0xbd), day_f);
    let mut horizon = mixc(Color32::from_rgb(0x16, 0x23, 0x3f), Color32::from_rgb(0x9f, 0xd3, 0xf0), day_f);
    if time < day_len {
        let tn = time / day_len;
        let dawn = ((0.16 - tn) / 0.16).max(0.0);
        let dusk = ((tn - 0.84) / 0.16).max(0.0);
        let sunset = (dawn + dusk).clamp(0.0, 1.0);
        horizon = mixc(horizon, Color32::from_rgb(0xf0, 0x8a, 0x4a), sunset * 0.55);
        top = mixc(top, Color32::from_rgb(0x7a, 0x4a, 0x8a), sunset * 0.25);
    }
    (top, horizon, day_f)
}

pub fn paint_background(painter: &Painter, g: &Game, cam: &Camera, rect: Rect, daylight: f32, t: f32) {
    let scale = cam.scale();
    let (day_len, night_len) = (g.data.config.day_length, g.data.config.night_length);
    let cycle = day_len + night_len;
    let time = g.world.time.rem_euclid(cycle);
    let (sky_top, sky_horizon, day_f) = sky_colors(daylight, time, day_len);
    let cam_tx = ((cam.x / TILE) as i32).clamp(0, g.world.w as i32 - 1) as usize;
    let surf = g.world.surface_at[cam_tx] as f32;

    let cave = Color32::from_rgb(0x0f, 0x0c, 0x14);
    let hell_top = Color32::from_rgb(0x2c, 0x0a, 0x0a);
    let hell_bot = Color32::from_rgb(0x5c, 0x17, 0x08);

    // gradiente vertical em faixas
    let bands = 72;
    let band_h = rect.height() / bands as f32;
    for i in 0..bands {
        let y_mid = rect.top() + (i as f32 + 0.5) * band_h;
        let wy_tile = (cam.y + (y_mid - rect.center().y) / scale) / TILE;
        let col = if wy_tile >= HELL_Y as f32 {
            let f = ((wy_tile - HELL_Y as f32) / 48.0).clamp(0.0, 1.0);
            mixc(hell_top, hell_bot, f)
        } else if wy_tile >= surf - 1.5 {
            let u = ((wy_tile - (surf - 1.5)) / 16.0).clamp(0.0, 1.0);
            mixc(sky_horizon, cave, u * u * (3.0 - 2.0 * u))
        } else {
            let s = ((surf - 1.5 - wy_tile) / 34.0).clamp(0.0, 1.0);
            mixc(sky_horizon, sky_top, s)
        };
        let r = Rect::from_min_size(pos2(rect.left(), rect.top() + i as f32 * band_h), egui::vec2(rect.width(), band_h + 0.6));
        painter.rect_filled(r, 0.0, col);
    }

    let horizon_y = rect.center().y + (surf * TILE - cam.y) * scale;
    let sky_visible = horizon_y > rect.top() + 10.0;

    // estrelas (à noite)
    if sky_visible && day_f < 0.98 {
        let star_alpha = (1.0 - day_f) * 0.95;
        for i in 0..130u32 {
            let x0 = hash_f(i * 3 + 1);
            let y0 = hash_f(i * 3 + 2);
            let ph = hash_f(i * 3 + 3) * 6.28;
            let period = rect.width() * 1.4;
            let sx = rect.left() + (x0 * period - cam.x * 0.02).rem_euclid(period) - rect.width() * 0.2;
            let sy = horizon_y - 30.0 - y0 * rect.height() * 0.78;
            if sx < rect.left() - 4.0 || sx > rect.right() || sy < rect.top() || sy > horizon_y - 8.0 {
                continue;
            }
            let tw = 0.55 + 0.45 * (t * 1.8 + ph).sin();
            let a = star_alpha * tw;
            let size = if i % 11 == 0 { 3.5 } else if i % 3 == 0 { 2.6 } else { 2.0 };
            painter.rect_filled(Rect::from_min_size(pos2(sx, sy), egui::vec2(size, size)), 0.0, Color32::from_rgba_unmultiplied(0xdf, 0xe8, 0xff, (a * 255.0) as u8));
        }
    }

    // sol / lua em arco
    if horizon_y > rect.top() - 40.0 {
        if time < day_len {
            let p = ((time / day_len) * 0.92 + 0.04).clamp(0.0, 1.0);
            let sx = rect.left() - 90.0 + p * (rect.width() + 180.0);
            let sy = horizon_y - (p * std::f32::consts::PI).sin() * rect.height() * 0.60 - 16.0;
            if sy < horizon_y + 10.0 {
                let glow = Color32::from_rgba_unmultiplied(0xff, 0xd7, 0x6a, (40.0 * day_f) as u8);
                painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(74.0, 74.0)), 6.0, glow);
                painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(42.0, 42.0)), 2.0, Color32::from_rgb(0xff, 0xb3, 0x47));
                painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(32.0, 32.0)), 2.0, Color32::from_rgb(0xff, 0xe0, 0x8a));
                painter.rect_filled(Rect::from_center_size(pos2(sx - 3.0, sy - 3.0), egui::vec2(16.0, 16.0)), 1.0, Color32::from_rgb(0xff, 0xf6, 0xd0));
            }
        } else {
            let p = (((time - day_len) / night_len) * 0.92 + 0.04).clamp(0.0, 1.0);
            let sx = rect.left() - 90.0 + p * (rect.width() + 180.0);
            let sy = horizon_y - (p * std::f32::consts::PI).sin() * rect.height() * 0.55 - 16.0;
            if sy < horizon_y + 10.0 {
                let glow = Color32::from_rgba_unmultiplied(0xbf, 0xd4, 0xff, 26);
                painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(76.0, 76.0)), 8.0, glow);
                painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(36.0, 36.0)), 2.0, Color32::from_rgb(0xdf, 0xe8, 0xf5));
                painter.rect_filled(Rect::from_center_size(pos2(sx - 6.0, sy - 4.0), egui::vec2(10.0, 10.0)), 1.0, Color32::from_rgb(0xb9, 0xc8, 0xdf));
                painter.rect_filled(Rect::from_center_size(pos2(sx + 5.0, sy + 7.0), egui::vec2(8.0, 8.0)), 1.0, Color32::from_rgb(0xb9, 0xc8, 0xdf));
                // sombra crescente
                painter.rect_filled(Rect::from_center_size(pos2(sx + 11.0, sy - 8.0), egui::vec2(30.0, 30.0)), 2.0, Color32::from_rgb(0x0b, 0x11, 0x25));
            }
        }
    }

    // nuvens
    if sky_visible && day_f > 0.1 {
        for i in 0..6u32 {
            let x0 = hash_f(i * 5 + 11);
            let y0 = hash_f(i * 5 + 12);
            let speed = 5.0 + hash_f(i * 5 + 13) * 9.0;
            let period = rect.width() * 1.5;
            let sx = rect.left() + (x0 * period + t * speed - cam.x * 0.05).rem_euclid(period) - rect.width() * 0.25;
            let sy = horizon_y - 110.0 - y0 * rect.height() * 0.5;
            if sy < rect.top() + 8.0 || sy > horizon_y - 60.0 {
                continue;
            }
            let a = (0.16 + 0.26 * day_f) * 255.0;
            let c = Color32::from_rgba_unmultiplied(0xff, 0xf2, 0xf6, a as u8);
            painter.rect_filled(Rect::from_min_size(pos2(sx, sy), egui::vec2(86.0, 14.0)), 3.0, c);
            painter.rect_filled(Rect::from_min_size(pos2(sx + 14.0, sy - 11.0), egui::vec2(52.0, 13.0)), 3.0, c);
            painter.rect_filled(Rect::from_min_size(pos2(sx + 30.0, sy - 20.0), egui::vec2(28.0, 11.0)), 3.0, c);
        }
    }

    // montanhas em parallax
    if horizon_y > rect.top() - 80.0 {
        let layers: [(f32, Color32, Color32, f32, f32, u64, f32); 3] = [
            (0.14, Color32::from_rgb(0x6b, 0x8d, 0xb3), Color32::from_rgb(0x0d, 0x14, 0x26), 74.0, 0.0042, 0x11, 10.0),
            (0.30, Color32::from_rgb(0x4a, 0x70, 0x82), Color32::from_rgb(0x0a, 0x11, 0x1f), 54.0, 0.0075, 0x22, 26.0),
            (0.52, Color32::from_rgb(0x33, 0x58, 0x55), Color32::from_rgb(0x08, 0x0e, 0x18), 38.0, 0.013, 0x33, 42.0),
        ];
        for (par, day_c, night_c, amp, freq, salt, base_off) in layers {
            let col = mixc(night_c, day_c, day_f);
            let y_base = horizon_y + base_off;
            let mut sx = rect.left();
            while sx < rect.right() {
                let world_x = ((sx - rect.center().x) / scale + cam.x) * par * freq;
                let n = noise1(world_x, salt) * 0.62 + noise1(world_x * 2.4 + 3.0, salt ^ 0x99) * 0.38;
                let top = y_base - amp * (0.2 + n);
                painter.rect_filled(Rect::from_min_max(pos2(sx, top), pos2(sx + 11.0, horizon_y + 320.0)), 0.0, col);
                sx += 10.0;
            }
        }
    }

    // brasas flutuantes no Inferno
    let cam_ty = cam.y / TILE;
    if cam_ty > HELL_Y as f32 - 14.0 {
        let h = rect.height();
        for i in 0..60u32 {
            let x0 = hash_f(i * 7 + 101);
            let y0 = hash_f(i * 7 + 102);
            let sp = 14.0 + hash_f(i * 7 + 103) * 26.0;
            let sx = rect.left() + x0 * rect.width() + (t * 0.8 + i as f32).sin() * 10.0;
            let sy = rect.bottom() - (y0 * h + t * sp).rem_euclid(h);
            let w = 2.0 + hash_f(i * 7 + 104) * 2.0;
            let a = (0.35 + 0.45 * ((t * 2.0 + i as f32).sin() * 0.5 + 0.5)) * 255.0;
            let c = if i % 3 == 0 { Color32::from_rgba_unmultiplied(0xff, 0xd7, 0x5e, a as u8) } else { Color32::from_rgba_unmultiplied(0xff, 0x8a, 0x2e, a as u8) };
            painter.rect_filled(Rect::from_center_size(pos2(sx, sy), egui::vec2(w, w)), 0.0, c);
        }
    }
}

// Água ---------------------------------------------------------------------------

/// Quadrilátero com gradiente vertical (usado no corpo da água).
fn water_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

fn water_cell_hash(tx: i32, ty: i32) -> u32 {
    (tx as u32).wrapping_mul(73_856_093) ^ (ty as u32).wrapping_mul(19_349_663) ^ 0x51A7_3B21
}

/// Célula de ar entre uma fonte que está caindo e a água logo abaixo. Como a
/// simulação move pacotes discretos de água, no meio da queda pode haver um
/// ou mais tiles vazios entre dois trechos molhados; a renderização preenche
/// esse vão com a coluna da cascata para que ela pareça contínua.
fn water_fall_bridge(g: &Game, tx: i32, ty: i32) -> Option<u8> {
    let w = g.world.w as i32;
    let h = g.world.h as i32;
    if tx < 0 || ty < 0 || tx >= w || ty >= h {
        return None;
    }
    let idx = |y: i32| y as usize * g.world.w + tx as usize;
    if g.world.tiles[idx(ty)] != AIR {
        return None;
    }
    let mut src = 0u8;
    for d in 1..=16 {
        let y = ty - d;
        if y < 0 {
            break;
        }
        let j = idx(y);
        match g.world.tiles[j] {
            WATER => {
                if g.world.water_flow[j] && g.world.water[j] > 0 {
                    src = g.world.water[j];
                }
                break;
            }
            AIR => {}
            _ => break,
        }
    }
    if src == 0 {
        return None;
    }
    let mut lands = false;
    for d in 1..=16 {
        let y = ty + d;
        if y >= h {
            break;
        }
        let j = idx(y);
        match g.world.tiles[j] {
            WATER => {
                lands = true;
                break;
            }
            AIR => {}
            _ => break,
        }
    }
    if lands {
        Some(src)
    } else {
        None
    }
}

/// Desenha a água com quantidade por tile: poças com superfície proporcional
/// ao preenchimento, ondas sutis e quedas contínuas. É desenhada depois dos
/// blocos e antes da escuridão, então a iluminação subterrânea se aplica igual.
fn draw_water_pass(
    painter: &Painter,
    rect: Rect,
    g: &Game,
    cam: &Camera,
    tx0: i32,
    ty0: i32,
    tx1: i32,
    ty1: i32,
    t: f32,
) {
    let scale = cam.scale();
    let px = scale; // 1 pixel de arte em pixels de tela
    let size = TILE * scale;
    let w = g.world.w as i32;
    let h = g.world.h as i32;

    for ty in ty0..=ty1 {
        if ty < 0 || ty >= h {
            continue;
        }
        for tx in tx0..=tx1 {
            if tx < 0 || tx >= w {
                continue;
            }
            let level_raw = g.world.water_level(tx as usize, ty as usize);
            let idx = ty as usize * g.world.w + tx as usize;
            let flow_raw = level_raw > 0 && g.world.water_flow[idx];
            let (level, flow, actual) = if level_raw > 0 {
                (level_raw, flow_raw, true)
            } else if let Some(src) = water_fall_bridge(g, tx, ty) {
                (src, true, false)
            } else {
                continue;
            };
            let p = cam.to_screen(rect, tx as f32 * TILE, ty as f32 * TILE);
            let r = Rect::from_min_size(p, egui::vec2(size, size));
            let frac = (level as f32 / WATER_MAX as f32).clamp(0.0, 1.0);
            let above = if ty > 0 { g.world.water_level(tx as usize, (ty - 1) as usize) } else { 0 };
            let below = if ty + 1 < h { g.world.water_level(tx as usize, (ty + 1) as usize) } else { 0 };
            let left = if tx > 0 { g.world.water_level((tx - 1) as usize, ty as usize) } else { 0 };
            let right = if tx + 1 < w { g.world.water_level((tx + 1) as usize, ty as usize) } else { 0 };
            let cell_h = water_cell_hash(tx, ty);
            let edge_w = (0.55 * px).max(1.1);

            if flow {
                // ── queda d'água: coluna contínua com veios animados ──────────
                let base_a = (132.0 + 58.0 * frac) as u8;
                painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0x3f, 0x82, 0xd8, base_a));
                // veios verticais que descem e se repetem, dando sensação de fluxo
                for k in 0..3u32 {
                    let xf = match k {
                        0 => 0.26,
                        1 => 0.50,
                        _ => 0.73,
                    };
                    let jitter = (hash_f(cell_h ^ (k * 7919)) - 0.5) * 0.10;
                    let sw = if k == 1 { 0.14 } else { 0.075 } * size;
                    let x0 = r.left() + (xf + jitter) * size - sw * 0.5;
                    let dash_h = size * (0.26 + 0.08 * ((cell_h >> (k * 3)) & 3) as f32 / 3.0);
                    let period = size - dash_h;
                    let phase = hash_f(cell_h ^ (k * 104_729));
                    let y0 = r.top() + ((t * (1.35 + 0.18 * k as f32) + phase + tx as f32 * 0.13 + ty as f32 * 0.31).rem_euclid(1.0)) * period;
                    let dr = Rect::from_min_size(pos2(x0, y0), egui::vec2(sw, dash_h));
                    let a = (52.0 + 36.0 * frac) as u8;
                    painter.rect_filled(dr, 0.0, Color32::from_rgba_unmultiplied(0xbf, 0xe3, 0xff, a));
                }
                // borda superior iluminada apenas na nascente real da queda
                if actual && above == 0 {
                    let top_h = (0.9 * px).min(size);
                    painter.rect_filled(
                        Rect::from_min_size(r.left_top(), egui::vec2(size, top_h)),
                        0.0,
                        Color32::from_rgba_unmultiplied(0xaf, 0xd9, 0xff, 150),
                    );
                }
                // bordas laterais discretas quando há ar dos lados
                if left == 0 {
                    painter.rect_filled(Rect::from_min_size(r.left_top(), egui::vec2(edge_w, size)), 0.0, Color32::from_rgba_unmultiplied(0x1e, 0x4a, 0x95, 85));
                }
                if right == 0 {
                    painter.rect_filled(Rect::from_min_size(pos2(r.right() - edge_w, r.top()), egui::vec2(edge_w, size)), 0.0, Color32::from_rgba_unmultiplied(0x1e, 0x4a, 0x95, 85));
                }
                continue;
            }

            // ── poça / corpo d'água: preenche de baixo para cima ─────────────
            let fill_h = (size * frac).max(1.0).min(size);
            let top_y = r.bottom() - fill_h;
            let body = Rect::from_min_size(pos2(r.left(), top_y), egui::vec2(size, fill_h));
            let surface = above == 0;
            let full = level >= WATER_MAX;

            if full && !surface {
                // interior de uma coluna cheia: cor uniforme (sem faixas entre tiles)
                let deep_a = (0.78 + 0.12 * ((ty as f32 * 0.7 + t * 0.6).sin() * 0.5 + 0.5)) * 205.0;
                painter.rect_filled(body, 0.0, Color32::from_rgba_unmultiplied(0x30, 0x6a, 0xc0, deep_a as u8));
                // pequenos reflexos internos muito sutis
                for k in 0..2u32 {
                    let ph = hash_f(cell_h ^ (k * 3571));
                    let gx = r.left() + (0.15 + 0.6 * ph) * size + (t * 0.35 + ph * 6.0).sin() * 0.06 * size;
                    let gy = r.top() + (0.25 + 0.5 * hash_f(cell_h ^ (k * 911))) * size;
                    let gr = Rect::from_min_size(pos2(gx, gy), egui::vec2(size * 0.20, (0.5 * px).max(1.0)));
                    let a = (14.0 + 10.0 * ((t * 1.1 + ph * 9.0).sin() * 0.5 + 0.5)) as u8;
                    painter.rect_filled(gr.intersect(body), 0.0, Color32::from_rgba_unmultiplied(0x9f, 0xcf, 0xff, a));
                }
            } else {
                // superfície (parcial ou topo de coluna cheia): gradiente suave
                let top_col = Color32::from_rgba_unmultiplied(0x58, 0x9e, 0xe8, 200);
                let bot_col = Color32::from_rgba_unmultiplied(0x2b, 0x62, 0xb8, 212);
                water_gradient(painter, body, top_col, bot_col);
            }

            if surface {
                // linha de superfície com pequena ondulação coerente entre tiles
                let segs = 4usize;
                let seg_w = size / segs as f32;
                let wave_h = (fill_h * 0.35).clamp(1.0, 1.15 * px);
                for s in 0..segs {
                    let art_x = tx as f32 * 16.0 + (s as f32 + 0.5) * 4.0;
                    let ph = art_x * 0.21 + t * 2.2;
                    let wave = (ph.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
                    let a = (92.0 + 112.0 * wave) as u8;
                    let hh = (wave_h * (0.72 + 0.28 * wave)).min(fill_h).max(1.0);
                    let sr = Rect::from_min_size(pos2(r.left() + s as f32 * seg_w, top_y), egui::vec2(seg_w + 0.25, hh));
                    painter.rect_filled(sr, 0.0, Color32::from_rgba_unmultiplied(0xb9, 0xe0, 0xff, a));
                }
                // brilhos deslizando de leve sobre a superfície
                if level >= 4 {
                    let n = if level >= 10 { 2 } else { 1 };
                    for k in 0..n {
                        let ph = hash_f(cell_h ^ (k * 6151 + 17));
                        let gl_w = size * (0.10 + 0.06 * ph);
                        let travel = ((t * 0.22 + ph * 3.0).sin() * 0.5 + 0.5) * 0.55;
                        let gx = r.left() + size * (0.18 + travel);
                        let gy = (top_y + (0.55 * px)).min(r.bottom() - 1.0);
                        let a = (60.0 + 75.0 * ((t * 1.7 + ph * 7.0).sin() * 0.5 + 0.5)) as u8;
                        let gr = Rect::from_min_size(pos2(gx, gy), egui::vec2(gl_w, (0.5 * px).max(1.0)));
                        painter.rect_filled(gr.intersect(body), 0.0, Color32::from_rgba_unmultiplied(0xd6, 0xee, 0xff, a));
                    }
                }
            }

            // borda inferior mais escura quando a água repousa sobre algo
            if below == 0 && level < WATER_MAX {
                let bh = (0.55 * px).min(fill_h);
                painter.rect_filled(
                    Rect::from_min_size(pos2(r.left(), r.bottom() - bh), egui::vec2(size, bh)),
                    0.0,
                    Color32::from_rgba_unmultiplied(0x1d, 0x48, 0x92, 105),
                );
            }
            // bordas laterais discretas só contra o ar (sem costura entre águas)
            if left == 0 {
                painter.rect_filled(
                    Rect::from_min_size(pos2(r.left(), top_y), egui::vec2(edge_w, fill_h)),
                    0.0,
                    Color32::from_rgba_unmultiplied(0x1e, 0x4a, 0x95, 80),
                );
            }
            if right == 0 {
                painter.rect_filled(
                    Rect::from_min_size(pos2(r.right() - edge_w, top_y), egui::vec2(edge_w, fill_h)),
                    0.0,
                    Color32::from_rgba_unmultiplied(0x1e, 0x4a, 0x95, 80),
                );
            }
        }
    }
}

// Mundo --------------------------------------------------------------------------

/// Desenha o quadro completo do jogo dentro de `rect`.
pub fn draw_world(
    painter: &Painter,
    rect: Rect,
    g: &Game,
    cam: &Camera,
    atlas: &Atlas,
    t: f32,
    cursor_world: Option<(f32, f32)>,
    show_cursor: bool,
    skin: &crate::skins::Skin,
) {
    let (day_len, night_len) = (g.data.config.day_length, g.data.config.night_length);
    let (daylight, _is_night) = g.world.daylight(day_len, night_len);
    let scale = cam.scale();

    paint_background(painter, g, cam, rect, daylight, t);

    // tiles
    let (tx0, ty0, tx1, ty1) = cam.visible_tiles(rect);
    for ty in ty0..=ty1 {
        if ty < 0 || ty as usize >= g.world.h {
            continue;
        }
        for tx in tx0..=tx1 {
            if tx < 0 || tx as usize >= g.world.w {
                continue;
            }
            let tile = g.world.get(tx as usize, ty as usize);
            if tile == AIR {
                continue;
            }
            // a água tem passe próprio (quantidade por tile); os demais tiles
            // continuam vindo do atlas procedural
            if tile == WATER {
                continue;
            }
            let is_anim = matches!(tile, TORCH | LAVA);
            let variant = if is_anim {
                let sp = match tile {
                    LAVA => 5.0,
                    _ => 9.0,
                };
                (((t * sp) as u32) + tile_variant(tx, ty)) % 3
            } else {
                tile_variant(tx, ty)
            };
            let uv = atlas.tile(tile, variant);
            draw_uv(painter, atlas, uv, cam.tile_rect(rect, tx, ty), Color32::WHITE, false);
        }
    }
    draw_water_pass(painter, rect, g, cam, tx0, ty0, tx1, ty1, t);

    // realce do tile sob o cursor + rachaduras da mineração
    if show_cursor {
        if let Some((mx, my)) = cursor_world {
            let tx = (mx / TILE).floor() as i32;
            let ty = (my / TILE).floor() as i32;
            let reach = g.reach_px();
            let dist = (((tx as f32 + 0.5) * TILE - g.player.cx()).powi(2) + ((ty as f32 + 0.5) * TILE - g.player.cy()).powi(2)).sqrt();
            if dist <= reach && tx >= 0 && ty >= 0 && (tx as usize) < g.world.w && (ty as usize) < g.world.h {
                let r = cam.tile_rect(rect, tx, ty);
                let has_tile = g.world.get(tx as usize, ty as usize) != AIR;
                let stroke = if has_tile { Color32::from_rgba_unmultiplied(255, 255, 255, 110) } else { Color32::from_rgba_unmultiplied(255, 215, 120, 70) };
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.6_f32, stroke), egui::StrokeKind::Inside);
            }
        }
    }
    if let Some((tx, ty)) = g.player.mining {
        if g.player.mine_progress > 0.02 && tx >= 0 && ty >= 0 && (tx as usize) < g.world.w && (ty as usize) < g.world.h {
            let r = cam.tile_rect(rect, tx, ty);
            let prog = g.player.mine_progress.clamp(0.0, 1.0);
            let cracks: [[(f32, f32); 2]; 5] = [
                [(3.0, 2.0), (7.0, 6.0)],
                [(7.0, 6.0), (5.0, 11.0)],
                [(9.0, 2.0), (11.0, 7.0)],
                [(11.0, 7.0), (14.0, 11.0)],
                [(8.0, 9.0), (12.0, 13.0)],
            ];
            let n = (prog * cracks.len() as f32).ceil() as usize;
            let a = (120.0 + 120.0 * prog) as u8;
            for seg in cracks.iter().take(n) {
                let p0 = pos2(r.left() + seg[0].0 / 16.0 * r.width(), r.top() + seg[0].1 / 16.0 * r.height());
                let p1 = pos2(r.left() + seg[1].0 / 16.0 * r.width(), r.top() + seg[1].1 / 16.0 * r.height());
                painter.line_segment([p0, p1], egui::Stroke::new(1.8_f32, Color32::from_rgba_unmultiplied(12, 9, 16, a)));
            }
        }
    }

    // itens no chão
    for d in &g.drops {
        let uv = atlas.get(&item_key(&g.data, &d.item));
        let bob = (t * 3.5 + d.x * 0.07).sin() * 1.6;
        let c = cam.to_screen(rect, d.x + d.w * 0.5, d.y + d.h * 0.5 + bob);
        let size = 8.0 * scale;
        let r = Rect::from_center_size(c, egui::vec2(size, size));
        draw_uv(painter, atlas, uv, r, Color32::WHITE, false);
    }

    // NPCs
    for n in &g.npcs {
        let uv = atlas.get(&format!("npc:{}", n.id));
        let (sw, sh) = atlas.size_of(&format!("npc:{}", n.id));
        let feet = cam.to_screen(rect, n.x + n.w * 0.5, n.y + n.h);
        let r = Rect::from_min_size(pos2(feet.x - sw * scale * 0.5, feet.y - sh * scale), egui::vec2(sw * scale, sh * scale));
        draw_uv(painter, atlas, uv, r, Color32::WHITE, n.facing < 0);
    }

    // inimigos
    for e in &g.enemies {
        let key = enemy_key(e.kind);
        let uv = atlas.get(key);
        let (sw, sh) = atlas.size_of(key);
        let feet = cam.to_screen(rect, e.cx(), e.y + e.h);
        let mut tint = Color32::WHITE;
        if e.hurt_t > 0.0 {
            tint = Color32::from_rgb(255, 150, 150);
        }
        let bob = 0.0;
        // slimes têm uma leve "respiração" ao pular
        let squash = if matches!(e.kind, crate::game::EnemyKind::Slime) && !e.on_ground { 1.06 } else { 1.0 };
        let w = sw * scale * squash;
        let h = sh * scale / squash;
        let r = Rect::from_min_size(pos2(feet.x - w * 0.5, feet.y - h + bob), egui::vec2(w, h));
        draw_uv(painter, atlas, uv, r, tint, e.facing < 0);
    }

    // chefe: O Arauto das Raízes (parte de baixo enterrada no chão)
    if let Some(b) = &g.boss {
        let key = "boss:root_herald";
        let uv = atlas.get(key);
        let (sw, sh) = atlas.size_of(key);
        let sink = if b.state == BossState::Intro {
            (b.intro_t / 1.4).clamp(0.0, 1.0) * 34.0 + 6.0
        } else {
            6.0
        };
        let shake = if b.state == BossState::ChargeWindup {
            (t * 58.0).sin() * 1.7
        } else {
            0.0
        };
        let mut feet = cam.to_screen(rect, b.cx() + shake, b.y + b.h);
        feet.y += sink * scale;
        let (squash_w, squash_h) = match b.state {
            BossState::Charge => (1.06, 0.96),
            BossState::ChargeWindup => (1.04, 0.94),
            BossState::Roots | BossState::Seeds => (1.0 + 0.025 * (b.anim * 6.0).sin(), 1.0 - 0.02 * (b.anim * 6.0).sin()),
            _ => {
                let br = (b.anim * 2.4).sin();
                (1.0 - 0.018 * br, 1.0 + 0.018 * br)
            }
        };
        let w = sw * scale * squash_w;
        let h = sh * scale * squash_h;
        let mut tint = Color32::WHITE;
        if b.hurt_t > 0.0 {
            tint = Color32::from_rgb(255, 160, 140);
        } else if b.rage {
            tint = Color32::from_rgb(255, 210, 185);
        }
        if b.state == BossState::Intro && ((t * 16.0) as i32) % 2 == 0 {
            tint = Color32::from_rgba_unmultiplied(255, 255, 255, 185);
        }
        let r = Rect::from_min_size(pos2(feet.x - w * 0.5, feet.y - h), egui::vec2(w, h));
        draw_uv(painter, atlas, uv, r, tint, b.facing < 0);
        // brilho vermelho do olho (realce quando furioso / atacando)
        if b.rage || matches!(b.state, BossState::Roots | BossState::Seeds | BossState::ChargeWindup) {
            let glow = ((t * 9.0).sin() * 0.5 + 0.5) * 0.55 + 0.45;
            let eye = cam.to_screen(rect, b.cx() - b.facing as f32 * 0.0, b.y + 11.0);
            let _ = eye;
            let _ = glow;
        }
    }
    // projéteis do chefe: raízes saindo do chão e sementes em arco
    for pr in &g.boss_projs {
        match pr.kind {
            BossProjKind::Root => {
                if pr.delay > 0.0 {
                    let key = "boss:root_mark";
                    let uv = atlas.get(key);
                    let pulse = 0.55 + 0.45 * ((t * 15.0 + pr.x * 0.05).sin() * 0.5 + 0.5);
                    let c = cam.to_screen(rect, pr.x, pr.y);
                    let size = 16.0 * scale * (0.82 + 0.18 * pulse);
                    let r = Rect::from_center_size(pos2(c.x, c.y - 3.0 * scale), egui::vec2(size, size * 0.5));
                    draw_uv(painter, atlas, uv, r, Color32::from_rgba_unmultiplied(255, 130, 95, (pulse * 255.0) as u8), false);
                } else {
                    let key = "boss:root";
                    let uv = atlas.get(key);
                    let frac = (pr.life / pr.max_life.max(0.01)).clamp(0.0, 1.0);
                    let grow = ((1.0 - frac) * 7.0).clamp(0.0, 1.0);
                    let retract = if frac < 0.25 { (frac / 0.25).max(0.25) } else { 1.0 };
                    let hp = 34.0 * (0.3 + 0.7 * grow) * retract;
                    let bottom = cam.to_screen(rect, pr.x, pr.y);
                    let w = 14.0 * scale;
                    let r = Rect::from_min_size(pos2(bottom.x - w * 0.5, bottom.y - hp * scale), egui::vec2(w, hp * scale));
                    draw_uv(painter, atlas, uv, r, Color32::WHITE, false);
                }
            }
            BossProjKind::Seed => {
                let key = "boss:seed";
                let uv = atlas.get(key);
                let c = cam.to_screen(rect, pr.x, pr.y);
                let size = 10.0 * scale;
                let r = Rect::from_center_size(c, egui::vec2(size, size));
                let tint = if (pr.anim * 18.0) as i32 % 2 == 0 { Color32::WHITE } else { Color32::from_rgb(255, 225, 160) };
                draw_uv(painter, atlas, uv, r, tint, false);
            }
        }
    }

    // jogador
    let p = &g.player;
    if !p.dead {
        let mut tint = Color32::WHITE;
        if p.hurt_flash > 0.0 {
            tint = Color32::from_rgb(255, 130, 130);
        } else if p.invuln > 0.0 && p.invuln < 3.5 && ((t * 18.0) as i32) % 2 == 0 {
            tint = Color32::from_rgba_unmultiplied(255, 255, 255, 120);
        }
        if skin.sprite.is_some() {
            // skin de imagem: corrida com quadros próprios (se houver) ou
            // balanço, impulso e inclinação calculados a partir da ação
            draw_static_skin(painter, atlas, cam, rect, p, skin, scale, t, tint);
        } else {
            // quadro conforme a ação: parado (piscando), andando (4), pulando,
            // caindo, ataque de espada (2) ou mineração com picareta (2)
            let frame_idx: usize = if p.swing_t > 0.0 {
                let prog = 1.0 - (p.swing_t / crate::game::SWING_TIME).clamp(0.0, 1.0);
                if prog < 0.45 { 8 } else { 9 }
            } else if p.mining.is_some() {
                if ((p.mine_anim_t * 8.0) as i32) % 2 == 0 { 10 } else { 11 }
            } else if !p.on_ground {
                if p.vy < 0.0 { 6 } else { 7 }
            } else if p.vx.abs() > 18.0 {
                2 + ((p.anim * 9.0) as i32).rem_euclid(4) as usize
            } else if ((t * 1.4) as i32) % 2 == 0 {
                0
            } else {
                1
            };
            let key = crate::sprites::PLAYER_KEYS[frame_idx];
            let uv = atlas.get(key);
            let (sw, sh) = atlas.size_of(key);
            let feet = cam.to_screen(rect, p.cx(), p.feet());
            let r = Rect::from_min_size(pos2(feet.x - sw * scale * 0.5, feet.y - sh * scale), egui::vec2(sw * scale, sh * scale));
            draw_uv(painter, atlas, uv, r, tint, p.facing < 0);
        }

        // item na mão
        if let Some(stack) = g.selected_stack() {
            let uv2 = atlas.get(&item_key(&g.data, &stack.item));
            let tint2 = if tint.a() < 255 { Color32::from_rgba_unmultiplied(255, 255, 255, tint.a()) } else { Color32::WHITE };
            if p.swing_t > 0.0 {
                let prog = 1.0 - (p.swing_t / crate::game::SWING_TIME).clamp(0.0, 1.0);
                let facing = p.swing_dir as f32;
                let local = -2.2 + 3.0 * prog;
                let angle = if facing >= 0.0 { local } else { std::f32::consts::PI - local };
                let shoulder = cam.to_screen(rect, p.cx(), p.cy() - 1.0);
                let radius = 13.0 * scale;
                let center = pos2(shoulder.x + angle.cos() * radius, shoulder.y + angle.sin() * radius);
                quad_rot(painter, atlas.tex_id(), uv2.rect(), center, egui::vec2(15.0 * scale, 15.0 * scale), angle, tint2);
            } else if p.mining.is_some() {
                // golpe da picareta acompanha o braço levantado/descendo
                let phase = ((p.mine_anim_t * 8.0) as i32) % 2;
                let facing = p.facing as f32;
                let local = if phase == 0 { -1.75 } else { 0.55 };
                let angle = if facing >= 0.0 { local } else { std::f32::consts::PI - local };
                let shoulder = cam.to_screen(rect, p.cx(), p.cy() - 1.0);
                let radius = 13.5 * scale;
                let center = pos2(shoulder.x + angle.cos() * radius, shoulder.y + angle.sin() * radius);
                quad_rot(painter, atlas.tex_id(), uv2.rect(), center, egui::vec2(17.0 * scale, 17.0 * scale), angle, tint2);
            } else {
                let c = cam.to_screen(rect, p.cx() + p.facing as f32 * 8.5, p.feet() - 12.0);
                let size = 11.0 * scale;
                let r2 = Rect::from_center_size(c, egui::vec2(size, size));
                draw_uv(painter, atlas, uv2, r2, tint2, false);
            }
        }
    }

    // escuridão / iluminação
    paint_darkness(painter, g, cam, rect, daylight, t);

    // partículas
    for pt in &g.particles {
        let c = cam.to_screen(rect, pt.x, pt.y);
        let a = (pt.life / pt.max_life).clamp(0.0, 1.0);
        let col = Color32::from_rgba_unmultiplied((pt.color[0] * 255.0) as u8, (pt.color[1] * 255.0) as u8, (pt.color[2] * 255.0) as u8, (a * 255.0) as u8);
        let s = pt.size * scale * (0.5 + 0.5 * a);
        painter.rect_filled(Rect::from_center_size(c, egui::vec2(s, s)), 0.0, col);
    }

    // textos flutuantes
    for ft in &g.texts {
        let c = cam.to_screen(rect, ft.x, ft.y);
        let a = (ft.life / 0.9).clamp(0.0, 1.0);
        let col = Color32::from_rgba_unmultiplied((ft.color[0] * 255.0) as u8, (ft.color[1] * 255.0) as u8, (ft.color[2] * 255.0) as u8, (a * 255.0) as u8);
        painter.text(c + egui::vec2(1.2, 1.2), egui::Align2::CENTER_CENTER, &ft.text, theme::f_pixel(17.0), Color32::from_rgba_unmultiplied(0, 0, 0, (a * 200.0) as u8));
        painter.text(c, egui::Align2::CENTER_CENTER, &ft.text, theme::f_pixel(17.0), col);
    }

    // barras de vida e nomes (depois da escuridão para ficarem legíveis)
    for e in &g.enemies {
        if e.hp <= 0 {
            continue;
        }
        let top = cam.to_screen(rect, e.cx(), e.y - 3.0);
        if e.hp < e.max_hp {
            let w = 27.0;
            let bg = Rect::from_center_size(pos2(top.x, top.y), egui::vec2(w, 4.5));
            painter.rect_filled(bg, 1.0, Color32::from_rgba_unmultiplied(10, 8, 14, 200));
            let frac = (e.hp as f32 / e.max_hp as f32).clamp(0.0, 1.0);
            let fr = Rect::from_min_size(pos2(top.x - w * 0.5 + 0.8, top.y - 1.45), egui::vec2((w - 1.6) * frac, 2.9));
            painter.rect_filled(fr, 0.5, Color32::from_rgb(0xe9, 0x57, 0x60));
        }
    }
    for n in &g.npcs {
        if let Some(def) = g.data.npc(&n.id) {
            let top = cam.to_screen(rect, n.x + n.w * 0.5, n.y - 4.0);
            let font = theme::f_pixel(15.0);
            let galley = painter.layout_no_wrap(def.name.clone(), font, theme::GOLD_BRIGHT);
            let w = galley.size().x;
            let bg = Rect::from_center_size(pos2(top.x, top.y - 8.0), egui::vec2(w + 12.0, 18.0));
            painter.rect_filled(bg, 5.0, Color32::from_rgba_unmultiplied(10, 8, 14, 175));
            painter.galley(pos2(top.x - w * 0.5, top.y - 17.5), galley, Color32::WHITE);
        }
    }
}

/// Desenha uma skin de imagem única (sem quadros próprios) com animação
/// procedural: respiração parada, balanço ao andar, inclinação ao pular/cair,
/// impulso ao atacar com espada e inclinação ao minerar com picareta.
#[allow(clippy::too_many_arguments)]
fn draw_static_skin(
    painter: &Painter,
    atlas: &Atlas,
    cam: &Camera,
    rect: Rect,
    p: &crate::game::Player,
    skin: &crate::skins::Skin,
    scale: f32,
    t: f32,
    tint: Color32,
) {
    // corrida com quadros próprios (de skins de imagem com .gif): alterna os quadros
    // enquanto anda no chão; para a esquerda basta espelhar o mesmo quadro
    if !skin.run.is_empty() && p.on_ground && p.vx.abs() > 18.0 && p.swing_t <= 0.0 && p.mining.is_none() {
        let n = skin.run.len();
        let idx = ((p.anim * 11.0).floor() as i32).rem_euclid(n as i32) as usize;
        let key = skin.run_key(idx);
        let uv = atlas.get(&key);
        let (rsw, rsh) = atlas.size_of(&key);
        let (_, ish) = atlas.size_of(&skin.atlas_key());
        if rsw > 0.0 && rsh > 0.0 && ish > 0.0 {
            let target_h = 27.0 * scale * (rsh / ish);
            let target_w = target_h * (rsw / rsh);
            let feet = cam.to_screen(rect, p.cx(), p.feet());
            let r = Rect::from_min_size(
                pos2(feet.x - target_w * 0.5, feet.y - target_h),
                egui::vec2(target_w, target_h),
            );
            draw_uv(painter, atlas, uv, r, tint, p.facing < 0);
            return;
        }
    }

    let key = skin.atlas_key();
    let uv = atlas.get(&key);
    let (sw, sh) = atlas.size_of(&key);
    if sw <= 0.0 || sh <= 0.0 {
        return;
    }
    let facing = p.facing as f32;
    let mut angle = 0.0f32; // positivo inclina o topo para a frente (direção em que olha)
    let mut dx = 0.0f32; // deslocamento horizontal em pixels de mundo
    let mut dy = 0.0f32; // deslocamento vertical em pixels de mundo (+ = para baixo)
    let mut stretch = 1.0f32;

    if p.swing_t > 0.0 {
        let prog = 1.0 - (p.swing_t / crate::game::SWING_TIME).clamp(0.0, 1.0);
        let lunge = (prog * std::f32::consts::PI).sin();
        angle = 0.22 * lunge;
        dx = 3.0 * lunge;
        dy = 0.8 * lunge;
    } else if p.mining.is_some() {
        let phase = ((p.mine_anim_t * 8.0) as i32).rem_euclid(2) as f32;
        angle = 0.07 + 0.11 * phase;
        dx = 0.8 + 1.2 * phase;
        dy = 0.5 * phase;
    } else if !p.on_ground {
        if p.vy < 0.0 {
            angle = -0.12;
            dy = -0.5;
        } else {
            angle = 0.10;
            stretch = 1.03;
        }
    } else if p.vx.abs() > 18.0 {
        let ph = p.anim * 12.0;
        angle = 0.055 + 0.05 * ph.sin();
        dy = -0.9 * ph.sin().abs();
    } else {
        // respiração bem leve quando parado
        let b = (t * 2.2).sin();
        dy = 0.3 * b.max(0.0);
        stretch = 1.0 + 0.012 * b;
    }

    let target_h = 27.0 * scale;
    let target_w = target_h * (sw / sh);
    let feet = cam.to_screen(rect, p.cx(), p.feet());
    let center = pos2(feet.x + facing * dx * scale, feet.y - target_h * 0.5 * stretch + dy * scale);
    let uv_rect = if p.facing < 0 { uv.flip_x().rect() } else { uv.rect() };
    // o sprite original olha para a direita; para a esquerda espelhamos a
    // textura e invertemos o sentido da rotação
    quad_rot(
        painter,
        atlas.tex_id(),
        uv_rect,
        center,
        egui::vec2(target_w, target_h * stretch),
        facing * angle,
        tint,
    );
}

/// Malha de escuridão com luz interpolada por vértice + brilho ao redor do jogador.
fn paint_darkness(painter: &Painter, g: &Game, cam: &Camera, rect: Rect, daylight: f32, t: f32) {
    let (tx0, ty0, tx1, ty1) = cam.visible_tiles(rect);
    let cols = (tx1 - tx0 + 2).max(2) as usize;
    let rows = (ty1 - ty0 + 2).max(2) as usize;
    let scale = cam.scale();
    let step = TILE * scale;
    let ox = rect.center().x + (tx0 as f32 * TILE - cam.x) * scale;
    let oy = rect.center().y + (ty0 as f32 * TILE - cam.y) * scale;
    let w = g.world.w as i32;
    let h = g.world.h as i32;
    let ptx = g.player.cx() / TILE;
    let pty = g.player.cy() / TILE;

    let mut mesh = Mesh::default();
    for j in 0..rows {
        for i in 0..cols {
            // vértice (i,j) ↔ canto superior esquerdo do tile (tx0+i-1, ty0+j-1)
            let vx = tx0 + i as i32 - 1;
            let vy = ty0 + j as i32 - 1;
            let mut sum = 0.0f32;
            let mut n = 0.0f32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = (vx + dx, vy + dy);
                if x >= 0 && y >= 0 && x < w && y < h {
                    sum += g.world.light_at(x, y, daylight);
                    n += 1.0;
                }
            }
            let mut l = if n > 0.0 { sum / n / 15.0 } else { 0.0 };
            // brilho suave ao redor do jogador
            let d = (((vx as f32 + 0.5) - ptx).powi(2) + ((vy as f32 + 0.5) - pty).powi(2)).sqrt();
            let glow = (1.0 - d / 3.4).clamp(0.0, 1.0);
            l = l.max(glow * 0.34);
            let dark = (1.0 - l.clamp(0.0, 1.0)).powf(1.35);
            // pulso mínimo para o breu nunca ser 100% chapado
            let flicker = ((t * 1.7 + (vx + vy) as f32 * 0.31).sin() * 0.5 + 0.5) * 0.012;
            let a = ((dark * 0.94 + flicker).clamp(0.0, 0.96) * 255.0) as u8;
            let pos = pos2(ox + i as f32 * step, oy + j as f32 * step);
            mesh.colored_vertex(pos, Color32::from_rgba_unmultiplied(4, 3, 9, a));
        }
    }
    for j in 0..rows - 1 {
        for i in 0..cols - 1 {
            let a = (j * cols + i) as u32;
            let b = a + 1;
            let c = a + cols as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Cor de partícula para um tile (reexporta para manter a API de renderização).
pub fn particle_color(tile: u8) -> [f32; 3] {
    tile_particle_color(tile)
}

/// Desenha um ícone de item centralizado em `rect` (usado pela interface).
pub fn paint_item(painter: &Painter, atlas: &Atlas, data: &crate::data::Data, item: &str, rect: Rect, tint: Color32) {
    let uv = atlas.get(&item_key(data, item));
    draw_uv(painter, atlas, uv, rect, tint, false);
}
