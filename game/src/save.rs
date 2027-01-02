//! Salvamento do mundo em `~/.local/share/mortalha/save/world.json.gz`
//! (ou `$MORTALHA_HOME/data/save`, ou `$MORTALHA_SAVE_DIR`).

use crate::game::{Equipment, Game, Npc, Player, Stats, EQUIP_SLOTS};
use crate::inventory::{Inventory, Stack};
use crate::world::{
    rle_decode, rle_encode, tile_def, Chest, AIR, CHEST, LEAVES, LEGACY_WORLD_H,
    LEGACY_WORLD_W, TILE, TRUNK, WATER, WATER_MAX,
};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const SAVE_VERSION: u32 = 2;
/// Mensagem de erro usada para identificar saves de formato antigo.
pub const OLD_SAVE_PREFIX: &str = "save de versão anterior";

#[derive(Serialize, Deserialize)]
pub struct PlayerSave {
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub max_hp: i32,
    pub facing: i32,
    /// Acessório equipado (formato antigo, até a 0.3.10; espelha o 1º acessório).
    #[serde(default)]
    pub accessory: Option<String>,
    /// Armaduras e acessórios equipados (opcional em saves antigos).
    #[serde(default)]
    pub equipment: Equipment,
}

#[derive(Serialize, Deserialize)]
pub struct NpcSave {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub home_x: f32,
}

#[derive(Serialize, Deserialize)]
pub struct ChestSave {
    pub x: i32,
    pub y: i32,
    pub items: Vec<Stack>,
}

#[derive(Serialize, Deserialize)]
struct SaveData {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    seed: u64,
    tiles_rle: Vec<u8>,
    /// Quantidade de água por tile (0..=WATER_MAX), RLE. Saves anteriores à
    /// 0.3.15 não tinham esse campo: neles cada tile WATER vale um tile cheio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    water_rle: Vec<u8>,
    time: f32,
    day: u32,
    player: PlayerSave,
    inv: Inventory,
    selected: usize,
    stats: Stats,
    npcs: Vec<NpcSave>,
    chests: Vec<ChestSave>,
    /// true depois que os baús de caverna já foram atualizados com a chance de
    /// Semente Antiga (saves antigos não tinham esse campo).
    #[serde(default)]
    seed_retrofit: bool,
}

pub fn save_dir() -> PathBuf {
    if let Ok(d) = std::env::var("MORTALHA_SAVE_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    if let Ok(home) = std::env::var("MORTALHA_HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join("data").join("save");
        }
    }
    if cfg!(windows) {
        // Windows: %LOCALAPPDATA%\mortalha\save (ou %APPDATA%\mortalha\save)
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("mortalha").join("save");
            }
        }
        if let Ok(roaming) = std::env::var("APPDATA") {
            if !roaming.trim().is_empty() {
                return PathBuf::from(roaming).join("mortalha").join("save");
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("mortalha").join("save");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local").join("share").join("mortalha").join("save");
        }
    }
    std::env::temp_dir().join("mortalha-save")
}

pub fn save_file(dir: &Path) -> PathBuf {
    save_file_for(dir, 1)
}

/// Arquivo de um mundo: o slot 1 é o `world.json.gz` original (compatível com
/// versões antigas e com o launcher); slots novos usam `world-<n>.json.gz`.
pub fn save_file_for(dir: &Path, slot: usize) -> PathBuf {
    if slot <= 1 {
        dir.join("world.json.gz")
    } else {
        dir.join(format!("world-{slot}.json.gz"))
    }
}

pub fn slot_from_file_name(name: &str) -> Option<usize> {
    if name == "world.json.gz" {
        return Some(1);
    }
    let rest = name.strip_prefix("world-")?.strip_suffix(".json.gz")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: usize = rest.parse().ok()?;
    if n >= 2 { Some(n) } else { None }
}

pub fn has_save(dir: &Path) -> bool {
    save_file(dir).is_file()
}

/// Resumo de um mundo salvo, usado pelo seletor de mundos do menu.
#[derive(Clone, Debug)]
pub struct WorldInfo {
    pub slot: usize,
    pub file: PathBuf,
    pub name: String,
    pub day: u32,
    pub hp: f32,
    pub max_hp: i32,
    pub kills: u32,
    pub seed: u64,
    pub modified: Option<std::time::SystemTime>,
    /// `Some` quando o arquivo existe mas não pode ser carregado (corrompido ou de versão antiga).
    pub error: Option<String>,
}

impl WorldInfo {
    pub fn playable(&self) -> bool {
        self.error.is_none()
    }

    pub fn summary(&self) -> String {
        if let Some(err) = &self.error {
            return err.clone();
        }
        format!(
            "Dia {}  ·  Vida {}/{}  ·  {} abates",
            self.day,
            self.hp.ceil().max(0.0) as i32,
            self.max_hp,
            self.kills
        )
    }
}

fn read_save_data(path: &Path) -> Result<SaveData, String> {
    let raw = std::fs::read(path).map_err(|e| format!("falha ao ler save: {e}"))?;
    let mut dec = GzDecoder::new(&raw[..]);
    let mut json = Vec::new();
    dec.read_to_end(&mut json).map_err(|e| format!("save corrompido: {e}"))?;
    serde_json::from_slice(&json).map_err(|e| format!("save inválido: {e}"))
}

fn world_info(slot: usize, path: PathBuf, modified: Option<std::time::SystemTime>) -> WorldInfo {
    let mut info = WorldInfo {
        slot,
        file: path.clone(),
        name: format!("Mundo {slot}"),
        day: 1,
        hp: 0.0,
        max_hp: 100,
        kills: 0,
        seed: 0,
        modified,
        error: None,
    };
    match read_save_data(&path) {
        Ok(d) => {
            if d.version < SAVE_VERSION {
                info.error = Some(format!("{OLD_SAVE_PREFIX} (formato {})", d.version));
            } else if d.version != SAVE_VERSION {
                info.error = Some(format!("versão de save não suportada: {}", d.version));
            } else {
                if let Some(n) = d.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    info.name = n.to_string();
                }
                info.day = d.day.max(1);
                info.hp = d.player.hp;
                info.max_hp = d.player.max_hp.max(1);
                info.kills = d.stats.enemies_killed;
                info.seed = d.seed;
            }
        }
        Err(e) => info.error = Some(e),
    }
    info
}

/// Lista os mundos salvos em `dir` (mais recentes primeiro).
pub fn list_worlds(dir: &Path) -> Vec<WorldInfo> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(slot) = slot_from_file_name(fname) else {
            continue;
        };
        let modified = entry.metadata().ok().and_then(|m| m.modified().ok());
        out.push(world_info(slot, path, modified));
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.slot.cmp(&b.slot)));
    out
}

/// Próximo slot livre (mínimo 2; o slot 1 é o save original).
pub fn next_slot(dir: &Path) -> usize {
    let mut max = 0usize;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            if let Some(n) = entry.file_name().to_str().and_then(slot_from_file_name) {
                max = max.max(n);
            }
        }
    }
    if max == 0 { 1 } else { max + 1 }
}

/// Apaga um mundo salvo.
pub fn delete_world(dir: &Path, slot: usize) -> Result<(), String> {
    let path = save_file_for(dir, slot);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("falha ao apagar {}: {e}", path.display())),
    }
}

