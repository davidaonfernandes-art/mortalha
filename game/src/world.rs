//! Mundo em tiles: definições, geração procedural (superfície, biomas,
//! cavernas, minérios, Inferno, baús) e iluminação (céu + luz de blocos).

use crate::inventory::Stack;
use std::collections::HashMap;

/// Lado de um bloco em pixels de mundo. Com TILE = 10 o personagem (12 x 26 px)
/// ocupa ~1,2 x 2,6 blocos, proporção parecida com a do Terraria.
pub const TILE: f32 = 10.0;
/// Tamanho do mundo em tiles. O mundo é bem maior que o original (1000x480),
/// mas mantém a mesma altura para que saves antigos possam ser encaixados no
/// centro sem quebrar o Inferno nem a superfície.
pub const WORLD_W: usize = 6000;
pub const WORLD_H: usize = 480;
/// Tamanho dos mundos das versões antigas (usado para migrar saves).
pub const LEGACY_WORLD_W: usize = 1000;
pub const LEGACY_WORLD_H: usize = 480;
pub const HELL_Y: usize = 405;

// Ids de tiles ----------------------------------------------------------------
pub const AIR: u8 = 0;
pub const DIRT: u8 = 1;
pub const GRASS: u8 = 2;
pub const STONE: u8 = 3;
pub const SAND: u8 = 4;
pub const SANDSTONE: u8 = 5;
pub const SNOW: u8 = 6;
pub const WOOD: u8 = 7;
pub const LEAVES: u8 = 8;
pub const COPPER: u8 = 9;
pub const IRON: u8 = 10;
pub const GOLD: u8 = 11;
pub const HELLSTONE: u8 = 12;
pub const ASH: u8 = 13;
pub const PLANKS: u8 = 14;
pub const BRICKS: u8 = 15;
pub const TORCH: u8 = 16;
pub const WORKBENCH: u8 = 17;
pub const FURNACE: u8 = 18;
pub const ANVIL: u8 = 19;
pub const CHEST: u8 = 20;
pub const LIFE_CRYSTAL: u8 = 21;
pub const WATER: u8 = 22;
pub const LAVA: u8 = 23;
pub const OBSIDIAN_BRICKS: u8 = 24;
pub const MUSHROOM: u8 = 25;
pub const HERB: u8 = 26;
/// Tronco de árvore: NÃO é sólido (dá para passar na frente, como no Terraria).
pub const TRUNK: u8 = 27;
/// Vidro: bloco decorativo/translúcido feito de areia na fornalha.
pub const GLASS: u8 = 28;
/// Madeira Corrompida: bloco retorcido das raízes do Arauto.
pub const DEAD_WOOD: u8 = 29;
/// Raiz gigante decorativa (não é sólida, como o tronco): árvore morta e paredes da estrutura.
pub const ROOT: u8 = 30;
/// Altar das Raízes: interagível no subsolo da árvore morta.
pub const ALTAR: u8 = 31;
pub const NB_TILES: u8 = 32;

/// Unidades de água em um tile cheio (0..=WATER_MAX). A quantidade é um
/// inteiro para a simulação conservar a água exatamente.
pub const WATER_MAX: u8 = 255;
/// Quantidade mínima para o jogador ser considerado dentro da água (nadar).
pub const WATER_WET_MIN: u8 = 80;
/// Passo fixo da simulação de líquidos (segundos).
const LIQUID_TICK: f32 = 1.0 / 30.0;
/// Máximo de unidades transferidas para baixo por passo (meio tile cheio).
const LIQUID_FLOW_DOWN: u8 = 128;
/// Máximo de unidades transferidas lateralmente por passo.
const LIQUID_FLOW_SIDE: u8 = 64;
/// Células processadas por passo (orçamento para não travar em reservatórios).
const LIQUID_BUDGET: usize = 4096;
/// Raio (em tiles) ao redor do jogador em que a água é ativada.
pub const LIQUID_ACTIVATE_RADIUS: i32 = 44;

pub struct TileDef {
    pub name: &'static str,
    pub solid: bool,
    pub hardness: f32,
    pub min_power: f32,
    /// Item derrubado ao minerar ("" = nada).
    pub drop: &'static str,
    pub light: u8,
    /// 0 = nenhum, 1 = água, 2 = lava.
    pub liquid: u8,
    /// Pode ser minerado/removido.
    pub mineable: bool,
    /// Móvel atravessável (bancada, fornalha, bigorna, baú): o corpo passa na
    /// horizontal e só colide quando cai por cima — dá para andar através e
    /// ficar em pé em cima, como no Terraria.
    pub platform: bool,
}

const fn t(name: &'static str, solid: bool, hardness: f32, drop: &'static str) -> TileDef {
    TileDef {
        name,
        solid,
        hardness,
        min_power: 0.0,
        drop,
        light: 0,
        liquid: 0,
        mineable: true,
        platform: false,
    }
}

static DEFS: [TileDef; 32] = [
    /* 0 AIR */ t("air", false, 0.0, ""),
    /* 1 DIRT */ t("dirt", true, 0.25, "dirt"),
    /* 2 GRASS */ t("grass", true, 0.30, "dirt"),
    /* 3 STONE */ t("stone", true, 0.50, "stone"),
    /* 4 SAND */ t("sand", true, 0.20, "sand"),
    /* 5 SANDSTONE */ t("sandstone", true, 0.40, "sand"),
    /* 6 SNOW */ t("snow", true, 0.20, "snow"),
    /* 7 WOOD */ t("wood", true, 0.55, "wood"),
    /* 8 LEAVES */ t("leaves", false, 0.10, ""),
    /* 9 COPPER */ t("copper_ore", true, 0.65, "copper_ore"),
    /* 10 IRON */ t("iron_ore", true, 0.85, "iron_ore"),
    /* 11 GOLD */ t("gold_ore", true, 1.10, "gold_ore"),
    /* 12 HELLSTONE */ TileDef {
        name: "hellstone",
        solid: true,
        hardness: 1.80,
        min_power: 1.5,
        drop: "hellstone_ore",
        light: 3,
        liquid: 0,
        mineable: true,
        platform: false,
    },
    /* 13 ASH */ t("ash", true, 0.28, "ash"),
    /* 14 PLANKS */ t("planks", true, 0.40, "planks"),
    /* 15 BRICKS */ t("stone_bricks", true, 0.60, "stone_bricks"),
    /* 16 TORCH */ TileDef {
        name: "torch",
        solid: false,
        hardness: 0.05,
        min_power: 0.0,
        drop: "torch",
        light: 14,
        liquid: 0,
        mineable: true,
        platform: false,
    },
    /* 17 WORKBENCH (atravessável: dá para andar por dentro e subir em cima) */
    TileDef {
        name: "workbench",
        solid: true,
        hardness: 0.35,
        min_power: 0.0,
        drop: "workbench",
        light: 0,
        liquid: 0,
        mineable: true,
        platform: true,
    },
    /* 18 FURNACE (atravessável) */
    TileDef {
        name: "furnace",
        solid: true,
        hardness: 0.50,
        min_power: 0.0,
        drop: "furnace",
        light: 10,
        liquid: 0,
        mineable: true,
        platform: true,
    },
    /* 19 ANVIL (atravessável) */
    TileDef {
        name: "anvil",
        solid: true,
        hardness: 0.50,
        min_power: 0.0,
        drop: "anvil",
        light: 0,
        liquid: 0,
        mineable: true,
        platform: true,
    },
    /* 20 CHEST (atravessável e craftável) */
    TileDef {
        name: "chest",
        solid: true,
        hardness: 0.40,
        min_power: 0.0,
        drop: "chest",
        light: 0,
        liquid: 0,
        mineable: true,
        platform: true,
    },
    /* 21 LIFE_CRYSTAL */ TileDef {
        name: "life_crystal",
        solid: true,
        hardness: 0.60,
        min_power: 0.0,
        drop: "life_crystal",
        light: 9,
        liquid: 0,
        mineable: true,
        platform: false,
    },
    /* 22 WATER */ TileDef {
        name: "water",
        solid: false,
        hardness: 0.0,
        min_power: 0.0,
        drop: "",
        light: 0,
        liquid: 1,
        mineable: false,
        platform: false,
    },
    /* 23 LAVA */ TileDef {
        name: "lava",
        solid: false,
        hardness: 0.0,
        min_power: 0.0,
        drop: "",
        light: 12,
        liquid: 2,
        mineable: false,
        platform: false,
    },
    /* 24 OBSIDIAN_BRICKS */ t("obsidian_bricks", true, 0.90, "obsidian_bricks"),
    /* 25 MUSHROOM */ t("mushroom", false, 0.05, "mushroom"),
    /* 26 HERB */ t("herb", false, 0.05, "herb"),
    /* 27 TRUNK */ TileDef {
        name: "trunk",
        solid: false,
        hardness: 0.55,
        min_power: 0.0,
        drop: "wood",
        light: 0,
        liquid: 0,
        mineable: true,
        platform: false,
    },
    /* 28 GLASS */ t("glass", true, 0.30, "glass"),
    /* 29 DEAD_WOOD */ t("dead_wood", true, 0.55, "corrupted_wood"),
    /* 30 ROOT */ TileDef {
        name: "root",
        solid: false,
        hardness: 0.40,
        min_power: 0.0,
        drop: "",
        light: 0,
        liquid: 0,
        mineable: true,
        platform: false,
    },
    /* 31 ALTAR */ TileDef {
        name: "root_altar",
        solid: true,
        hardness: 1.0,
        min_power: 0.0,
        drop: "",
        light: 10,
        liquid: 0,
        mineable: false,
        platform: true,
    },
];

pub fn tile_def(id: u8) -> &'static TileDef {
    &DEFS[id as usize]
}

pub fn tile_by_name(name: &str) -> Option<u8> {
    DEFS.iter().position(|d| d.name == name).map(|i| i as u8)
}

// PRNG e ruído ----------------------------------------------------------------

#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0xA0761D6478BD642F)
    }
    pub fn next_u64(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % (hi - lo) as u64) as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }
}

fn hash_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^ (x >> 31)
}

