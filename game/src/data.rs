//! Carregamento dos dados do jogo a partir do Lua embutido (`lua/data.lua`):
//! itens, receitas, NPCs, textos e parâmetros de simulação.

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;
use std::collections::HashMap;

pub const DATA_LUA: &str = include_str!("../lua/data.lua");

#[derive(Clone, Debug, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub tile: Option<String>,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub max_stack: Option<u32>,
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub damage: i32,
    #[serde(default)]
    pub heal: i32,
    #[serde(default)]
    pub max_hp: i32,
    #[serde(default)]
    pub light: u8,
}

impl ItemDef {
    pub fn stack_max(&self) -> u32 {
        self.max_stack.unwrap_or(999)
    }
    pub fn is_tool(&self) -> bool {
        self.kind == "pickaxe" || self.kind == "sword"
    }
    pub fn is_placeable(&self) -> bool {
        matches!(self.kind.as_str(), "block" | "torch" | "station")
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct NeedDef {
    pub item: String,
    pub count: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RecipeDef {
    pub out: String,
    pub count: u32,
    pub needs: Vec<NeedDef>,
    #[serde(default)]
    pub station: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct MoveIn {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub stat: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    pub tex: String,
    #[serde(default)]
    pub greeting: String,
    #[serde(default)]
    pub dialogue: Vec<String>,
    #[serde(default)]
    pub move_in: Option<MoveIn>,
    #[serde(default)]
    pub arrival: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GameConfig {
    pub base_life: i32,
    pub life_per_crystal: i32,
    pub max_life: i32,
    pub day_length: f32,
    pub night_length: f32,
    pub gravity: f32,
    pub jump_speed: f32,
    pub walk_speed: f32,
    pub reach: f32,
    pub max_enemies: usize,
    pub target_fps: u32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            base_life: 100,
            life_per_crystal: 20,
            max_life: 400,
            day_length: 300.0,
            night_length: 150.0,
            gravity: 900.0,
            jump_speed: 305.0,
            walk_speed: 135.0,
            reach: 5.5,
            max_enemies: 10,
            target_fps: 60,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct RawData {
    config: GameConfig,
    items: Vec<ItemDef>,
    recipes: Vec<RecipeDef>,
    npcs: Vec<NpcDef>,
    strings: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct Data {
    pub config: GameConfig,
    pub items: Vec<ItemDef>,
    pub recipes: Vec<RecipeDef>,
    pub npcs: Vec<NpcDef>,
    pub strings: HashMap<String, String>,
    index: HashMap<String, usize>,
}

impl Data {
    pub fn load() -> Result<Self, String> {
        let lua = Lua::new();
        let value: Value = lua
            .load(DATA_LUA)
            .set_name("data.lua")
            .eval()
            .map_err(|e| format!("erro no data.lua: {e}"))?;
        let raw: RawData = lua
            .from_value(value)
            .map_err(|e| format!("data.lua inválido: {e}"))?;
        let mut index = HashMap::new();
        for (i, it) in raw.items.iter().enumerate() {
            if index.insert(it.id.clone(), i).is_some() {
                return Err(format!("item duplicado no data.lua: {}", it.id));
            }
        }
        for r in &raw.recipes {
            if !index.contains_key(&r.out) {
                return Err(format!("receita aponta para item inexistente: {}", r.out));
            }
            for n in &r.needs {
                if !index.contains_key(&n.item) {
                    return Err(format!("receita {} usa item inexistente: {}", r.out, n.item));
                }
            }
        }
        if raw.items.is_empty() || raw.npcs.is_empty() {
            return Err("data.lua sem itens ou NPCs".into());
        }
        Ok(Self {
            config: raw.config,
            items: raw.items,
            recipes: raw.recipes,
            npcs: raw.npcs,
            strings: raw.strings,
            index,
        })
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.index.get(id).map(|&i| &self.items[i])
    }

    pub fn idx(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn s<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    /// Substitui `{nome}` em um texto dos strings.
    pub fn fmt(&self, key: &str, args: &[(&str, String)]) -> String {
        let mut out = self.s(key).to_string();
        for (k, v) in args {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }

    pub fn npc(&self, id: &str) -> Option<&NpcDef> {
        self.npcs.iter().find(|n| n.id == id)
    }
}

/// Textos de HUD/interface que ficam no Rust (não dependem de dados).
pub mod ui {
    pub const INVENTORY: &str = "Inventário";
    pub const CRAFTING: &str = "Criação";
    pub const STATIONS: &str = "Estações por perto";
    pub const NONE: &str = "Nenhuma";
    pub const CLOSE_ESC: &str = "Esc / I para fechar";
    pub const CLICK_TO_CRAFT: &str = "Clique em uma receita para criar";
    pub const NO_RECIPE: &str = "Nenhuma receita disponível com os itens atuais.";
    pub const NEEDS: &str = "Materiais:";
    pub const STATION: &str = "Estação:";
    pub const HEALTH: &str = "Vida";
    pub const MENU_PLAY: &str = "JOGAR";
    pub const MENU_CONTINUE: &str = "Continuar";
    pub const MENU_NEW: &str = "Novo mundo";
    pub const MENU_SEED: &str = "Semente (opcional)";
    pub const MENU_QUIT: &str = "Sair";
    pub const MENU_TAGLINE: &str = "Um mundo subterrâneo espera por você.";
    pub const MENU_CONTROLS: &str = "A/D mover · Espaço pular · Mouse esquerdo minerar/atacar · Direito colocar bloco · I inventário · E interagir · Esc menu";
    pub const TALK: &str = "E para conversar";
    pub const OPEN_CHEST: &str = "E para abrir o baú";
    pub const PAUSED: &str = "Jogo pausado";
    pub const RESUME: &str = "Continuar";
    pub const SAVE: &str = "Salvar jogo";
    pub const SAVE_QUIT: &str = "Salvar e sair";
    pub const DEAD: &str = "Você morreu";
    pub const RESPAWNING: &str = "Renascendo na vila...";
    pub const SAVED: &str = "Jogo salvo.";
    pub const INVENTORY_FULL: &str = "Inventário cheio!";
    pub const NEED_PICKAXE: &str = "Precisa de uma picareta melhor para isso.";
    pub const CRAFTED: &str = "Criado: {item}";
    pub const GOT_ITEM: &str = "Recebeu: {item}";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dados_carregam_e_sao_coerentes() {
        let d = Data::load().expect("data.lua deve carregar");
        assert!(d.items.len() >= 36, "itens: {}", d.items.len());
        assert!(d.recipes.len() >= 20, "receitas: {}", d.recipes.len());
        assert_eq!(d.npcs.len(), 4);
        assert!(d.item("life_crystal").unwrap().max_hp == 20);
        assert_eq!(d.config.max_life, 400);
        assert!(d.item("copper_pickaxe").unwrap().power > 0.9);
        assert!(d.s("game_title") == "MORTALHA");
        let every_recipe_out = d.recipes.iter().all(|r| d.item(&r.out).is_some());
        assert!(every_recipe_out);
        // vidro sai da areia na fornalha; espelho usa vidro + ferro + ouro
        let glass = d.recipes.iter().find(|r| r.out == "glass").expect("receita de vidro");
        assert_eq!(glass.station.as_deref(), Some("furnace"));
        assert_eq!(glass.needs.len(), 1);
        assert_eq!(glass.needs[0].item, "sand");
        let mirror = d.recipes.iter().find(|r| r.out == "magic_mirror").expect("receita de espelho");
        assert_eq!(mirror.station.as_deref(), Some("workbench"));
        for need in ["glass", "iron_ore", "gold_ore"] {
            assert!(mirror.needs.iter().any(|n| n.item == need), "falta {need} no espelho");
        }
        assert_eq!(d.item("magic_mirror").unwrap().kind, "mirror");
        // chefe: itens, acessório e receita da arma especial
        assert_eq!(d.item("corrupted_wood").unwrap().tile.as_deref(), Some("dead_wood"));
        assert_eq!(d.item("ancient_seed").unwrap().kind, "material");
        assert_eq!(d.item("root_core").unwrap().kind, "material");
        assert_eq!(d.item("root_essence").unwrap().kind, "material");
        let heart = d.item("root_heart").expect("acessório do chefe");
        assert_eq!(heart.kind, "accessory");
        assert_eq!(heart.stack_max(), 1);
        let blade = d.item("root_blade").expect("arma especial do chefe");
        assert_eq!(blade.kind, "sword");
        assert_eq!(blade.damage, 35, "Lâmina das Raízes com 35 de dano");
        let blade_rec = d.recipes.iter().find(|r| r.out == "root_blade").expect("receita da Lâmina das Raízes");
        assert_eq!(blade_rec.station.as_deref(), Some("workbench"));
        for need in ["corrupted_wood", "root_essence", "root_core"] {
            assert!(blade_rec.needs.iter().any(|n| n.item == need), "falta {need} na Lâmina das Raízes");
        }
        // todo item "placeable" tem tile mapeável
        for it in &d.items {
            if it.is_placeable() {
                let t = it.tile.as_deref().expect("tile do item");
                assert!(crate::world::tile_by_name(t).is_some(), "tile desconhecido: {t}");
            }
        }
    }
}