pub fn save_game(dir: &Path, g: &Game) -> Result<(), String> {
    save_game_slot(dir, 1, g, None)
}

pub fn save_game_slot(dir: &Path, slot: usize, g: &Game, name: Option<&str>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("não foi possível criar {}: {e}", dir.display()))?;
    // garante que só tiles WATER guardem quantidade de água
    let mut water = g.world.water.clone();
    if water.len() != g.world.tiles.len() {
        water = vec![0; g.world.tiles.len()];
    }
    for i in 0..water.len() {
        if g.world.tiles[i] == WATER {
            water[i] = water[i].min(WATER_MAX);
        } else {
            water[i] = 0;
        }
    }
    let data = SaveData {
        version: SAVE_VERSION,
        name: name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
        seed: g.world.seed,
        tiles_rle: rle_encode(&g.world.tiles),
        water_rle: rle_encode(&water),
        time: g.world.time,
        day: g.world.day,
        player: PlayerSave {
            x: g.player.x,
            y: g.player.y,
            hp: g.player.hp,
            max_hp: g.player.max_hp,
            facing: g.player.facing,
            accessory: g.player.equipment.slot(crate::game::EQUIP_ACC1).map(str::to_string),
            equipment: g.player.equipment.clone().normalized(),
        },
        inv: g.inv.clone(),
        selected: g.selected,
        stats: g.stats.clone(),
        npcs: g
            .npcs
            .iter()
            .map(|n| NpcSave {
                id: n.id.clone(),
                x: n.x,
                y: n.y,
                home_x: n.home_x,
            })
            .collect(),
        seed_retrofit: true,
        chests: g
            .world
            .chests
            .iter()
            .map(|(&(x, y), c)| ChestSave {
                x,
                y,
                items: c.items.clone(),
            })
            .collect(),
    };
    let json = serde_json::to_vec(&data).map_err(|e| format!("falha ao serializar: {e}"))?;
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&json).map_err(|e| format!("falha ao comprimir: {e}"))?;
    let bytes = enc.finish().map_err(|e| format!("falha ao comprimir: {e}"))?;
    let path = save_file_for(dir, slot);
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("world.json.gz");
    let tmp = dir.join(format!("{fname}.tmp"));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("falha ao escrever save: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("falha ao gravar save: {e}"))?;
    Ok(())
}

/// Guarda um save de formato antigo com outro nome (para não aparecer como
/// mundo quebrado no seletor) e devolve o caminho do backup, se houver.
pub fn archive_old_save(dir: &Path) -> Option<PathBuf> {
    archive_old_slot(dir, 1)
}

pub fn archive_old_slot(dir: &Path, slot: usize) -> Option<PathBuf> {
    let path = save_file_for(dir, slot);
    let data = read_save_data(&path).ok()?;
    if data.version >= SAVE_VERSION {
        return None;
    }
    let bak = dir.join(if slot <= 1 {
        "world-antigo.json.gz".to_string()
    } else {
        format!("world-antigo-{slot}.json.gz")
    });
    let _ = std::fs::copy(&path, &bak);
    let _ = std::fs::remove_file(&path);
    Some(bak)
}

/// Limpeza feita ao carregar um mundo:
/// 1. remove água flutuando no ar em qualquer profundidade (o bug de lagos da
///    0.2.0 também deixava água presa em cavernas);
/// 2. conserta árvores: reconecta lacunas no tronco (abertas por água antiga)
///    e remove restos de tronco/copa que ficaram flutuando sem base no chão.
fn cleanup_loaded_tiles(tiles: &mut [u8], w: usize, h: usize) {
    // 1) água de saves antigos (sem quantidades): de baixo para cima em cada
    // coluna; sem apoio sólido/líquido abaixo, some.
    for x in 0..w {
        for y in (0..h.saturating_sub(1)).rev() {
            if tiles[y * w + x] != WATER {
                continue;
            }
            let below = tiles[(y + 1) * w + x];
            let supported = tile_def(below).solid || tile_def(below).liquid != 0;
            if !supported {
                tiles[y * w + x] = AIR;
            }
        }
    }
    // 2) árvores
    repair_loaded_trees(tiles, w, h);
}

/// Conserta árvores de um save (fecha lacunas no tronco e remove restos
/// flutuantes). Não mexe na água: as quantidades carregadas são preservadas.
fn repair_loaded_trees(tiles: &mut [u8], w: usize, h: usize) {
    for x in 0..w {
        let ys: Vec<usize> = (0..h).filter(|&y| tiles[y * w + x] == TRUNK).collect();
        if ys.is_empty() {
            continue;
        }
        let top = ys[0];
        let bottom = *ys.last().unwrap();
        let supported = bottom + 1 < h && tile_def(tiles[(bottom + 1) * w + x]).solid;
        if supported {
            // árvore com base no chão: fecha lacunas de ar entre os troncos
            for y in top..bottom {
                if tiles[y * w + x] == AIR {
                    tiles[y * w + x] = TRUNK;
                }
            }
        } else {
            // resto de árvore cortada que ficou flutuando: remove tronco e copa
            for &y in &ys {
                tiles[y * w + x] = AIR;
            }
            let y0 = top.saturating_sub(5);
            let y1 = (bottom + 1).min(h - 1);
            let x0 = x.saturating_sub(4);
            let x1 = (x + 4).min(w - 1);
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    if tiles[yy * w + xx] == LEAVES {
                        tiles[yy * w + xx] = AIR;
                    }
                }
            }
        }
    }
}