fn hash2(x: i32, y: i32, seed: u64) -> f32 {
    let h = hash_u64(
        seed ^ (x as i64 as u64).wrapping_mul(0x9E3779B1) ^ (y as i64 as u64).wrapping_mul(0x85EBCA77),
    );
    (h >> 40) as f32 / (1u32 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn noise1(x: f32, seed: u64) -> f32 {
    let xi = x.floor();
    let f = x - xi;
    let a = hash2(xi as i32, 0, seed);
    let b = hash2(xi as i32 + 1, 0, seed);
    a + (b - a) * smooth(f)
}

pub fn noise2(x: f32, y: f32, seed: u64) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = smooth(x - xi);
    let fy = smooth(y - yi);
    let (x0, y0) = (xi as i32, yi as i32);
    let a = hash2(x0, y0, seed);
    let b = hash2(x0 + 1, y0, seed);
    let c = hash2(x0, y0 + 1, seed);
    let d = hash2(x0 + 1, y0 + 1, seed);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

/// Ruído fractal (fbm) de valor com rotação entre oitavas: quebra o
/// alinhamento da grade e produz formas mais orgânicas.
fn fbm2(mut x: f32, mut y: f32, seed: u64, octaves: u32) -> f32 {
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut sum = 0.0f32;
    let mut s = seed;
    for _ in 0..octaves {
        sum += amp * noise2(x, y, s);
        norm += amp;
        let nx = (x * 0.8 + y * 0.6) * 2.02 + 17.31;
        let ny = (-x * 0.6 + y * 0.8) * 2.02 + 9.73;
        x = nx;
        y = ny;
        amp *= 0.5;
        s = hash_u64(s ^ 0xA5A5_5A5A_1234_5678);
    }
    sum / norm
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

/// Campo escalar amostrado numa grade grossa e interpolado suavemente.
/// Avalia o ruído caro em poucos pontos e mantém a geração rápida.
struct CaveField {
    step: usize,
    gw: usize,
    gh: usize,
    data: Vec<f32>,
}

impl CaveField {
    fn new(w: usize, h: usize, step: usize) -> Self {
        let gw = w / step + 3;
        let gh = h / step + 3;
        CaveField {
            step,
            gw,
            gh,
            data: vec![0.0; gw * gh],
        }
    }

    fn sample(&self, x: f32, y: f32) -> f32 {
        let fx = (x / self.step as f32).clamp(0.0, (self.gw - 2) as f32);
        let fy = (y / self.step as f32).clamp(0.0, (self.gh - 2) as f32);
        let ix = fx as usize;
        let iy = fy as usize;
        let tx = fx - ix as f32;
        let ty = fy - iy as f32;
        let sx = tx * tx * (3.0 - 2.0 * tx);
        let sy = ty * ty * (3.0 - 2.0 * ty);
        let i = iy * self.gw + ix;
        let a = self.data[i];
        let b = self.data[i + 1];
        let c = self.data[i + self.gw];
        let d = self.data[i + self.gw + 1];
        let top = a + (b - a) * sx;
        let bot = c + (d - c) * sx;
        top + (bot - top) * sy
    }
}

#[derive(Clone, Copy)]
struct Worm {
    x: f32,
    y: f32,
    ang: f32,
    base_ang: f32,
    steps: usize,
    radius: f32,
    phase: f32,
    depth: u8,
    allow_surface: bool,
    room_chance: f32,
    taper: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Forest,
    Desert,
    Snow,
}

#[derive(Clone, Debug)]
pub struct Chest {
    pub items: Vec<Stack>,
}

pub struct World {
    pub w: usize,
    pub h: usize,
    pub tiles: Vec<u8>,
    pub sky: Vec<u8>,
    pub blk: Vec<u8>,
    pub light_dirty: bool,
    pub seed: u64,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub spawn_tile: (usize, usize),
    pub chests: HashMap<(i32, i32), Chest>,
    /// Segundos dentro do ciclo dia+noite.
    pub time: f32,
    pub day: u32,
    pub biome_at: Vec<Biome>,
    pub surface_at: Vec<usize>,
    /// Posição (tile x, y) do Altar das Raízes, se a estrutura existir no mundo.
    pub altar_tile: Option<(usize, usize)>,
    /// Quantidade de água por tile (0..=WATER_MAX). Um tile com água tem
    /// `tiles[i] == WATER` e `water[i] > 0`.
    pub water: Vec<u8>,
    /// Marca os tiles com escoamento vertical no último passo (renderização
    /// de quedas d'água). Não é salvo.
    pub water_flow: Vec<bool>,
    /// Fila de células ativas da simulação de líquidos.
    water_queue: std::collections::VecDeque<usize>,
    water_queued: Vec<bool>,
    water_accum: f32,
    water_scan_t: f32,
}

impl World {
    pub fn generate(seed: u64) -> Self {
        let w = WORLD_W;
        let h = WORLD_H;
        let mut rng = Rng::new(seed);
        let tiles = vec![AIR; w * h];
        let mut world = World {
            w,
            h,
            tiles,
            sky: vec![0; w * h],
            blk: vec![0; w * h],
            light_dirty: true,
            seed,
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_tile: (w / 2, 0),
            chests: HashMap::new(),
            time: 60.0,
            day: 1,
            biome_at: vec![Biome::Forest; w],
            surface_at: vec![110; w],
            altar_tile: None,
            water: vec![0; w * h],
            water_flow: vec![false; w * h],
            water_queue: std::collections::VecDeque::new(),
            water_queued: vec![false; w * h],
            water_accum: 0.0,
            water_scan_t: 0.0,
        };
        world.build_terrain(&mut rng);
        world.carve_caves(&mut rng);
        world.build_hell(&mut rng);
        world.place_ores(&mut rng);
        world.place_liquids(&mut rng);
        world.place_decor(&mut rng);
        world.place_crystals_and_chests(&mut rng);
        world.place_trees(&mut rng);
        world.finish_spawn();
        world.build_root_altar();
        world.init_liquids_after_generation();
        world.activate_liquids_near(
            world.spawn_tile.0 as i32,
            world.spawn_tile.1 as i32,
            LIQUID_ACTIVATE_RADIUS,
        );
        world.recompute_light();
        world
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        if x >= self.w || y >= self.h {
            return STONE;
        }
        self.tiles[y * self.w + x]
    }

    /// Tile em coordenadas possivelmente fora do mundo (fora = pedra, topo = ar).
    #[inline]
    pub fn tile_i(&self, x: i32, y: i32) -> u8 {
        if y < 0 {
            return AIR;
        }
        if x < 0 || y as usize >= self.h || x as usize >= self.w {
            return STONE;
        }
        self.tiles[y as usize * self.w + x as usize]
    }

    #[inline]
    pub fn solid_i(&self, x: i32, y: i32) -> bool {
        if y < 0 {
            return false;
        }
        if x < 0 || y as usize >= self.h || x as usize >= self.w {
            return true;
        }
        tile_def(self.tiles[y as usize * self.w + x as usize]).solid
    }

    #[inline]
    pub fn solid_at_px(&self, px: f32, py: f32) -> bool {
        let tx = (px / TILE).floor() as i32;
        let ty = (py / TILE).floor() as i32;
        self.solid_i(tx, ty)
    }

    pub fn set(&mut self, x: usize, y: usize, id: u8) {
        if x < self.w && y < self.h {
            let i = y * self.w + x;
            self.tiles[i] = id;
            // Qualquer alteração externa (minerar, construir, tocha, etc.)
            // atualiza a camada de água e acorda a simulação ao redor.
            if id == WATER {
                self.water[i] = WATER_MAX;
            } else {
                self.water[i] = 0;
            }
            self.water_flow[i] = false;
            self.light_dirty = true;
            self.wake_liquid_around(x, y);
        }
    }

    pub fn is_hell(&self, y: usize) -> bool {
        y >= HELL_Y
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Geração
    // ─────────────────────────────────────────────────────────────────────────

    fn build_terrain(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        for x in 0..w {
            let xf = x as f32;
            let base = 122.0
                + (noise1(xf * 0.0065, self.seed ^ 0x11) - 0.5) * 70.0
                + (noise1(xf * 0.028, self.seed ^ 0x22) - 0.5) * 16.0;
            let sy = (base.round() as i32).clamp(70, 190) as usize;
            self.surface_at[x] = sy;
            let b = noise1(xf * 0.0045 + 3.3, self.seed ^ 0x33);
            let biome = if b < 0.36 {
                Biome::Snow
            } else if b > 0.64 {
                Biome::Desert
            } else {
                Biome::Forest
            };
            self.biome_at[x] = biome;

            let dirt_depth = 5 + (noise1(xf * 0.08, self.seed ^ 0x44) * 5.0) as usize;
            let sand_depth = 7 + (noise1(xf * 0.06, self.seed ^ 0x45) * 4.0) as usize;
            let sand_bottom = sand_depth + 5;
            for y in sy..h {
                let d = y - sy;
                let tile = match biome {
                    Biome::Desert => {
                        if d == 0 || d < sand_depth {
                            SAND
                        } else if d < sand_bottom {
                            SANDSTONE
                        } else {
                            STONE
                        }
                    }
                    Biome::Snow => {
                        if d < 4 {
                            SNOW
                        } else if d < 4 + dirt_depth {
                            DIRT
                        } else {
                            STONE
                        }
                    }
                    Biome::Forest => {
                        if d == 0 {
                            GRASS
                        } else if d < 1 + dirt_depth {
                            DIRT
                        } else {
                            STONE
                        }
                    }
                };
                self.tiles[y * w + x] = tile;
            }
            // "leito" de pedra no fundo para nada cair do mundo
            for y in (h - 3)..h {
                self.tiles[y * w + x] = STONE;
            }
        }
        // pequenos lagos de superfície em bacias naturais do terreno
        self.place_surface_lakes(rng);
    }

    /// Enche de água bacias naturais da superfície: o espelho d'água fica
    /// `depth` blocos acima do ponto mais fundo e é contido pelas laterais do
    /// terreno — nunca sobra água flutuando no ar.
    fn place_surface_lakes(&mut self, rng: &mut Rng) {
        let w = self.w;
        let k = (self.w / 1000).max(1);
        let mut placed = 0;
        let mut tries = 0;
        while placed < 6 * k && tries < 600 * k {
            tries += 1;
            let cx = rng.range(30, (w - 30) as i32) as usize;
            let depth = rng.range(1, 4) as usize; // 1..3 blocos de profundidade no centro
            let Some(level) = self.surface_at[cx].checked_sub(depth) else {
                continue;
            };
            if level < 4 {
                continue;
            }
            // a bacia se estende enquanto o chão estiver abaixo do nível da água
            let mut left = cx;
            while left > cx.saturating_sub(18) && self.surface_at[left - 1] > level {
                left -= 1;
            }
            let mut right = cx;
            while right < (cx + 18).min(w - 1) && self.surface_at[right + 1] > level {
                right += 1;
            }
            // precisa de paredes dos dois lados (terreno no nível da água ou acima)
            let closed_left = left > 0 && self.surface_at[left - 1] <= level;
            let closed_right = right < w - 1 && self.surface_at[right + 1] <= level;
            if !closed_left || !closed_right {
                continue;
            }
            let width = right - left + 1;
            if !(3..=14).contains(&width) {
                continue;
            }
            // não coloca lago onde já existe líquido ou construção
            let mut ok = true;
            'check: for x in left..=right {
                for y in level..self.surface_at[x] {
                    if self.tiles[y * w + x] != AIR {
                        ok = false;
                        break 'check;
                    }
                }
            }
            if !ok {
                continue;
            }
            for x in left..=right {
                for y in level..self.surface_at[x] {
                    self.tiles[y * w + x] = WATER;
                }
            }
            placed += 1;
        }
    }

    // ── Geração de cavernas em três escalas ────────────────────────────────
    // Macro: sistemas amplos, salões e túneis-tronco; Média: túneis sinuosos,
    // ramificações, corredores, poços e bolsões; Micro: rugosidade fina das
    // paredes. A caverna nasce de campos de ruído com domínio retorcido
    // (formas arredondadas, sem grades) + túneis esculpidos por splines com
    // raio variável e contorno lobulado; ao final tudo é ligado à rede
    // principal e bolsões minúsculos são fechados.

    /// Campo macro de cavernas (0..1): regiões altas concentram sistemas
    /// maiores e mais ramificados; regiões baixas ficam mais sólidas.
    fn cave_macro(&self, x: f32, y: f32) -> f32 {
        let seed = self.seed;
        fbm2(x * 0.0030 + 3.7, y * 0.0046 + 1.9, seed ^ 0x33C, 3)
    }

    fn build_cave_fields(&self) -> (CaveField, CaveField) {
        let (w, h) = (self.w, self.h);
        let seed = self.seed;
        let mut macro_f = CaveField::new(w, h, 8);
        for gy in 0..macro_f.gh {
            for gx in 0..macro_f.gw {
                let x = (gx * 8) as f32;
                let y = (gy * 8) as f32;
                let m = fbm2(x * 0.0030 + 3.7, y * 0.0046 + 1.9, seed ^ 0x33C, 3);
                macro_f.data[gy * macro_f.gw + gx] = m;
            }
        }
        // Campo de cavernas amplas: fbm de 3 oitavas com o domínio retorcido
        // por dois ruídos de baixa frequência (paredes curvas e irregulares).
        let mut cav = CaveField::new(w, h, 2);
        for gy in 0..cav.gh {
            for gx in 0..cav.gw {
                let x = (gx * 2) as f32;
                let y = (gy * 2) as f32;
                let w1 = fbm2(x * 0.0042, y * 0.0062, seed ^ 0x11A, 2);
                let w2 = fbm2(x * 0.0042 + 13.7, y * 0.0062 + 7.3, seed ^ 0x22B, 2);
                let cx = x * 0.0105 + (w1 - 0.5) * 2.8;
                let cy = y * 0.0165 + (w2 - 0.5) * 2.8;
                cav.data[gy * cav.gw + gx] = fbm2(cx, cy, seed ^ 0x44D, 3);
            }
        }
        (macro_f, cav)
    }

    fn carve_cell_soft(&mut self, tx: i32, ty: i32, allow_surface: bool) {
        let w = self.w as i32;
        if tx < 2 || tx >= w - 2 || ty < 2 || ty >= HELL_Y as i32 - 1 {
            return;
        }
        let xu = tx as usize;
        let yu = ty as usize;
        let sy = self.surface_at[xu] as i32;
        if !allow_surface && ty <= sy + 4 {
            return;
        }
        let cur = self.tiles[yu * self.w + xu];
        if cur == AIR || cur == WATER || cur == LAVA {
            return;
        }
        // nunca escava a base de sustentação de água de superfície
        if yu > 0 && self.tiles[(yu - 1) * self.w + xu] == WATER {
            return;
        }
        self.tiles[yu * self.w + xu] = AIR;
    }

    /// Escava uma elipse orgânica: harmônicos no contorno quebram o formato
    /// oval, criando saliências, reentrâncias e curvas naturais.
    fn carve_blob(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        harm: f32,
        phase: f32,
        allow_surface: bool,
    ) {
        if rx <= 0.3 || ry <= 0.3 {
            return;
        }
        let maxr = rx.max(ry) * (1.0 + harm) + 1.5;
        let x0 = (cx - maxr).floor() as i32;
        let x1 = (cx + maxr).ceil() as i32;
        let y0 = (cy - maxr).floor() as i32;
        let y1 = (cy + maxr).ceil() as i32;
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let dx = tx as f32 + 0.5 - cx;
                let dy = ty as f32 + 0.5 - cy;
                let ang = dy.atan2(dx);
                let s = 1.0
                    + harm
                        * (0.55 * (ang * 3.0 + phase).sin()
                            + 0.30 * (ang * 5.0 - phase * 1.7).sin()
                            + 0.15 * (ang * 2.0 + phase * 0.5).sin());
                let nx = dx / (rx * s);
                let ny = dy / (ry * s);
                if nx * nx + ny * ny <= 1.0 {
                    self.carve_cell_soft(tx, ty, allow_surface);
                }
            }
        }
    }

    /// Grande salão ou bolsão: elipse principal + lóbulos deslocados para um
    /// contorno irregular, sem paredes retas.
    fn carve_room(
        &mut self,
        rng: &mut Rng,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        lobes: i32,
        allow_surface: bool,
    ) {
        use std::f32::consts::TAU;
        let phase = rng.f32() * TAU;
        self.carve_blob(cx, cy, rx, ry, 0.24, phase, allow_surface);
        for j in 0..lobes {
            let ang = phase + j as f32 * 2.1 + rng.f32() * 0.6;
            let off = 0.35 + rng.f32() * 0.35;
            let lx = cx + ang.cos() * rx * off;
            let ly = cy + ang.sin() * ry * off * 0.8;
            let lrx = rx * (0.42 + rng.f32() * 0.25);
            let lry = ry * (0.42 + rng.f32() * 0.25);
            self.carve_blob(lx, ly, lrx, lry, 0.26, phase + j as f32 * 1.7, allow_surface);
        }
    }

    fn nearest_cave_node(nodes: &[(f32, f32)], x: f32, y: f32) -> Option<(f32, f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        for &(nx, ny) in nodes {
            let dx = nx - x;
            let dy = ny - y;
            let d2 = dx * dx + dy * dy;
            if best.map(|b| d2 < b.2).unwrap_or(true) {
                best = Some((nx, ny, d2));
            }
        }
        best
    }

    /// Liga um ponto novo à rede de cavernas existente por uma passagem
    /// sinuosa.
    fn attach_point(
        &mut self,
        rng: &mut Rng,
        nodes: &mut Vec<(f32, f32)>,
        x: f32,
        y: f32,
        radius: f32,
    ) {
        if let Some((nx, ny, d2)) = Self::nearest_cave_node(nodes, x, y) {
            if d2 > 4.0 {
                let phase = rng.f32() * 20.0;
                self.carve_connector(x, y, nx, ny, radius, phase, nodes);
            }
        }
    }

    /// Liga o sistema recém-escavado (em `local`) à rede global pelo par de
    /// nós mais próximos, garantindo um único grande sistema interligado.
    fn connect_local_to_network(
        &mut self,
        rng: &mut Rng,
        local: &[(f32, f32)],
        nodes: &mut Vec<(f32, f32)>,
        radius: f32,
    ) {
        if local.is_empty() || nodes.is_empty() {
            return;
        }
        let mut best: Option<(f32, f32, f32, f32, f32)> = None;
        for &(lx, ly) in local {
            let xu = lx.clamp(0.0, (self.w - 1) as f32) as usize;
            if ly < self.surface_at[xu] as f32 + 18.0 {
                continue;
            }
            if let Some((nx, ny, d2)) = Self::nearest_cave_node(nodes, lx, ly) {
                if best.map(|b| d2 < b.0).unwrap_or(true) {
                    best = Some((d2, lx, ly, nx, ny));
                }
            }
        }
        if let Some((d2, lx, ly, nx, ny)) = best {
            if d2 > 4.0 {
                let phase = rng.f32() * 20.0;
                self.carve_connector(lx, ly, nx, ny, radius, phase, nodes);
            }
        }
    }

    /// Escolhe um ponto já escavado da rede dentro de uma faixa de
    /// profundidade (tiles abaixo da superfície).
    fn pick_network_node(
        &self,
        rng: &mut Rng,
        nodes: &[(f32, f32)],
        min_depth: f32,
        max_depth: f32,
    ) -> Option<(f32, f32)> {
        if nodes.is_empty() {
            return None;
        }
        for _ in 0..48 {
            let &(nx, ny) = &nodes[rng.range(0, nodes.len() as i32) as usize];
            let xu = nx.clamp(0.0, (self.w - 1) as f32) as usize;
            let depth = ny - self.surface_at[xu] as f32;
            if depth >= min_depth && depth <= max_depth {
                return Some((nx, ny));
            }
        }
        None
    }

    /// Túnel sinuoso com rumo ondulante, raio variável (ruído médio + campo
    /// macro + profundidade + bioma), contorno lobulado, ramificações e
    /// salas ocasionais. A direção é suavizada e desviada das fronteiras
    /// (superfície, inferno e bordas do mundo) sem cantos retos.
    fn carve_worm_system(
        &mut self,
        rng: &mut Rng,
        start: Worm,
        max_branch_depth: u8,
        nodes: &mut Vec<(f32, f32)>,
    ) {
        let seed = self.seed;
        let mut stack = vec![start];
        while let Some(mut worm) = stack.pop() {
            let mut next_branch = rng.range(20, 40) as usize;
            let mut branches_made = 0usize;
            let total = worm.steps.max(1);
            let mut room_at = if worm.room_chance > 0.0 {
                rng.range(32, 72) as usize
            } else {
                usize::MAX
            };
            for step in 0..worm.steps {
                if step >= next_branch && worm.depth < max_branch_depth && branches_made < 3 {
                    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                    let bang = worm.ang + side * (0.6 + rng.f32() * 0.7);
                    let remain = (total - step) as f32;
                    let bsteps = ((remain * (0.35 + rng.f32() * 0.4)) as usize).max(24);
                    let bradius = (worm.radius * (0.68 + rng.f32() * 0.22)).max(2.0);
                    stack.push(Worm {
                        x: worm.x,
                        y: worm.y,
                        ang: bang,
                        base_ang: bang,
                        steps: bsteps,
                        radius: bradius,
                        phase: rng.f32() * 20.0,
                        depth: worm.depth + 1,
                        allow_surface: false,
                        room_chance: worm.room_chance * 0.5,
                        taper: true,
                    });
                    branches_made += 1;
                    next_branch += rng.range(28, 56) as usize;
                }
                let t = step as f32;
                // rumo ondulante em duas frequências (curvas amplas + serpenteio)
                let wob = (noise1(t * 0.032 + worm.phase, seed ^ 0x77A) - 0.5) * 2.35
                    + (noise1(t * 0.084 + worm.phase * 2.3, seed ^ 0x771) - 0.5) * 0.9;
                let mut tx = (worm.base_ang + wob).cos();
                let mut ty = (worm.base_ang + wob).sin();
                let xu = worm.x.clamp(0.0, (self.w - 1) as f32) as usize;
                let sy = self.surface_at[xu] as f32;
                let min_y = sy + 9.0;
                let max_y = HELL_Y as f32 - 8.0;
                if worm.y < min_y + 8.0 {
                    let k = ((min_y + 8.0 - worm.y) / 8.0).clamp(0.0, 1.0);
                    ty += k * 2.6;
                }
                if worm.y > max_y - 8.0 {
                    let k = ((worm.y - (max_y - 8.0)) / 8.0).clamp(0.0, 1.0);
                    ty -= k * 2.6;
                }
                if worm.x < 18.0 {
                    tx += ((18.0 - worm.x) / 18.0) * 2.2;
                }
                if worm.x > self.w as f32 - 18.0 {
                    tx -= ((worm.x - (self.w as f32 - 18.0)) / 18.0) * 2.2;
                }
                let target = ty.atan2(tx);
                let diff = wrap_angle(target - worm.ang);
                worm.ang += diff * 0.22;
                let stride = 1.1 + 0.25 * noise1(t * 0.035, seed ^ 0x773);
                worm.x += worm.ang.cos() * stride;
                worm.y += worm.ang.sin() * stride;
                worm.x = worm.x.clamp(5.0, (self.w - 6) as f32);
                worm.y = worm.y.clamp(5.0, (HELL_Y - 4) as f32);
                let taper = if worm.taper {
                    let e = (t / 9.0)
                        .min(1.0)
                        .min(((total as f32 - t) / 9.0).max(0.0));
                    0.76 + 0.24 * smooth01(e)
                } else {
                    1.0
                };
                let xi = worm.x.clamp(0.0, (self.w - 1) as f32) as usize;
                let mval = self.cave_macro(worm.x, worm.y);
                let (bmx, bmy) = match self.biome_at[xi] {
                    Biome::Forest => (1.0, 1.0),
                    Biome::Desert => (1.14, 0.92),
                    Biome::Snow => (0.92, 1.06),
                };
                let depth = ((worm.y - self.surface_at[xi] as f32)
                    / (HELL_Y as f32 - self.surface_at[xi] as f32).max(1.0))
                    .clamp(0.0, 1.0);
                let radius = (worm.radius
                    * (0.82 + 0.42 * mval)
                    * (0.92 + 0.18 * depth)
                    * (0.78 + 0.48 * noise1(t * 0.022 + worm.phase * 1.7, seed ^ 0x78B))
                    * taper)
                    .max(2.0);
                let phase = worm.phase + t * 0.014;
                self.carve_blob(
                    worm.x,
                    worm.y,
                    radius * 1.05 * bmx,
                    radius * 0.96 * bmy,
                    0.20,
                    phase,
                    worm.allow_surface,
                );
                if step == room_at {
                    if rng.chance(worm.room_chance) {
                        let rx = radius * (1.7 + rng.f32() * 0.9) * bmx;
                        let ry = radius * (1.15 + rng.f32() * 0.55) * bmy;
                        let rp = rng.f32() * std::f32::consts::TAU;
                        self.carve_blob(worm.x, worm.y, rx, ry, 0.25, rp, worm.allow_surface);
                    }
                    room_at += rng.range(45, 92) as usize;
                }
                if step % 6 == 0
                    && nodes.len() < 14000
                    && worm.y > self.surface_at[xi] as f32 + 12.0
                {
                    nodes.push((worm.x, worm.y));
                }
            }
        }
    }

    /// Passagem sinuosa entre dois pontos (usada para ligar sistemas, bolsões
    /// e câmaras). O desvio lateral cresce com o comprimento e some nas
    /// pontas; o traçado é mantido abaixo da superfície.
    fn carve_connector(
        &mut self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        radius: f32,
        phase: f32,
        nodes: &mut Vec<(f32, f32)>,
    ) {
        let dx = bx - ax;
        let dy = by - ay;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 0.5 {
            return;
        }
        let steps = ((dist / 0.8).ceil() as usize).max(2);
        let px = -dy / dist;
        let py = dx / dist;
        let seed = self.seed;
        let amp = (dist * 0.075).clamp(2.0, 55.0);
        let waves = (dist / 150.0).max(2.0);
        // desvio vertical suave para não raspar a superfície em colinas
        let mut dip = 0.0f32;
        for k in 1..40 {
            let t = k as f32 / 40.0;
            let bx = (ax + dx * t).clamp(5.0, (self.w - 6) as f32);
            let xi = bx as usize;
            let arc = (t * std::f32::consts::PI).sin();
            let min_y = self.surface_at[xi] as f32 + 9.0;
            let by = ay + dy * t;
            if by < min_y {
                let need = (min_y - by) / arc.max(0.15);
                if need > dip {
                    dip = need;
                }
            }
        }
        let dip = dip.min(260.0);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let arc = (t * std::f32::consts::PI).sin();
            let wob = ((noise1(t * waves + phase, seed ^ 0x79C) - 0.5) * 2.0
                + (noise1(t * waves * 2.2 + phase * 2.1, seed ^ 0x79D) - 0.5) * 0.7)
                * amp
                * arc;
            let x = (ax + dx * t + px * wob).clamp(5.0, (self.w - 6) as f32);
            let xi = x as usize;
            let min_y = self.surface_at[xi] as f32 + 7.0;
            let y = (ay + dy * t + py * wob + dip * arc)
                .max(min_y)
                .clamp(5.0, (HELL_Y - 4) as f32);
            let r = (radius * (0.95 + 0.14 * noise1(t * 3.0 + phase * 1.3, seed ^ 0x7AD)))
                .max(1.9);
            self.carve_blob(x, y, r, r * 0.95, 0.14, phase + t * 3.0, false);
            if i % 9 == 0 && nodes.len() < 14000 && y > self.surface_at[xi] as f32 + 12.0 {
                nodes.push((x, y));
            }
        }
    }

    /// Campo de cavernas amplas: manchas arredondadas e redes sinuosas que
    /// variam com profundidade, bioma e concentração macro.
    fn carve_noise_caves(&mut self, macro_f: &CaveField, cav: &CaveField) {
        let w = self.w;
        let seed = self.seed;
        for x in 4..w - 4 {
            let sy = self.surface_at[x];
            let top = sy + 7;
            if top + 6 >= HELL_Y - 2 {
                continue;
            }
            let xf = x as f32;
            let biome_adj = match self.biome_at[x] {
                Biome::Forest => 0.0,
                Biome::Desert => -0.028,
                Biome::Snow => 0.026,
            };
            for y in top..HELL_Y - 2 {
                let cur = self.tiles[y * w + x];
                if !matches!(cur, STONE | DIRT | SAND | SANDSTONE | SNOW | GRASS) {
                    continue;
                }
                let yf = y as f32;
                let depth = (y - top) as f32 / (HELL_Y - 2 - top) as f32;
                let ds = smooth01(depth);
                let m = macro_f.sample(xf, yf);
                let ms = smooth01((m - 0.28) / 0.44);
                let near_surface = 0.05 * (1.0 - ds) * (1.0 - ds) * (1.0 - ds);
                let th = 0.668 + biome_adj + near_surface - 0.048 * ds - (ms - 0.5) * 0.085;
                let c = cav.sample(xf, yf);
                if c > th - 0.015 {
                    // perturbação fina apenas na borda (micro escala) para a
                    // fronteira não ficar lisa demais
                    let micro = (noise2(xf * 0.16, yf * 0.16, seed ^ 0x66F) - 0.5) * 0.030;
                    if c + micro > th {
                        self.tiles[y * w + x] = AIR;
                    }
                }
            }
        }
    }

    /// Micro escala: talha reentrâncias de 1 bloco nas paredes de rocha
    /// expostas, dando textura rochosa sem fechar passagens (só alarga).
    fn apply_micro_roughness(&mut self) {
        let w = self.w;
        let src = self.tiles.clone();
        let seed = self.seed;
        let solid_nat = |t: u8| matches!(t, STONE | DIRT | SAND | SANDSTONE | SNOW | GRASS);
        for x in 3..w.saturating_sub(3) {
            let top = self.surface_at[x] + 6;
            if top + 4 >= HELL_Y {
                continue;
            }
            for y in top..HELL_Y - 2 {
                let i = y * w + x;
                if !solid_nat(src[i]) {
                    continue;
                }
                let adj_air = src[i - 1] == AIR
                    || src[i + 1] == AIR
                    || src[i - w] == AIR
                    || src[i + w] == AIR;
                if !adj_air {
                    continue;
                }
                let n = noise2(x as f32 * 0.55, y as f32 * 0.55, seed ^ 0x81A) * 0.72
                    + noise2(x as f32 * 1.15 + 5.0, y as f32 * 1.15 + 2.0, seed ^ 0x81B) * 0.28;
                if n > 0.60 {
                    self.tiles[i] = AIR;
                }
            }
        }
    }

    /// Limpeza e garantia de conectividade: fecha bolsões minúsculos de ar e
    /// liga qualquer sistema subterrâneo isolado à rede principal por uma
    /// passagem sinuosa, para não existirem cavernas inalcançáveis.
    fn cleanup_and_connect_caves(&mut self, rng: &mut Rng) {
        use std::collections::VecDeque;
        const MIN_POCKET: usize = 12;
        let (w, rows) = (self.w, HELL_Y);
        let total = w * rows;

        // 1) rotula todos os componentes de ar (inclui o céu)
        let mut labels = vec![0i32; total];
        let mut sizes: Vec<usize> = vec![0];
        let mut queue: VecDeque<usize> = VecDeque::new();
        for y in 0..rows {
            for x in 0..w {
                let idx = y * w + x;
                if self.tiles[idx] != AIR || labels[idx] != 0 {
                    continue;
                }
                let cid = sizes.len() as i32;
                sizes.push(0);
                labels[idx] = cid;
                queue.push_back(idx);
                while let Some(ci) = queue.pop_front() {
                    sizes[cid as usize] += 1;
                    let cx = ci % w;
                    let cy = ci / w;
                    if cx > 0 {
                        let ni = ci - 1;
                        if self.tiles[ni] == AIR && labels[ni] == 0 {
                            labels[ni] = cid;
                            queue.push_back(ni);
                        }
                    }
                    if cx + 1 < w {
                        let ni = ci + 1;
                        if self.tiles[ni] == AIR && labels[ni] == 0 {
                            labels[ni] = cid;
                            queue.push_back(ni);
                        }
                    }
                    if cy > 0 {
                        let ni = ci - w;
                        if self.tiles[ni] == AIR && labels[ni] == 0 {
                            labels[ni] = cid;
                            queue.push_back(ni);
                        }
                    }
                    if cy + 1 < rows {
                        let ni = ci + w;
                        if self.tiles[ni] == AIR && labels[ni] == 0 {
                            labels[ni] = cid;
                            queue.push_back(ni);
                        }
                    }
                }
            }
        }
        let main = sizes
            .iter()
            .enumerate()
            .skip(1)
            .max_by_key(|&(_, &s)| s)
            .map(|(i, _)| i as i32)
            .unwrap_or(0);
        if main == 0 {
            return;
        }

        // 2) fecha bolsões minúsculos (ilhas de 1..11 tiles) devolvendo rocha
        for y in 0..rows {
            for x in 0..w {
                let idx = y * w + x;
                if self.tiles[idx] != AIR {
                    continue;
                }
                let cid = labels[idx];
                if cid == main || sizes[cid as usize] >= MIN_POCKET {
                    continue;
                }
                let fill = [idx.wrapping_sub(1), idx + 1, idx.wrapping_sub(w), idx + w]
                    .iter()
                    .map(|&ni| self.tiles[ni])
                    .find(|&t| matches!(t, STONE | DIRT | SAND | SANDSTONE | SNOW))
                    .unwrap_or(STONE);
                self.tiles[idx] = fill;
            }
        }

        // 3) BFS multi-fonte a partir do ar da rede principal no subsolo:
        // distância e pai até o ponto mais próximo da rede principal.
        let mut dist = vec![u32::MAX; total];
        let mut parent = vec![u32::MAX; total];
        let mut q: VecDeque<usize> = VecDeque::new();
        let mut in_domain = |x: usize, y: usize| -> bool {
            x >= 4 && x + 4 < w && y >= 5 && y + 2 < rows && y >= self.surface_at[x] + 5
        };
        for y in 0..rows {
            for x in 0..w {
                let idx = y * w + x;
                if labels[idx] == main && in_domain(x, y) {
                    dist[idx] = 0;
                    q.push_back(idx);
                }
            }
        }
        while let Some(ci) = q.pop_front() {
            let d = dist[ci];
            let cx = ci % w;
            let cy = ci / w;
            let mut push = |ni: usize, nx: usize, ny: usize| {
                if dist[ni] == u32::MAX && in_domain(nx, ny) {
                    dist[ni] = d + 1;
                    parent[ni] = ci as u32;
                    q.push_back(ni);
                }
            };
            if cx > 4 {
                push(ci - 1, cx - 1, cy);
            }
            if cx + 5 < w {
                push(ci + 1, cx + 1, cy);
            }
            if cy > 5 {
                push(ci - w, cx, cy - 1);
            }
            if cy + 3 < rows {
                push(ci + w, cx, cy + 1);
            }
        }

        // 4) para cada componente isolado grande, escolhe a célula mais perto
        // da rede e escava uma passagem sinuosa até ela.
        let ncomp = sizes.len();
        let mut best: Vec<(u32, usize)> = vec![(u32::MAX, 0); ncomp];
        for y in 5..rows - 2 {
            for x in 4..w - 4 {
                let idx = y * w + x;
                if self.tiles[idx] != AIR {
                    continue;
                }
                let cid = labels[idx] as usize;
                if cid == main as usize || sizes[cid] < MIN_POCKET || dist[idx] == u32::MAX {
                    continue;
                }
                if dist[idx] < best[cid].0 {
                    best[cid] = (dist[idx], idx);
                }
            }
        }
        let mut dummy_nodes: Vec<(f32, f32)> = Vec::new();
        for cid in 1..ncomp {
            if cid as i32 == main || sizes[cid] < MIN_POCKET || best[cid].0 == u32::MAX {
                continue;
            }
            // reconstrói o caminho do componente até a rede principal
            let mut path: Vec<(f32, f32)> = Vec::new();
            let mut cur = best[cid].1;
            let mut guard = 0usize;
            loop {
                path.push(((cur % w) as f32 + 0.5, (cur / w) as f32 + 0.5));
                let p = parent[cur];
                if p == u32::MAX || dist[cur] == 0 || guard > 3000 {
                    break;
                }
                cur = p as usize;
                guard += 1;
            }
            if path.len() < 2 {
                continue;
            }
            path.reverse(); // começa na rede principal e termina no componente
            let n = path.len();
            let a = path[0];
            let b = path[n - 1];
            let cdx = b.0 - a.0;
            let cdy = b.1 - a.1;
            let clen = (cdx * cdx + cdy * cdy).sqrt().max(1.0);
            let nx = -cdy / clen;
            let ny = cdx / clen;
            let amp = (clen * 0.10).clamp(1.5, 18.0);
            let waves = (clen / 110.0).clamp(1.0, 5.0);
            let phase = rng.f32() * 20.0;
            for (i, &(px, py)) in path.iter().enumerate() {
                let t = i as f32 / (n - 1).max(1) as f32;
                let arc = (t * std::f32::consts::PI).sin();
                let wob = (noise1(t * waves * 2.0 + phase, self.seed ^ 0x7C1) - 0.5)
                    * 2.0
                    * amp
                    * arc;
                let x = (px + nx * wob).clamp(5.0, (w - 6) as f32);
                let xi = x as usize;
                let min_y = self.surface_at[xi] as f32 + 7.0;
                let y = (py + ny * wob)
                    .max(min_y)
                    .clamp(4.0, (HELL_Y - 4) as f32);
                let r = 1.95 + 0.25 * noise1(t * 15.0 + phase, self.seed ^ 0x7D2);
                self.carve_blob(x, y, r, r * 0.95, 0.13, phase + t * 4.0, false);
            }
        }
    }

    fn carve_caves(&mut self, rng: &mut Rng) {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let w = self.w;
        let k = (w / 1000).max(1);
        let mut nodes: Vec<(f32, f32)> = Vec::new();

        // 0) Campos de ruído (macro + cavernas amplas) e escavação orgânica
        let (macro_f, cav_f) = self.build_cave_fields();
        self.carve_noise_caves(&macro_f, &cav_f);

        // 1) Entradas de caverna na superfície: escolhidas espalhadas e em
        // ordem da esquerda para a direita; cada uma é ligada à rede
        // existente (a primeira inicia a rede), formando um grande sistema.
        let mut entrance_x: Vec<f32> = Vec::new();
        let mut tries = 0usize;
        while entrance_x.len() < 2 * k && tries < 40 * k {
            tries += 1;
            let x = rng.range(30, (w - 30) as i32) as f32;
            if (x - w as f32 * 0.5).abs() < 42.0 {
                continue;
            }
            if entrance_x.iter().any(|&ox| (ox - x).abs() < 230.0) {
                continue;
            }
            let xi = x as usize;
            let sy = self.surface_at[xi];
            // evita abrir buraco dentro de lagos de superfície
            if (sy.saturating_sub(4)..sy).any(|y| self.tiles[y * w + xi] == WATER) {
                continue;
            }
            entrance_x.push(x);
        }
        entrance_x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for x in entrance_x {
            let xi = x as usize;
            let sy = self.surface_at[xi];
            let ang = FRAC_PI_2 + (rng.f32() - 0.5) * 0.7;
            let steps = rng.range(80, 145) as usize;
            let radius = 2.3 + rng.f32() * 0.7;
            let phase = rng.f32() * 20.0;
            let start = Worm {
                x,
                y: sy as f32 - 1.0,
                ang,
                base_ang: ang,
                steps,
                radius,
                phase,
                depth: 0,
                allow_surface: true,
                room_chance: 0.22,
                taper: true,
            };
            let mut local: Vec<(f32, f32)> = Vec::new();
            self.carve_worm_system(rng, start, 1, &mut local);
            if !nodes.is_empty() {
                let cr = 2.7 + rng.f32() * 0.4;
                self.connect_local_to_network(rng, &local, &mut nodes, cr);
            }
            nodes.extend(local);
        }

        // 2) Macro: grandes câmaras/salões raros em zonas de campo macro alto,
        // ligados à rede e com braços grossos saindo deles.
        let n_chambers = (2 + k / 2).max(2) as usize;
        let mut chambers: Vec<(f32, f32)> = Vec::new();
        for _ in 0..n_chambers {
            let mut best: Option<(f32, f32, f32)> = None;
            for _ in 0..16 {
                let cx = rng.range(70, (w - 70) as i32) as f32;
                let xi = cx as usize;
                let sy = self.surface_at[xi] as f32;
                let lo = sy + 95.0;
                let hi = HELL_Y as f32 - 30.0;
                if hi <= lo + 15.0 {
                    continue;
                }
                let cy = lo + rng.f32() * (hi - lo);
                let m = self.cave_macro(cx, cy);
                let close = chambers
                    .iter()
                    .any(|&(ox, oy)| ((ox - cx).powi(2) + (oy - cy).powi(2)).sqrt() < 220.0);
                let score = m - if close { 0.6 } else { 0.0 };
                if best.map(|b| score > b.2).unwrap_or(true) {
                    best = Some((cx, cy, score));
                }
            }
            let Some((cx, cy, _)) = best else { continue };
            let xi = cx as usize;
            let m = self.cave_macro(cx, cy);
            let (bx, by) = match self.biome_at[xi] {
                Biome::Forest => (1.0, 1.0),
                Biome::Desert => (1.18, 1.04),
                Biome::Snow => (0.92, 1.08),
            };
            let size = 0.9 + 0.42 * m;
            let rx = (13.5 + rng.f32() * 9.0) * size * bx;
            let ry = (6.5 + rng.f32() * 4.5) * (0.9 + 0.28 * m) * by;
            self.carve_room(rng, cx, cy, rx, ry, 3, false);
            if !nodes.is_empty() {
                let cr = 3.1 + rng.f32() * 0.4;
                self.attach_point(rng, &mut nodes, cx, cy, cr);
            }
            nodes.push((cx, cy));
            for j in 0..6 {
                let a = j as f32 * TAU / 6.0 + rng.f32();
                nodes.push((cx + a.cos() * rx * 0.55, cy + a.sin() * ry * 0.55));
            }
            chambers.push((cx, cy));
            let arms = 2 + if rng.chance(0.4) { 1 } else { 0 };
            for _ in 0..arms {
                let ang = rng.f32() * TAU;
                let steps = rng.range(70, 135) as usize;
                let radius = (3.0 + rng.f32() * 1.4) * (0.85 + 0.3 * m);
                let phase = rng.f32() * 20.0;
                let start = Worm {
                    x: cx,
                    y: cy,
                    ang,
                    base_ang: ang,
                    steps,
                    radius,
                    phase,
                    depth: 1,
                    allow_surface: false,
                    room_chance: 0.25,
                    taper: true,
                };
                self.carve_worm_system(rng, start, 1, &mut nodes);
            }
        }

        // 3) Macro: túneis-tronco longos e grossos que ampliam a rede.
        for _ in 0..k {
            let (x, y, from_node) = if rng.chance(0.6) {
                match self.pick_network_node(rng, &nodes, 55.0, 320.0) {
                    Some((nx, ny)) => (nx, ny, true),
                    None => (0.0, 0.0, false),
                }
            } else {
                (0.0, 0.0, false)
            };
            let (x, y) = if from_node {
                (x, y)
            } else {
                let x = rng.range(20, (w - 20) as i32) as f32;
                let xi = x as usize;
                let sy = self.surface_at[xi] as f32;
                let lo = sy + 55.0;
                let hi = HELL_Y as f32 - 28.0;
                if hi <= lo {
                    continue;
                }
                (x, lo + rng.f32() * (hi - lo))
            };
            if !from_node {
                self.attach_point(rng, &mut nodes, x, y, 2.8);
            }
            let ang = if rng.chance(0.55) {
                (rng.f32() - 0.5) * 0.9
            } else {
                FRAC_PI_2 + (rng.f32() - 0.5) * 1.1
            };
            let steps = rng.range(150, 250) as usize;
            let radius = 3.5 + rng.f32() * 1.6;
            let phase = rng.f32() * 20.0;
            let start = Worm {
                x,
                y,
                ang,
                base_ang: ang,
                steps,
                radius,
                phase,
                depth: 0,
                allow_surface: false,
                room_chance: 0.55,
                taper: true,
            };
            self.carve_worm_system(rng, start, 2, &mut nodes);
        }

        // 4) Média: corredores horizontais (rasos/médios), poços verticais
        // (profundos) e túneis pequenos de ligação, muitos brotando da rede.
        for _ in 0..3 * k {
            let (x, y, from_node) = if rng.chance(0.6) {
                match self.pick_network_node(rng, &nodes, 20.0, 135.0) {
                    Some((nx, ny)) => (nx, ny, true),
                    None => (0.0, 0.0, false),
                }
            } else {
                (0.0, 0.0, false)
            };
            let (x, y) = if from_node {
                (x, y)
            } else {
                let x = rng.range(20, (w - 20) as i32) as f32;
                let xi = x as usize;
                let sy = self.surface_at[xi] as f32;
                let lo = sy + 20.0;
                let hi = (sy + 120.0).min(HELL_Y as f32 - 26.0);
                if hi <= lo {
                    continue;
                }
                (x, lo + rng.f32() * (hi - lo))
            };
            if !from_node {
                self.attach_point(rng, &mut nodes, x, y, 2.2);
            }
            let ang = (rng.f32() - 0.5) * 1.0;
            let steps = rng.range(60, 130) as usize;
            let radius = 2.35 + rng.f32() * 0.9;
            let phase = rng.f32() * 20.0;
            let start = Worm {
                x,
                y,
                ang,
                base_ang: ang,
                steps,
                radius,
                phase,
                depth: 0,
                allow_surface: false,
                room_chance: 0.22,
                taper: true,
            };
            self.carve_worm_system(rng, start, 1, &mut nodes);
        }
        for _ in 0..2 * k {
            let (x, y, from_node) = if rng.chance(0.6) {
                match self.pick_network_node(rng, &nodes, 70.0, 310.0) {
                    Some((nx, ny)) => (nx, ny, true),
                    None => (0.0, 0.0, false),
                }
            } else {
                (0.0, 0.0, false)
            };
            let (x, y) = if from_node {
                (x, y)
            } else {
                let x = rng.range(20, (w - 20) as i32) as f32;
                let xi = x as usize;
                let sy = self.surface_at[xi] as f32;
                let lo = sy + 45.0;
                let hi = HELL_Y as f32 - 55.0;
                if hi <= lo {
                    continue;
                }
                (x, lo + rng.f32() * (hi - lo))
            };
            if !from_node {
                self.attach_point(rng, &mut nodes, x, y, 2.2);
            }
            let down = if rng.chance(0.62) { 1.0 } else { -1.0 };
            let ang = down * FRAC_PI_2 + (rng.f32() - 0.5) * 0.6;
            let steps = rng.range(70, 135) as usize;
            let radius = 2.3 + rng.f32() * 0.85;
            let phase = rng.f32() * 20.0;
            let start = Worm {
                x,
                y,
                ang,
                base_ang: ang,
                steps,
                radius,
                phase,
                depth: 0,
                allow_surface: false,
                room_chance: 0.15,
                taper: true,
            };
            self.carve_worm_system(rng, start, 1, &mut nodes);
        }
        for _ in 0..4 * k {
            let (x, y, from_node) = if rng.chance(0.55) {
                match self.pick_network_node(rng, &nodes, 18.0, 300.0) {
                    Some((nx, ny)) => (nx, ny, true),
                    None => (0.0, 0.0, false),
                }
            } else {
                (0.0, 0.0, false)
            };
            let (x, y) = if from_node {
                (x, y)
            } else {
                let x = rng.range(15, (w - 15) as i32) as f32;
                let xi = x as usize;
                let sy = self.surface_at[xi] as f32;
                let lo = sy + 15.0;
                let hi = HELL_Y as f32 - 15.0;
                if hi <= lo {
                    continue;
                }
                (x, lo + rng.f32() * (hi - lo))
            };
            if !from_node {
                self.attach_point(rng, &mut nodes, x, y, 2.0);
            }
            let ang = rng.f32() * TAU;
            let steps = rng.range(34, 78) as usize;
            let radius = 2.1 + rng.f32() * 0.6;
            let phase = rng.f32() * 20.0;
            let start = Worm {
                x,
                y,
                ang,
                base_ang: ang,
                steps,
                radius,
                phase,
                depth: 0,
                allow_surface: false,
                room_chance: 0.1,
                taper: true,
            };
            self.carve_worm_system(rng, start, 1, &mut nodes);
        }

        // 5) Média: bolsões arredondados, cada um ligado à rede por uma
        // passagem estreita e sinuosa.
        for _ in 0..6 * k {
            let x = rng.range(15, (w - 15) as i32) as f32;
            let xi = x as usize;
            let sy = self.surface_at[xi] as f32;
            let lo = sy + 25.0;
            let hi = HELL_Y as f32 - 14.0;
            if hi <= lo {
                continue;
            }
            let y = lo + rng.f32() * (hi - lo);
            let m = self.cave_macro(x, y);
            let (bx, by) = match self.biome_at[xi] {
                Biome::Forest => (1.0, 1.0),
                Biome::Desert => (1.15, 0.96),
                Biome::Snow => (0.92, 1.08),
            };
            let scale = (0.85 + 0.4 * m) * (0.8 + 0.45 * smooth01((y - lo) / (hi - lo).max(1.0)));
            let rx = (3.0 + rng.f32() * 2.3) * scale * bx;
            let ry = (2.2 + rng.f32() * 1.5) * scale * by;
            self.attach_point(rng, &mut nodes, x, y, 2.0);
            self.carve_room(rng, x, y, rx, ry, 1, false);
            nodes.push((x, y));
        }

        // 6) Micro: rugosidade fina nas paredes
        self.apply_micro_roughness();

        // 7) Fecha bolsões minúsculos e liga sistemas isolados à rede
        self.cleanup_and_connect_caves(rng);
    }

    fn build_hell(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let seed = self.seed;
        // limpa a região e constrói o piso de cinza
        let mut floor_at = vec![0usize; w];
        for x in 0..w {
            let xf = x as f32;
            let fl = (h - 20) as f32
                - (noise1(xf * 0.02 + 7.0, seed ^ 0x404) - 0.5) * 34.0
                - (noise1(xf * 0.06, seed ^ 0x405) - 0.5) * 8.0;
            let fl = (fl as usize).clamp(HELL_Y + 10, h - 9);
            floor_at[x] = fl;
            for y in HELL_Y..h {
                self.tiles[y * w + x] = if y >= fl { ASH } else { AIR };
            }
            for y in (h - 2)..h {
                self.tiles[y * w + x] = ASH;
            }
            // teto irregular de cinza/pedra na fronteira com o subterrâneo
            let roof = HELL_Y - 1 - (noise1(xf * 0.05, seed ^ 0x406) * 4.0) as usize;
            for y in roof..=HELL_Y {
                self.tiles[y * w + x] = STONE;
            }
        }
        // lagos de lava: onde o piso é mais baixo que o nível h-16
        let level = h - 16;
        for x in 0..w {
            let fl = floor_at[x];
            if fl > level {
                for y in level..fl {
                    self.tiles[y * w + x] = LAVA;
                }
            }
        }
        // ruínas de tijolos de obsidiana (torres ocas com baú e cristal)
        let k = (w / 1000).max(1);
        for _ in 0..8 * k {
            let cx = rng.range(40, (w - 40) as i32) as usize;
            let base = floor_at[cx];
            if base > h - 4 {
                continue;
            }
            let tw = 9usize;
            let th = 9 + rng.range(0, 5) as usize;
            let x0 = cx.saturating_sub(tw / 2);
            if x0 + tw >= w {
                continue;
            }
            if base < th + 12 {
                continue;
            }
            let y0 = base - th;
            // piso interno
            for x in x0..x0 + tw {
                for y in base..(base + 3).min(h) {
                    self.tiles[y * w + x] = OBSIDIAN_BRICKS;
                }
                if floor_at[x] < base {
                    for y in floor_at[x]..base {
                        self.tiles[y * w + x] = OBSIDIAN_BRICKS;
                    }
                }
            }
            for y in y0..base {
                for x in x0..x0 + tw {
                    let edge = x == x0 || x == x0 + tw - 1 || y == y0;
                    let door = y >= base - 3 && (x == x0 || x == x0 + tw - 1);
                    let tile = if edge && !door { OBSIDIAN_BRICKS } else { AIR };
                    self.tiles[y * w + x] = tile;
                }
            }
            // tesouro
            let cx_in = x0 + tw / 2;
            if base >= 2 && base - 1 < h {
                self.tiles[(base - 1) * w + cx_in] = CHEST;
                self.chests.insert(
                    (cx_in as i32, (base - 1) as i32),
                    Chest {
                        items: vec![
                            Stack::new("gold_bar", rng.range(2, 6) as u32),
                            Stack::new("hellstone_bar", rng.range(1, 4) as u32),
                            Stack::new("healing_potion", rng.range(1, 4) as u32),
                            Stack::new("life_crystal", 1),
                            Stack::new("gold_coin", rng.range(1, 5) as u32),
                        ],
                    },
                );
            }
            let cxs = x0 + 2;
            if base >= 2 {
                self.tiles[(base - 1) * w + cxs] = LIFE_CRYSTAL;
            }
        }
    }

    fn place_ores(&mut self, rng: &mut Rng) {
        let w = self.w;
        let k = (w / 1000).max(1);
        let rock = [STONE, DIRT, SANDSTONE, SNOW, SAND];
        // cobre
        for _ in 0..560 * k {
            let x = rng.range(4, (w - 4) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 4).min(HELL_Y - 6) as i32;
            let hi = (HELL_Y - 4) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            self.blob(x as i32, y as i32, rng.range(3, 8), COPPER, &rock, rng);
        }
        // ferro
        for _ in 0..450 * k {
            let x = rng.range(4, (w - 4) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 22).min(HELL_Y - 6) as i32;
            let hi = (HELL_Y - 4) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            self.blob(x as i32, y as i32, rng.range(3, 7), IRON, &rock, rng);
        }
        // ouro
        for _ in 0..280 * k {
            let x = rng.range(4, (w - 4) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 62).min(HELL_Y - 6) as i32;
            let hi = (HELL_Y - 4) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            self.blob(x as i32, y as i32, rng.range(2, 6), GOLD, &rock, rng);
        }
        // pedra do inferno
        let ash = [ASH];
        for _ in 0..170 * k {
            let x = rng.range(4, (w - 4) as i32) as usize;
            let y = rng.range((HELL_Y + 8) as i32, (self.h - 3) as i32);
            self.blob(x as i32, y, rng.range(3, 7), HELLSTONE, &ash, rng);
        }
    }

    fn blob(&mut self, cx: i32, cy: i32, size: i32, tile: u8, replace: &[u8], rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let mut x = cx;
        let mut y = cy;
        for _ in 0..size * 3 {
            if x > 1 && y > 1 && (x as usize) < w - 1 && (y as usize) < h - 1 {
                let i = y as usize * w + x as usize;
                if replace.contains(&self.tiles[i]) {
                    self.tiles[i] = tile;
                }
            }
            x += rng.range(-1, 2);
            y += rng.range(-1, 2);
        }
    }

    fn place_liquids(&mut self, rng: &mut Rng) {
        let w = self.w;
        let k = (w / 1000).max(1);
        let mut placed = 0;
        let mut tries = 0;
        while placed < 45 * k && tries < 10000 * k {
            tries += 1;
            let x = rng.range(8, (w - 8) as i32) as usize;
            let sy = self.surface_at[x];
            let y = rng.range((sy + 18) as i32, (HELL_Y - 12) as i32) as usize;
            // procura piso de caverna
            if self.tiles[y * w + x] != AIR || !tile_def(self.tiles[(y + 1) * w + x]).solid {
                continue;
            }
            if self.tiles[(y - 1) * w + x] != AIR {
                continue;
            }
            let depth = rng.range(2, 4) as usize;
            let level = y.saturating_sub(depth);
            // inunda a vizinhança abaixo do nível (BFS limitado)
            let mut queue = std::collections::VecDeque::new();
            let mut seen = std::collections::HashSet::new();
            queue.push_back((x, y));
            seen.insert((x, y));
            let mut filled = 0;
            while let Some((cx, cy)) = queue.pop_front() {
                if self.tiles[cy * w + cx] != AIR || cy < level || cy > y {
                    continue;
                }
                // só inunda com apoio embaixo (chão sólido ou água já colocada):
                // sem isso a BFS espalhava água para o lado sobre buracos e ela
                // ficava flutuando no ar nas cavernas
                let below_supported = cy + 1 < self.h && {
                    let b = self.tiles[(cy + 1) * w + cx];
                    tile_def(b).solid || b == WATER
                };
                if !below_supported {
                    continue;
                }
                self.tiles[cy * w + cx] = WATER;
                filled += 1;
                if filled > 140 {
                    break;
                }
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1)] {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx > 0 && ny > 0 && (nx as usize) < w - 1 && ny < y as i32 + 1 {
                        let key = (nx as usize, ny as usize);
                        if seen.insert(key) && self.tiles[ny as usize * w + nx as usize] == AIR {
                            queue.push_back(key);
                        }
                    }
                }
            }
            if filled > 0 {
                placed += 1;
            }
        }
    }

    fn place_decor(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        for x in 0..w {
            let sy = self.surface_at[x];
            if sy < 10 {
                continue;
            }
            // ervas na superfície
            if self.tiles[sy * w + x] == GRASS && self.tiles[(sy - 1) * w + x] == AIR && rng.chance(0.10) {
                self.tiles[(sy - 1) * w + x] = HERB;
            }
        }
        // cogumelos em cavernas
        let k = (w / 1000).max(1);
        let mut count = 0;
        let mut tries = 0;
        while count < 320 * k && tries < 14000 * k {
            tries += 1;
            let x = rng.range(4, (w - 4) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 10) as i32;
            let hi = (HELL_Y - 2) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            if self.tiles[y * w + x] == AIR
                && self.tiles[(y - 1) * w + x] == AIR
                && matches!(self.tiles[(y + 1) * w + x], DIRT | STONE | ASH | SANDSTONE)
            {
                self.tiles[y * w + x] = MUSHROOM;
                count += 1;
            }
        }
        let _ = h;
    }

    fn place_crystals_and_chests(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        // cristais de vida em cavernas
        let k = (w / 1000).max(1);
        let mut placed = 0;
        let mut tries = 0;
        while placed < 44 * k && tries < 20000 * k {
            tries += 1;
            let x = rng.range(6, (w - 6) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 26) as i32;
            let hi = (HELL_Y - 4) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            if self.tiles[y * w + x] == AIR
                && self.tiles[(y - 1) * w + x] == AIR
                && self.tiles[(y - 2) * w + x] == AIR
                && self.tiles[(y - 3) * w + x] == AIR
                && tile_def(self.tiles[(y + 1) * w + x]).solid
                && !matches!(self.tiles[(y + 1) * w + x], CHEST | LIFE_CRYSTAL)
            {
                self.tiles[y * w + x] = LIFE_CRYSTAL;
                placed += 1;
            }
        }
        // baús espalhados pelo subsolo
        let mut placed = 0;
        tries = 0;
        while placed < 56 * k && tries < 22000 * k {
            tries += 1;
            let x = rng.range(6, (w - 6) as i32) as usize;
            let sy = self.surface_at[x];
            let lo = (sy + 14) as i32;
            let hi = (HELL_Y - 8) as i32;
            if hi <= lo {
                continue;
            }
            let y = rng.range(lo, hi) as usize;
            if self.tiles[y * w + x] != AIR
                || self.tiles[(y - 1) * w + x] != AIR
                || self.tiles[(y - 2) * w + x] != AIR
                || self.tiles[(y - 3) * w + x] != AIR
                || !tile_def(self.tiles[(y + 1) * w + x]).solid
                || matches!(self.tiles[(y + 1) * w + x], CHEST | LIFE_CRYSTAL)
            {
                continue;
            }
            // não empilha baú em cima de cristal/baú nem tapa o espaço livre
            // acima de um cristal já colocado
            let blocks_headroom = (1..=3).any(|dy| {
                matches!(self.tiles[(y + dy) * w + x], CHEST | LIFE_CRYSTAL)
            });
            if blocks_headroom {
                continue;
            }
            self.tiles[y * w + x] = CHEST;
            let mut items = Vec::new();
            // pilhas de loot
            let n = rng.range(2, 5);
            for _ in 0..n {
                let item = match rng.range(0, 12) {
                    0 => ("torch", rng.range(3, 9) as u32),
                    1 => ("copper_bar", rng.range(2, 6) as u32),
                    2 => ("iron_bar", rng.range(1, 5) as u32),
                    3 => ("gold_bar", rng.range(1, 3) as u32),
                    4 => ("healing_potion", rng.range(1, 3) as u32),
                    5 => ("gel", rng.range(2, 8) as u32),
                    6 => ("mushroom", rng.range(1, 4) as u32),
                    7 => ("copper_coin", rng.range(8, 25) as u32),
                    8 => ("silver_coin", rng.range(1, 6) as u32),
                    9 => ("gold_coin", 1),
                    10 => ("torch", rng.range(4, 12) as u32),
                    _ => ("planks", rng.range(4, 12) as u32),
                };
                items.push(Stack::new(item.0, item.1));
            }
            if rng.chance(0.30) {
                items.push(Stack::new("life_crystal", 1));
            }
            // Semente Antiga: encontrada em baús das cavernas, desperta o chefe no altar
            if rng.chance(0.14) {
                items.push(Stack::new("ancient_seed", 1));
            }
            // evita itens duplicados no mesmo baú (soma as pilhas)
            let mut merged: Vec<Stack> = Vec::new();
            for it in items {
                if let Some(e) = merged.iter_mut().find(|s| s.item == it.item) {
                    e.count += it.count;
                } else {
                    merged.push(it);
                }
            }
            self.chests.insert((x as i32, y as i32), Chest { items: merged });
            placed += 1;
        }
        let _ = h;
    }

    fn place_trees(&mut self, rng: &mut Rng) {
        let w = self.w;
        let mut last = 0i32;
        for x in 3..w - 3 {
            let sy = self.surface_at[x];
            if sy < 12 || self.tiles[sy * w + x] != GRASS {
                continue;
            }
            if (x as i32) - last < 6 {
                continue;
            }
            if !(rng.chance(0.28) && self.tiles[(sy - 1) * w + x] == AIR) {
                continue;
            }
            last = x as i32;
            // árvores altas e finas, com tronco por onde se passa (TRUNK não é sólido)
            let height = rng.range(9, 16) as usize;
            for i in 1..=height {
                if sy > i && self.tiles[(sy - i) * w + x] == AIR {
                    self.tiles[(sy - i) * w + x] = TRUNK;
                }
            }
            let top = sy - height;
            let r = 3 + rng.range(0, 2) as usize;
            for dy in 0..=r {
                for dx in -(r as i32)..=(r as i32) {
                    if dx * dx + (dy as i32) * (dy as i32) > (r * r + 1) as i32 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let ny = top as i32 - dy as i32 + 1;
                    if nx > 0 && ny > 0 && (nx as usize) < w {
                        let i = ny as usize * w + nx as usize;
                        if self.tiles[i] == AIR {
                            self.tiles[i] = LEAVES;
                        }
                    }
                }
            }
        }
    }

    /// Estrutura natural do primeiro chefe: uma árvore morta gigante com raízes
    /// enormes na superfície; descendo pelo tronco oco chega-se a uma câmara
    /// subterrânea aberta com o Altar das Raízes (e um baú com Semente Antiga).
    /// A câmara não é uma arena fechada: é só terreno escavado no mundo real.
    pub fn build_root_altar(&mut self) {
        let w = self.w;
        let h = self.h;
        if w < 120 || self.spawn_tile.1 >= h {
            return;
        }
        let (sx, _sy_spawn) = self.spawn_tile;
        let mut rng = Rng::new(self.seed ^ 0xA17A_2501);
        // procura uma coluna de floresta a uma distância caminhável do spawn
        let first_sign = if rng.chance(0.5) { 1i32 } else { -1i32 };
        let mut bx_opt: Option<usize> = None;
        'busca: for d in 24..90i32 {
            for sign in [first_sign, -first_sign] {
                let cand = sx as i32 + sign * d;
                if cand < 40 || cand >= w as i32 - 40 {
                    continue;
                }
                let cand = cand as usize;
                if self.biome_at.get(cand).copied() != Some(Biome::Forest) {
                    continue;
                }
                let sy = self.surface_at[cand];
                if !(75..=175).contains(&sy) {
                    continue;
                }
                // sem lago/água na superfície e sem paredão muito íngreme
                if (0..sy).any(|y| self.tiles[y * w + cand] == WATER || self.tiles[y * w + cand] == LAVA) {
                    continue;
                }
                let lo = self.surface_at[cand - 18..=cand + 18].iter().copied().min().unwrap_or(sy);
                let hi = self.surface_at[cand - 18..=cand + 18].iter().copied().max().unwrap_or(sy);
                if hi - lo > 34 {
                    continue;
                }
                bx_opt = Some(cand);
                break 'busca;
            }
        }
        // Fallback para mundos antigos/terrenos atípicos: se nenhuma coluna
        // atendeu aos critérios estéticos, escolhe uma coluna válida perto do
        // spawn assim mesmo (a câmara é escavada, então sempre funciona).
        if bx_opt.is_none() {
            let first = if self.seed & 1 == 0 { 1i32 } else { -1i32 };
            'fallback: for d in 16..400i32 {
                for sign in [first, -first] {
                    let cand = sx as i32 + sign * d;
                    if cand >= 24 && cand < w as i32 - 24 {
                        bx_opt = Some(cand as usize);
                        break 'fallback;
                    }
                }
            }
        }
        let Some(bx) = bx_opt else { return };
        let sy = self.surface_at[bx];
        let half = 20usize; // meia largura da câmara (41 blocos)
        let cy = (sy + 22).min(HELL_Y - 14); // piso da câmara (subterrâneo raso)
        let ceil = cy - 9; // teto da câmara (10 blocos de altura)
        if cy <= ceil + 4 || bx < half + 4 || bx + half + 4 >= w {
            return;
        }

        // limpa árvores/folhas comuns ao redor da árvore morta na superfície
        // (raio maior para não sobrar copa flutuando de árvores vizinhas)
        for x in bx.saturating_sub(18)..=(bx + 18).min(w - 1) {
            let s = self.surface_at[x];
            for y in s.saturating_sub(26)..s.min(h) {
                let t = self.tiles[y * w + x];
                if t == TRUNK || t == LEAVES {
                    self.tiles[y * w + x] = AIR;
                }
            }
        }

        // câmara: escava o interior, garante piso e paredes de pedra (mundo real,
        // sem bloqueio invisível) e mantém a entrada pelo poço sob o tronco.
        // Buracos de cavernas naturais que já cruzavam a casca são preservados
        // para que a estrutura não corte sistemas de caverna existentes.
        let x0 = bx - half;
        let x1 = bx + half;
        let oa_y0 = ceil.saturating_sub(1);
        let oa_y1 = (cy + 4).min(h - 1);
        let oa_x0 = x0.saturating_sub(1);
        let oa_x1 = (x1 + 1).min(w - 1);
        let oa_w = oa_x1 - oa_x0 + 1;
        let was_air: Vec<bool> = (oa_y0..=oa_y1)
            .flat_map(|y| (oa_x0..=oa_x1).map(move |x| (y, x)))
            .map(|(y, x)| self.tiles[y * w + x] == AIR)
            .collect();
        let old_air = |x: usize, y: usize| -> bool {
            if y >= oa_y0 && y <= oa_y1 && x >= oa_x0 && x <= oa_x1 {
                was_air[(y - oa_y0) * oa_w + (x - oa_x0)]
            } else {
                false
            }
        };
        for x in (x0 - 1)..=(x1 + 1) {
            if x >= w {
                continue;
            }
            for y in (ceil - 1)..ceil {
                if !old_air(x, y) {
                    self.tiles[y * w + x] = STONE; // teto (será aberto no poço)
                }
            }
            for y in ceil..cy {
                self.tiles[y * w + x] = AIR;
            }
            for y in cy..(cy + 4).min(h) {
                let center_floor = y == cy && (x as i32 - bx as i32).abs() <= 3;
                if center_floor || !old_air(x, y) {
                    self.tiles[y * w + x] = if y == cy { STONE } else { DIRT };
                }
            }
        }
        for x in [x0 - 1, x1 + 1] {
            if x < w {
                for y in (ceil - 1)..(cy + 4).min(h) {
                    if !old_air(x, y) {
                        self.tiles[y * w + x] = STONE;
                    }
                }
            }
        }
        // baús/vida gerados dentro da câmara dão lugar à estrutura
        let (cx0, cx1, cy0, cy1) = ((x0 as i32) - 2, (x1 as i32) + 2, (ceil as i32) - 2, (cy as i32) + 4);
        self.chests.retain(|&(x, y), _| !(x >= cx0 && x <= cx1 && y >= cy0 && y <= cy1));

        // poço de 3 blocos de largura do tronco oco até a câmara
        let shaft_bottom = ceil - 1;
        for y in (sy.saturating_sub(1))..shaft_bottom {
            for dx in -1i32..=1 {
                let x = (bx as i32 + dx) as usize;
                self.tiles[y * w + x] = AIR;
            }
        }
        // paredes do poço: raízes decorativas (não sólidas) e pedra atrás
        for y in (sy + 1)..shaft_bottom {
            for dx in [-2i32, 2] {
                let x = (bx as i32 + dx) as usize;
                if self.tiles[y * w + x] != AIR || true {
                    self.tiles[y * w + x] = ROOT;
                }
            }
        }
        // abre o teto da câmara no poço e garante acesso
        for dx in -1i32..=1 {
            let x = (bx as i32 + dx) as usize;
            for y in (ceil - 1)..ceil {
                self.tiles[y * w + x] = AIR;
            }
            for y in (shaft_bottom.saturating_sub(2))..shaft_bottom {
                self.tiles[y * w + x] = AIR;
            }
        }

        // tronco morto (oco, não sólido) saindo da superfície
        for y in sy.saturating_sub(13)..sy {
            for dx in -1i32..=1 {
                let x = (bx as i32 + dx) as usize;
                self.tiles[y * w + x] = ROOT;
            }
        }
        // galhos secos no topo
        let top = sy.saturating_sub(13);
        for i in 0..6i32 {
            let lx = bx as i32 - 2 - i;
            let ly = top as i32 + 1 + i / 2;
            if lx > 1 && ly > 1 {
                self.tiles[ly as usize * w + lx as usize] = ROOT;
                if i % 2 == 0 && lx > 2 {
                    self.tiles[(ly + 1) as usize * w + (lx - 1) as usize] = ROOT;
                }
            }
            let rx = bx as i32 + 2 + i;
            let ry = top as i32 + 2 + i / 2;
            if rx + 1 < w as i32 && ry > 1 {
                self.tiles[ry as usize * w + rx as usize] = ROOT;
                if i % 2 == 0 && rx + 1 < w as i32 {
                    self.tiles[(ry + 1) as usize * w + (rx + 1) as usize] = ROOT;
                }
            }
        }
        // raízes enormes rastejando pela superfície dos dois lados da árvore
        for sign in [-1i32, 1] {
            for d in 2..=17i32 {
                let xx = bx as i32 + sign * d;
                if xx < 1 || xx >= w as i32 - 1 {
                    continue;
                }
                let xx = xx as usize;
                let gy = self.surface_at[xx] as i32;
                let arch = ((d as f32 - 2.0) / 15.0 * std::f32::consts::PI).sin();
                let bump = arch * (2.6 + if sign > 0 { 0.8 } else { 0.3 });
                let yy = gy - 1 - bump.round() as i32;
                for th in 0..2i32 {
                    let y = yy + th;
                    if y > 1 && y < h as i32 {
                        let i = y as usize * w + xx;
                        if self.tiles[i] == AIR || self.tiles[i] == LEAVES || self.tiles[i] == TRUNK {
                            self.tiles[i] = ROOT;
                        }
                    }
                }
            }
        }

        // decoração da câmara: pilares/raízes nas laterais e teto (sem fechar o centro)
        for dx in [-(half as i32 - 4), half as i32 - 4] {
            let px = (bx as i32 + dx) as usize;
            for y in (cy - 3)..cy {
                self.tiles[y * w + px] = DEAD_WOOD;
            }
            self.tiles[(cy - 4) * w + px] = ROOT;
            self.tiles[(cy - 5) * w + px] = ROOT;
            self.tiles[(cy - 4) * w + (px as i32 - dx.signum()) as usize] = DEAD_WOOD;
        }
        for &(dx, len) in &[(-(half as i32) + 5, 3i32), (-(half as i32) + 6, 2), (half as i32 - 5, 3), (half as i32 - 6, 2)] {
            let px = (bx as i32 + dx) as usize;
            for k in 0..len {
                let y = ceil + k as usize;
                if y < cy {
                    self.tiles[y * w + px] = DEAD_WOOD;
                }
            }
        }
        // raízes decorativas nas pontas da câmara
        for &(dx, dy0, dy1) in &[(-(half as i32 - 1), 3i32, 7i32), (half as i32 - 1, 3, 7), (-(half as i32 - 2), 4, 6), (half as i32 - 2, 4, 6)] {
            let px = (bx as i32 + dx) as usize;
            for dy in dy0..=dy1 {
                let y = cy - dy as usize;
                if y > ceil {
                    self.tiles[y * w + px] = ROOT;
                }
            }
        }

        // piso da câmara: altar no centro, baú com Semente Antiga à esquerda
        for y in cy..(cy + 4).min(h) {
            for x in x0..=x1 {
                let center_floor = y == cy && (x as i32 - bx as i32).abs() <= 3;
                if center_floor || !old_air(x, y) {
                    self.tiles[y * w + x] = if y == cy { STONE } else { DIRT };
                }
            }
        }
        let ax = bx;
        let ay = cy - 1;
        self.tiles[ay * w + ax] = ALTAR;
        self.altar_tile = Some((ax, ay));
        // baú da estrutura (garante a Semente Antiga para quem chegar ao altar)
        let chx = bx.saturating_sub(half - 7);
        let chy = cy - 1;
        self.tiles[chy * w + chx] = CHEST;
        self.chests.insert(
            (chx as i32, chy as i32),
            Chest {
                items: vec![
                    Stack::new("ancient_seed", 1),
                    Stack::new("torch", 6),
                    Stack::new("healing_potion", 1),
                    Stack::new("corrupted_wood", 2),
                ],
            },
        );
    }

    /// Localiza o altar dentre os tiles (usado ao carregar saves).
    pub fn find_altar_in_tiles(&mut self) -> bool {
        self.altar_tile = None;
        for y in 0..self.h {
            let row = y * self.w;
            for x in 0..self.w {
                if self.tiles[row + x] == ALTAR {
                    self.altar_tile = Some((x, y));
                    return true;
                }
            }
        }
        false
    }

    /// Recalcula `surface_at` e `biome_at` a partir dos blocos realmente
    /// carregados (saves antigos podem ter a superfície em outra altura) e
    /// ajusta o ponto de spawn para a superfície real, sem alterar blocos.
    pub fn refresh_loaded_terrain(&mut self) {
        let (w, h) = (self.w, self.h);
        for x in 0..w {
            let mut top = h.saturating_sub(1);
            for y in 0..h {
                let t = self.tiles[y * w + x];
                // só terreno natural conta como superfície (ignora construções)
                if matches!(t, GRASS | SAND | SNOW | DIRT | SANDSTONE | STONE | ASH | HELLSTONE) {
                    top = y;
                    break;
                }
            }
            self.surface_at[x] = top;
            let t = self.tiles[top * w + x];
            self.biome_at[x] = match t {
                SAND | SANDSTONE => Biome::Desert,
                SNOW => Biome::Snow,
                _ => Biome::Forest,
            };
        }
        let sx = ((self.spawn_x / TILE).floor() as i32).clamp(0, w as i32 - 1) as usize;
        let sy = self.surface_at[sx];
        self.spawn_tile = (sx, sy);
        self.spawn_y = sy as f32 * TILE;
    }

    fn finish_spawn(&mut self) {
        let w = self.w;
        // procura um lugar de floresta perto do centro para nascer
        let mut best = w / 2;
        for dx in 0..w / 3 {
            for cand in [w / 2 + dx, w / 2 - dx] {
                if cand > 8 && cand < w - 8 && self.biome_at[cand] == Biome::Forest {
                    best = cand;
                    break;
                }
            }
            if self.biome_at[best] == Biome::Forest {
                break;
            }
        }
        let sy = self.surface_at[best];
        // limpa árvores/obstáculos ao redor do spawn e nivela o chão
        for x in best.saturating_sub(9)..=(best + 9).min(w - 1) {
            let s = self.surface_at[x];
            for y in s.saturating_sub(22)..s {
                self.tiles[y * w + x] = AIR;
            }
            for y in s..(s + 3).min(self.h) {
                if x >= best - 3 && x <= best + 3 {
                    self.tiles[y * w + x] = if y == s { GRASS } else { DIRT };
                }
            }
        }
        self.spawn_tile = (best, sy);
        self.spawn_x = best as f32 * TILE + TILE * 0.5;
        self.spawn_y = sy as f32 * TILE;
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Iluminação
    // ─────────────────────────────────────────────────────────────────────────

    pub fn recompute_light(&mut self) {
        let (w, h) = (self.w, self.h);
        let n = w * h;
        self.sky.clear();
        self.sky.resize(n, 0);
        self.blk.clear();
        self.blk.resize(n, 0);
        let solid: Vec<bool> = self.tiles.iter().map(|&t| tile_def(t).solid).collect();

        // luz do céu: colunas abertas até o primeiro bloco sólido
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); 16];
        for x in 0..w {
            for y in 0..h {
                let i = y * w + x;
                if solid[i] {
                    break;
                }
                self.sky[i] = 15;
                buckets[15].push(i);
            }
        }
        spread_light(w, h, &solid, &mut self.sky, &mut buckets);

        // luz de blocos (tochas, lava, fornalha, cristais, pedra do inferno)
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); 16];
        for i in 0..n {
            let l = tile_def(self.tiles[i]).light;
            if l > 0 {
                self.blk[i] = l.max(self.blk[i]);
                buckets[l as usize].push(i);
            }
        }
        spread_light(w, h, &solid, &mut self.blk, &mut buckets);
        self.light_dirty = false;
    }

    /// Luz final (0..=15 em ponto flutuante) na posição do tile, considerando
    /// o fator de luz do dia.
    #[inline]
    pub fn light_at(&self, x: i32, y: i32, daylight: f32) -> f32 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return 15.0;
        }
        let i = y as usize * self.w + x as usize;
        let s = self.sky[i] as f32 * daylight;
        let mut b = self.blk[i] as f32;
        if y as usize >= HELL_Y {
            b = b.max(4.0);
        }
        s.max(b)
    }

    pub fn ensure_light(&mut self) {
        if self.light_dirty {
            self.recompute_light();
        }
    }

    /// Fator de luminosidade do céu (0..1) e se é noite.
    pub fn daylight(&self, day_len: f32, night_len: f32) -> (f32, bool) {
        let cycle = day_len + night_len;
        let t = self.time.rem_euclid(cycle);
        if t < day_len {
            // amanhecer (0..25s) e anoitecer (últimos 25s do dia)
            let dawn = (t / 25.0).clamp(0.0, 1.0);
            let dusk = ((day_len - t) / 25.0).clamp(0.0, 1.0);
            let f = dawn.min(dusk);
            (0.14 + 0.86 * smooth(f), false)
        } else {
            (0.14, true)
        }
    }

    pub fn advance_time(&mut self, dt: f32, day_len: f32, night_len: f32) {
        let cycle = day_len + night_len;
        self.time += dt;
        if self.time >= cycle {
            self.time -= cycle;
            self.day += 1;
        }
    }

    /// Altura em tiles de um ponto do mundo → categoria de profundidade.
    /// Usa a coluna do próprio ponto (o mundo é largo e a superfície varia).
    pub fn depth_label(&self, x_tile: i32, y_tile: i32, _strings: &crate::data::Data) -> &'static str {
        let x = x_tile.clamp(0, self.w.saturating_sub(1) as i32) as usize;
        let sy = self.surface_at.get(x).copied().unwrap_or(110) as i32;
        if y_tile >= HELL_Y as i32 {
            return "hell";
        }
        if y_tile < sy + 6 {
            return "surface";
        }
        if y_tile < sy + 50 {
            return "underground";
        }
        "cavern"
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Simulação de líquidos (água por quantidade)
// ─────────────────────────────────────────────────────────────────────────────

