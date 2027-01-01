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
            self.tiles[y * self.w + x] = id;
            self.light_dirty = true;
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

    fn carve_caves(&mut self, rng: &mut Rng) {
        let (w, h) = (self.w, self.h);
        let seed = self.seed;
        for x in 0..w {
            let xf = x as f32;
            let sy = self.surface_at[x];
            let top = sy + 8;
            for y in top..HELL_Y {
                let yf = y as f32;
                // túneis "espaguete": faixa estreita em torno de 0.5 no ruído
                let n = noise2(xf * 0.042, yf * 0.062, seed ^ 0x101);
                let band = 0.040 + 0.018 * ((yf - sy as f32) / 200.0).clamp(0.0, 1.0);
                let tunnel = (n - 0.5).abs() < band;
                // cavernas maiores
                let m = noise2(xf * 0.024 + 37.0, yf * 0.036 + 11.0, seed ^ 0x202);
                let blob = m > 0.69 && y > sy + 20;
                // salões profundos
                let k = noise2(xf * 0.055 + 5.0, yf * 0.07 + 9.0, seed ^ 0x303);
                let hall = k > 0.74 && y > sy + 60;
                if (tunnel || blob || hall) && self.tiles[y * w + x] != AIR {
                    self.tiles[y * w + x] = AIR;
                }
            }
        }
        // túneis artificiais: "vermes" que cavam caminhos sinuosos
        let k = (w / 1000).max(1);
        for _ in 0..120 * k {
            let mut x = rng.range(10, (w - 10) as i32) as f32;
            let sy = self.surface_at[x as usize] as f32;
            let mut y = sy + rng.range(12, 60) as f32;
            let mut ang = rng.f32() * std::f32::consts::TAU;
            let steps = rng.range(80, 200);
            let radius = 1.0 + rng.f32() * 1.6;
            for _ in 0..steps {
                ang += (rng.f32() - 0.5) * 0.55;
                // tende a descer
                let down = std::f32::consts::FRAC_PI_2;
                ang = ang * 0.96 + down * 0.04;
                x = (x + ang.cos() * 1.1).clamp(4.0, (w - 5) as f32);
                y = (y + ang.sin() * 0.8).clamp(sy + 8.0, (HELL_Y - 2) as f32);
                let r = radius.ceil() as i32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        if (dx * dx + dy * dy) as f32 <= radius * radius {
                            let tx = x as i32 + dx;
                            let ty = y as i32 + dy;
                            if tx > 2 && ty > 2 && (tx as usize) < w - 2 && (ty as usize) < HELL_Y - 1 {
                                let sy_here = self.surface_at[tx as usize];
                                if ty > (sy_here + 7) as i32 {
                                    self.tiles[ty as usize * w + tx as usize] = AIR;
                                }
                            }
                        }
                    }
                }
            }
        }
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
                && tile_def(self.tiles[(y + 1) * w + x]).solid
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
                || !tile_def(self.tiles[(y + 1) * w + x]).solid
            {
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
        // sem bloqueio invisível) e mantém a entrada pelo poço sob o tronco
        let x0 = bx - half;
        let x1 = bx + half;
        for x in (x0 - 1)..=(x1 + 1) {
            if x >= w {
                continue;
            }
            for y in (ceil - 1)..ceil {
                self.tiles[y * w + x] = STONE; // teto (será aberto no poço)
            }
            for y in ceil..cy {
                self.tiles[y * w + x] = AIR;
            }
            for y in cy..(cy + 4).min(h) {
                self.tiles[y * w + x] = if y == cy { STONE } else { DIRT };
            }
        }
        for x in [x0 - 1, x1 + 1] {
            if x < w {
                for y in (ceil - 1)..(cy + 4).min(h) {
                    self.tiles[y * w + x] = STONE;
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
                self.tiles[y * w + x] = if y == cy { STONE } else { DIRT };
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
}