/// Garante uma Semente Antiga acessível para quem ainda não venceu o chefe:
/// se o jogador não carrega uma e não há nenhuma em baús perto do altar,
/// coloca no baú da estrutura (ou cria um ao lado do altar). Devolve true se
/// precisou repor/criar.
/// Sorteio determinístico por (seed, x, y) para atualizar saves antigos sem
/// depender da ordem do HashMap.
fn chest_roll(seed: u64, x: i32, y: i32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    h ^= (x as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = h.rotate_left(27).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= (y as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (h >> 32) as u32
}

/// Saves antigos não tinham Semente Antiga nos baús comuns das cavernas.
/// Ao carregar um save assim pela primeira vez, sorteia a semente nos baús
/// subterrâneos existentes (mesma chance de 14% dos mundos novos) e garante
/// pelo menos um baú de caverna com semente.
fn retrofit_cave_seeds(w: &mut crate::world::World) -> u32 {
    let (ww, hh) = (w.w, w.h);
    let seed = w.seed;
    let altar = w.altar_tile;
    let (spx, spy) = (w.spawn_tile.0 as i32, w.spawn_tile.1 as i32);
    let mut coffers: Vec<(i32, i32)> = w
        .chests
        .keys()
        .copied()
        .filter(|&(x, y)| {
            if x < 0 || y < 0 || x as usize >= ww || y as usize >= hh {
                return false;
            }
            let (xu, yu) = (x as usize, y as usize);
            if w.tiles[yu * ww + xu] != CHEST {
                return false;
            }
            // só baús de caverna (bem abaixo da superfície), fora da estrutura do altar
            if y < w.surface_at[xu] as i32 + 12 {
                return false;
            }
            if let Some((ax, ay)) = altar {
                if (x - ax as i32).abs() <= 45 && (y - ay as i32).abs() <= 45 {
                    return false;
                }
            }
            true
        })
        .collect();
    coffers.sort_by_key(|&(x, y)| {
        let dx = x - spx;
        let dy = y - spy;
        (dx * dx + dy * dy, x, y)
    });
    let mut added = 0u32;
    let mut any = false;
    for &(x, y) in &coffers {
        let Some(chest) = w.chests.get_mut(&(x, y)) else { continue };
        if chest.items.iter().any(|it| it.item == "ancient_seed") {
            any = true;
            continue;
        }
        if chest.items.is_empty() {
            continue; // baú já esvaziado pelo jogador
        }
        if chest_roll(seed, x, y) % 100 < 14 {
            chest.items.insert(0, Stack::new("ancient_seed", 1));
            added += 1;
            any = true;
        }
    }
    if !any {
        // garante pelo menos um baú de caverna com semente
        let pick = coffers
            .iter()
            .copied()
            .find(|&(x, y)| w.chests.get(&(x, y)).map(|c| !c.items.is_empty()).unwrap_or(false));
        if let Some((x, y)) = pick {
            if let Some(chest) = w.chests.get_mut(&(x, y)) {
                chest.items.insert(0, Stack::new("ancient_seed", 1));
                added += 1;
            }
        }
    }
    added
}

fn ensure_ancient_seed_near_altar(g: &mut Game) -> bool {
    if g.stats.bosses_killed > 0 || g.inv.count("ancient_seed") > 0 {
        return false;
    }
    let Some((ax, ay)) = g.world.altar_tile else { return false };
    let (w, h) = (g.world.w, g.world.h);
    let near = |x: i32, y: i32| (x - ax as i32).abs() <= 80 && (y - ay as i32).abs() <= 80;
    let has_near_seed = g.world.chests.iter().any(|(&(cx, cy), c)| {
        near(cx, cy) && c.items.iter().any(|it| it.item == "ancient_seed" && it.count > 0)
    });
    if has_near_seed {
        return false;
    }
    // 1) baú já existente perto do altar (preferindo a mesma altura do piso)
    let mut target: Option<(i32, i32)> = None;
    'procura: for d in 1..=40i32 {
        for sign in [-1i32, 1] {
            let x = ax as i32 + sign * d;
            let y = ay as i32;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            if g.world.tiles[y as usize * w + x as usize] == CHEST {
                target = Some((x, y));
                break 'procura;
            }
        }
    }
    if let Some((x, y)) = target {
        let chest = g
            .world
            .chests
            .entry((x, y))
            .or_insert_with(|| Chest { items: Vec::new() });
        if let Some(st) = chest.items.iter_mut().find(|it| it.item == "ancient_seed") {
            st.count = st.count.max(1);
        } else {
            chest.items.insert(0, Stack::new("ancient_seed", 1));
        }
        return true;
    }
    // 2) nenhum baú por perto: cria um em local livre com chão sólido ao lado do altar
    'cria: for d in 4..=30i32 {
        for sign in [-1i32, 1] {
            let x = ax as i32 + sign * d;
            if x <= 0 || x >= w as i32 - 1 {
                continue;
            }
            let x = x as usize;
            for y in [ay, ay.saturating_sub(1), ay.saturating_add(1)] {
                if y + 1 >= h {
                    continue;
                }
                let idx = y * w + x;
                if g.world.tiles[idx] != AIR {
                    continue;
                }
                let below = g.world.tiles[(y + 1) * w + x];
                if !tile_def(below).solid {
                    continue;
                }
                g.world.tiles[idx] = CHEST;
                g.world.chests.insert(
                    (x as i32, y as i32),
                    Chest {
                        items: vec![
                            Stack::new("ancient_seed", 1),
                            Stack::new("torch", 6),
                            Stack::new("healing_potion", 1),
                            Stack::new("corrupted_wood", 2),
                        ],
                    },
                );
                g.world.light_dirty = true;
                break 'cria;
            }
        }
    }
    true
}

pub fn load_game(dir: &Path) -> Result<Option<Game>, String> {
    Ok(load_world(dir, 1)?.map(|(g, _)| g))
}

pub fn load_game_slot(dir: &Path, slot: usize) -> Result<Option<Game>, String> {
    Ok(load_world(dir, slot)?.map(|(g, _)| g))
}