impl World {
    pub fn water_level(&self, x: usize, y: usize) -> u8 {
        if x >= self.w || y >= self.h {
            return 0;
        }
        let i = y * self.w + x;
        if self.tiles[i] == WATER {
            self.water[i].min(WATER_MAX)
        } else {
            0
        }
    }

    #[inline]
    pub fn water_level_i(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return 0;
        }
        self.water_level(x as usize, y as usize)
    }

    /// O jogador está dentro de água funda o bastante para nadar?
    pub fn is_deep_water_at(&self, x: i32, y: i32) -> bool {
        self.water_level_i(x, y) >= WATER_WET_MIN
    }

    /// Define a quantidade de água de um tile (0 remove). Só coloca água em
    /// ar ou em água já existente (não sobrescreve blocos/decoração).
    pub fn set_water(&mut self, x: usize, y: usize, amount: u8) {
        if x >= self.w || y >= self.h {
            return;
        }
        let i = y * self.w + x;
        let amount = amount.min(WATER_MAX);
        if amount == 0 {
            if self.tiles[i] == WATER {
                self.tiles[i] = AIR;
            }
            self.water[i] = 0;
        } else {
            if !matches!(self.tiles[i], AIR | WATER) {
                return;
            }
            self.tiles[i] = WATER;
            self.water[i] = amount;
        }
        self.water_flow[i] = false;
        self.light_dirty = true;
        self.wake_liquid_around(x, y);
    }

    /// Soma total de unidades de água no mundo (usada nos testes de conservação).
    pub fn total_water(&self) -> u64 {
        self.water.iter().map(|&v| v as u64).sum()
    }

    /// Preenche a camada de água depois da geração: cada tile WATER antigo
    /// vira um tile cheio (WATER_MAX unidades).
    fn init_liquids_after_generation(&mut self) {
        for i in 0..self.tiles.len() {
            self.water[i] = if self.tiles[i] == WATER { WATER_MAX } else { 0 };
            self.water_flow[i] = false;
        }
        self.water_queue.clear();
        self.water_queued.fill(false);
        self.water_accum = 0.0;
        self.water_scan_t = 0.0;
    }

    /// Instala mapa e águas carregados de um save, normalizando a consistência
    /// entre `tiles` e `water` e zerando a fila da simulação. `water = None`
    /// indica um save antigo (sem quantidades): cada tile WATER vira um tile
    /// cheio, preservando o comportamento dos mundos anteriores à 0.3.15.
    pub fn install_loaded_tiles(&mut self, mut tiles: Vec<u8>, water: Option<Vec<u8>>) {
        let n = self.w * self.h;
        if tiles.len() != n {
            tiles = vec![AIR; n];
        }
        let has_water = matches!(&water, Some(w) if w.len() == n);
        let mut out_water = match water {
            Some(w) if w.len() == n => w,
            _ => vec![0; n],
        };
        for i in 0..n {
            if tiles[i] == WATER {
                if has_water {
                    let v = out_water[i].min(WATER_MAX);
                    if v == 0 {
                        // quantidade zero não mantém um tile de água fantasma
                        tiles[i] = AIR;
                        out_water[i] = 0;
                    } else {
                        out_water[i] = v;
                    }
                } else {
                    out_water[i] = WATER_MAX;
                }
            } else {
                out_water[i] = 0;
            }
        }
        self.tiles = tiles;
        self.water = out_water;
        self.water_flow.fill(false);
        self.water_queue.clear();
        self.water_queued.fill(false);
        self.water_accum = 0.0;
        self.water_scan_t = 0.0;
    }

    #[inline]
    fn cell_water(&self, i: usize) -> u8 {
        if self.tiles.get(i).copied() == Some(WATER) {
            self.water.get(i).copied().unwrap_or(0)
        } else {
            0
        }
    }

    /// Uma célula pode receber água? Ar sempre; água parcial até completar;
    /// blocos, lava e decoração bloqueiam.
    #[inline]
    fn liquid_can_enter(&self, i: usize) -> bool {
        match self.tiles.get(i).copied() {
            Some(AIR) => true,
            Some(WATER) => self.water[i] < WATER_MAX,
            _ => false,
        }
    }

    fn enqueue_liquid(&mut self, i: usize) {
        if i < self.water_queued.len() && !self.water_queued[i] {
            self.water_queued[i] = true;
            self.water_queue.push_back(i);
        }
    }

    fn enqueue_liquid_area(&mut self, cx: i32, cy: i32, r: i32) {
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.w as i32 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.h as i32 - 1);
        for y in y0..=y1 {
            let row = y as usize * self.w;
            for x in x0..=x1 {
                let i = row + x as usize;
                if self.water[i] > 0 {
                    self.enqueue_liquid(i);
                }
            }
        }
    }

    /// Acorda as células de água que podem ter ficado instáveis por causa de
    /// uma alteração do terreno (minerar/construir/abrir caminho). O raio
    /// pequeno cobre a vizinhança imediata sem varrer o mundo inteiro.
    fn wake_liquid_around(&mut self, x: usize, y: usize) {
        self.activate_liquids_near(x as i32, y as i32, 6);
        // a própria célula pode ter virado água (set/set_water)
        let i = y * self.w + x;
        if self.water[i] > 0 && self.liquid_needs_update(i) {
            self.enqueue_liquid(i);
        }
    }

    /// Ativa somente a água que tem para onde escoar/espalhar dentro de um
    /// raio ao redor de um ponto (normalmente o jogador). Água parada não é
    /// enfileirada, evitando trabalho redundante.
    pub fn activate_liquids_near(&mut self, cx: i32, cy: i32, radius: i32) {
        let x0 = (cx - radius).max(0);
        let x1 = (cx + radius).min(self.w as i32 - 1);
        let y0 = (cy - radius).max(0);
        let y1 = (cy + radius).min(self.h as i32 - 1);
        for y in y0..=y1 {
            let row = y as usize * self.w;
            for x in x0..=x1 {
                let i = row + x as usize;
                if self.tiles[i] == WATER && self.water[i] > 0 && self.liquid_needs_update(i) {
                    self.enqueue_liquid(i);
                }
            }
        }
    }

    fn liquid_needs_update(&self, i: usize) -> bool {
        if self.cell_water(i) == 0 {
            return false;
        }
        let x = i % self.w;
        let y = i / self.w;
        let cur = self.water[i];
        if y + 1 < self.h && self.liquid_can_enter(i + self.w) {
            return true;
        }
        if x > 0 && self.liquid_can_enter(i - 1) && cur > self.cell_water(i - 1) + 1 {
            return true;
        }
        if x + 1 < self.w && self.liquid_can_enter(i + 1) && cur > self.cell_water(i + 1) + 1 {
            return true;
        }
        false
    }

    /// Avança a simulação de líquidos conforme o tempo real, em passos fixos.
    /// A ativação ao redor do jogador é refeita periodicamente.
    pub fn update_liquids(&mut self, dt: f32, focus_x: i32, focus_y: i32) {
        self.water_scan_t -= dt;
        if self.water_scan_t <= 0.0 {
            self.water_scan_t = 0.35;
            self.activate_liquids_near(focus_x, focus_y, LIQUID_ACTIVATE_RADIUS);
        }
        self.water_accum = (self.water_accum + dt.max(0.0)).min(LIQUID_TICK * 4.0);
        let mut steps = 0;
        while self.water_accum >= LIQUID_TICK && steps < 3 {
            self.step_liquids();
            self.water_accum -= LIQUID_TICK;
            steps += 1;
        }
    }

    /// Um passo da simulação: processa no máximo LIQUID_BUDGET células ativas.
    /// Cada transferência tira de uma célula e soma em outra (conservação exata).
    pub fn step_liquids(&mut self) {
        let n = self.water_queue.len().min(LIQUID_BUDGET);
        for _ in 0..n {
            let Some(i) = self.water_queue.pop_front() else { break };
            if i >= self.water_queued.len() {
                continue;
            }
            self.water_queued[i] = false;
            self.process_liquid_cell(i);
        }
    }

    fn transfer_liquid(&mut self, src: usize, dst: usize, amount: u8) {
        let sm = self.cell_water(src);
        let dm = self.cell_water(dst);
        if sm == 0 || amount == 0 {
            return;
        }
        let free = WATER_MAX.saturating_sub(dm);
        let mv = amount.min(sm).min(free);
        if mv == 0 {
            return;
        }
        let dst_tile = self.tiles[dst];
        if dst_tile == AIR {
            self.tiles[dst] = WATER;
        } else if dst_tile != WATER {
            return;
        }
        self.water[src] = sm - mv;
        self.water[dst] = dm + mv;
        if self.water[src] == 0 {
            self.tiles[src] = AIR;
            self.water_flow[src] = false;
        }
    }

    fn process_liquid_cell(&mut self, i: usize) {
        self.water_flow[i] = false;
        if self.cell_water(i) == 0 {
            return;
        }
        let w = self.w;
        let x = i % w;
        let y = i / w;
        let cur = self.water[i];

        // 1) Gravidade: tenta descer primeiro.
        if y + 1 < self.h {
            let bi = i + w;
            if self.liquid_can_enter(bi) {
                let bamt = self.cell_water(bi);
                let free = WATER_MAX - bamt;
                let mv = cur.min(free).min(LIQUID_FLOW_DOWN);
                if mv > 0 {
                    self.transfer_liquid(i, bi, mv);
                    self.water_flow[i] = true;
                    self.water_flow[bi] = true;
                    self.enqueue_liquid_area(x as i32, y as i32, 1);
                    self.enqueue_liquid_area(x as i32, (y + 1) as i32, 1);
                    return;
                }
            }
        }

        // 2) Sem espaço abaixo: espalha lateralmente para o lado mais baixo,
        //    igualando os níveis (diferença máxima de 1 unidade é estável).
        let mut sides: [(usize, u8); 2] = [(usize::MAX, 0); 2];
        let mut count = 0usize;
        if x > 0 && self.liquid_can_enter(i - 1) {
            sides[count] = (i - 1, self.cell_water(i - 1));
            count += 1;
        }
        if x + 1 < self.w && self.liquid_can_enter(i + 1) {
            let ni = i + 1;
            let na = self.cell_water(ni);
            // insere ordenado pelo menor nível; empate mantém esquerda primeiro
            if count == 1 {
                if na < sides[0].1 {
                    sides[1] = sides[0];
                    sides[0] = (ni, na);
                } else {
                    sides[1] = (ni, na);
                }
            } else {
                sides[0] = (ni, na);
            }
            count += 1;
        }
        for &(ni, na) in sides.iter().take(count) {
            if self.cell_water(i) == 0 {
                break;
            }
            let cur = self.water[i];
            if cur > na + 1 {
                let mv = ((cur - na) / 2).clamp(1, LIQUID_FLOW_SIDE);
                self.transfer_liquid(i, ni, mv);
                self.enqueue_liquid_area(x as i32, y as i32, 1);
                let nx = ni % w;
                self.enqueue_liquid_area(nx as i32, y as i32, 1);
            }
        }
    }
}

