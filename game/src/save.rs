//! Salvamento do mundo em `~/.local/share/mortalha/save/world.json.gz`
//! (ou `$MORTALHA_HOME/data/save`, ou `$MORTALHA_SAVE_DIR`).

use crate::game::{Game, Npc, Player, Stats};
use crate::inventory::{Inventory, Stack};
use crate::world::{rle_decode, rle_encode, Chest, AIR, TILE, WATER};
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
    seed: u64,
    tiles_rle: Vec<u8>,
    time: f32,
    day: u32,
    player: PlayerSave,
    inv: Inventory,
    selected: usize,
    stats: Stats,
    npcs: Vec<NpcSave>,
    chests: Vec<ChestSave>,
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
    dir.join("world.json.gz")
}

pub fn has_save(dir: &Path) -> bool {
    save_file(dir).is_file()
}

pub fn save_game(dir: &Path, g: &Game) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("não foi possível criar {}: {e}", dir.display()))?;
    let data = SaveData {
        version: SAVE_VERSION,
        seed: g.world.seed,
        tiles_rle: rle_encode(&g.world.tiles),
        time: g.world.time,
        day: g.world.day,
        player: PlayerSave {
            x: g.player.x,
            y: g.player.y,
            hp: g.player.hp,
            max_hp: g.player.max_hp,
            facing: g.player.facing,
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
    let path = save_file(dir);
    let tmp = dir.join("world.json.gz.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("falha ao escrever save: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("falha ao gravar save: {e}"))?;
    Ok(())
}

/// Guarda um save de formato antigo com outro nome (para não virar um botão
/// "Continuar" quebrado) e devolve o caminho do backup, se houver.
pub fn archive_old_save(dir: &Path) -> Option<PathBuf> {
    let path = save_file(dir);
    let raw = std::fs::read(&path).ok()?;
    let mut dec = GzDecoder::new(&raw[..]);
    let mut json = Vec::new();
    dec.read_to_end(&mut json).ok()?;
    let data: SaveData = serde_json::from_slice(&json).ok()?;
    if data.version >= SAVE_VERSION {
        return None;
    }
    let bak = dir.join("world-antigo.json.gz");
    let _ = std::fs::copy(&path, &bak);
    let _ = std::fs::remove_file(&path);
    Some(bak)
}

pub fn load_game(dir: &Path) -> Result<Option<Game>, String> {
    let path = save_file(dir);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read(&path).map_err(|e| format!("falha ao ler save: {e}"))?;
    let mut dec = GzDecoder::new(&raw[..]);
    let mut json = Vec::new();
    dec.read_to_end(&mut json).map_err(|e| format!("save corrompido: {e}"))?;
    let data: SaveData = serde_json::from_slice(&json).map_err(|e| format!("save inválido: {e}"))?;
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
    let tiles = rle_decode(&data.tiles_rle, expected).ok_or_else(|| "mapa do save inválido".to_string())?;
    // Limpeza de saves da 0.2.0: remove água que ficou flutuando no ar (bug da
    // geração de lagos, corrigido na 0.2.1). Água apoiada no chão (lago raso ou
    // poça de caverna) é mantida; qualquer água com ar embaixo é descartada.
    let mut tiles = tiles;
    let w = g.world.w;
    let h = g.world.h;
    for x in 0..w {
        let sy = g.world.surface_at.get(x).copied().unwrap_or(0);
        // de baixo para cima: água acima do chão sem apoio embaixo é descartada
        // em cascata (a linha de cima perde o apoio quando a de baixo some)
        for y in (0..(sy.min(h).saturating_sub(1))).rev() {
            if tiles[y * w + x] != WATER {
                continue;
            }
            let below = tiles[(y + 1) * w + x];
            let supported = crate::world::tile_def(below).solid || crate::world::tile_def(below).liquid != 0;
            if !supported {
                tiles[y * w + x] = AIR;
            }
        }
    }
    g.world.tiles = tiles;
    g.world.time = data.time;
    g.world.day = data.day.max(1);
    g.world.chests.clear();
    for c in data.chests {
        let (x, y) = (c.x, c.y);
        if x >= 0 && y >= 0 && (x as usize) < g.world.w && (y as usize) < g.world.h {
            g.world.chests.insert((c.x, c.y), Chest { items: c.items });
        }
    }
    g.world.light_dirty = true;
    g.world.recompute_light();

    let p = data.player;
    g.player.x = p.x.clamp(0.0, g.world.w as f32 * TILE - crate::game::PW);
    g.player.y = p.y.clamp(0.0, g.world.h as f32 * TILE - crate::game::PH);
    g.player.hp = p.hp.clamp(1.0, p.max_hp.max(1) as f32);
    g.player.max_hp = p.max_hp.max(1);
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

    if !data.npcs.is_empty() {
        g.npcs = data
            .npcs
            .into_iter()
            .filter(|n| g.data.npc(&n.id).is_some())
            .map(|n| Npc {
                id: n.id,
                x: n.x,
                y: n.y,
                vx: 0.0,
                vy: 0.0,
                w: 12.0,
                h: 26.0,
                on_ground: false,
                facing: 1,
                anim: 0.0,
                home_x: n.home_x,
                target_x: n.x,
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
    g.spawn_timer = 4.0;
    Ok(Some(g))
}

/// Reconstrói o `Player` (usado em testes).
#[allow(dead_code)]
pub fn player_from_save(p: PlayerSave) -> Player {
    Player {
        x: p.x,
        y: p.y,
        vx: 0.0,
        vy: 0.0,
        on_ground: false,
        coyote: 0.0,
        facing: p.facing,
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
}