/// Carrega um mundo pelo slot e devolve também o nome salvo (se houver).
pub fn load_world(dir: &Path, slot: usize) -> Result<Option<(Game, Option<String>)>, String> {
    let path = save_file_for(dir, slot);
    if !path.is_file() {
        return Ok(None);
    }
    let data = read_save_data(&path)?;
    if data.version < SAVE_VERSION {
        return Err(format!(
            "{OLD_SAVE_PREFIX} (formato {}); nesta versão o mundo mudou de tamanho",
            data.version
        ));
    }
    if data.version != SAVE_VERSION {
        return Err(format!("versão de save não suportada: {}", data.version));
    }
    let mut g = Game::new(data.seed);
    let expected = g.world.w * g.world.h;
    let w = g.world.w;
    let h = g.world.h;
    // saves antigos tinham 1000x480: encaixa o mundo antigo no centro do novo
    let mut legacy_x_tiles = 0i32;
    let has_water_data = !data.water_rle.is_empty();
    let (tiles, water_opt) = match rle_decode(&data.tiles_rle, expected) {
        Some(mut t) => {
            if has_water_data {
                // save novo: preserva as quantidades exatas; só repara árvores
                repair_loaded_trees(&mut t, w, h);
                let water = rle_decode(&data.water_rle, expected)
                    .ok_or_else(|| "mapa de água do save inválido".to_string())?;
                (t, Some(water))
            } else {
                // save antigo (sem quantidades): limpeza histórica e água cheia
                cleanup_loaded_tiles(&mut t, w, h);
                (t, None)
            }
        }
        None => {
            let mut old = rle_decode(&data.tiles_rle, LEGACY_WORLD_W * LEGACY_WORLD_H)
                .ok_or_else(|| "mapa do save inválido".to_string())?;
            if LEGACY_WORLD_H != g.world.h || LEGACY_WORLD_W > g.world.w {
                return Err("mapa do save inválido".to_string());
            }
            cleanup_loaded_tiles(&mut old, LEGACY_WORLD_W, LEGACY_WORLD_H);
            let off = (g.world.w - LEGACY_WORLD_W) / 2;
            legacy_x_tiles = off as i32;
            let mut merged = g.world.tiles.clone();
            let mut merged_water = g.world.water.clone();
            if merged_water.len() != expected {
                merged_water = vec![0; expected];
            }
            for y in 0..LEGACY_WORLD_H {
                let src = y * LEGACY_WORLD_W;
                let dst = y * g.world.w + off;
                merged[dst..dst + LEGACY_WORLD_W].copy_from_slice(&old[src..src + LEGACY_WORLD_W]);
                for i in 0..LEGACY_WORLD_W {
                    merged_water[dst + i] = if old[src + i] == WATER { WATER_MAX } else { 0 };
                }
            }
            // os baús gerados dentro da área antiga dão lugar aos baús do save
            let lo = off as i32;
            let hi = (off + LEGACY_WORLD_W) as i32;
            g.world.chests.retain(|&(x, _), _| x < lo || x >= hi);
            (merged, Some(merged_water))
        }
    };
    if legacy_x_tiles == 0 {
        g.world.chests.clear();
    }
    g.world.install_loaded_tiles(tiles, water_opt);
    g.world.time = data.time;
    g.world.day = data.day.max(1);
    for c in data.chests {
        let (x, y) = (c.x + legacy_x_tiles, c.y);
        if x >= 0 && y >= 0 && (x as usize) < g.world.w && (y as usize) < g.world.h {
            g.world.chests.insert((x, y), Chest { items: c.items });
        }
    }
    // Metadados de superfície/bioma precisam refletir os tiles carregados
    // (especialmente em saves antigos, cuja altura do terreno pode ser outra).
    g.world.refresh_loaded_terrain();
    // Saves anteriores ao chefe não têm o Altar das Raízes: constrói a estrutura
    // no mundo carregado (determinística pela semente) para ninguém ficar sem ele.
    let mut structure_created = false;
    if !g.world.find_altar_in_tiles() {
        g.world.build_root_altar();
        structure_created = g.world.find_altar_in_tiles();
    }
    g.world.light_dirty = true;

    let p = data.player;
    g.player.x = (p.x + legacy_x_tiles as f32 * TILE).clamp(0.0, g.world.w as f32 * TILE - crate::game::PW);
    g.player.y = p.y.clamp(0.0, g.world.h as f32 * TILE - crate::game::PH);
    g.player.hp = p.hp.clamp(1.0, p.max_hp.max(1) as f32);
    g.player.max_hp = p.max_hp.max(1);
    // equipamento: formato novo (equipment) ou o antigo (accessory único)
    let mut eq = p.equipment.clone().normalized();
    if eq.accessories.iter().all(|a| a.is_none()) {
        if let Some(acc) = p.accessory.clone() {
            if g.data.item(&acc).is_some() {
                eq.accessories[0] = Some(acc);
            }
        }
    }
    g.player.equipment = eq;
    let mut invalid_slots: Vec<usize> = Vec::new();
    for i in 0..EQUIP_SLOTS {
        if let Some(id) = g.player.equipment.slot(i).map(str::to_string) {
            if !g.equip_fits(&id, i) {
                invalid_slots.push(i);
            }
        }
    }
    for i in invalid_slots {
        g.player.equipment.set_slot(i, None);
    }
    // o chefe nunca é salvo no meio da luta: começa sempre adormecido
    g.boss = None;
    g.boss_projs.clear();
    g.player.facing = if p.facing >= 0 { 1 } else { -1 };
    g.player.vx = 0.0;
    g.player.vy = 0.0;
    g.player.dead = false;
    g.player.invuln = 1.0;

    g.inv = data.inv;
    if g.inv.slots.len() != crate::inventory::SLOTS {
        g.inv.slots.resize(crate::inventory::SLOTS, None);
    }
    // descarta itens que não existem mais no data.lua
    for slot in g.inv.slots.iter_mut() {
        if let Some(s) = slot {
            if g.data.item(&s.item).is_none() || s.count == 0 {
                *slot = None;
            }
        }
    }
    g.selected = data.selected.min(crate::inventory::HOTBAR - 1);
    g.stats = data.stats;
    // Mundo antigo (ou Semente Antiga perdida antes de vencer o chefe): garante
    // uma semente no baú ao lado do Altar das Raízes.
    let seed_added = ensure_ancient_seed_near_altar(&mut g);
    // Saves anteriores à 0.3.9 não tinham Semente Antiga nos baús comuns das
    // cavernas: atualiza os baús existentes uma única vez.
    let cave_seeds_added = if !data.seed_retrofit && g.stats.bosses_killed == 0 {
        retrofit_cave_seeds(&mut g.world)
    } else {
        0
    };

    if !data.npcs.is_empty() {
        g.npcs = data
            .npcs
            .into_iter()
            .filter(|n| g.data.npc(&n.id).is_some())
            .map(|n| Npc {
                id: n.id,
                x: n.x + legacy_x_tiles as f32 * TILE,
                y: n.y,
                vx: 0.0,
                vy: 0.0,
                w: 12.0,
                h: 26.0,
                on_ground: false,
                facing: 1,
                anim: 0.0,
                home_x: n.home_x + legacy_x_tiles as f32 * TILE,
                target_x: n.x + legacy_x_tiles as f32 * TILE,
                idle_t: 1.0,
                jumping: false,
            })
            .collect();
    }
    g.enemies.clear();
    g.drops.clear();
    g.particles.clear();
    g.texts.clear();
    g.toasts.clear();
    if structure_created {
        g.toast("O Altar das Raízes e a Árvore Morta surgiram perto do spawn: pegue a Semente Antiga no baú da câmara do altar.");
    } else if seed_added && cave_seeds_added > 0 {
        g.toast("Baús antigos das cavernas foram atualizados e uma Semente Antiga foi deixada no baú ao lado do Altar das Raízes.");
    } else if seed_added {
        g.toast("Uma Semente Antiga foi deixada no baú ao lado do Altar das Raízes, perto do spawn.");
    } else if cave_seeds_added > 0 {
        g.toast("Baús antigos das cavernas foram atualizados: eles agora podem conter Sementes Antigas.");
    } else if g.stats.bosses_killed == 0 && g.inv.count("ancient_seed") == 0 {
        g.toast("Dica: a Semente Antiga fica no baú da câmara do Altar das Raízes, sob a Árvore Morta perto do spawn.");
    }
    // Retoma a simulação de água perto do jogador com as quantidades exatas
    // que acabaram de ser carregadas (nenhuma célula é recriada/zerada).
    let pcx = (g.player.cx() / TILE).floor() as i32;
    let pcy = (g.player.cy() / TILE).floor() as i32;
    g.world.activate_liquids_near(pcx, pcy, crate::world::LIQUID_ACTIVATE_RADIUS);
    g.world.recompute_light();
    g.spawn_timer = 4.0;
    Ok(Some((g, data.name)))
}