fn spread_light(w: usize, h: usize, solid: &[bool], arr: &mut [u8], buckets: &mut [Vec<usize>]) {
    let n = w * h;
    let mut cur = 15usize;
    while cur >= 1 {
        // processa o bucket atual (inclusive novos do mesmo nível não ocorrem, pois o custo mínimo é 1)
        let items = std::mem::take(&mut buckets[cur]);
        for i in items {
            if arr[i] as usize != cur {
                continue;
            }
            let x = i % w;
            let y = i / w;
            let mut push = |nx: usize, ny: usize| {
                let ni = ny * w + nx;
                let cost = if solid[ni] { 4usize } else { 1 };
                if cur > cost {
                    let nl = (cur - cost) as u8;
                    if nl > arr[ni] {
                        arr[ni] = nl;
                        buckets[nl as usize].push(ni);
                    }
                }
            };
            if x > 0 {
                push(x - 1, y);
            }
            if x + 1 < w {
                push(x + 1, y);
            }
            if y > 0 {
                push(x, y - 1);
            }
            if y + 1 < h {
                push(x, y + 1);
            }
        }
        if cur == 0 {
            break;
        }
        cur -= 1;
    }
    let _ = n;
}

// Serialização compacta dos tiles (RLE) usada pelo save -----------------------