/// Reconstrói o `Player` (usado em testes).
#[allow(dead_code)]
pub fn player_from_save(p: PlayerSave) -> Player {
    let mut equipment = p.equipment.clone().normalized();
    if equipment.accessories.iter().all(|a| a.is_none()) {
        if let Some(acc) = p.accessory.clone() {
            equipment.accessories[0] = Some(acc);
        }
    }
    Player {
        x: p.x,
        y: p.y,
        vx: 0.0,
        vy: 0.0,
        on_ground: false,
        coyote: 0.0,
        facing: p.facing,
        equipment,
        hp: p.hp,
        max_hp: p.max_hp,
        invuln: 0.0,
        hurt_flash: 0.0,
        anim: 0.0,
        swing_t: 0.0,
        swing_dir: 1,
        swing_id: 1,
        in_water: false,
        in_lava: false,
        dead: false,
        respawn_t: 0.0,
        mining: None,
        mine_progress: 0.0,
        fall_peak: 0.0,
        mine_anim_t: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_de_formato_antigo_e_arquivado() {
        let dir = tempfile::tempdir().unwrap();
        // grava um save "v1" fake (só o suficiente para detectar a versão)
        let raw = br#"{"version":1,"seed":7,"tiles_rle":[],"time":0.0,"day":1,"player":{"x":0.0,"y":0.0,"hp":100.0,"max_hp":100,"facing":1},"inv":{"slots":[]},"selected":0,"stats":{"life_crystals":0,"enemies_killed":0,"chests_looted":0,"deaths":0},"npcs":[],"chests":[]}"#;
        {
            let f = std::fs::File::create(save_file(dir.path())).unwrap();
            let mut enc = GzEncoder::new(f, Compression::default());
            enc.write_all(raw).unwrap();
            enc.finish().unwrap();
        }
        let err = match load_game(dir.path()) {
            Err(e) => e,
            Ok(_) => panic!("save antigo deveria ser recusado"),
        };
        assert!(err.starts_with(OLD_SAVE_PREFIX), "erro: {err}");
        let bak = archive_old_save(dir.path()).expect("deve arquivar o save antigo");
        assert!(bak.is_file());
        assert!(!save_file(dir.path()).exists());
        assert!(load_game(dir.path()).unwrap().is_none());
    }

    #[test]
    fn save_preserva_agua_e_conserta_arvores() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(99);
        let w = g.world.w;
        let h = g.world.h;
        // água flutuando em caverna (bem abaixo da superfície, com ar embaixo)
        let mut spot = None;
        'busca: for y in 220..h - 6 {
            for x in w / 3..2 * w / 3 {
                if g.world.get(x, y) == AIR
                    && g.world.get(x, y + 1) == AIR
                    && g.world.get(x, y - 1) == AIR
                {
                    spot = Some((x, y));
                    break 'busca;
                }
            }
        }
        let (wx, wy) = spot.expect("deveria achar ar no subsolo");
        g.world.set(wx, wy, WATER);
        g.world.set(wx, wy - 1, WATER);
        // água apoiada em chão sólido (deve ficar)
        let mut poça = None;
        'poca: for y in 220..h - 3 {
            for x in w / 3..2 * w / 3 {
                if g.world.get(x, y) == AIR && tile_def(g.world.get(x, y + 1)).solid {
                    poça = Some((x, y));
                    break 'poca;
                }
            }
        }
        let (sx, sy) = poça.expect("deveria achar chão no subsolo");
        g.world.set(sx, sy, WATER);
        // árvore com lacuna no tronco e resto flutuante
        let (tx, ty) = g
            .world
            .spawn_tile;
        let _ = (tx, ty);
        let mut tree = None;
        'arvore: for x in 6..w - 6 {
            for y in 20..200 {
                if g.world.get(x, y) == TRUNK && g.world.get(x, y + 1) != TRUNK && tile_def(g.world.get(x, y + 1)).solid {
                    tree = Some((x, y));
                    break 'arvore;
                }
            }
        }
        let (tx, ty) = tree.expect("deveria existir árvore");
        g.world.set(tx, ty - 2, AIR);
        g.world.set(tx, ty - 3, AIR);
        let top = (1..ty).find(|&y| g.world.get(tx, y) == TRUNK).unwrap();
        // outra árvore: remove a base para o resto ficar flutuando
        let mut tree2 = None;
        'arvore2: for x in 6..w - 6 {
            if (x as i32 - tx as i32).abs() < 12 {
                continue;
            }
            for y in 20..200 {
                if g.world.get(x, y) == TRUNK && g.world.get(x, y + 1) != TRUNK && tile_def(g.world.get(x, y + 1)).solid {
                    tree2 = Some((x, y));
                    break 'arvore2;
                }
            }
        }
        let (ux, uy) = tree2.expect("deveria existir outra árvore");
        g.world.set(ux, uy, AIR);
        let utop = (1..uy).find(|&y| g.world.get(ux, y) == TRUNK).unwrap();

        save_game(dir.path(), &g).unwrap();
        let g2 = load_game(dir.path()).unwrap().expect("save carregado");
        // as quantidades de água são preservadas exatamente no save/load
        assert_eq!(g2.world.get(wx, wy), WATER);
        assert_eq!(g2.world.get(wx, wy - 1), WATER);
        assert_eq!(g2.world.water_level(wx, wy), WATER_MAX);
        assert_eq!(g2.world.water_level(wx, wy - 1), WATER_MAX);
        assert_eq!(g2.world.get(sx, sy), WATER);
        assert_eq!(g2.world.water_level(sx, sy), WATER_MAX);
        // lacuna fechada
        assert_eq!(g2.world.get(tx, ty - 2), TRUNK);
        assert_eq!(g2.world.get(tx, ty - 3), TRUNK);
        assert_eq!(g2.world.get(tx, top), TRUNK);
        // resto flutuante removido
        for yy in utop..uy {
            assert_ne!(g2.world.get(ux, yy), TRUNK, "tronco flutuante sobrou em y={yy}");
        }
    }

    #[test]
    fn seletor_lista_cria_e_apaga_mundos() {
        let dir = tempfile::tempdir().unwrap();
        let g1 = Game::new(1);
        let g2 = Game::new(2);
        assert_eq!(next_slot(dir.path()), 1);
        save_game_slot(dir.path(), 1, &g1, Some("Principal")).unwrap();
        assert_eq!(next_slot(dir.path()), 2);
        save_game_slot(dir.path(), 2, &g2, Some("Do amigo")).unwrap();
        assert!(dir.path().join("world-2.json.gz").is_file());
        assert_eq!(slot_from_file_name("world.json.gz"), Some(1));
        assert_eq!(slot_from_file_name("world-2.json.gz"), Some(2));
        assert_eq!(slot_from_file_name("world-1.json.gz"), None);
        assert_eq!(slot_from_file_name("world-antigo.json.gz"), None);
        let list = list_worlds(dir.path());
        assert_eq!(list.len(), 2);
        let names: Vec<_> = list.iter().map(|w| w.name.as_str()).collect();
        assert!(names.contains(&"Principal") && names.contains(&"Do amigo"));
        assert!(list.iter().all(|w| w.playable()));
        let (g, name) = load_world(dir.path(), 2).unwrap().unwrap();
        assert_eq!(g.world.seed, 2);
        assert_eq!(name.as_deref(), Some("Do amigo"));
        delete_world(dir.path(), 2).unwrap();
        assert_eq!(list_worlds(dir.path()).len(), 1);
        assert!(!dir.path().join("world-2.json.gz").exists());
        // save antigo sem nome no slot 1 aparece como "Mundo 1"
        save_game(dir.path(), &g1).unwrap();
        let list = list_worlds(dir.path());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].slot, 1);
        assert_eq!(list[0].name, "Mundo 1");
    }

    #[test]
    fn salvar_e_carregar_mantem_estado() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(2024);
        for _ in 0..20 {
            g.update(1.0 / 60.0, &crate::game::Controls::default());
        }
        g.inv.add(&g.data, "iron_bar", 7);
        g.player.max_hp = 140;
        g.stats.life_crystals = 2;
        let (sx, sy) = g.world.spawn_tile;
        g.world.set(sx + 2, sy - 1, crate::world::TORCH);
        save_game(dir.path(), &g).unwrap();
        let g2 = load_game(dir.path()).unwrap().expect("save");
        assert_eq!(g2.world.seed, 2024);
        assert_eq!(g2.world.tiles, g.world.tiles);
        assert_eq!(g2.player.max_hp, 140);
        assert_eq!(g2.inv.count("iron_bar"), 7);
        assert_eq!(g2.stats.life_crystals, 2);
        assert_eq!(g2.npcs.len(), g.npcs.len());
        assert_eq!(g2.world.day, g.world.day);
        assert!((g2.world.time - g.world.time).abs() < 5.0);
        let _ = crate::world::World::generate(1);
    }

    #[test]
    fn save_guarda_armaduras_e_acessorios_equipados() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(4321);
        g.player.equipment.set_slot(0, Some("iron_helmet".into()));
        g.player.equipment.set_slot(1, Some("gold_chestplate".into()));
        g.player.equipment.set_slot(2, Some("copper_leggings".into()));
        g.player.equipment.set_slot(crate::game::EQUIP_ACC1, Some("root_heart".into()));
        save_game(dir.path(), &g).unwrap();
        let loaded = load_game(dir.path()).unwrap().expect("save carregado");
        assert_eq!(loaded.player.equipment.slot(0), Some("iron_helmet"));
        assert_eq!(loaded.player.equipment.slot(1), Some("gold_chestplate"));
        assert_eq!(loaded.player.equipment.slot(2), Some("copper_leggings"));
        assert_eq!(loaded.player.equipment.slot(crate::game::EQUIP_ACC1), Some("root_heart"));
        assert_eq!(loaded.player.equipment.slot(crate::game::EQUIP_ACC2), None);
        assert_eq!(loaded.armor_defense(), 2 + 5 + 1);
        // item inválido no espaço é descartado ao carregar
        let path = save_file(dir.path());
        let mut raw = String::new();
        {
            let bytes = std::fs::read(&path).unwrap();
            let mut dec = GzDecoder::new(&bytes[..]);
            dec.read_to_string(&mut raw).unwrap();
        }
        let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        v["player"]["equipment"]["helmet"] = serde_json::json!("root_heart");
        v["player"]["equipment"]["accessories"] = serde_json::json!(["copper_helmet", "root_heart"]);
        let json = serde_json::to_vec(&v).unwrap();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&json).unwrap();
        std::fs::write(&path, enc.finish().unwrap()).unwrap();
        let loaded2 = load_game(dir.path()).unwrap().expect("save carregado com itens inválidos");
        assert_eq!(loaded2.player.equipment.slot(0), None, "capacete inválido é removido");
        assert_eq!(loaded2.player.equipment.slot(crate::game::EQUIP_ACC1), None, "acessório inválido é removido");
        assert!(loaded2.player.equipment.has_accessory("root_heart"));
    }

    #[test]
    fn save_de_antes_do_chefe_ganha_altar_e_guarda_acessorio() {
        use crate::world::{ALTAR, DEAD_WOOD, ROOT, STONE};
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(909);
        // simula um save da 0.3.8: sem altar/estrutura e sem o campo accessory
        let altar = g.world.altar_tile.unwrap();
        for y in 0..g.world.h {
            for x in 0..g.world.w {
                let i = y * g.world.w + x;
                let t = g.world.tiles[i];
                if t == ALTAR || t == ROOT || t == DEAD_WOOD {
                    g.world.tiles[i] = if t == DEAD_WOOD { STONE } else { AIR };
                }
            }
        }
        g.world.altar_tile = None;
        g.world.chests.retain(|&(x, y), c| !c.items.iter().any(|it| it.item == "ancient_seed") && (x, y) != (altar.0 as i32, altar.1 as i32));
        g.player.equipment.set_slot(crate::game::EQUIP_ACC1, Some("root_heart".into()));
        // save com campo accessory presente (como o save novo)
        save_game(dir.path(), &g).unwrap();
        let loaded = load_game(dir.path()).unwrap().expect("mundo carregado");
        assert!(loaded.player.equipment.has_accessory("root_heart"));
        assert_eq!(loaded.player.equipment.slot(crate::game::EQUIP_ACC1), Some("root_heart"));
        let (ax, ay) = loaded.world.altar_tile.expect("estrutura do chefe recriada ao carregar");
        assert_eq!(loaded.world.tile_i(ax as i32, ay as i32), ALTAR);
        assert!(loaded.world.tiles.iter().any(|&t| t == ROOT));
        assert!(loaded.world.tiles.iter().any(|&t| t == DEAD_WOOD));
        assert!(loaded.world.chests.values().any(|c| c.items.iter().any(|it| it.item == "ancient_seed")));
        // save antigo sem o campo `accessory` também carrega (None)
        let path = save_file(dir.path());
        let mut raw = String::new();
        {
            let bytes = std::fs::read(&path).unwrap();
            let mut dec = GzDecoder::new(&bytes[..]);
            dec.read_to_string(&mut raw).unwrap();
        }
        let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        // save anterior à 0.3.11: só tinha `accessory`, sem `equipment`
        v["player"].as_object_mut().unwrap().remove("equipment");
        let json = serde_json::to_vec(&v).unwrap();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&json).unwrap();
        std::fs::write(&path, enc.finish().unwrap()).unwrap();
        let loaded2 = load_game(dir.path()).unwrap().expect("mundo carregado com accessory antigo");
        assert!(loaded2.player.equipment.has_accessory("root_heart"), "acessório antigo vira 1º acessório");
        assert_eq!(loaded2.player.equipment.slot(crate::game::EQUIP_ACC1), Some("root_heart"));
        // sem `accessory` e sem `equipment` (save bem antigo): carrega sem acessório
        let mut raw2 = String::new();
        {
            let bytes = std::fs::read(&path).unwrap();
            let mut dec = GzDecoder::new(&bytes[..]);
            dec.read_to_string(&mut raw2).unwrap();
        }
        let mut v2: serde_json::Value = serde_json::from_str(&raw2).unwrap();
        v2["player"].as_object_mut().unwrap().remove("accessory");
        let json2 = serde_json::to_vec(&v2).unwrap();
        let mut enc2 = GzEncoder::new(Vec::new(), Compression::default());
        enc2.write_all(&json2).unwrap();
        std::fs::write(&path, enc2.finish().unwrap()).unwrap();
        let loaded3 = load_game(dir.path()).unwrap().expect("mundo carregado sem accessory/equipment");
        assert!(!loaded3.player.equipment.has_accessory("root_heart"));
    }

    #[test]
    fn save_antigo_de_mundo_pequeno_e_encaixado_no_centro() {
        use crate::world::ALTAR;
        let dir = tempfile::tempdir().unwrap();
        let g = Game::new(555);
        let off = (g.world.w - LEGACY_WORLD_W) / 2;
        // recorta o miolo de 1000x480 como se fosse um mundo da versão antiga
        let mut old_tiles = Vec::with_capacity(LEGACY_WORLD_W * LEGACY_WORLD_H);
        for y in 0..LEGACY_WORLD_H {
            let start = y * g.world.w + off;
            old_tiles.extend_from_slice(&g.world.tiles[start..start + LEGACY_WORLD_W]);
        }
        let old_px = 512.0 * TILE;
        let old_npc_x = 480.0 * TILE;
        let data = SaveData {
            version: SAVE_VERSION,
            name: None,
            seed: 555,
            tiles_rle: rle_encode(&old_tiles),
            water_rle: Vec::new(),
            time: 12.0,
            day: 2,
            player: PlayerSave { x: old_px, y: 150.0 * TILE, hp: 80.0, max_hp: 100, facing: 1, accessory: None, equipment: Equipment::default() },
            inv: g.inv.clone(),
            selected: 0,
            stats: g.stats.clone(),
            npcs: vec![NpcSave { id: "guide".into(), x: old_npc_x, y: 120.0 * TILE, home_x: old_npc_x }],
            chests: vec![ChestSave { x: 100, y: 300, items: vec![Stack::new("glass", 2)] }],
            seed_retrofit: false,
        };
        let json = serde_json::to_vec(&data).unwrap();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&json).unwrap();
        std::fs::write(save_file(dir.path()), enc.finish().unwrap()).unwrap();

        let g2 = load_game(dir.path()).unwrap().expect("save antigo carregado");
        assert_eq!(g2.world.w, crate::world::WORLD_W);
        assert_eq!(g2.world.h, crate::world::WORLD_H);
        // o miolo antigo foi preservado no centro
        for y in 0..LEGACY_WORLD_H {
            let start = y * g2.world.w + off;
            assert_eq!(&g2.world.tiles[start..start + LEGACY_WORLD_W], &old_tiles[y * LEGACY_WORLD_W..(y + 1) * LEGACY_WORLD_W], "linha {y}");
        }
        // jogador, NPC e baú foram deslocados junto
        assert!((g2.player.x - (old_px + off as f32 * TILE)).abs() < 0.01);
        assert!((g2.npcs[0].x - (old_npc_x + off as f32 * TILE)).abs() < 0.01);
        assert!((g2.npcs[0].home_x - (old_npc_x + off as f32 * TILE)).abs() < 0.01);
        let chest = g2.world.chests.get(&(100 + off as i32, 300)).expect("baú deslocado");
        assert_eq!(chest.items[0].item, "glass");
        assert_eq!(chest.items[0].count, 2);
        // e o mundo continua maior que a área antiga nos dois lados
        assert!(off > 1000 && off + LEGACY_WORLD_W < g2.world.w - 1000);
        // mesmo com o miolo antigo sem altar, o carregamento garante o altar e a semente
        let (ax, ay) = g2.world.altar_tile.expect("mundo antigo ganha Altar das Raízes");
        assert_eq!(g2.world.get(ax, ay), ALTAR);
        let seed_near = g2.world.chests.iter().any(|(&(cx, cy), c)| {
            (cx - ax as i32).abs() <= 80
                && (cy - ay as i32).abs() <= 80
                && c.items.iter().any(|it| it.item == "ancient_seed" && it.count >= 1)
        });
        assert!(seed_near, "mundo antigo ganha baú com Semente Antiga perto do altar");
    }

    #[test]
    fn mundo_antigo_sem_altar_e_sem_semente_ganha_os_dois() {
        use crate::world::{ALTAR, DEAD_WOOD, ROOT};
        let dir = tempfile::tempdir().unwrap();
        let g = Game::new(777);
        let off = (g.world.w - LEGACY_WORLD_W) / 2;
        // simula um mundo pequeno bem antigo (0.3.8): miolo sem altar/raízes e sem baús de semente
        let mut old_tiles = Vec::with_capacity(LEGACY_WORLD_W * LEGACY_WORLD_H);
        for y in 0..LEGACY_WORLD_H {
            let start = y * g.world.w + off;
            for x in 0..LEGACY_WORLD_W {
                let mut t = g.world.tiles[start + x];
                if t == ALTAR || t == ROOT || t == DEAD_WOOD || t == CHEST {
                    t = if t == DEAD_WOOD { crate::world::STONE } else { AIR };
                }
                old_tiles.push(t);
            }
        }
        let data = SaveData {
            version: SAVE_VERSION,
            name: Some("antigo".into()),
            seed: 777,
            tiles_rle: rle_encode(&old_tiles),
            water_rle: Vec::new(),
            time: 30.0,
            day: 3,
            player: PlayerSave {
                x: 520.0 * TILE,
                y: 120.0 * TILE,
                hp: 100.0,
                max_hp: 100,
                facing: 1,
                accessory: None,
                equipment: Equipment::default(),
            },
            inv: Inventory::default(),
            selected: 0,
            stats: Stats::default(),
            npcs: vec![],
            chests: vec![ChestSave { x: 100, y: 300, items: vec![Stack::new("torch", 3)] }],
            seed_retrofit: false,
        };
        let json = serde_json::to_vec(&data).unwrap();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&json).unwrap();
        std::fs::write(save_file(dir.path()), enc.finish().unwrap()).unwrap();

        let mut g2 = load_game(dir.path()).unwrap().expect("save antigo carregado");
        let (ax, ay) = g2.world.altar_tile.expect("altar construído no mundo antigo");
        assert_eq!(g2.world.get(ax, ay), ALTAR);
        let seed_chest = g2
            .world
            .chests
            .iter()
            .find(|(&(cx, cy), c)| {
                (cx - ax as i32).abs() <= 40
                    && (cy - ay as i32).abs() <= 40
                    && c.items.iter().any(|it| it.item == "ancient_seed" && it.count >= 1)
            })
            .expect("baú com semente ao lado do altar");
        assert!(g2.world.chests.contains_key(seed_chest.0));
        assert!(g2.toasts.iter().any(|t| t.text.contains("Semente Antiga")));
        // e dá para invocar o chefe de fato com a semente do baú
        g2.player.x = ax as f32 * TILE;
        g2.player.y = ay as f32 * TILE - crate::game::PH - 1.0;
        g2.inv.add(&g2.data, "ancient_seed", 1);
        let _ = g2.interact();
        assert!(g2.boss.is_some(), "chefe invocado com a semente");
    }

    #[test]
    fn semente_perdida_antes_do_chefe_e_reposta_ao_carregar() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(4242);
        // remove todas as sementes dos baús e do inventário
        for c in g.world.chests.values_mut() {
            c.items.retain(|it| it.item != "ancient_seed");
        }
        g.inv.slots = vec![None; crate::inventory::SLOTS];
        save_game(dir.path(), &g).unwrap();
        let loaded = load_game(dir.path()).unwrap().expect("mundo carregado");
        let (ax, ay) = loaded.world.altar_tile.expect("altar");
        let near_seed = loaded.world.chests.iter().any(|(&(cx, cy), c)| {
            (cx - ax as i32).abs() <= 80
                && (cy - ay as i32).abs() <= 80
                && c.items.iter().any(|it| it.item == "ancient_seed" && it.count >= 1)
        });
        assert!(near_seed, "semente reposta perto do altar");
        assert!(loaded.toasts.iter().any(|t| t.text.contains("Semente Antiga")));

        // depois de vencer o chefe não precisa mais repor (receita liberada)
        let mut g2 = loaded;
        for c in g2.world.chests.values_mut() {
            c.items.retain(|it| it.item != "ancient_seed");
        }
        g2.inv.slots = vec![None; crate::inventory::SLOTS];
        g2.stats.bosses_killed = 1;
        save_game(dir.path(), &g2).unwrap();
        let loaded2 = load_game(dir.path()).unwrap().expect("mundo carregado 2");
        let any_seed_chest = loaded2.world.chests.values().any(|c| c.items.iter().any(|it| it.item == "ancient_seed"));
        assert!(!any_seed_chest, "com chefe derrotado não repõe semente");
    }

    #[test]
    fn save_antigo_ganha_semente_nos_baus_comuns_das_cavernas() {
        use crate::world::CHEST;
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(3131);
        // simula um save anterior à 0.3.9: nenhum baú tem Semente Antiga
        for c in g.world.chests.values_mut() {
            c.items.retain(|it| it.item != "ancient_seed");
        }
        g.inv.slots = vec![None; crate::inventory::SLOTS];
        save_game(dir.path(), &g).unwrap();
        // remove o campo novo para o save parecer antigo
        let path = save_file(dir.path());
        let mut raw = String::new();
        {
            let bytes = std::fs::read(&path).unwrap();
            let mut dec = GzDecoder::new(&bytes[..]);
            dec.read_to_string(&mut raw).unwrap();
        }
        let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        v.as_object_mut().unwrap().remove("seed_retrofit");
        let json = serde_json::to_vec(&v).unwrap();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&json).unwrap();
        std::fs::write(&path, enc.finish().unwrap()).unwrap();

        let loaded = load_game(dir.path()).unwrap().expect("save antigo carregado");
        let (ax, ay) = loaded.world.altar_tile.expect("altar");
        let mut cave_with_seed = 0;
        for (&(x, y), c) in &loaded.world.chests {
            let (xu, yu) = (x as usize, y as usize);
            let is_cave = loaded.world.tiles[yu * loaded.world.w + xu] == CHEST
                && y >= loaded.world.surface_at[xu] as i32 + 12
                && !((x - ax as i32).abs() <= 45 && (y - ay as i32).abs() <= 45);
            if is_cave && c.items.iter().any(|it| it.item == "ancient_seed" && it.count >= 1) {
                cave_with_seed += 1;
            }
        }
        assert!(cave_with_seed >= 1, "pelo menos um baú de caverna ganha Semente Antiga");
        assert!(
            !loaded.toasts.is_empty(),
            "avisa que os baús antigos foram atualizados"
        );
        assert!(loaded.toasts.iter().any(|t| t.text.contains("Semente Antiga")));
        // ao salvar de novo, o campo fica marcado e não sorteia outra vez
        let count_before = cave_with_seed;
        save_game(dir.path(), &loaded).unwrap();
        let loaded2 = load_game(dir.path()).unwrap().expect("save atualizado");
        let (ax2, ay2) = loaded2.world.altar_tile.expect("altar");
        let mut cave_after = 0;
        for (&(x, y), c) in &loaded2.world.chests {
            let (xu, yu) = (x as usize, y as usize);
            let is_cave = loaded2.world.tiles[yu * loaded2.world.w + xu] == CHEST
                && y >= loaded2.world.surface_at[xu] as i32 + 12
                && !((x - ax2 as i32).abs() <= 45 && (y - ay2 as i32).abs() <= 45);
            if is_cave && c.items.iter().any(|it| it.item == "ancient_seed" && it.count >= 1) {
                cave_after += 1;
            }
        }
        assert_eq!(cave_after, count_before, "não repete o sorteio depois de atualizar");
    }

    #[test]
    fn save_carrega_agua_exata_e_retoma_simulacao() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = Game::new(2024);
        let (x0, y0, w, h) = (100usize, 180usize, 16usize, 12usize);
        // sala isolada por pedra (paredes, teto e piso)
        for x in x0 - 1..=x0 + w {
            for y in y0 - 1..=y0 + h {
                g.world.set(x, y, crate::world::STONE);
            }
        }
        g.world.chests.retain(|&(x, y), _| {
            let (xu, yu) = (x as usize, y as usize);
            !(xu >= x0 - 1 && xu <= x0 + w && yu >= y0 - 1 && yu <= y0 + h)
        });
        for x in x0..x0 + w {
            for y in y0..y0 + h {
                g.world.set(x, y, AIR);
            }
        }
        let yf = y0 + h - 1; // linha do piso interno
        // água cai de uma altura e se espalha: a origem fica seca
        g.world.set_water(x0 + 2, yf - 6, 200);
        for _ in 0..80 {
            g.world.update_liquids(1.0 / 30.0, (x0 + 2) as i32, yf as i32);
        }
        assert_eq!(g.world.tile_i((x0 + 2) as i32, (yf - 6) as i32), AIR);
        assert_eq!(g.world.water_level(x0 + 2, yf - 6), 0);
        // níveis parciais variados no piso + uma célula ainda suspensa
        g.world.set_water(x0 + 5, yf, 37);
        g.world.set_water(x0 + 6, yf, 151);
        g.world.set_water(x0 + 7, yf, WATER_MAX);
        g.world.set_water(x0 + 10, yf - 5, 88);
        let total = g.world.total_water();
        let tiles_antes: Vec<u8> = (y0..y0 + h)
            .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
            .map(|(x, y)| g.world.get(x, y))
            .collect();
        let niveis_antes: Vec<u8> = (y0..y0 + h)
            .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
            .map(|(x, y)| g.world.water_level(x, y))
            .collect();

        save_game(dir.path(), &g).unwrap();
        let mut g2 = load_game(dir.path()).unwrap().expect("mundo salvo carregado");
        let tiles_depois: Vec<u8> = (y0..y0 + h)
            .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
            .map(|(x, y)| g2.world.get(x, y))
            .collect();
        let niveis_depois: Vec<u8> = (y0..y0 + h)
            .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
            .map(|(x, y)| g2.world.water_level(x, y))
            .collect();
        assert_eq!(tiles_depois, tiles_antes, "tiles da região preservados");
        assert_eq!(niveis_depois, niveis_antes, "quantidades de água preservadas exatamente");
        assert_eq!(g2.world.total_water(), total, "total de água preservado");
        // a origem antiga continua seca (a água não reaparece onde já saiu)
        assert_eq!(g2.world.tile_i((x0 + 2) as i32, (yf - 6) as i32), AIR);
        assert_eq!(g2.world.water_level(x0 + 2, yf - 6), 0);
        assert_eq!(g2.world.water_level(x0 + 5, yf), 37);
        assert_eq!(g2.world.water_level(x0 + 6, yf), 151);
        assert_eq!(g2.world.water_level(x0 + 7, yf), WATER_MAX);
        assert_eq!(g2.world.water_level(x0 + 10, yf - 5), 88);

        // a simulação retoma do estado carregado: a célula suspensa cai
        for _ in 0..300 {
            g2.world.update_liquids(1.0 / 30.0, (x0 + 8) as i32, (yf - 2) as i32);
        }
        assert_eq!(g2.world.total_water(), total, "conservação após retomar");
        assert_eq!(g2.world.water_level(x0 + 10, yf - 5), 0, "água suspensa deveria cair");
        assert_eq!(g2.world.tile_i((x0 + 10) as i32, (yf - 5) as i32), AIR);
        assert!(
            (yf - 4..=yf).any(|y| g2.world.water_level(x0 + 10, y) > 0),
            "água deveria ter descido para a região abaixo"
        );
    }

}