pub fn rle_encode(tiles: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tiles.len() {
        let t = tiles[i];
        let mut run = 1usize;
        while i + run < tiles.len() && tiles[i + run] == t && run < 0xFFFF_FFFF {
            run += 1;
        }
        out.push(t);
        out.extend_from_slice(&(run as u32).to_le_bytes());
        i += run;
    }
    out
}

pub fn rle_decode(data: &[u8], expected: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(expected);
    let mut i = 0;
    while i + 5 <= data.len() {
        let t = data[i];
        let run = u32::from_le_bytes([data[i + 1], data[i + 2], data[i + 3], data[i + 4]]) as usize;
        if out.len() + run > expected + 1 {
            return None;
        }
        out.extend(std::iter::repeat(t).take(run));
        i += 5;
    }
    if out.len() != expected {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_ida_e_volta() {
        let tiles = vec![0u8, 0, 0, 3, 3, 1, 0, 0, 0, 0, 9];
        let enc = rle_encode(&tiles);
        assert_eq!(rle_decode(&enc, tiles.len()).unwrap(), tiles);
        assert!(rle_decode(&enc, tiles.len() + 1).is_none());
    }

    #[test]
    fn geracao_deterministica_e_com_camadas() {
        let a = World::generate(4242);
        let b = World::generate(4242);
        assert_eq!(a.tiles, b.tiles);
        assert_eq!(a.chests.len(), b.chests.len());
        assert_ne!(a.tiles, World::generate(99).tiles);

        // superfície tem grama/árvores
        let grass = a.tiles.iter().filter(|&&t| t == GRASS).count();
        let wood = a.tiles.iter().filter(|&&t| t == TRUNK).count();
        let leaves = a.tiles.iter().filter(|&&t| t == LEAVES).count();
        assert!(grass > 100, "grama: {grass}");
        assert!(wood > 100, "troncos: {wood}");
        assert!(leaves > 50, "folhas: {leaves}");
        // troncos de árvore não são sólidos (dá para passar na frente)
        assert!(!tile_def(TRUNK).solid);
        // o bloco de madeira colocado pelo jogador continua sólido
        assert!(tile_def(WOOD).solid);
        // minérios presentes
        for (name, id) in [("cobre", COPPER), ("ferro", IRON), ("ouro", GOLD), ("hellstone", HELLSTONE)] {
            let c = a.tiles.iter().filter(|&&t| t == id).count();
            assert!(c > 20, "{name}: {c}");
        }
        // inferno: cinza, lava, tijolos, baús
        assert!(a.tiles.iter().filter(|&&t| t == ASH).count() > 1000);
        assert!(a.tiles.iter().filter(|&&t| t == LAVA).count() > 100);
        assert!(a.tiles.iter().filter(|&&t| t == OBSIDIAN_BRICKS).count() > 100);
        assert!(a.tiles.iter().filter(|&&t| t == CHEST).count() >= 30);
        assert!(a.tiles.iter().filter(|&&t| t == LIFE_CRYSTAL).count() >= 26);
        // nenhuma água flutuando no céu: lago raso fica no máximo 4 blocos
        // acima do chão da própria coluna (antes havia lençóis a 40+ blocos)
        let mut floating = 0usize;
        for x in 0..a.w {
            let sy = a.surface_at[x];
            for y in 0..sy {
                if a.tiles[y * a.w + x] == WATER {
                    assert!(sy - y <= 4, "água flutuando em ({x},{y}): {} blocos acima do chão", sy - y);
                    floating += 1;
                }
            }
        }
        let _ = floating;
        // spawn em local seguro: ar acima, sólido abaixo
        let (sx, sy) = a.spawn_tile;
        assert_eq!(a.get(sx, sy - 1), AIR);
        assert!(tile_def(a.get(sx, sy)).solid);
        // cavernas: ar no subsolo
        let underground_air = (0..a.w)
            .filter(|&x| {
                let s = a.surface_at[x] + 12;
                (s..HELL_Y).filter(|&y| a.get(x, y) == AIR).count() > 10
            })
            .count();
        assert!(underground_air > a.w / 3, "colunas com cavernas: {underground_air}");
    }

    #[test]
    fn altar_existe_em_muitos_seeds() {
        for seed in 1..=40u64 {
            let w = World::generate(seed);
            let (ax, ay) = w.altar_tile.unwrap_or_else(|| panic!("seed {seed}: sem altar"));
            assert_eq!(w.get(ax, ay), ALTAR, "seed {seed}");
            let has_chest = w.chests.values().any(|c| c.items.iter().any(|s| s.item == "ancient_seed"));
            assert!(has_chest, "seed {seed}: sem baú com Semente Antiga");
        }
    }

    #[test]
    fn estrutura_do_arauto_tem_arvore_morta_altar_e_semente() {
        let mut w = World::generate(2024);
        let (ax, ay) = w.altar_tile.expect("mundo deve ter o Altar das Raízes");
        assert_eq!(w.get(ax, ay), ALTAR, "tile do altar");
        // o altar é interagível: não pode ser minerado
        assert!(!tile_def(ALTAR).mineable);
        // câmara aberta ao redor do altar e chão sólido (dá para ficar em pé)
        for dx in -3i32..=3 {
            let expect = if dx == 0 { ALTAR } else { AIR };
            assert_eq!(w.tile_i(ax as i32 + dx, ay as i32), expect, "tile ao lado do altar dx={dx}");
            assert!(tile_def(w.tile_i(ax as i32 + dx, ay as i32 + 1)).solid, "piso sob o altar dx={dx}");
        }
        for dy in 1..=6i32 {
            assert_eq!(w.tile_i(ax as i32, ay as i32 - dy), AIR, "espaço acima do altar dy={dy}");
        }
        // o poço sob o tronco morto liga a superfície à câmara sem blocos sólidos
        let sy = w.surface_at[ax];
        for y in (sy - 2)..=(ay - 2) {
            let t = w.tile_i(ax as i32, y as i32);
            assert!(t == AIR || t == ROOT, "poço bloqueado em y={y}: tile {t}");
        }
        // tronco morto e raízes enormes na superfície
        let roots_near = (0..w.h)
            .flat_map(|y| ((ax.saturating_sub(16))..=(ax + 16).min(w.w - 1)).map(move |x| (x, y)))
            .filter(|&(x, y)| w.get(x, y) == ROOT && y < sy + 2)
            .count();
        assert!(roots_near > 40, "raízes na superfície: {roots_near}");
        // baú da estrutura tem a Semente Antiga
        let has_seed_chest = w.chests.values().any(|c| c.items.iter().any(|s| s.item == "ancient_seed" && s.count >= 1));
        assert!(has_seed_chest, "baú com Semente Antiga na estrutura");
        // a semente também aparece em baús de cavernas (itens de baús espalhados)
        let cave_seeds: u32 = w
            .chests
            .iter()
            .filter(|(&(x, y), _)| (x as usize) < ax.saturating_sub(30) || (x as usize) > ax + 30 || y < ay as i32 - 15)
            .map(|(_, c)| c.items.iter().filter(|s| s.item == "ancient_seed").map(|s| s.count).sum::<u32>())
            .sum();
        assert!(cave_seeds >= 3, "sementes antigas em baús de cavernas: {cave_seeds}");
        // o altar é localizável pelos tiles (como ao carregar um save)
        w.altar_tile = None;
        assert!(w.find_altar_in_tiles());
        assert_eq!(w.altar_tile, Some((ax, ay)));
    }

    #[test]
    fn luz_do_ceu_e_tochas() {
        let mut w = World::generate(7);
        w.recompute_light();
        let (sx, sy) = w.spawn_tile;
        // acima do spawn recebe luz do céu
        assert!(w.sky[(sy - 3) * w.w + sx] >= 14);
        // dentro da pedra profunda a luz do céu é 0
        let deep = (HELL_Y - 20) * w.w + sx;
        assert!(w.sky[deep] <= 4);
        // colocar tocha ilumina o tile vizinho
        let x = sx + 1;
        let y = sy - 2;
        w.set(x, y, TORCH);
        w.recompute_light();
        assert!(w.blk[y * w.w + x + 1] >= 12);
        // areia não deixa luz do céu atravessar
        assert!(w.sky[(sy + 30) * w.w + x] < 6);
    }

    fn passavel(t: u8) -> bool {
        !tile_def(t).solid
    }

    /// Inunda a partir do spawn por todos os tiles atravessáveis (ar, água,
    /// lava, plantas, tochas, raízes...) e devolve o mapa de alcançados.
    fn alcancaveis_do_spawn(w: &World) -> Vec<bool> {
        let (sx, sy) = w.spawn_tile;
        let mut start = (sx, sy.saturating_sub(2));
        for y in sy.saturating_sub(4)..(sy + 2).min(w.h) {
            for x in sx.saturating_sub(3)..=(sx + 3).min(w.w - 1) {
                if passavel(w.tiles[y * w.w + x]) {
                    start = (x, y);
                    break;
                }
            }
        }
        if !passavel(w.tiles[start.1 * w.w + start.0]) {
            start = (sx, sy);
        }
        let n = w.w * w.h;
        let mut seen = vec![false; n];
        let mut fila = std::collections::VecDeque::new();
        let si = start.1 * w.w + start.0;
        seen[si] = true;
        fila.push_back(si);
        while let Some(i) = fila.pop_front() {
            let x = i % w.w;
            let y = i / w.w;
            let mut push = |nx: usize, ny: usize| {
                let ni = ny * w.w + nx;
                if !seen[ni] && passavel(w.tiles[ni]) {
                    seen[ni] = true;
                    fila.push_back(ni);
                }
            };
            if x > 0 {
                push(x - 1, y);
            }
            if x + 1 < w.w {
                push(x + 1, y);
            }
            if y > 0 {
                push(x, y - 1);
            }
            if y + 1 < w.h {
                push(x, y + 1);
            }
        }
        seen
    }

    #[test]
    fn cavernas_multiescala_sao_organicas_e_conectadas() {
        let w = World::generate(2024);
        let W = w.w;
        // ar subterrâneo: abaixo da superfície e acima do Inferno
        let mut ar_sub = 0usize;
        let mut total_sub = 0usize;
        let mut alcanc = 0usize;
        let seen = alcancaveis_do_spawn(&w);
        for x in 4..W - 4 {
            let sy = w.surface_at[x];
            for y in (sy + 5)..HELL_Y {
                total_sub += 1;
                if w.tiles[y * W + x] == AIR {
                    ar_sub += 1;
                    if seen[y * W + x] {
                        alcanc += 1;
                    }
                }
            }
        }
        // ainda há muito terreno sólido para minerar/construir
        let razao_ar = ar_sub as f32 / total_sub as f32;
        assert!(
            (0.12..0.38).contains(&razao_ar),
            "proporção de ar subterrâneo fora do esperado: {razao_ar:.3}"
        );
        // praticamente todo o ar subterrâneo é alcançável a pé a partir do spawn
        let conectado = alcanc as f32 / ar_sub as f32;
        assert!(
            conectado >= 0.97,
            "cavernas desconectadas: {alcanc}/{ar_sub} ({conectado:.4})"
        );
        // salões médios/grandes: células de ar com vizinhança 11x11 toda livre
        let mut prefix = vec![0i32; (W + 1) * (HELL_Y + 1)];
        for y in 0..HELL_Y {
            let mut row = 0i32;
            for x in 0..W {
                let a = if w.tiles[y * W + x] == AIR { 1 } else { 0 };
                row += a;
                prefix[(y + 1) * (W + 1) + (x + 1)] = prefix[y * (W + 1) + (x + 1)] + row;
            }
        }
        let soma = |x0: usize, y0: usize, x1: usize, y1: usize| -> i32 {
            let p = |x: usize, y: usize| prefix[y * (W + 1) + x];
            p(x1, y1) - p(x0, y1) - p(x1, y0) + p(x0, y0)
        };
        let mut abertos_11 = 0usize;
        for y in 5..HELL_Y - 5 {
            for x in 5..W - 5 {
                if w.tiles[y * W + x] == AIR && soma(x - 5, y - 5, x + 6, y + 6) == 121 {
                    abertos_11 += 1;
                }
            }
        }
        assert!(abertos_11 > 2000, "poucos salões abertos (11x11): {abertos_11}");
        // entradas na superfície: colunas com abertura para o subsolo
        let mut entradas = 0usize;
        for x in 10..W - 10 {
            let sy = w.surface_at[x];
            if (sy + 6..(sy + 40).min(HELL_Y)).any(|y| w.tiles[y * W + x] == AIR) {
                entradas += 1;
            }
        }
        assert!(entradas > 200, "poucas entradas de caverna: {entradas}");
        // variação por semente
        let outro = World::generate(777);
        assert_ne!(w.tiles, outro.tiles);
    }

    #[test]
    fn baus_e_cristais_das_cavernas_tem_espaco_livre() {
        let w = World::generate(4242);
        let W = w.w;
        let mut baus = 0usize;
        let mut cristais = 0usize;
        for x in 6..W - 6 {
            let sy = w.surface_at[x];
            for y in (sy + 10)..HELL_Y - 4 {
                let t = w.tiles[y * W + x];
                if t != CHEST && t != LIFE_CRYSTAL {
                    continue;
                }
                if t == CHEST {
                    baus += 1;
                } else {
                    cristais += 1;
                }
                for dy in 1..=3 {
                    assert_eq!(
                        w.tiles[(y - dy) * W + x],
                        AIR,
                        "tile {t} em ({x},{y}) sem espaço livre {dy} acima"
                    );
                }
            }
        }
        assert!(baus > 150, "baús subterrâneos: {baus}");
        assert!(cristais > 100, "cristais subterrâneos: {cristais}");
    }

    #[test]
    fn cavernas_nao_invadem_spawn_nem_o_inferno() {
        let w = World::generate(777);
        let (sx, sy) = w.spawn_tile;
        let W = w.w;
        // spawn seguro e nivelado
        for dx in -3i32..=3 {
            let x = (sx as i32 + dx) as usize;
            for dy in 1..=3 {
                assert!(
                    passavel(w.tiles[(sy - dy) * W + x]),
                    "spawn bloqueado em ({x},{})",
                    sy - dy
                );
            }
            assert!(tile_def(w.tiles[(sy + 1) * W + x]).solid);
        }
        // o Inferno continua selado: sem ar escavado nas camadas de cinza
        // logo abaixo do teto de pedra (y >= HELL_Y)
        let mut ar_no_inferno = 0usize;
        for y in HELL_Y..w.h {
            for x in 0..W {
                if w.tiles[y * W + x] == AIR {
                    ar_no_inferno += 1;
                }
            }
        }
        let total_inf = (w.h - HELL_Y) * W;
        let razao_inf = ar_no_inferno as f32 / total_inf as f32;
        assert!(
            (0.25..0.85).contains(&razao_inf),
            "proporção de ar no Inferno fora do esperado: {razao_inf:.3}"
        );
        // o Inferno mantém seu relevo próprio (cinza, lava, torres)
        let cinza = w.tiles[HELL_Y * W..].iter().filter(|&&t| t == ASH).count();
        let lava = w.tiles[HELL_Y * W..].iter().filter(|&&t| t == LAVA).count();
        let tijolos = w.tiles[HELL_Y * W..].iter().filter(|&&t| t == OBSIDIAN_BRICKS).count();
        assert!(cinza > 500 && lava > 100 && tijolos > 50, "inferno alterado: cinza {cinza}, lava {lava}, tijolos {tijolos}");
        // o chão imediatamente sob o spawn continua sólido (sem poço que
        // derrube o jogador ao nascer)
        for dx in -3i32..=3 {
            let x = (sx as i32 + dx) as usize;
            for dy in 1..=6 {
                assert!(
                    tile_def(w.tiles[(sy + dy) * W + x]).solid,
                    "chão do spawn com buraco em ({x},{})",
                    sy + dy
                );
            }
        }
    }

    // ── Simulação de água por quantidade (testes obrigatórios) ────────────

    fn mundo_teste(w: usize, h: usize) -> World {
        World {
            w,
            h,
            tiles: vec![AIR; w * h],
            sky: vec![0; w * h],
            blk: vec![0; w * h],
            light_dirty: false,
            seed: 42,
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_tile: (0, 0),
            chests: HashMap::new(),
            time: 0.0,
            day: 1,
            biome_at: vec![Biome::Forest; w],
            surface_at: vec![h; w],
            altar_tile: None,
            water: vec![0; w * h],
            water_flow: vec![false; w * h],
            water_queue: std::collections::VecDeque::new(),
            water_queued: vec![false; w * h],
            water_accum: 0.0,
            water_scan_t: 0.0,
        }
    }

    fn passos_agua(w: &mut World, passos: usize, fx: i32, fy: i32) {
        for _ in 0..passos {
            w.update_liquids(1.0 / 30.0, fx, fy);
        }
    }

    #[test]
    fn agua_cai_em_espaco_vazio() {
        let mut w = mundo_teste(9, 14);
        for x in 0..9 {
            w.set(x, 11, STONE);
        }
        w.set_water(4, 2, WATER_MAX);
        assert_eq!(w.total_water(), WATER_MAX as u64);
        passos_agua(&mut w, 90, 4, 2);
        // a água desceu e repousa no chão, sem sumir nem multiplicar
        assert_eq!(w.total_water(), WATER_MAX as u64);
        assert_eq!(w.water_level(4, 2), 0, "origem deveria ter esvaziado");
        assert_eq!(w.get(4, 2), AIR);
        let no_chao: u32 = (0..9).map(|x| w.water_level(x, 10) as u32).sum();
        assert_eq!(no_chao, WATER_MAX as u32, "toda a água deveria estar sobre o piso");
        assert!(w.water_level(4, 10) > 0, "coluna abaixo da origem recebeu água");
    }

    #[test]
    fn agua_se_espalha_horizontalmente() {
        let mut w = mundo_teste(17, 8);
        for x in 0..17 {
            w.set(x, 5, STONE);
        }
        for y in 0..8 {
            w.set(0, y, STONE);
            w.set(16, y, STONE);
        }
        w.set_water(8, 4, WATER_MAX);
        passos_agua(&mut w, 500, 8, 4);
        assert_eq!(w.total_water(), WATER_MAX as u64, "conservação");
        let niveis: Vec<u8> = (1..=15).map(|x| w.water_level(x, 4)).collect();
        assert!(niveis.iter().all(|&n| n > 0), "deveria espalhar por todo o piso: {niveis:?}");
        let max = *niveis.iter().max().unwrap();
        let min = *niveis.iter().min().unwrap();
        // equilíbrio local: vizinhos diferem no máximo 1 unidade
        for par in niveis.windows(2) {
            assert!(par[0].abs_diff(par[1]) <= 1, "vizinhos deveriam equalizar: {niveis:?}");
        }
        assert!(max - min <= 12, "superfície deveria ficar quase plana: {niveis:?}");
        let soma: u32 = niveis.iter().map(|&n| n as u32).sum();
        assert_eq!(soma, WATER_MAX as u32);
    }

    #[test]
    fn agua_forma_poca_em_cavidade() {
        let mut w = mundo_teste(11, 12);
        // cavidade em U: piso em y=10, paredes em x=2 e x=8
        for x in 2..=8 {
            w.set(x, 10, STONE);
        }
        for y in 4..=10 {
            w.set(2, y, STONE);
            w.set(8, y, STONE);
        }
        for x in 4..=6 {
            w.set_water(x, 6, WATER_MAX);
        }
        let total = 3 * WATER_MAX as u64;
        assert_eq!(w.total_water(), total);
        passos_agua(&mut w, 700, 5, 8);
        assert_eq!(w.total_water(), total, "conservação na poça");
        let fundo: Vec<u8> = (3..=7).map(|x| w.water_level(x, 9)).collect();
        assert!(fundo.iter().all(|&n| n > 0), "fundo da cavidade deveria ficar coberto: {fundo:?}");
        let max = *fundo.iter().max().unwrap();
        let min = *fundo.iter().min().unwrap();
        for par in fundo.windows(2) {
            assert!(par[0].abs_diff(par[1]) <= 1, "poça deveria equalizar entre vizinhos: {fundo:?}");
        }
        assert!(max - min <= 4, "poça deveria ficar plana: {fundo:?}");
        let soma: u32 = fundo.iter().map(|&n| n as u32).sum();
        assert_eq!(soma as u64, total, "toda a água deveria estar no fundo da cavidade");
        assert!(w.water_level(5, 8) == 0, "3 tiles cheios cabem numa única camada de 5 células");
        for y in 0..12 {
            for x in 0..11 {
                if w.water_level(x, y) > 0 {
                    assert!((3..=7).contains(&x) && (4..=9).contains(&y), "vazou para ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn agua_contida_por_paredes() {
        let mut w = mundo_teste(13, 10);
        // caixa selada: paredes x=1 e x=9, teto y=1, piso y=8
        for x in 1..=9 {
            w.set(x, 1, STONE);
            w.set(x, 8, STONE);
        }
        for y in 1..=8 {
            w.set(1, y, STONE);
            w.set(9, y, STONE);
        }
        for (x, y) in [(3, 3), (4, 3), (5, 3), (6, 3)] {
            w.set_water(x, y, WATER_MAX);
        }
        let total = 4 * WATER_MAX as u64;
        passos_agua(&mut w, 800, 5, 6);
        assert_eq!(w.total_water(), total);
        for y in 0..10 {
            for x in 0..13 {
                assert_eq!(w.get(1, y), if (1..=8).contains(&y) { STONE } else { w.get(1, y) });
                if w.water_level(x, y) > 0 {
                    assert!((2..=8).contains(&x) && (2..=7).contains(&y), "água atravessou a parede em ({x},{y})");
                }
            }
        }
        // fora da caixa continua tudo seco
        for x in 0..13 {
            if x < 1 || x > 9 {
                for y in 0..10 {
                    assert_eq!(w.water_level(x, y), 0, "vazou para fora em ({x},{y})");
                }
            }
        }
        // as paredes continuam sólidas
        for x in 1..=9 {
            assert_eq!(w.get(x, 1), STONE);
            assert_eq!(w.get(x, 8), STONE);
        }
        for y in 1..=8 {
            assert_eq!(w.get(1, y), STONE);
            assert_eq!(w.get(9, y), STONE);
        }
    }

    #[test]
    fn agua_conservada_em_cenario_complexo() {
        let mut w = mundo_teste(22, 16);
        // piso com degraus e uma bacia; água cai de duas alturas diferentes
        for x in 0..22 {
            w.set(x, 14, STONE);
        }
        for y in 8..=13 {
            w.set(5, y, STONE);
            w.set(16, y, STONE);
        }
        for x in 5..=16 {
            w.set(x, 11, STONE);
        }
        // abre um vão no patamar para a água descer em cascata
        w.set(10, 11, AIR);
        for (x, y, n) in [(8, 2, 16), (9, 2, 7), (7, 5, 13), (12, 6, 16), (13, 6, 9), (4, 9, 16)] {
            w.set_water(x, y, n);
        }
        let total = w.total_water();
        assert!(total > 0);
        for passo in 0..1200 {
            w.update_liquids(1.0 / 30.0, 10, 8);
            assert_eq!(w.total_water(), total, "água mudou de quantidade no passo {passo}");
            // consistência: todo tile WATER tem quantidade > 0 e todo tile
            // não-WATER tem quantidade 0
            for i in 0..w.tiles.len() {
                if w.tiles[i] == WATER {
                    assert!(w.water[i] > 0 && w.water[i] <= WATER_MAX);
                } else {
                    assert_eq!(w.water[i], 0, "quantidade órfã no índice {i}");
                }
            }
        }
        assert_eq!(w.total_water(), total);
    }


    #[test]
    fn agua_estavel_nao_gera_trabalho_redundante() {
        // Depois de equalizada, a água parada não deve ser enfileirada pela
        // varredura de ativação (fila de células ativas fica vazia).
        let mut w = mundo_teste(17, 8);
        for x in 0..17 {
            w.set(x, 5, STONE);
        }
        for y in 0..8 {
            w.set(0, y, STONE);
            w.set(16, y, STONE);
        }
        w.set_water(8, 4, WATER_MAX);
        passos_agua(&mut w, 500, 8, 4);
        w.water_queue.clear();
        w.water_queued.fill(false);
        w.activate_liquids_near(8, 4, 40);
        assert!(w.water_queue.is_empty(), "água parada não deveria acordar: {} células", w.water_queue.len());
        // e um passo da simulação não altera nenhum nível
        let antes: Vec<u8> = w.water.clone();
        w.step_liquids();
        assert_eq!(w.water, antes, "passo sem trabalho não deveria mudar a água");
        assert_eq!(w.total_water(), WATER_MAX as u64);
    }

}
