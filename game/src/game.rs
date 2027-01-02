//! Simulação do jogo: jogador, física, mineração/construção, combate,
//! inimigos, NPCs, itens no chão, criação e progressão de vida.

use crate::data::{Data, RecipeDef};
use crate::inventory::{Inventory, Stack};
use crate::world::*;
use serde::{Deserialize, Serialize};

pub const PW: f32 = 12.0;
pub const PH: f32 = 26.0;
pub const SWING_TIME: f32 = 0.28;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub life_crystals: u32,
    #[serde(default)]
    pub enemies_killed: u32,
    #[serde(default)]
    pub chests_looted: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub bosses_killed: u32,
}

/// Quantidade de espaços de equipamento: 0 capacete, 1 peitoral, 2 grevas,
/// 3 e 4 acessórios.
pub const EQUIP_SLOTS: usize = 5;
pub const EQUIP_ACC1: usize = 3;
pub const EQUIP_ACC2: usize = 4;

/// Equipamento vestido pelo jogador. Guarda os ids dos itens (armaduras e
/// acessórios não empilham), por isso é leve de salvar/carregar.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Equipment {
    #[serde(default)]
    pub helmet: Option<String>,
    #[serde(default)]
    pub chest: Option<String>,
    #[serde(default)]
    pub legs: Option<String>,
    #[serde(default)]
    pub accessories: Vec<Option<String>>,
}

impl Equipment {
    pub fn new() -> Self {
        Self::default().normalized()
    }

    pub fn normalized(mut self) -> Self {
        self.accessories.resize(2, None);
        self.accessories.truncate(2);
        self
    }

    pub fn slot(&self, idx: usize) -> Option<&str> {
        match idx {
            0 => self.helmet.as_deref(),
            1 => self.chest.as_deref(),
            2 => self.legs.as_deref(),
            3 => self.accessories.first().and_then(|a| a.as_deref()),
            4 => self.accessories.get(1).and_then(|a| a.as_deref()),
            _ => None,
        }
    }

    pub fn set_slot(&mut self, idx: usize, item: Option<String>) {
        if self.accessories.len() < 2 {
            self.accessories.resize(2, None);
        }
        match idx {
            0 => self.helmet = item,
            1 => self.chest = item,
            2 => self.legs = item,
            3 => self.accessories[0] = item,
            4 => self.accessories[1] = item,
            _ => {}
        }
    }

    pub fn has_accessory(&self, id: &str) -> bool {
        self.accessories.iter().flatten().any(|a| a == id)
    }

    pub fn accessory_slot_of(&self, id: &str) -> Option<usize> {
        self.accessories.iter().position(|a| a.as_deref() == Some(id))
    }

    pub fn remove_accessory(&mut self, id: &str) -> bool {
        if self.accessories.len() < 2 {
            self.accessories.resize(2, None);
        }
        if let Some(i) = self.accessory_slot_of(id) {
            self.accessories[i] = None;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub on_ground: bool,
    pub coyote: f32,
    pub facing: i32,
    pub hp: f32,
    pub max_hp: i32,
    pub invuln: f32,
    pub hurt_flash: f32,
    pub anim: f32,
    pub swing_t: f32,
    pub swing_dir: i32,
    pub swing_id: u32,
    pub in_water: bool,
    pub in_lava: bool,
    pub dead: bool,
    pub respawn_t: f32,
    pub mining: Option<(i32, i32)>,
    pub mine_progress: f32,
    pub fall_peak: f32,
    /// Tempo (s) desde que começou a minerar; anima o braço/picareta.
    pub mine_anim_t: f32,
    /// Armaduras e acessórios equipados (capacete, peitoral, grevas, 2 acessórios).
    pub equipment: Equipment,
}

impl Player {
    pub fn cx(&self) -> f32 {
        self.x + PW * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + PH * 0.5
    }
    pub fn feet(&self) -> f32 {
        self.y + PH
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyKind {
    Slime,
    Zombie,
    Bat,
    Demon,
}

impl EnemyKind {
    pub fn stats(self) -> (f32, f32, i32, i32, bool) {
        // (largura, altura, vida, dano, voa)
        match self {
            EnemyKind::Slime => (14.0, 10.0, 22, 8, false),
            EnemyKind::Zombie => (12.0, 26.0, 34, 12, false),
            EnemyKind::Bat => (14.0, 9.0, 16, 10, true),
            EnemyKind::Demon => (18.0, 18.0, 46, 16, true),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            EnemyKind::Slime => "Slime",
            EnemyKind::Zombie => "Zumbi",
            EnemyKind::Bat => "Morcego",
            EnemyKind::Demon => "Demônio",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub on_ground: bool,
    pub hurt_t: f32,
    pub anim: f32,
    pub ai_t: f32,
    pub facing: i32,
    pub hit_swing: u32,
}

impl Enemy {
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Chefe: O Arauto das Raízes
// ─────────────────────────────────────────────────────────────────────────

pub const BOSS_NAME: &str = "O Arauto das Raízes";
pub const BOSS_W: f32 = 40.0;
pub const BOSS_H: f32 = 42.0;
pub const BOSS_MAX_HP: i32 = 780;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossState {
    /// Surgindo do chão depois de invocado no altar.
    Intro,
    Idle,
    ChargeWindup,
    Charge,
    Roots,
    Seeds,
    /// Bateu numa parede durante a investida e ficou um instante exposto.
    Stunned,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub facing: i32,
    pub on_ground: bool,
    pub state: BossState,
    pub state_t: f32,
    pub attack_cd: f32,
    pub next_attack: u32,
    pub anim: f32,
    pub hurt_t: f32,
    pub rage: bool,
    pub hit_cd: f32,
    pub intro_t: f32,
    pub hit_swing: u32,
}

impl Boss {
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossProjKind {
    Root,
    Seed,
}

/// Projétil do chefe: raiz que sai do chão (com aviso antes) ou semente.
#[derive(Clone, Debug)]
pub struct BossProj {
    pub kind: BossProjKind,
    /// Root: x central, y = chão (base). Seed: centro.
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub w: f32,
    pub h: f32,
    pub delay: f32,
    pub life: f32,
    pub max_life: f32,
    pub dmg: i32,
    pub hit_player: bool,
    pub anim: f32,
}

#[derive(Clone, Debug)]
pub struct Npc {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub w: f32,
    pub h: f32,
    pub on_ground: bool,
    pub facing: i32,
    pub anim: f32,
    pub home_x: f32,
    pub target_x: f32,
    pub idle_t: f32,
    pub jumping: bool,
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub w: f32,
    pub h: f32,
    pub item: String,
    pub count: u32,
    pub age: f32,
    pub on_ground: bool,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [f32; 3],
    pub gravity: f32,
}

#[derive(Clone, Debug)]
pub struct FloatText {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub life: f32,
    pub text: String,
    pub color: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub text: String,
    pub ttl: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Controls {
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub down: bool,
    /// Posição do mouse no mundo, em pixels.
    pub mouse_world: Option<(f32, f32)>,
    pub primary: bool,
    pub secondary: bool,
    pub primary_pressed: bool,
    pub secondary_pressed: bool,
}

pub struct Game {
    pub data: Data,
    pub world: World,
    pub player: Player,
    pub inv: Inventory,
    pub selected: usize,
    pub enemies: Vec<Enemy>,
    pub npcs: Vec<Npc>,
    pub drops: Vec<Drop>,
    pub particles: Vec<Particle>,
    pub texts: Vec<FloatText>,
    pub toasts: Vec<Notice>,
    pub stats: Stats,
    pub rng: Rng,
    pub spawn_timer: f32,
    pub npc_check_t: f32,
    pub time_alive: f32,
    pub last_pick_toast: f32,
    /// Baú que o jogador pediu para abrir com E (consumido pela interface).
    pub pending_chest: Option<(i32, i32)>,
    /// Chefe ativo (O Arauto das Raízes), se invocado.
    pub boss: Option<Boss>,
    pub boss_projs: Vec<BossProj>,
}

pub struct MoveResult {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub on_ground: bool,
    pub hit_x: bool,
}

/// Colisão AABB do corpo (x, y, w, h) contra os tiles sólidos.
pub fn collides(world: &World, x: f32, y: f32, w: f32, h: f32) -> bool {
    let x0 = (x / TILE).floor() as i32;
    let x1 = ((x + w - 0.001) / TILE).floor() as i32;
    let y0 = (y / TILE).floor() as i32;
    let y1 = ((y + h - 0.001) / TILE).floor() as i32;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            if world.solid_i(tx, ty) {
                return true;
            }
        }
    }
    false
}

/// Move um corpo com colisão por eixo (X e depois Y).
pub fn move_body(
    world: &World,
    mut x: f32,
    mut y: f32,
    w: f32,
    h: f32,
    mut vx: f32,
    mut vy: f32,
    dt: f32,
) -> MoveResult {
    let mut hit_x = false;
    let mut on_ground = false;
    // móveis (bancada, fornalha, bigorna, baú) são atravessáveis na horizontal
    // e só bloqueiam quando o corpo cai em cima deles (estilo plataforma do Terraria).
    let blocks_x = |tx: i32, ty: i32| -> bool { world.solid_i(tx, ty) && !tile_def(world.tile_i(tx, ty)).platform };

    // eixo X
    x += vx * dt;
    if vx != 0.0 {
        let y0 = (y / TILE).floor() as i32;
        let y1 = ((y + h - 0.001) / TILE).floor() as i32;
        if vx > 0.0 {
            let tx = ((x + w) / TILE).floor() as i32;
            if (y0..=y1).any(|ty| blocks_x(tx, ty)) {
                x = tx as f32 * TILE - w - 0.001;
                vx = 0.0;
                hit_x = true;
            }
        } else {
            let tx = (x / TILE).floor() as i32;
            if (y0..=y1).any(|ty| blocks_x(tx, ty)) {
                x = (tx + 1) as f32 * TILE + 0.001;
                vx = 0.0;
                hit_x = true;
            }
        }
    }

    // eixo Y
    let old_bottom = y + h;
    y += vy * dt;
    let x0 = (x / TILE).floor() as i32;
    let x1 = ((x + w - 0.001) / TILE).floor() as i32;
    if vy > 0.0 {
        let ty = ((y + h) / TILE).floor() as i32;
        let blocks_fall = |tx: i32| -> bool {
            if !world.solid_i(tx, ty) {
                return false;
            }
            if tile_def(world.tile_i(tx, ty)).platform && old_bottom > ty as f32 * TILE + 0.05 {
                // o corpo já estava dentro/abaixo do móvel: atravessa
                return false;
            }
            true
        };
        if (x0..=x1).any(blocks_fall) {
            y = ty as f32 * TILE - h - 0.001;
            vy = 0.0;
            on_ground = true;
        }
    } else if vy < 0.0 {
        let ty = (y / TILE).floor() as i32;
        if (x0..=x1).any(|tx| world.solid_i(tx, ty)) {
            y = (ty + 1) as f32 * TILE + 0.001;
            vy = 0.0;
        }
    } else {
        // parado: checa se está apoiado
        let ty = ((y + h + 0.5) / TILE).floor() as i32;
        if (x0..=x1).any(|tx| world.solid_i(tx, ty)) {
            on_ground = true;
        }
    }

    // chão logo abaixo (para o caso de vy == 0 depois de cair)
    if !on_ground {
        let ty = ((y + h + 0.5) / TILE).floor() as i32;
        if (x0..=x1).any(|tx| world.solid_i(tx, ty)) && ((y + h + 0.5) / TILE).floor() as f32 * TILE - h - y < 1.0 {
            on_ground = true;
        }
    }

    MoveResult {
        x,
        y,
        vx,
        vy,
        on_ground,
        hit_x,
    }
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let data = Data::load().expect("data.lua embutido deve carregar");
        let world = World::generate(seed);
        let cfg = &data.config;
        let player = Player {
            x: world.spawn_x - PW * 0.5,
            y: world.spawn_y - PH,
            vx: 0.0,
            vy: 0.0,
            on_ground: true,
            coyote: 0.0,
            facing: 1,
            hp: cfg.base_life as f32,
            max_hp: cfg.base_life,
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
            equipment: Equipment::new(),
        };
        let mut game = Game {
            data,
            world,
            player,
            inv: Inventory::starter(),
            selected: 0,
            enemies: Vec::new(),
            npcs: Vec::new(),
            drops: Vec::new(),
            particles: Vec::new(),
            texts: Vec::new(),
            toasts: Vec::new(),
            stats: Stats::default(),
            rng: Rng::new(seed ^ 0x5EED_1234),
            spawn_timer: 3.0,
            npc_check_t: 0.5,
            time_alive: 0.0,
            last_pick_toast: -10.0,
            pending_chest: None,
            boss: None,
            boss_projs: Vec::new(),
        };
        // Guia já mora na vila
        let guide_x = game.find_village_spot(-3.0);
        let gtx = ((guide_x / TILE).floor() as i32).clamp(0, game.world.w as i32 - 1);
        let gsy = game.world.surface_at[gtx as usize] as i32;
        let guide_y = ground_top_y(&game.world, gtx, gsy).unwrap_or(game.world.spawn_y - 26.0);
        game.npcs.push(Npc {
            id: "guide".into(),
            x: guide_x,
            y: guide_y,
            vx: 0.0,
            vy: 0.0,
            w: 12.0,
            h: 26.0,
            on_ground: true,
            facing: 1,
            anim: 0.0,
            home_x: guide_x,
            target_x: guide_x,
            idle_t: 1.0,
            jumping: false,
        });
        game.toast(game.data.s("tip_controls").to_string());
        game
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.toasts.iter().any(|t| t.text == text) {
            return;
        }
        self.toasts.push(Notice { text, ttl: 4.0 });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn selected_stack(&self) -> Option<&Stack> {
        self.inv.slots.get(self.selected).and_then(|s| s.as_ref())
    }

    pub fn selected_def(&self) -> Option<&crate::data::ItemDef> {
        self.selected_stack().and_then(|s| self.data.item(&s.item))
    }

    /// Estações de criação disponíveis num raio de 6 blocos do jogador.
    pub fn stations(&self) -> Vec<&'static str> {
        let cx = (self.player.cx() / TILE).floor() as i32;
        let cy = (self.player.cy() / TILE).floor() as i32;
        let mut out = Vec::new();
        for dy in -6..=6 {
            for dx in -6..=6 {
                let t = self.world.tile_i(cx + dx, cy + dy);
                let name = match t {
                    WORKBENCH => "workbench",
                    FURNACE => "furnace",
                    ANVIL => "anvil",
                    _ => continue,
                };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Alcance (em blocos) para minerar/colocar, considerando acessórios.
    pub fn reach_tiles(&self) -> f32 {
        let base = self.data.config.reach;
        if self.player.equipment.has_accessory("root_heart") {
            base + 1.0
        } else {
            base
        }
    }

    /// Defesa total das armaduras equipadas (cada ponto reduz 1 de dano recebido,
    /// com mínimo de 1 de dano).
    pub fn armor_defense(&self) -> i32 {
        let mut total = 0;
        for i in 0..3 {
            if let Some(id) = self.player.equipment.slot(i) {
                if let Some(def) = self.data.item(id) {
                    total += def.defense.max(0);
                }
            }
        }
        total
    }

    /// O item combina com o espaço de equipamento `slot_idx`?
    pub fn equip_fits(&self, item: &str, slot_idx: usize) -> bool {
        let Some(def) = self.data.item(item) else { return false };
        match slot_idx {
            0 => def.kind == "armor" && def.slot.as_deref() == Some("helmet"),
            1 => def.kind == "armor" && def.slot.as_deref() == Some("chest"),
            2 => def.kind == "armor" && def.slot.as_deref() == Some("legs"),
            3 | 4 => def.kind == "accessory",
            _ => false,
        }
    }

    pub fn is_equippable(&self, item: &str) -> bool {
        (0..EQUIP_SLOTS).any(|i| self.equip_fits(item, i))
    }

    /// Primeiro espaço vazio compatível com o item (usado no Shift+clique).
    pub fn find_free_equip_slot(&self, item: &str) -> Option<usize> {
        (0..EQUIP_SLOTS).find(|&i| self.equip_fits(item, i) && self.player.equipment.slot(i).is_none())
    }

    /// Receita liberada? Receitas com `unlock = "boss_kill"` só aparecem depois
    /// de derrotar O Arauto das Raízes pela primeira vez.
    pub fn recipe_unlocked(&self, recipe: &RecipeDef) -> bool {
        match recipe.unlock.as_deref() {
            None => true,
            Some("boss_kill") => self.stats.bosses_killed >= 1,
            Some(_) => false,
        }
    }

    /// Texto explicando por que a receita está bloqueada (None = liberada).
    pub fn recipe_lock_text(&self, recipe: &RecipeDef) -> Option<String> {
        if self.recipe_unlocked(recipe) {
            return None;
        }
        match recipe.unlock.as_deref() {
            Some("boss_kill") => Some(self.data.s("craft_locked_boss").to_string()),
            _ => Some("Receita bloqueada".into()),
        }
    }

    /// Alcance em pixels (mesma fórmula usada por mineração, construção e realce).
    pub fn reach_px(&self) -> f32 {
        self.reach_tiles() * TILE + 10.0
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Atualização principal
    // ─────────────────────────────────────────────────────────────────────────

    pub fn update(&mut self, dt: f32, c: &Controls) {
        let dt = dt.clamp(0.0, 0.05);
        self.time_alive += dt;
        // avisos e textos flutuantes
        for t in &mut self.toasts {
            t.ttl -= dt;
        }
        self.toasts.retain(|t| t.ttl > 0.0);
        for t in &mut self.texts {
            t.life -= dt;
            t.y += t.vy * dt;
        }
        self.texts.retain(|t| t.life > 0.0);
        self.last_pick_toast -= dt;

        // relógio do mundo
        let (day_len, night_len) = (self.data.config.day_length, self.data.config.night_length);
        let prev_day = self.world.day;
        let was_night = self.world.time >= day_len;
        self.world.advance_time(dt, day_len, night_len);
        if self.world.day != prev_day {
            self.toast(format!("Dia {}", self.world.day));
        }
        let _ = was_night;

        if self.player.dead {
            self.player.respawn_t -= dt;
            self.update_particles(dt);
            self.update_drops(dt);
            if self.player.respawn_t <= 0.0 {
                self.respawn();
            }
            let ptx = (self.player.cx() / TILE).floor() as i32;
            let pty = (self.player.cy() / TILE).floor() as i32;
            self.world.update_liquids(dt, ptx, pty);
            self.world.ensure_light();
            return;
        }

        self.update_player(dt, c);
        let ptx = (self.player.cx() / TILE).floor() as i32;
        let pty = (self.player.cy() / TILE).floor() as i32;
        self.world.update_liquids(dt, ptx, pty);
        self.update_boss(dt);
        self.update_boss_projs(dt);
        self.update_enemies(dt);
        self.update_npcs(dt);
        self.update_drops(dt);
        self.update_particles(dt);
        self.try_spawn_enemies(dt);
        self.check_npc_arrivals(dt);
        // recalcula a iluminação quando tochas/blocos mudam (antes só era
        // recalculada ao carregar o mundo, por isso a tocha só brilhava ao sair e voltar)
        self.world.ensure_light();
    }

    /// Volta o jogador ao ponto de spawn do mundo (usado pelo Espelho Mágico e
    /// pelo renascimento).
    pub fn teleport_to_spawn(&mut self) {
        let (sx, sy) = (self.world.spawn_x, self.world.spawn_y);
        let (ox, oy) = (self.player.cx(), self.player.cy());
        let p = &mut self.player;
        p.x = sx - PW * 0.5;
        p.y = sy - PH - 2.0;
        p.vx = 0.0;
        p.vy = 0.0;
        p.fall_peak = 0.0;
        p.on_ground = false;
        p.mining = None;
        p.mine_progress = 0.0;
        p.swing_t = 0.0;
        p.invuln = p.invuln.max(1.0);
        self.burst(ox, oy, 18, [0.62, 0.90, 1.0], 90.0);
        self.burst(sx, sy - PH * 0.5, 22, [0.85, 0.97, 1.0], 100.0);
        self.float_text(sx, sy - PH - 8.0, "Spawn!".into(), [0.70, 0.95, 1.0]);
        self.toast("Espelho Mágico: de volta ao spawn!");
    }

    fn respawn(&mut self) {
        self.dismiss_boss(Some("O Arauto das Raízes voltou para as profundezas..."));
        let p = &mut self.player;
        p.dead = false;
        p.hp = p.max_hp as f32;
        p.x = self.world.spawn_x - PW * 0.5;
        p.y = self.world.spawn_y - PH - 2.0;
        p.vx = 0.0;
        p.vy = 0.0;
        p.invuln = 2.0;
        p.fall_peak = 0.0;
        p.mining = None;
        p.mine_progress = 0.0;
        // afasta inimigos muito perto do spawn
        for e in &mut self.enemies {
            let d = ((e.cx() - self.world.spawn_x).abs()).max((e.cy() - self.world.spawn_y).abs());
            if d < 320.0 {
                e.hp = 0;
            }
        }
        self.enemies.retain(|e| e.hp > 0);
    }

    fn update_player(&mut self, dt: f32, c: &Controls) {
        let cfg = self.data.config.clone();
        let mut fall_hit: Option<(i32, f32)> = None;
        let p = &mut self.player;
        p.invuln = (p.invuln - dt).max(0.0);
        p.hurt_flash = (p.hurt_flash - dt).max(0.0);
        if p.swing_t > 0.0 {
            p.swing_t = (p.swing_t - dt).max(0.0);
        }
        p.coyote = (p.coyote - dt).max(0.0);

        // detecta água/lava no centro do corpo
        let tcx = (p.cx() / TILE).floor() as i32;
        let tcy = (p.cy() / TILE).floor() as i32;
        let liq = tile_def(self.world.tile_i(tcx, tcy)).liquid;
        // água rasa (pouca quantidade) não conta como nadar; lava continua tile
        p.in_water = self.world.is_deep_water_at(tcx, tcy);
        p.in_lava = liq == 2;

        // movimento horizontal
        let mut dir = 0.0f32;
        if c.left {
            dir -= 1.0;
        }
        if c.right {
            dir += 1.0;
        }
        let accel_bonus = if p.equipment.has_accessory("root_heart") { 1.12 } else { 1.0 };
        let speed = cfg.walk_speed * accel_bonus * if p.in_water { 0.62 } else { 1.0 };
        let target = dir * speed;
        let accel = if p.on_ground { 1500.0 } else { 900.0 };
        if (target - p.vx).abs() < accel * dt {
            p.vx = target;
        } else {
            p.vx += (target - p.vx).signum() * accel * dt;
        }
        if dir != 0.0 {
            p.facing = dir as i32;
        }
        if dir != 0.0 && p.on_ground {
            p.anim += dt;
        }

        // pulo / nadar
        if c.jump {
            if p.on_ground || p.coyote > 0.0 {
                p.vy = -cfg.jump_speed;
                p.on_ground = false;
                p.coyote = 0.0;
            } else if p.in_water {
                p.vy = -95.0;
            }
        }

        // gravidade
        let grav = if p.in_water { cfg.gravity * 0.35 } else { cfg.gravity };
        p.vy += grav * dt;
        let max_fall = if p.in_water { 110.0 } else { 720.0 };
        if p.vy > max_fall {
            p.vy = max_fall;
        }
        if p.in_water {
            p.vy *= 1.0 - (1.5 * dt).min(0.5);
            p.fall_peak = 0.0;
        }

        let was_on_ground = p.on_ground;
        let pre_vy = p.vy;
        let res = move_body(&self.world, p.x, p.y, PW, PH, p.vx, p.vy, dt);
        let mut nx = res.x;
        let mut ny = res.y;
        p.on_ground = res.on_ground;
        p.vx = res.vx;
        p.vy = res.vy;

        // degrau automático de 1 bloco
        if res.hit_x && was_on_ground && dir != 0.0 {
            let step_x = nx + dir * 0.6;
            let step_y = ny - TILE - 0.01;
            if !collides(&self.world, step_x, step_y, PW, PH) && !collides(&self.world, nx, step_y, PW, PH) {
                nx = step_x;
                ny = step_y;
                p.vx = target;
                p.on_ground = true;
            }
        }
        p.x = nx;
        p.y = ny;
        p.x = p.x.clamp(0.0, (self.world.w as f32) * TILE - PW);
        p.y = p.y.min((self.world.h as f32) * TILE - PH);
        if p.on_ground {
            p.coyote = 0.09;
        }

        // dano de queda
        if !p.on_ground {
            if p.vy > p.fall_peak {
                p.fall_peak = p.vy;
            }
        } else if !was_on_ground || pre_vy > 0.0 {
            if p.fall_peak > 640.0 && !p.in_water {
                let dmg = ((p.fall_peak - 640.0) / 11.0).round() as i32;
                if dmg > 0 {
                    fall_hit = Some((dmg, p.cx()));
                }
            }
            p.fall_peak = 0.0;
        }
        let in_lava = p.in_lava;
        if let Some((dmg, px)) = fall_hit {
            self.hurt(dmg, px);
        }

        // lava
        if in_lava && self.player.invuln <= 0.0 {
            self.hurt(24, self.player.cx());
            self.player.vy = -150.0;
        }

        // morte
        if self.player.hp <= 0.0 && !self.player.dead {
            self.player.dead = true;
            self.player.respawn_t = 2.8;
            self.player.hp = 0.0;
            self.player.mining = None;
            self.player.mine_progress = 0.0;
            self.player.swing_t = 0.0;
            self.stats.deaths += 1;
            let (x, y) = (self.player.cx(), self.player.cy());
            self.burst(x, y, 14, [0.8, 0.15, 0.2], 90.0);
            return;
        }
        if self.player.dead {
            return;
        }

        // ações com o mouse
        self.update_tools(dt, c);
    }

    fn update_tools(&mut self, dt: f32, c: &Controls) {
        // direção para o mouse
        if let Some((mx, _my)) = c.mouse_world {
            let dx = mx - self.player.cx();
            if dx.abs() > 6.0 && self.player.swing_t <= 0.0 {
                self.player.facing = if dx > 0.0 { 1 } else { -1 };
            }
        }

        let stack = self.selected_stack().cloned();
        let Some(stack) = stack else {
            self.player.mining = None;
            self.player.mine_progress = 0.0;
            return;
        };
        let Some(def) = self.data.item(&stack.item).cloned() else {
            return;
        };

        // Só a picareta mantém o progresso de mineração entre quadros; qualquer
        // outro item (ou soltar o botão) cancela a mineração em andamento.
        if def.kind != "pickaxe" {
            self.player.mining = None;
            self.player.mine_progress = 0.0;
        }

        match def.kind.as_str() {
            "pickaxe" => {
                // Importante: NÃO zerar mining/mine_progress aqui antes de tentar
                // minerar — o try_mine zera o progresso sempre que o tile alvo muda,
                // então zerar a cada quadro impedia o bloco de quebrar.
                if c.primary {
                    if let Some((mx, my)) = c.mouse_world {
                        self.try_mine(dt, mx, my, def.power);
                    } else {
                        self.player.mining = None;
                        self.player.mine_progress = 0.0;
                    }
                } else {
                    self.player.mining = None;
                    self.player.mine_progress = 0.0;
                }
                if self.player.mining.is_some() {
                    self.player.mine_anim_t += dt;
                } else {
                    self.player.mine_anim_t = 0.0;
                }
            }
            "sword" => {
                if c.primary && self.player.swing_t <= 0.0 {
                    self.player.swing_t = SWING_TIME;
                    self.player.swing_id = self.player.swing_id.wrapping_add(1);
                    if let Some((mx, _)) = c.mouse_world {
                        let dx = mx - self.player.cx();
                        if dx.abs() > 2.0 {
                            self.player.swing_dir = if dx > 0.0 { 1 } else { -1 };
                            self.player.facing = self.player.swing_dir;
                        }
                    }
                    self.player.swing_t = SWING_TIME;
                }
                if self.player.swing_t > 0.0 {
                    self.resolve_swing(def.damage);
                }
            }
            "heal" => {
                if c.primary_pressed && self.player.hp < self.player.max_hp as f32 {
                    let heal = def.heal.min((self.player.max_hp as f32 - self.player.hp).ceil() as i32).max(0);
                    if heal > 0 {
                        self.player.hp = (self.player.hp + heal as f32).min(self.player.max_hp as f32);
                        self.inv.remove(&stack.item, 1);
                        self.float_text(self.player.cx(), self.player.y - 6.0, format!("+{heal}"), [0.45, 0.95, 0.5]);
                    }
                }
            }
            "mirror" => {
                if c.primary_pressed {
                    self.teleport_to_spawn();
                }
            }
            "life" => {
                if c.primary_pressed {
                    let gain = def.max_hp.max(self.data.config.life_per_crystal);
                    if self.player.max_hp + gain <= self.data.config.max_life {
                        self.player.max_hp += gain;
                        self.player.hp = (self.player.hp + (def.heal.max(gain)) as f32).min(self.player.max_hp as f32);
                        self.inv.remove(&stack.item, 1);
                        self.stats.life_crystals += 1;
                        let msg = format!("Vida máxima: {}", self.player.max_hp);
                        self.toast(msg.clone());
                        self.float_text(self.player.cx(), self.player.y - 8.0, format!("+{gain} vida"), [1.0, 0.55, 0.75]);
                    } else {
                        self.toast("Vida máxima já está no limite.");
                    }
                }
            }
            "accessory" => {
                // atalho: usar o acessório com o botão esquerdo equipa no primeiro
                // espaço livre (ou desequipa, devolvendo ao inventário, se já estiver)
                if c.primary_pressed {
                    if self.player.equipment.has_accessory(&def.id) {
                        if self.inv.add(&self.data, &def.id, 1) == 0 {
                            self.player.equipment.remove_accessory(&def.id);
                            self.toast(format!("{} desequipado.", def.name));
                            self.float_text(self.player.cx(), self.player.y - 6.0, "desequipado".into(), [0.8, 0.8, 0.85]);
                        } else {
                            self.toast("Inventário cheio!");
                        }
                    } else if let Some(slot) = (EQUIP_ACC1..=EQUIP_ACC2).find(|&i| self.player.equipment.slot(i).is_none()) {
                        if self.inv.remove(&def.id, 1) {
                            self.player.equipment.set_slot(slot, Some(def.id.clone()));
                            self.equip_feedback(&def.id);
                        }
                    } else {
                        self.toast("Os dois espaços de acessório estão ocupados.");
                    }
                }
            }
            "block" | "torch" | "station" => {
                if c.secondary_pressed {
                    if let Some((mx, my)) = c.mouse_world {
                        self.try_place(mx, my, &def);
                    }
                }
            }
            _ => {}
        }
    }

    /// Aviso/partículas ao equipar algo (usado pelo atalho e pelo inventário).
    pub fn equip_feedback(&mut self, item_id: &str) {
        let Some(def) = self.data.item(item_id).cloned() else { return };
        let msg = if def.kind == "accessory" {
            if item_id == "root_heart" {
                format!("{} equipado: alcance +1 bloco e velocidade +12%!", def.name)
            } else {
                format!("{} equipado!", def.name)
            }
        } else {
            format!("{} equipado. Defesa total: {}.", def.name, self.armor_defense())
        };
        self.toast(msg);
        self.burst(self.player.cx(), self.player.cy(), 12, [0.95, 0.75, 0.35], 60.0);
        self.float_text(self.player.cx(), self.player.y - 6.0, format!("{} equipado", def.name), [1.0, 0.85, 0.45]);
    }

    fn try_mine(&mut self, dt: f32, mx: f32, my: f32, power: f32) {
        let tx = (mx / TILE).floor() as i32;
        let ty = (my / TILE).floor() as i32;
        let reach = self.reach_px();
        let dist = (((tx as f32 + 0.5) * TILE - self.player.cx()).powi(2) + ((ty as f32 + 0.5) * TILE - self.player.cy()).powi(2)).sqrt();
        if dist > reach {
            self.player.mining = None;
            self.player.mine_progress = 0.0;
            return;
        }
        let tile = self.world.tile_i(tx, ty);
        let def = tile_def(tile);
        if tile == AIR || !def.mineable {
            self.player.mining = None;
            self.player.mine_progress = 0.0;
            return;
        }
        if def.min_power > power {
            if self.last_pick_toast <= 0.0 {
                self.last_pick_toast = 2.0;
                self.toast("Precisa de uma picareta melhor para isso.");
            }
            self.player.mining = None;
            self.player.mine_progress = 0.0;
            return;
        }
        if self.player.mining != Some((tx, ty)) {
            self.player.mining = Some((tx, ty));
            self.player.mine_progress = 0.0;
        }
        self.player.mine_progress += dt * power / def.hardness.max(0.01);
        // partículas de lasca
        if self.rng.chance(0.35) {
            let col = crate::sprites::tile_particle_color(tile);
            let (px, py) = ((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);
            self.particles.push(Particle {
                x: px + self.rng.f32() * 8.0 - 4.0,
                y: py + self.rng.f32() * 8.0 - 4.0,
                vx: self.rng.f32() * 50.0 - 25.0,
                vy: -self.rng.f32() * 50.0,
                life: 0.35,
                max_life: 0.35,
                size: 2.0,
                color: col,
                gravity: 300.0,
            });
        }
        if self.player.mine_progress >= 1.0 {
            self.player.mine_progress = 0.0;
            self.player.mining = None;
            self.break_tile(tx, ty);
        }
    }

    /// Quebra um tile: derruba item (ou saque de baú) e atualiza o mundo.
    pub fn break_tile(&mut self, tx: i32, ty: i32) {
        if tx < 1 || ty < 1 || tx as usize >= self.world.w - 1 || ty as usize >= self.world.h - 1 {
            return;
        }
        let tile = self.world.tile_i(tx, ty);
        let def = tile_def(tile);
        if tile == AIR || !def.mineable {
            return;
        }
        let (cx, cy) = ((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);

        if tile == CHEST {
            if let Some(chest) = self.world.chests.remove(&(tx, ty)) {
                self.stats.chests_looted += 1;
                for st in chest.items {
                    self.give_or_drop(&st.item, st.count, cx, cy, true);
                }
            }
            // o próprio baú volta para o inventário (dá para guardar e recolocar)
            self.give_or_drop("chest", 1, cx, cy, false);
        } else if !def.drop.is_empty() {
            self.give_or_drop(def.drop, 1, cx, cy, false);
        }

        self.world.set(tx as usize, ty as usize, AIR);
        let col = crate::sprites::tile_particle_color(tile);
        self.burst(cx, cy, 6, col, 70.0);

        // tronco de árvore: derruba a árvore inteira (troncos acima + copa de folhas)
        if tile == TRUNK {
            let mut top = ty;
            let mut yy = ty - 1;
            // atravessa pequenos vãos de ar/folhas para não deixar pedaços
            // da árvore flutuando em mundos antigos com tronco "quebrado"
            while yy >= 1 && ty - yy <= 24 {
                let t = self.world.tile_i(tx, yy);
                if t == TRUNK {
                    self.world.set(tx as usize, yy as usize, AIR);
                    let (px, py) = ((tx as f32 + 0.5) * TILE, (yy as f32 + 0.5) * TILE);
                    self.give_or_drop("wood", 1, px, py, false);
                    self.burst(px, py, 3, crate::sprites::tile_particle_color(TRUNK), 50.0);
                    top = yy;
                    yy -= 1;
                } else if t == AIR || t == LEAVES {
                    yy -= 1;
                } else {
                    break;
                }
            }
            let r = 6i32;
            for ly in (top - r).max(1)..=(top + 2).min(self.world.h as i32 - 2) {
                for lx in (tx - r).max(1)..=(tx + r).min(self.world.w as i32 - 2) {
                    if self.world.tile_i(lx, ly) == LEAVES {
                        self.world.set(lx as usize, ly as usize, AIR);
                        if self.rng.chance(0.22) {
                            let (px, py) = ((lx as f32 + 0.5) * TILE, (ly as f32 + 0.5) * TILE);
                            self.burst(px, py, 1, crate::sprites::tile_particle_color(LEAVES), 35.0);
                        }
                    }
                }
            }
        }
    }

    fn give_or_drop(&mut self, item: &str, count: u32, x: f32, y: f32, _from_chest: bool) {
        let left = self.inv.add(&self.data, item, count);
        if left > 0 {
            self.spawn_drop(item, left, x, y);
        }
    }

    pub fn spawn_drop(&mut self, item: &str, count: u32, x: f32, y: f32) {
        self.drops.push(Drop {
            x: x - 5.0,
            y: y - 5.0,
            vx: self.rng.f32() * 60.0 - 30.0,
            vy: -90.0 - self.rng.f32() * 40.0,
            w: 10.0,
            h: 10.0,
            item: item.to_string(),
            count,
            age: 0.0,
            on_ground: false,
        });
    }

    fn try_place(&mut self, mx: f32, my: f32, def: &crate::data::ItemDef) {
        let tx = (mx / TILE).floor() as i32;
        let ty = (my / TILE).floor() as i32;
        let reach = self.reach_px();
        let dist = (((tx as f32 + 0.5) * TILE - self.player.cx()).powi(2) + ((ty as f32 + 0.5) * TILE - self.player.cy()).powi(2)).sqrt();
        if dist > reach {
            return;
        }
        if tx < 1 || ty < 1 || tx as usize >= self.world.w - 1 || ty as usize >= self.world.h - 1 {
            return;
        }
        if self.world.tile_i(tx, ty) != AIR {
            return;
        }
        let Some(tile_name) = def.tile.as_deref() else { return };
        let Some(tile_id) = tile_by_name(tile_name) else { return };
        // precisa de um bloco/estação/tocha ao lado (apoio)
        let adj = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .iter()
            .any(|(dx, dy)| self.world.tile_i(tx + dx, ty + dy) != AIR);
        if !adj {
            return;
        }
        let tdef = tile_def(tile_id);
        if tdef.solid && !tdef.platform {
            // não pode colocar em cima do jogador nem de NPCs
            let rx = tx as f32 * TILE;
            let ry = ty as f32 * TILE;
            let overlaps = |x: f32, y: f32, w: f32, h: f32| -> bool {
                x < rx + TILE && x + w > rx && y < ry + TILE && y + h > ry
            };
            if overlaps(self.player.x, self.player.y, PW, PH) {
                return;
            }
            if self.npcs.iter().any(|n| overlaps(n.x, n.y, n.w, n.h)) {
                return;
            }
            if self.enemies.iter().any(|e| overlaps(e.x, e.y, e.w, e.h)) {
                return;
            }
        }
        if self.inv.remove(&def.id, 1) {
            self.world.set(tx as usize, ty as usize, tile_id);
            if tile_id == CHEST {
                // baú colocado pelo jogador começa vazio
                self.world.chests.insert((tx, ty), Chest { items: Vec::new() });
            }
            let col = crate::sprites::tile_particle_color(tile_id);
            let (cx, cy) = ((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);
            self.burst(cx, cy, 4, col, 40.0);
        }
    }

    fn resolve_swing(&mut self, damage: i32) {
        let p = &self.player;
        let hit_cx = p.cx() + p.swing_dir as f32 * 20.0;
        let hit_cy = p.cy() - 2.0;
        let reach = 30.0f32;
        let swing_id = p.swing_id;
        let mut events: Vec<(usize, bool)> = Vec::new();
        // golpe no chefe (mesma área do golpe; ele é grande)
        let mut boss_hit: Option<(f32, f32, bool)> = None;
        if let Some(b) = self.boss.as_mut() {
            if b.hp > 0 && b.hit_swing != swing_id && b.state != BossState::Intro {
                let dx = b.cx() - hit_cx;
                let dy = b.cy() - hit_cy;
                let r = reach + b.w.max(b.h) * 0.35;
                if dx * dx + dy * dy <= r * r {
                    b.hp -= damage;
                    b.hurt_t = 0.35;
                    b.hit_swing = swing_id;
                    if b.state != BossState::Charge {
                        b.vx += p.swing_dir as f32 * 40.0;
                    }
                    boss_hit = Some((b.cx(), b.cy(), b.hp <= 0));
                }
            }
        }
        for (i, e) in self.enemies.iter_mut().enumerate() {
            if e.hit_swing == swing_id || e.hp <= 0 {
                continue;
            }
            let dx = e.cx() - hit_cx;
            let dy = e.cy() - hit_cy;
            let r = reach + e.w.max(e.h) * 0.35;
            if dx * dx + dy * dy <= r * r {
                e.hp -= damage;
                e.hurt_t = 0.35;
                e.hit_swing = swing_id;
                e.vx = p.swing_dir as f32 * 190.0;
                if !e.kind.stats().4 {
                    e.vy = -140.0;
                }
                events.push((i, e.hp <= 0));
            }
        }
        if let Some((bx, by, killed)) = boss_hit {
            self.float_text(bx, by - 14.0, format!("{damage}"), [1.0, 0.9, 0.5]);
            if killed {
                self.on_boss_killed();
            }
        }
        if events.is_empty() {
            return;
        }
        // aplica knockback no jogador? não. Processa mortes.
        let mut dead: Vec<usize> = Vec::new();
        for (i, killed) in events {
            let (ex, ey, name, kind) = {
                let e = &self.enemies[i];
                (e.cx(), e.cy(), e.kind.name().to_string(), e.kind)
            };
            self.float_text(ex, ey - 8.0, format!("{damage}"), [1.0, 0.9, 0.5]);
            if killed {
                dead.push(i);
                let _ = name;
                self.on_enemy_killed(kind, ex, ey);
            }
        }
        dead.sort_unstable();
        dead.dedup();
        for i in dead.into_iter().rev() {
            self.enemies.remove(i);
        }
    }

    fn on_enemy_killed(&mut self, kind: EnemyKind, x: f32, y: f32) {
        self.stats.enemies_killed += 1;
        self.burst(x, y, 10, [0.7, 0.75, 0.85], 80.0);
        let mut drops: Vec<(&str, u32)> = Vec::new();
        match kind {
            EnemyKind::Slime => {
                drops.push(("gel", self.rng.range(1, 3) as u32));
                if self.rng.chance(0.35) {
                    drops.push(("copper_coin", self.rng.range(1, 4) as u32));
                }
            }
            EnemyKind::Zombie => {
                drops.push(("copper_coin", self.rng.range(1, 5) as u32));
                if self.rng.chance(0.18) {
                    drops.push(("silver_coin", 1));
                }
            }
            EnemyKind::Bat => {
                if self.rng.chance(0.35) {
                    drops.push(("copper_coin", self.rng.range(1, 3) as u32));
                }
                if self.rng.chance(0.10) {
                    drops.push(("mushroom", 1));
                }
            }
            EnemyKind::Demon => {
                if self.rng.chance(0.55) {
                    drops.push(("hellstone_ore", self.rng.range(1, 3) as u32));
                }
                if self.rng.chance(0.30) {
                    drops.push(("gold_coin", 1));
                }
                if self.rng.chance(0.15) {
                    drops.push(("healing_potion", 1));
                }
            }
        }
        for (item, count) in drops {
            self.spawn_drop(item, count, x, y);
        }
    }

    pub fn hurt(&mut self, dmg: i32, from_x: f32) {
        if self.player.invuln > 0.0 || self.player.dead || dmg <= 0 {
            return;
        }
        // armaduras reduzem o dano recebido (mínimo 1)
        let defense = self.armor_defense();
        let dmg = (dmg - defense).max(1);
        let p = &mut self.player;
        p.hp -= dmg as f32;
        p.invuln = 0.7;
        p.hurt_flash = 0.3;
        let dir = if p.cx() >= from_x { 1.0 } else { -1.0 };
        p.vx = dir * 150.0;
        p.vy = -150.0;
        let (x, y) = (p.cx(), p.y - 4.0);
        self.float_text(x, y, format!("-{dmg}"), [1.0, 0.35, 0.35]);
    }

    pub fn float_text(&mut self, x: f32, y: f32, text: String, color: [f32; 3]) {
        self.texts.push(FloatText {
            x,
            y,
            vy: -26.0,
            life: 0.9,
            text,
            color,
        });
        if self.texts.len() > 40 {
            self.texts.remove(0);
        }
    }

    pub fn burst(&mut self, x: f32, y: f32, n: usize, color: [f32; 3], speed: f32) {
        for _ in 0..n {
            let a = self.rng.f32() * std::f32::consts::TAU;
            let sp = speed * (0.3 + self.rng.f32() * 0.8);
            self.particles.push(Particle {
                x,
                y,
                vx: a.cos() * sp,
                vy: a.sin() * sp - 30.0,
                life: 0.45 + self.rng.f32() * 0.3,
                max_life: 0.75,
                size: 1.0 + self.rng.f32() * 2.0,
                color,
                gravity: 380.0,
            });
        }
        if self.particles.len() > 400 {
            let cut = self.particles.len() - 400;
            self.particles.drain(0..cut);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Inimigos
    // ─────────────────────────────────────────────────────────────────────────

    fn try_spawn_enemies(&mut self, dt: f32) {
        // durante a luta contra o chefe não nascem inimigos comuns
        if self.boss.is_some() {
            self.spawn_timer = 1.0;
            return;
        }
        self.spawn_timer -= dt;
        if self.spawn_timer > 0.0 {
            return;
        }
        self.spawn_timer = 0.8 + self.rng.f32() * 1.3;
        if self.enemies.len() >= self.data.config.max_enemies {
            return;
        }
        let (day_len, night_len) = (self.data.config.day_length, self.data.config.night_length);
        let (_, is_night) = self.world.daylight(day_len, night_len);
        let pcx = self.player.cx();
        let pcy = self.player.cy();
        let ptx = (pcx / TILE).floor() as i32;
        let pty = (pcy / TILE).floor() as i32;
        for _ in 0..10 {
            let side = if self.rng.chance(0.5) { 1 } else { -1 };
            // longe o bastante para nascer fora da tela (a tela mostra ~51 blocos de largura)
            let dist = self.rng.range(28, 40);
            let tx = ptx + side * dist;
            let ty = pty + self.rng.range(-6, 7);
            if tx < 4 || ty < 4 || tx as usize >= self.world.w - 4 || ty as usize >= self.world.h - 4 {
                continue;
            }
            let sy = self.world.surface_at.get(tx as usize).copied().unwrap_or(100) as i32;
            let in_hell = ty as usize >= HELL_Y;
            let underground = (ty as usize) > (sy + 14) as usize && !in_hell;
            let surface = ty <= sy + 2;
            // escolhe o tipo possível
            let kind = if in_hell {
                EnemyKind::Demon
            } else if underground {
                if self.rng.chance(0.32) {
                    EnemyKind::Slime
                } else {
                    EnemyKind::Bat
                }
            } else if surface {
                if is_night {
                    if self.rng.chance(0.55) {
                        EnemyKind::Zombie
                    } else {
                        EnemyKind::Slime
                    }
                } else if self.rng.chance(0.45) {
                    EnemyKind::Slime
                } else {
                    continue;
                }
            } else {
                continue;
            };
            let (w, h, hp, _, fly) = kind.stats();
            // precisa de espaço de ar
            let free = |x: i32, y: i32| !tile_def(self.world.tile_i(x, y)).solid && tile_def(self.world.tile_i(x, y)).liquid == 0;
            let ok = if fly {
                free(tx, ty) && free(tx, ty + 1)
            } else {
                free(tx, ty) && free(tx, ty - 1) && tile_def(self.world.tile_i(tx, ty + 1)).solid
            };
            if !ok {
                continue;
            }
            // não nascer colado no jogador
            let sx = tx as f32 * TILE + (TILE - w) * 0.5;
            let sy_px = (ty + 1) as f32 * TILE - h - 0.01;
            if fly {
                self.enemies.push(Enemy {
                    kind,
                    x: sx,
                    y: ty as f32 * TILE,
                    w,
                    h,
                    vx: 0.0,
                    vy: 0.0,
                    hp,
                    max_hp: hp,
                    on_ground: false,
                    hurt_t: 0.0,
                    anim: self.rng.f32() * 6.0,
                    ai_t: self.rng.f32(),
                    facing: -side,
                    hit_swing: 0,
                });
            } else {
                self.enemies.push(Enemy {
                    kind,
                    x: sx,
                    y: sy_px,
                    w,
                    h,
                    vx: 0.0,
                    vy: 0.0,
                    hp,
                    max_hp: hp,
                    on_ground: true,
                    hurt_t: 0.0,
                    anim: self.rng.f32() * 6.0,
                    ai_t: 0.4 + self.rng.f32(),
                    facing: -side,
                    hit_swing: 0,
                });
            }
            return;
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let grav = self.data.config.gravity;
        let px = self.player.cx();
        let py = self.player.cy();
        let mut to_hit: Vec<(i32, f32)> = Vec::new();
        let mut dead_flags: Vec<(usize, EnemyKind, f32, f32)> = Vec::new();

        for (i, e) in self.enemies.iter_mut().enumerate() {
            e.hurt_t = (e.hurt_t - dt).max(0.0);
            e.anim += dt;
            let dx = px - e.cx();
            let dy = py - e.cy();
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 52.0 * TILE {
                dead_flags.push((i, e.kind, f32::NAN, 0.0));
                continue;
            }
            let (_, _, _, _, _fly) = e.kind.stats();
            match e.kind {
                EnemyKind::Slime => {
                    e.ai_t -= dt;
                    if e.on_ground {
                        e.vx *= (1.0 - 6.0 * dt).max(0.0);
                        if e.ai_t <= 0.0 && dist < 22.0 * TILE {
                            e.ai_t = 0.55 + self.rng.f32() * 0.7;
                            e.vx = if dx >= 0.0 { 78.0 } else { -78.0 };
                            e.vy = -235.0 - self.rng.f32() * 50.0;
                            e.on_ground = false;
                            e.facing = if e.vx >= 0.0 { 1 } else { -1 };
                        }
                    }
                    e.vy = (e.vy + grav * dt).min(650.0);
                }
                EnemyKind::Zombie => {
                    if dist < 26.0 * TILE {
                        e.facing = if dx >= 0.0 { 1 } else { -1 };
                        e.vx = e.facing as f32 * 56.0;
                        if e.on_ground && e.ai_t <= 0.0 && (dx.abs() < 14.0 && dy < -20.0) {
                            e.vy = -275.0;
                            e.on_ground = false;
                            e.ai_t = 0.6;
                        }
                    } else {
                        e.vx *= (1.0 - 5.0 * dt).max(0.0);
                    }
                    e.ai_t -= dt;
                    e.vy = (e.vy + grav * dt).min(650.0);
                }
                EnemyKind::Bat => {
                    let tx = if dist < 15.0 * TILE { dx } else { (e.anim * 1.3).sin() * 120.0 };
                    let ty = if dist < 15.0 * TILE { dy } else { (e.anim * 2.1).cos() * 80.0 };
                    let len = (tx * tx + ty * ty).sqrt().max(1.0);
                    e.vx += (tx / len * 82.0 - e.vx) * (3.2 * dt).min(1.0);
                    e.vy += (ty / len * 70.0 - e.vy) * (3.2 * dt).min(1.0);
                    e.facing = if e.vx >= 0.0 { 1 } else { -1 };
                }
                EnemyKind::Demon => {
                    let dist_slow = 22.0 * TILE;
                    if dist < dist_slow {
                        e.facing = if dx >= 0.0 { 1 } else { -1 };
                        let len = dist.max(1.0);
                        e.vx += (dx / len * 92.0 - e.vx) * (2.2 * dt).min(1.0);
                        e.vy += (dy / len * 86.0 - e.vy) * (2.2 * dt).min(1.0);
                    } else {
                        e.ai_t -= dt;
                        if e.ai_t <= 0.0 {
                            e.ai_t = 2.0 + self.rng.f32() * 2.0;
                            e.facing = if self.rng.chance(0.5) { 1 } else { -1 };
                        }
                        e.vx += (e.facing as f32 * 35.0 - e.vx) * (1.5 * dt).min(1.0);
                        e.vy += ((e.anim * 1.7).sin() * 30.0 - e.vy) * (1.5 * dt).min(1.0);
                    }
                }
            }
            let res = move_body(&self.world, e.x, e.y, e.w, e.h, e.vx, e.vy, dt);
            e.x = res.x;
            e.y = res.y;
            e.vx = res.vx;
            e.vy = res.vy;
            e.on_ground = res.on_ground;
            // pula obstáculo se bater em parede
            if res.hit_x && e.on_ground && matches!(e.kind, EnemyKind::Slime | EnemyKind::Zombie) {
                e.vy = -240.0;
                e.on_ground = false;
                e.vx = e.facing as f32 * 60.0;
            }
            // não cair no vazio? (deixa cair)
            // contato com o jogador
            if e.hp > 0 {
                let (_, _, _, dmg, _) = e.kind.stats();
                if e.x < self.player.x + PW && e.x + e.w > self.player.x && e.y < self.player.y + PH && e.y + e.h > self.player.y {
                    to_hit.push((dmg, e.cx()));
                }
            }
        }
        for (dmg, from_x) in to_hit {
            self.hurt(dmg, from_x);
        }
        let mut removed_any = false;
        for (i, kind, x, y) in dead_flags {
            if i < self.enemies.len() {
                if x.is_nan() {
                    self.enemies.remove(i);
                    removed_any = true;
                } else {
                    let _ = (kind, x, y);
                }
            }
        }
        let _ = removed_any;
    }

    // ─────────────────────────────────────────────────────────────────────────
    // NPCs
    // ─────────────────────────────────────────────────────────────────────────

    /// Posição horizontal (em pixels) de um ponto da vila, deslocado `offset_tiles`
    /// em relação ao centro do spawn.
    fn find_village_spot(&self, offset_tiles: f32) -> f32 {
        let base_tx = self.world.spawn_x / TILE;
        let tx = (base_tx + offset_tiles).clamp(4.0, (self.world.w - 4) as f32);
        tx * TILE + TILE * 0.5 - 6.0
    }

    fn update_npcs(&mut self, dt: f32) {
        let grav = self.data.config.gravity;
        for n in &mut self.npcs {
            n.anim += dt;
            n.idle_t -= dt;
            if n.idle_t <= 0.0 {
                n.idle_t = 1.2 + self.rng.f32() * 2.4;
                n.target_x = n.home_x + (self.rng.f32() * 2.0 - 1.0) * 56.0;
            }
            let dx = n.target_x - (n.x + n.w * 0.5);
            if dx.abs() > 6.0 {
                n.facing = if dx > 0.0 { 1 } else { -1 };
                n.vx = n.facing as f32 * 34.0;
            } else {
                n.vx = 0.0;
            }
            n.vy = (n.vy + grav * dt).min(650.0);
            let res = move_body(&self.world, n.x, n.y, n.w, n.h, n.vx, n.vy, dt);
            n.x = res.x;
            n.y = res.y;
            n.vy = res.vy;
            n.vx = res.vx;
            n.on_ground = res.on_ground;
            if res.hit_x && n.on_ground {
                n.vy = -260.0;
                n.on_ground = false;
            }
            // se cair muito longe ou ficar preso, volta para casa
            if n.y > (self.world.h as f32) * TILE || (n.x - n.home_x).abs() > 260.0 {
                n.x = n.home_x.clamp(TILE * 3.0, (self.world.w as f32 - 3.0) * TILE);
                n.y = 0.0;
                // acha o chão da coluna
                let tx = (n.x / TILE).floor() as i32;
                for ty in (self.world.h as i32 - 2)..8 {
                    if self.world.solid_i(tx, ty) && !self.world.solid_i(tx, ty - 1) && !self.world.solid_i(tx, ty - 2) {
                        n.y = ty as f32 * TILE - n.h;
                        break;
                    }
                }
                n.vy = 0.0;
            }
        }
    }

    fn check_npc_arrivals(&mut self, dt: f32) {
        self.npc_check_t -= dt;
        if self.npc_check_t > 0.0 {
            return;
        }
        self.npc_check_t = 0.8;
        let defs = self.data.npcs.clone();
        for def in defs {
            if self.npcs.iter().any(|n| n.id == def.id) {
                continue;
            }
            let Some(cond) = &def.move_in else { continue };
            let ok = match cond.kind.as_str() {
                "has_item" => cond
                    .item
                    .as_deref()
                    .map(|it| self.inv.count(it) >= cond.count)
                    .unwrap_or(false),
                "stat" => match cond.stat.as_deref() {
                    Some("life_crystals") => self.stats.life_crystals >= cond.count,
                    Some("enemies_killed") => self.stats.enemies_killed >= cond.count,
                    Some("chests_looted") => self.stats.chests_looted >= cond.count,
                    _ => false,
                },
                _ => false,
            };
            if !ok {
                continue;
            }
            let offset = match def.id.as_str() {
                "merchant" => 4.0,
                "blacksmith" => -6.0,
                _ => 7.0,
            };
            let x = self.find_village_spot(offset);
            let tx = ((x / TILE).floor() as i32).clamp(0, self.world.w as i32 - 1);
            let sy = self.world.surface_at[tx as usize] as i32;
            let y = ground_top_y(&self.world, tx, sy).unwrap_or(self.world.spawn_y - 26.0);
            self.npcs.push(Npc {
                id: def.id.clone(),
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                w: 12.0,
                h: 26.0,
                on_ground: false,
                facing: 1,
                anim: 0.0,
                home_x: x,
                target_x: x,
                idle_t: 1.5,
                jumping: false,
            });
            let msg = if def.arrival.is_empty() {
                format!("{} chegou à vila!", def.name)
            } else {
                def.arrival.clone()
            };
            self.toast(msg);
        }
    }

    /// Interação (tecla E): conversa com NPC próximo ou saqueia baú próximo.
    pub fn interact(&mut self) -> Option<usize> {
        let px = self.player.cx();
        let py = self.player.cy();
        // Altar das Raízes: perto dele, E desperta o chefe (com Semente Antiga)
        let ptx0 = (px / TILE).floor() as i32;
        let pty0 = (py / TILE).floor() as i32;
        let mut near_altar: Option<(i32, i32)> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (tx, ty) = (ptx0 + dx, pty0 + dy);
                if self.world.tile_i(tx, ty) == ALTAR {
                    let d = (((tx as f32 + 0.5) * TILE - px).powi(2) + ((ty as f32 + 0.5) * TILE - py).powi(2)).sqrt();
                    if d < 44.0 {
                        near_altar = Some((tx, ty));
                    }
                }
            }
        }
        if let Some((tx, ty)) = near_altar {
            if self.boss.is_some() {
                self.toast("O Arauto das Raízes já está desperto!");
            } else if self.inv.count("ancient_seed") > 0 {
                self.inv.remove("ancient_seed", 1);
                self.summon_boss(tx, ty);
            } else {
                self.toast("O altar está dormente. Pegue uma Semente Antiga no baú da câmara do altar (ou em baús das cavernas) para despertá-lo.");
            }
            return None;
        }
        let mut best_npc: Option<(usize, f32)> = None;
        for (i, n) in self.npcs.iter().enumerate() {
            let d = (((n.x + n.w * 0.5) - px).powi(2) + ((n.y + n.h * 0.5) - py).powi(2)).sqrt();
            if d < 44.0 && best_npc.map(|b| d < b.1).unwrap_or(true) {
                best_npc = Some((i, d));
            }
        }
        if let Some((i, _)) = best_npc {
            return Some(i);
        }
        // baú próximo
        let ptx = (px / TILE).floor() as i32;
        let pty = (py / TILE).floor() as i32;
        let mut best_chest: Option<(i32, i32, f32)> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (tx, ty) = (ptx + dx, pty + dy);
                if self.world.tile_i(tx, ty) != CHEST {
                    continue;
                }
                let d = (((tx as f32 + 0.5) * TILE - px).powi(2) + ((ty as f32 + 0.5) * TILE - py).powi(2)).sqrt();
                if d < 42.0 && best_chest.map(|b| d < b.2).unwrap_or(true) {
                    best_chest = Some((tx, ty, d));
                }
            }
        }
        if let Some((tx, ty, _)) = best_chest {
            self.pending_chest = Some((tx, ty));
        }
        None
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Chefe: O Arauto das Raízes
    // ─────────────────────────────────────────────────────────────────────────

    /// Invoca o chefe a partir do altar em (ax, ay), consumindo a Semente Antiga
    /// fica a cargo de quem chama. O chefe surge no chão da câmara, alguns
    /// blocos ao lado do altar.
    pub fn summon_boss(&mut self, ax: i32, ay: i32) {
        if self.boss.is_some() {
            return;
        }
        let w = self.world.w as i32;
        let h = self.world.h as i32;
        // procura um piso sólido à direita do altar (ou à esquerda como reserva)
        let mut spot: Option<(i32, f32)> = None;
        'busca: for off in [9i32, -9, 7, -7, 11, -11] {
            let tx = (ax + off).clamp(2, w - 3);
            for ty in (ay - 3).max(1)..=(ay + 8).min(h - 3) {
                if self.world.tile_i(tx, ty) == AIR
                    && self.world.tile_i(tx, ty - 1) == AIR
                    && tile_def(self.world.tile_i(tx, ty + 1)).solid
                {
                    spot = Some((tx, ty as f32 * TILE + TILE));
                    break 'busca;
                }
            }
        }
        let floor_y = spot.map(|s| s.1).unwrap_or((ay as f32 + 1.0) * TILE);
        let tx = spot.map(|s| s.0).unwrap_or(ax + 9);
        let bx = tx as f32 * TILE + (TILE - BOSS_W) * 0.5;
        let by = floor_y - BOSS_H - 0.5;
        let (cx, cy) = (bx + BOSS_W * 0.5, by + BOSS_H * 0.5);
        self.boss = Some(Boss {
            x: bx,
            y: by,
            w: BOSS_W,
            h: BOSS_H,
            vx: 0.0,
            vy: 0.0,
            hp: BOSS_MAX_HP,
            max_hp: BOSS_MAX_HP,
            facing: -1,
            on_ground: true,
            state: BossState::Intro,
            state_t: 0.0,
            attack_cd: 1.0,
            next_attack: 0,
            anim: 0.0,
            hurt_t: 0.0,
            rage: false,
            hit_cd: 0.0,
            intro_t: 1.4,
            hit_swing: 0,
        });
        self.boss_projs.clear();
        self.burst(cx, cy, 30, [0.55, 0.28, 0.24], 150.0);
        self.burst(cx, cy, 18, [1.0, 0.35, 0.28], 110.0);
        self.float_text(cx, by - 12.0, BOSS_NAME.into(), [1.0, 0.55, 0.4]);
        self.toast(format!("{BOSS_NAME} desperta! Prepare-se para a luta!"));
    }

    /// Usado só pelo modo de captura de tela: deixa o chefe no ataque de
    /// Raízes com uma salva de Sementes já no ar para a foto.
    pub fn boss_capture_attacks(&mut self) {
        let Some(b) = self.boss.as_ref().cloned() else { return };
        self.spawn_root_wave(false);
        self.spawn_seed_volley(&b, false);
        if let Some(b) = self.boss.as_mut() {
            b.state = BossState::Roots;
            b.state_t = 1.6;
            b.attack_cd = 1.0;
            b.next_attack = 1;
        }
    }

    /// Remove o chefe do mundo (fuga, morte do jogador etc.).
    fn dismiss_boss(&mut self, msg: Option<&str>) {
        self.boss_projs.clear();
        if self.boss.take().is_some() {
            if let Some(m) = msg {
                self.toast(m.to_string());
            }
        }
    }

    fn on_boss_killed(&mut self) {
        let Some(b) = self.boss.take() else { return };
        let (x, y) = (b.cx(), b.cy());
        self.boss_projs.clear();
        self.stats.bosses_killed += 1;
        self.stats.enemies_killed += 1;
        self.burst(x, y, 42, [0.95, 0.35, 0.28], 140.0);
        self.burst(x, y, 26, [0.92, 0.78, 0.35], 115.0);
        let drops: [(&str, u32); 5] = [
            ("corrupted_wood", 14),
            ("root_core", 1),
            ("root_heart", 1),
            ("root_essence", 2),
            ("ancient_seed", 1),
        ];
        for (item, count) in drops {
            self.spawn_drop(item, count, x, y);
        }
        self.float_text(x, y - 16.0, "Derrotado!".into(), [1.0, 0.9, 0.55]);
        self.toast("O Arauto das Raízes foi derrotado! Recompensas: Madeira Corrompida, Núcleo de Raiz, Coração de Raiz e Essência de Raiz.");
    }

    /// Raízes que irrompem do chão perto do jogador (com aviso antes de sair).
    fn spawn_root_wave(&mut self, rage: bool) {
        let pcx = self.player.cx();
        let pty = (self.player.feet() / TILE).floor() as i32;
        let offsets: &[f32] = if rage {
            &[-96.0, -64.0, -32.0, 0.0, 32.0, 64.0, 96.0]
        } else {
            &[-80.0, -40.0, 0.0, 40.0, 80.0]
        };
        let delay = if rage { 0.42 } else { 0.65 };
        let life = if rage { 0.60 } else { 0.52 };
        let dmg = if rage { 20 } else { 16 };
        for &off in offsets {
            let wx = pcx + off + (self.rng.f32() - 0.5) * 10.0;
            let tx = (wx / TILE).floor() as i32;
            let mut ground: Option<f32> = None;
            for ty in (pty - 5)..=(pty + 22) {
                let here = self.world.tile_i(tx, ty);
                let below = self.world.tile_i(tx, ty + 1);
                if here == AIR && tile_def(below).solid {
                    ground = Some(ty as f32 * TILE + TILE);
                    break;
                }
            }
            let Some(gy) = ground else { continue };
            self.boss_projs.push(BossProj {
                kind: BossProjKind::Root,
                x: tx as f32 * TILE + TILE * 0.5,
                y: gy,
                vx: 0.0,
                vy: 0.0,
                w: 12.0,
                h: 32.0,
                delay,
                life,
                max_life: life,
                dmg,
                hit_player: false,
                anim: 0.0,
            });
            self.burst(tx as f32 * TILE + TILE * 0.5, gy - 3.0, 4, [0.38, 0.22, 0.2], 45.0);
        }
    }

    /// Dispara sementes em arco na direção do jogador.
    fn spawn_seed_volley(&mut self, b: &Boss, rage: bool) {
        let count = if rage { 5 } else { 3 };
        let ox = b.cx() + b.facing as f32 * 8.0;
        let oy = b.y + 12.0;
        let pcx = self.player.cx();
        let pcy = self.player.cy();
        let grav = 520.0f32;
        let base_t = if rage { 0.62 } else { 0.78 };
        let spread_step = if rage { 32.0 } else { 44.0 };
        for i in 0..count {
            let spread = if count > 1 { i as f32 - (count - 1) as f32 * 0.5 } else { 0.0 };
            let tx = pcx + spread * spread_step + (self.rng.f32() - 0.5) * 16.0;
            let ty = pcy - 6.0 + (self.rng.f32() - 0.5) * 14.0;
            let t = (base_t + i as f32 * 0.03).max(0.2);
            let vx = (tx - ox) / t;
            let vy = (ty - oy - 0.5 * grav * t * t) / t;
            self.boss_projs.push(BossProj {
                kind: BossProjKind::Seed,
                x: ox,
                y: oy,
                vx,
                vy,
                w: 8.0,
                h: 8.0,
                delay: 0.0,
                life: 2.6,
                max_life: 2.6,
                dmg: if rage { 14 } else { 11 },
                hit_player: false,
                anim: i as f32,
            });
        }
    }

    fn update_boss(&mut self, dt: f32) {
        let Some(mut b) = self.boss.take() else { return };
        let grav = self.data.config.gravity;
        b.anim += dt;
        b.hurt_t = (b.hurt_t - dt).max(0.0);
        b.hit_cd = (b.hit_cd - dt).max(0.0);
        let px = self.player.cx();
        let py = self.player.cy();
        let dx = px - b.cx();
        let dy = py - b.cy();
        let dist = (dx * dx + dy * dy).sqrt();
        // se o jogador fugir muito (ou morrer), o chefe recua
        if dist > 62.0 * TILE || self.player.dead {
            self.boss_projs.clear();
            self.toast("O Arauto das Raízes recuou para as profundezas...");
            return;
        }
        let was_rage = b.rage;
        b.rage = b.hp as f32 <= b.max_hp as f32 * 0.42;
        if b.rage && !was_rage {
            self.toast("O Arauto das Raízes está furioso!");
            self.float_text(b.cx(), b.y - 10.0, "FÚRIA!".into(), [1.0, 0.35, 0.25]);
            self.burst(b.cx(), b.cy(), 30, [1.0, 0.35, 0.22], 140.0);
        }
        let rage = b.rage;
        let mut vx_override: Option<f32> = None;
        match b.state {
            BossState::Intro => {
                b.intro_t -= dt;
                b.vx *= (1.0 - 8.0 * dt).max(0.0);
                if b.intro_t <= 0.0 {
                    b.state = BossState::Idle;
                    b.attack_cd = 0.65;
                }
            }
            BossState::Idle => {
                b.facing = if dx >= 0.0 { 1 } else { -1 };
                let speed = if rage { 96.0 } else { 58.0 };
                if dx.abs() > 22.0 {
                    b.vx += (b.facing as f32 * speed - b.vx) * (4.5 * dt).min(1.0);
                } else {
                    b.vx *= (1.0 - 8.0 * dt).max(0.0);
                }
                b.attack_cd -= dt;
                if b.attack_cd <= 0.0 {
                    b.next_attack = b.next_attack.wrapping_add(1);
                    match (b.next_attack - 1) % 3 {
                        0 => {
                            b.state = BossState::Roots;
                            b.state_t = if rage { 1.0 } else { 1.4 };
                            self.spawn_root_wave(rage);
                            self.float_text(b.cx(), b.y - 10.0, "Raízes!".into(), [0.9, 0.5, 0.4]);
                        }
                        1 => {
                            b.state = BossState::ChargeWindup;
                            b.state_t = if rage { 0.55 } else { 0.78 };
                            b.facing = if dx >= 0.0 { 1 } else { -1 };
                            self.float_text(b.cx(), b.y - 10.0, "Investida!".into(), [1.0, 0.75, 0.35]);
                        }
                        _ => {
                            b.state = BossState::Seeds;
                            b.state_t = if rage { 0.75 } else { 0.95 };
                            self.spawn_seed_volley(&b, rage);
                            self.float_text(b.cx(), b.y - 10.0, "Sementes!".into(), [0.95, 0.8, 0.4]);
                        }
                    }
                }
            }
            BossState::ChargeWindup => {
                b.facing = if dx >= 0.0 { 1 } else { -1 };
                b.vx *= (1.0 - 10.0 * dt).max(0.0);
                b.state_t -= dt;
                if b.state_t <= 0.0 {
                    b.state = BossState::Charge;
                    b.state_t = if rage { 0.95 } else { 0.85 };
                    b.hit_cd = 0.0;
                }
            }
            BossState::Charge => {
                let charge_speed = if rage { 480.0 } else { 390.0 };
                vx_override = Some(b.facing as f32 * charge_speed);
                b.state_t -= dt;
                if b.state_t <= 0.0 {
                    b.state = BossState::Idle;
                    b.attack_cd = if rage { 0.45 } else { 0.75 };
                    b.vx *= 0.35;
                }
            }
            BossState::Roots => {
                b.vx *= (1.0 - 9.0 * dt).max(0.0);
                b.state_t -= dt;
                if b.state_t <= 0.0 {
                    b.state = BossState::Idle;
                    b.attack_cd = if rage { 0.50 } else { 0.85 };
                }
            }
            BossState::Seeds => {
                b.vx *= (1.0 - 9.0 * dt).max(0.0);
                b.state_t -= dt;
                if b.state_t <= 0.0 {
                    b.state = BossState::Idle;
                    b.attack_cd = if rage { 0.45 } else { 0.80 };
                }
            }
            BossState::Stunned => {
                b.vx *= (1.0 - 9.0 * dt).max(0.0);
                b.state_t -= dt;
                if b.state_t <= 0.0 {
                    b.state = BossState::Idle;
                    b.attack_cd = 0.6;
                }
            }
        }
        if let Some(v) = vx_override {
            b.vx = v;
        }
        b.vy = (b.vy + grav * dt).min(650.0);
        let res = move_body(&self.world, b.x, b.y, b.w, b.h, b.vx, b.vy, dt);
        b.x = res.x;
        b.y = res.y;
        b.vx = res.vx;
        b.vy = res.vy;
        b.on_ground = res.on_ground;
        // investida: se bater na parede, fica atordoado e exposto por um instante
        if b.state == BossState::Charge && res.hit_x {
            b.state = BossState::Stunned;
            b.state_t = if rage { 0.65 } else { 0.95 };
            b.vx = 0.0;
            self.float_text(b.cx(), b.y - 8.0, "Atordoado!".into(), [1.0, 0.9, 0.5]);
            self.burst(b.cx() + b.facing as f32 * 18.0, b.cy(), 16, [0.6, 0.4, 0.3], 120.0);
        }
        // dano de contato (maior durante a investida; nulo surgindo/atordoado)
        let contact_dmg = match b.state {
            BossState::Charge => if rage { 30 } else { 22 },
            BossState::Intro | BossState::Stunned => 0,
            _ => if rage { 18 } else { 13 },
        };
        let overlaps = b.x < self.player.x + PW
            && b.x + b.w > self.player.x
            && b.y < self.player.y + PH
            && b.y + b.h > self.player.y;
        if overlaps && contact_dmg > 0 && b.hit_cd <= 0.0 {
            self.hurt(contact_dmg, b.cx());
            b.hit_cd = 0.65;
        }
        self.boss = Some(b);
    }

    fn update_boss_projs(&mut self, dt: f32) {
        if self.boss_projs.is_empty() {
            return;
        }
        let mut projs = std::mem::take(&mut self.boss_projs);
        let mut kept: Vec<BossProj> = Vec::with_capacity(projs.len());
        let mut hits: Vec<(i32, f32)> = Vec::new();
        for mut pr in projs.drain(..) {
            pr.anim += dt;
            match pr.kind {
                BossProjKind::Root => {
                    if pr.delay > 0.0 {
                        pr.delay -= dt;
                        kept.push(pr);
                    } else {
                        pr.life -= dt;
                        if pr.life > 0.0 {
                            if !pr.hit_player {
                                let (rx, ry, rw, rh) = (pr.x - pr.w * 0.5, pr.y - pr.h, pr.w, pr.h);
                                if self.player.x < rx + rw
                                    && self.player.x + PW > rx
                                    && self.player.y < ry + rh
                                    && self.player.y + PH > ry
                                {
                                    pr.hit_player = true;
                                    hits.push((pr.dmg, pr.x));
                                }
                            }
                            kept.push(pr);
                        } else {
                            self.burst(pr.x, pr.y - 4.0, 4, [0.4, 0.24, 0.2], 40.0);
                        }
                    }
                }
                BossProjKind::Seed => {
                    pr.life -= dt;
                    pr.vy += 520.0 * dt;
                    pr.x += pr.vx * dt;
                    pr.y += pr.vy * dt;
                    let tx = (pr.x / TILE).floor() as i32;
                    let ty = (pr.y / TILE).floor() as i32;
                    let ground = tile_def(self.world.tile_i(tx, ty)).solid;
                    if pr.life <= 0.0 || ground {
                        self.burst(pr.x, pr.y, 5, [0.85, 0.65, 0.3], 50.0);
                        continue;
                    }
                    if !pr.hit_player {
                        let (rx, ry, rw, rh) = (pr.x - 4.0, pr.y - 4.0, 8.0, 8.0);
                        if self.player.x < rx + rw
                            && self.player.x + PW > rx
                            && self.player.y < ry + rh
                            && self.player.y + PH > ry
                        {
                            pr.hit_player = true;
                            hits.push((pr.dmg, pr.x));
                            self.burst(pr.x, pr.y, 6, [0.9, 0.45, 0.3], 65.0);
                            continue;
                        }
                    }
                    kept.push(pr);
                }
            }
        }
        self.boss_projs = kept;
        for (dmg, from_x) in hits {
            self.hurt(dmg, from_x);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Itens no chão e partículas
    // ─────────────────────────────────────────────────────────────────────────

    fn update_drops(&mut self, dt: f32) {
        let grav = self.data.config.gravity;
        let px = self.player.x;
        let py = self.player.y;
        let pcx = self.player.cx();
        let pcy = self.player.cy();
        let mut collected: Vec<usize> = Vec::new();
        for (i, d) in self.drops.iter_mut().enumerate() {
            d.age += dt;
            if d.age > 180.0 {
                collected.push(i);
                continue;
            }
            let dx = d.x + d.w * 0.5 - pcx;
            let dy = d.y + d.h * 0.5 - pcy;
            let dist = (dx * dx + dy * dy).sqrt();
            if d.age > 0.35 && !self.player.dead && dist < 52.0 {
                // ímã: puxa para o jogador
                let sp = 240.0;
                d.x -= dx / dist.max(1.0) * sp * dt;
                d.y -= dy / dist.max(1.0) * sp * dt;
                if dist < 14.0 {
                    let left = self.inv.add(&self.data, &d.item, d.count);
                    d.count = left;
                    if left == 0 {
                        collected.push(i);
                    }
                }
                continue;
            }
            if d.age > 0.35 && dist < 16.0 {
                let left = self.inv.add(&self.data, &d.item, d.count);
                d.count = left;
                if left == 0 {
                    collected.push(i);
                }
                continue;
            }
            // física
            d.vy = (d.vy + grav * dt).min(500.0);
            if d.on_ground {
                d.vx *= (1.0 - 8.0 * dt).max(0.0);
                if d.vx.abs() < 2.0 {
                    d.vx = 0.0;
                }
            }
            let res = move_body(&self.world, d.x, d.y, d.w, d.h, d.vx, d.vy, dt);
            d.x = res.x;
            d.y = res.y;
            d.vx = res.vx;
            d.vy = res.vy;
            d.on_ground = res.on_ground;
            if res.on_ground && d.vy == 0.0 && res.hit_x {
                d.vx = -d.vx * 0.3;
            }
            let _ = (px, py, pcx, pcy);
        }
        collected.sort_unstable();
        collected.dedup();
        for i in collected.into_iter().rev() {
            self.drops.remove(i);
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.life -= dt;
            p.vy += p.gravity * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Criação
    // ─────────────────────────────────────────────────────────────────────────

    pub fn craft(&mut self, recipe_idx: usize) -> Result<String, String> {
        let Some(recipe) = self.data.recipes.get(recipe_idx).cloned() else {
            return Err("receita inválida".into());
        };
        if let Some(lock) = self.recipe_lock_text(&recipe) {
            return Err(lock);
        }
        let stations = self.stations();
        let count = self.inv.craft(&self.data, &recipe, &stations)?;
        let name = self.data.item(&recipe.out).map(|d| d.name.clone()).unwrap_or_else(|| recipe.out.clone());
        let msg = format!("Criado: {name} x{count}");
        self.toast(msg.clone());
        Ok(msg)
    }

    /// Salva o jogo no diretório padrão (ou em `dir`).
    pub fn save(&self) -> Result<(), String> {
        let dir = crate::save::save_dir();
        crate::save::save_game(&dir, self)
    }
}

/// Altura (y em pixels do topo do corpo de 26 px) do primeiro chão sólido com
/// 2 tiles de ar acima, procurando perto da superfície `around_sy`.
fn ground_top_y(world: &World, tx: i32, around_sy: i32) -> Option<f32> {
    let lo = (around_sy - 6).max(2);
    let hi = (around_sy + 24).min(world.h as i32 - 3);
    for ty in lo..hi {
        if world.solid_i(tx, ty) && !world.solid_i(tx, ty - 1) && !world.solid_i(tx, ty - 2) {
            return Some(ty as f32 * TILE - 26.0);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_game(seed: u64) -> Game {
        Game::new(seed)
    }

    #[test]
    fn jogador_nasce_no_chao_e_anda() {
        let mut g = new_game(4242);
        let start_x = g.player.x;
        let mut c = Controls::default();
        c.right = true;
        // anda para a direita e deixa assentar no chão
        for _ in 0..30 {
            g.update(1.0 / 60.0, &c);
        }
        for _ in 0..90 {
            if g.player.on_ground {
                break;
            }
            g.update(1.0 / 60.0, &Controls::default());
        }
        assert!(g.player.on_ground);
        assert!(g.player.x > start_x + 20.0, "x: {} -> {}", start_x, g.player.x);
        assert_eq!(g.player.facing, 1);
        // pula
        let mut c2 = Controls::default();
        c2.jump = true;
        let y0 = g.player.y;
        for _ in 0..10 {
            g.update(1.0 / 60.0, &c2);
        }
        assert!(g.player.y < y0 - 10.0, "pulou: {} -> {}", y0, g.player.y);
    }

    #[test]
    fn arvore_nao_bloqueia_e_derruba_inteira() {
        let mut g = new_game(4242);
        for _ in 0..60 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        // acha a base de uma árvore (tronco com chão embaixo e ar em cima do tronco)
        let w = g.world.w;
        let mut found = None;
        'outer: for x in 6..(w as i32 - 6) {
            for y in 20..200 {
                if g.world.tile_i(x, y) == TRUNK && g.world.tile_i(x, y + 1) != TRUNK {
                    found = Some((x, y));
                    break 'outer;
                }
            }
        }
        let (tx, ty) = found.expect("deve existir uma árvore no mundo");
        let mut trunks = 0;
        let mut yy = ty;
        while g.world.tile_i(tx, yy) == TRUNK {
            trunks += 1;
            yy -= 1;
        }
        assert!(trunks >= 9, "árvore alta o bastante: {trunks} troncos");
        // tronco não é sólido: a colisão não acusa bloco no espaço do tronco
        assert!(!collides(&g.world, tx as f32 * TILE + 1.0, (ty - 1) as f32 * TILE, 8.0, 8.0));
        // dá para atravessar o tronco andando
        if let Some(by) = crate::game::ground_top_y(&g.world, tx - 2, ty as i32) {
            g.player.x = (tx - 2) as f32 * TILE + TILE * 0.5 - PW * 0.5;
            g.player.y = by;
            g.player.vx = 0.0;
            g.player.vy = 0.0;
            g.player.on_ground = true;
            g.enemies.clear();
            let mut c = Controls::default();
            c.right = true;
            for _ in 0..50 {
                g.update(1.0 / 60.0, &c);
            }
            assert!(g.player.cx() > (tx as f32 + 1.5) * TILE, "atravessou o tronco: x={} tronco={}", g.player.cx() / TILE, tx);
        }
        // derrubar o tronco de baixo parte a árvore inteira e rende madeira
        let wood_before = g.inv.count("wood") + g.drops.iter().filter(|d| d.item == "wood").map(|d| d.count).sum::<u32>();
        g.break_tile(tx, ty);
        for k in 0..trunks {
            assert_eq!(g.world.tile_i(tx, ty - k), AIR, "tronco restante em {}", ty - k);
        }
        let wood_after = g.inv.count("wood") + g.drops.iter().filter(|d| d.item == "wood").map(|d| d.count).sum::<u32>();
        assert_eq!(wood_after, wood_before + trunks as u32);
        // a copa some junto
        let top = ty - trunks as i32 + 1;
        let leaves_near = (top - 5..=top + 1)
            .flat_map(|ly| (tx - 5..=tx + 5).map(move |lx| (lx, ly)))
            .filter(|&(lx, ly)| g.world.tile_i(lx, ly) == LEAVES)
            .count();
        assert!(leaves_near <= 2, "folhas restantes perto do topo: {leaves_near}");
    }

    #[test]
    fn tocha_ilumina_na_hora_sem_recarregar() {
        let mut g = new_game(77);
        for _ in 0..20 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let px = (g.player.cx() / TILE).floor() as i32;
        let py = (g.player.cy() / TILE).floor() as i32;
        let (tx, ty) = (px + 2, py);
        assert_eq!(g.world.tile_i(tx, ty), AIR);
        let i = ty as usize * g.world.w + tx as usize;
        assert_eq!(g.world.blk[i], 0, "sem tocha, sem luz de bloco");
        // coloca a tocha (o mesmo caminho de try_place) e roda um quadro
        g.world.set(tx as usize, ty as usize, TORCH);
        assert!(g.world.light_dirty);
        g.update(1.0 / 60.0, &Controls::default());
        assert!(!g.world.light_dirty, "o update precisa recalcular a luz");
        assert!(g.world.blk[i] >= 13, "tocha deveria iluminar o próprio tile: {}", g.world.blk[i]);
        let j = (ty as usize) * g.world.w + (tx as usize + 1);
        assert!(g.world.blk[j] > 0, "luz da tocha deveria se espalhar para o lado");
    }

    #[test]
    fn cortar_base_derruba_arvore_com_lacuna_no_tronco() {
        let mut g = new_game(4242);
        for _ in 0..60 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let w = g.world.w;
        let mut found = None;
        'outer: for x in 6..(w as i32 - 6) {
            for y in 20..200 {
                if g.world.tile_i(x, y) == TRUNK
                    && g.world.tile_i(x, y + 1) != TRUNK
                    && crate::world::tile_def(g.world.tile_i(x, y + 1)).solid
                {
                    found = Some((x, y));
                    break 'outer;
                }
            }
        }
        let (tx, ty) = found.expect("deveria existir uma árvore");
        // abre uma lacuna de 3 tiles no meio do tronco (como nos saves antigos)
        for dy in 1..=3 {
            g.world.set(tx as usize, (ty - dy) as usize, AIR);
        }
        assert_eq!(g.world.tile_i(tx, ty - 4), TRUNK, "tronco acima da lacuna");
        g.break_tile(tx, ty);
        for yy in (ty - 24).max(1)..=ty {
            assert_ne!(g.world.tile_i(tx, yy), TRUNK, "sobrou tronco em y={yy}");
        }
    }

    #[test]
    fn minerar_derruba_item() {
        // Segurar o botão esquerdo com a picareta deve quebrar o bloco ao longo
        // de vários quadros (regressão: o progresso era zerado a cada quadro).
        let mut g = new_game(77);
        for _ in 0..40 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let tx = (g.player.cx() / TILE).floor() as i32;
        let ty = (g.player.feet() / TILE).floor() as i32 + 1;
        let mut target = (tx, ty);
        for d in 1..6 {
            let t = g.world.tile_i(tx, ty + d);
            if tile_def(t).mineable && tile_def(t).drop == "dirt" {
                target = (tx, ty + d);
                break;
            }
        }
        let before = g.inv.count("dirt");
        let n_before = g.world.tile_i(target.0, target.1);
        assert!(tile_def(n_before).mineable, "bloco alvo deve ser minerável: {:?}", tile_def(n_before).name);
        let maze = ((target.0 as f32 + 0.5) * TILE, (target.1 as f32 + 0.5) * TILE);
        let hold = Controls {
            primary: true,
            mouse_world: Some(maze),
            ..Default::default()
        };
        for _ in 0..120 {
            g.update(1.0 / 60.0, &hold);
            if g.world.tile_i(target.0, target.1) == AIR {
                break;
            }
        }
        assert_eq!(g.world.tile_i(target.0, target.1), AIR, "o bloco deve quebrar segurando o botão");
        let total = g.inv.count("dirt") + g.drops.iter().filter(|d| d.item == "dirt").map(|d| d.count).sum::<u32>();
        assert_eq!(total, before + 1);
        // soltar o botão zera o progresso
        g.update(1.0 / 60.0, &Controls::default());
        assert_eq!(g.player.mine_progress, 0.0);
        assert!(g.player.mining.is_none());
    }

    #[test]
    fn trocar_de_item_cancela_mineracao() {
        let mut g = new_game(77);
        for _ in 0..40 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let tx = (g.player.cx() / TILE).floor() as i32;
        let ty = (g.player.feet() / TILE).floor() as i32 + 1;
        let maze = ((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE);
        let hold = Controls {
            primary: true,
            mouse_world: Some(maze),
            ..Default::default()
        };
        g.update(1.0 / 60.0, &hold);
        assert!(g.player.mine_progress > 0.0 || g.player.mining.is_some());
        // troca para a espada: mineração é cancelada
        g.selected = 1;
        g.update(1.0 / 60.0, &hold);
        assert!(g.player.mining.is_none());
        assert_eq!(g.player.mine_progress, 0.0);
    }

    #[test]
    fn colocar_e_minerar_bloco() {
        let mut g = new_game(5);
        for _ in 0..40 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        g.inv.add(&g.data, "planks", 5);
        // procura um espaço de ar apoiado perto do jogador
        let ptx = (g.player.cx() / TILE).floor() as i32;
        let pty = (g.player.cy() / TILE).floor() as i32;
        let mut spot = None;
        'outer: for dy in -4..=4 {
            for dx in -4..=4 {
                let (tx, ty) = (ptx + dx, pty + dy);
                if g.world.tile_i(tx, ty) == AIR {
                    let adj = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                        .iter()
                        .any(|(ax, ay)| g.world.tile_i(tx + ax, ty + ay) != AIR);
                    let px = tx as f32 * TILE;
                    let py = ty as f32 * TILE;
                    let overlaps = g.player.x < px + TILE
                        && g.player.x + PW > px
                        && g.player.y < py + TILE
                        && g.player.y + PH > py;
                    if adj && !overlaps {
                        spot = Some((tx, ty));
                        break 'outer;
                    }
                }
            }
        }
        let (tx, ty) = spot.expect("espaço para colocar bloco");
        let def = g.data.item("planks").unwrap().clone();
        g.try_place((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE, &def);
        assert_eq!(g.world.tile_i(tx, ty), PLANKS);
        assert_eq!(g.inv.count("planks"), 4);
    }

    #[test]
    fn espada_mata_slime_e_solta_item() {
        let mut g = new_game(9);
        for _ in 0..30 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        g.selected = 1; // espada de cobre
        let (w, h, hp, _, _) = EnemyKind::Slime.stats();
        let ex = g.player.x + 26.0;
        let ey = g.player.y + 16.0;
        g.enemies.push(Enemy {
            kind: EnemyKind::Slime,
            x: ex,
            y: ey,
            w,
            h,
            vx: 0.0,
            vy: 0.0,
            hp,
            max_hp: hp,
            on_ground: true,
            hurt_t: 0.0,
            anim: 0.0,
            ai_t: 5.0,
            facing: 1,
            hit_swing: 0,
        });
        let mut c = Controls::default();
        c.primary = true;
        c.mouse_world = Some((ex + w, ey));
        for _ in 0..120 {
            g.update(1.0 / 60.0, &c);
            // mantém o slime ao alcance da espada (o empurrão do golpe o afasta)
            let (px, py) = (g.player.x, g.player.y);
            if let Some(e) = g.enemies.first_mut() {
                e.x = px + 20.0;
                e.y = py + 14.0;
                e.vx = 0.0;
                e.vy = 0.0;
            }
        }
        assert!(g.enemies.is_empty(), "slime deveria ter morrido (hp restante: {:?})", g.enemies.iter().map(|e| e.hp).collect::<Vec<_>>());
        assert_eq!(g.stats.enemies_killed, 1);
        assert!(g.inv.count("gel") + g.drops.iter().filter(|d| d.item == "gel").map(|d| d.count).sum::<u32>() >= 1);
    }

    #[test]
    fn cristal_de_vida_aumenta_vida_maxima() {
        let mut g = new_game(11);
        for _ in 0..30 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        g.inv.slots[0] = Some(Stack::new("life_crystal", 3));
        g.selected = 0;
        let max0 = g.player.max_hp;
        let mut c = Controls::default();
        c.primary_pressed = true;
        c.primary = true;
        g.update(1.0 / 60.0, &c);
        assert_eq!(g.player.max_hp, max0 + 20);
        assert_eq!(g.inv.count("life_crystal"), 2);
        assert_eq!(g.stats.life_crystals, 1);
        // sobe até o limite de 400
        g.player.max_hp = 400 - 10;
        g.update(1.0 / 60.0, &c);
        assert_eq!(g.player.max_hp, 400 - 10, "não passa do limite");
        assert_eq!(g.inv.count("life_crystal"), 2);
    }

    #[test]
    fn espelho_magico_volta_ao_spawn_sem_gastar() {
        let mut g = new_game(31);
        for _ in 0..20 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let (sx, sy) = (g.world.spawn_x, g.world.spawn_y);
        g.inv.slots[0] = Some(Stack::new("magic_mirror", 1));
        g.selected = 0;
        // longe do spawn
        g.player.x = sx + 420.0;
        g.player.y = (sy - PH - 40.0).max(0.0);
        g.player.vx = 30.0;
        g.player.vy = 10.0;
        let mut c = Controls::default();
        c.primary_pressed = true;
        c.primary = true;
        c.mouse_world = Some((g.player.cx() + 40.0, g.player.cy()));
        g.update(1.0 / 60.0, &c);
        assert!((g.player.cx() - sx).abs() < 2.0, "deveria voltar ao spawn em x: {} vs {sx}", g.player.cx());
        assert!((g.player.y - (sy - PH - 2.0)).abs() < 12.0, "y após teleporte: {}", g.player.y);
        assert_eq!(g.inv.count("magic_mirror"), 1, "o espelho não é consumido");
        assert!(g.toasts.iter().any(|t| t.text.contains("Espelho Mágico")));
        assert!(g.player.invuln > 0.5);
    }

    fn setup_altar_combat(seed: u64) -> Game {
        let mut g = new_game(seed);
        let (ax, ay) = g.world.altar_tile.expect("altar das raízes");
        g.npcs.clear();
        g.enemies.clear();
        g.player.x = (ax as f32 + 2.0) * TILE;
        g.player.y = (ay as f32 + 1.0) * TILE - PH;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        g.player.facing = 1;
        g.player.on_ground = true;
        g.player.fall_peak = 0.0;
        g.player.invuln = 9999.0;
        g.player.dead = false;
        g.player.hp = g.player.max_hp as f32;
        g
    }

    #[test]
    fn altar_desperta_o_arauto_com_semente_antiga() {
        let mut g = setup_altar_combat(2024);
        let (ax, ay) = g.world.altar_tile.unwrap();
        assert_eq!(g.world.tile_i(ax as i32, ay as i32), ALTAR);
        // sem a Semente Antiga o altar só dá uma dica
        assert!(g.interact().is_none());
        assert!(g.boss.is_none(), "chefe não desperta sem semente");
        assert!(g.toasts.iter().any(|t| t.text.contains("Semente Antiga")));
        // com a semente, E no altar desperta o chefe e consome 1 semente
        g.inv.add(&g.data, "ancient_seed", 2);
        assert!(g.interact().is_none());
        let b = g.boss.as_ref().expect("chefe deveria acordar");
        assert_eq!(b.hp, BOSS_MAX_HP);
        assert_eq!(b.max_hp, BOSS_MAX_HP);
        assert_eq!(g.inv.count("ancient_seed"), 1, "consome exatamente 1 semente");
        assert!(g.toasts.iter().any(|t| t.text.contains("Arauto das Raízes")));
        // a semente aparece no baú da própria estrutura (e o chefe surge na câmara)
        assert!(g.world.chests.values().any(|c| c.items.iter().any(|it| it.item == "ancient_seed")));
        // interagir de novo com o chefe vivo não gasta outra semente
        assert!(g.interact().is_none());
        assert_eq!(g.inv.count("ancient_seed"), 1);
        assert!(g.toasts.iter().any(|t| t.text.contains("já está desperto")));
    }

    #[test]
    fn acessorio_coracao_de_raiz_aumenta_alcance_e_velocidade() {
        let mut g = new_game(77);
        for _ in 0..30 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let base_reach = g.reach_tiles();
        assert!((base_reach - g.data.config.reach).abs() < 0.001);
        g.enemies.clear();
        g.npcs.clear();
        g.inv.slots[0] = Some(Stack::new("root_heart", 1));
        g.selected = 0;
        let mut c = Controls::default();
        c.primary_pressed = true;
        c.primary = true;
        g.update(1.0 / 60.0, &c);
        assert!(g.player.equipment.has_accessory("root_heart"));
        assert!((g.reach_tiles() - (base_reach + 1.0)).abs() < 0.001, "alcance +1 bloco");
        assert_eq!(g.inv.count("root_heart"), 0, "acessório saiu do inventário para o espaço de equipar");
        assert!(g.player.equipment.has_accessory("root_heart"));
        assert!(g.toasts.iter().any(|t| t.text.contains("Coração de Raiz")));

        // velocidade: mesmo corredor plano, com e sem o acessório
        let (x0, fy) = (60usize, 200usize);
        carve_floor(&mut g, x0, 44, fy);
        let run = |g: &mut Game, acc: Option<&str>| -> f32 {
            if let Some(id) = acc {
                g.player.equipment.set_slot(EQUIP_ACC1, Some(id.to_string()));
            } else {
                g.player.equipment.set_slot(EQUIP_ACC1, None);
            }
            g.player.x = (x0 + 4) as f32 * TILE;
            g.player.y = fy as f32 * TILE - PH - 0.5;
            g.player.vx = 0.0;
            g.player.vy = 0.0;
            g.player.on_ground = true;
            g.player.fall_peak = 0.0;
            let mut c = Controls::default();
            c.right = true;
            for _ in 0..40 {
                g.update(1.0 / 60.0, &c);
            }
            g.player.x
        };
        let slow = run(&mut g, None);
        let fast = run(&mut g, Some("root_heart"));
        assert!(fast > slow + 4.0, "com acessório anda mais rápido: sem={slow}, com={fast}");

        // clicar de novo desequipa e devolve o acessório ao inventário
        g.player.equipment.set_slot(EQUIP_ACC1, Some("root_heart".into()));
        g.inv.slots[0] = Some(Stack::new("root_heart", 1));
        g.selected = 0;
        g.player.invuln = 9999.0;
        let mut c2 = Controls::default();
        c2.primary_pressed = true;
        g.update(1.0 / 60.0, &c2);
        assert!(!g.player.equipment.has_accessory("root_heart"), "segundo clique desequipa");
        assert_eq!(g.inv.count("root_heart"), 2, "as duas cópias voltam para o inventário");
        assert!((g.reach_tiles() - base_reach).abs() < 0.001);
    }

    #[test]
    fn arauto_usa_raizes_sementes_investida_e_fica_furioso() {
        let mut g = setup_altar_combat(2024);
        g.inv.add(&g.data, "ancient_seed", 1);
        assert!(g.interact().is_none());
        assert!(g.boss.is_some());
        // pula a introdução para testar os ataques
        if let Some(b) = g.boss.as_mut() {
            b.intro_t = 0.0;
            b.state = BossState::Idle;
            b.attack_cd = 0.0;
            b.next_attack = 0; // próximo ataque: Raízes
            b.hit_cd = 99.0;
            b.facing = -1;
        }
        // 1) Raízes saem do chão depois do aviso e machucam quem está parado em cima
        g.update(1.0 / 60.0, &Controls::default());
        assert_eq!(g.boss.as_ref().unwrap().state, BossState::Roots);
        let roots: Vec<&BossProj> = g.boss_projs.iter().filter(|p| p.kind == BossProjKind::Root).collect();
        assert!(roots.len() >= 3, "deveria criar várias raízes: {}", roots.len());
        assert!(roots.iter().all(|p| p.delay > 0.0), "raízes começam avisando");
        assert!(roots.iter().any(|p| (p.x - g.player.cx()).abs() < 12.0), "uma raiz sai sob o jogador");
        g.player.invuln = 0.0;
        g.player.hp = g.player.max_hp as f32;
        let mut root_hit = false;
        for _ in 0..80 {
            g.update(1.0 / 60.0, &Controls::default());
            if g.player.hp < g.player.max_hp as f32 {
                root_hit = true;
                break;
            }
        }
        assert!(root_hit, "as raízes deveriam acertar o jogador parado");
        assert!(g.boss_projs.iter().any(|p| p.kind == BossProjKind::Root && p.hit_player));

        // 2) Sementes: salva de projéteis em arco que some ao bater no chão
        g.boss_projs.clear();
        g.player.invuln = 9999.0;
        g.player.hp = g.player.max_hp as f32;
        g.player.x = (g.world.altar_tile.unwrap().0 as f32 + 2.0) * TILE;
        g.player.y = (g.world.altar_tile.unwrap().1 as f32 + 1.0) * TILE - PH;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        if let Some(b) = g.boss.as_mut() {
            b.x = (g.world.altar_tile.unwrap().0 as f32 + 9.0) * TILE;
            b.y = g.player.y;
            b.vx = 0.0;
            b.vy = 0.0;
            b.state = BossState::Idle;
            b.attack_cd = 0.0;
            b.next_attack = 2; // próximo ataque: Sementes
            b.hit_cd = 99.0;
            b.intro_t = 0.0;
        }
        g.update(1.0 / 60.0, &Controls::default());
        assert_eq!(g.boss.as_ref().unwrap().state, BossState::Seeds);
        let seeds: Vec<&BossProj> = g.boss_projs.iter().filter(|p| p.kind == BossProjKind::Seed).collect();
        assert_eq!(seeds.len(), 3, "três sementes por salva (normal)");
        assert!(seeds.iter().all(|p| p.vx.abs() > 20.0 && p.vy < 0.0), "sementes miram em arco");
        let mut seeds_gone = false;
        for _ in 0..220 {
            g.update(1.0 / 60.0, &Controls::default());
            if g.boss_projs.iter().all(|p| p.kind != BossProjKind::Seed) {
                seeds_gone = true;
                break;
            }
        }
        assert!(seeds_gone, "sementes deveriam sumir ao cair no chão");

        // 3) Investida: avança horizontalmente e atordoa ao bater na parede
        g.boss_projs.clear();
        g.player.invuln = 9999.0;
        let tx_altar = g.world.altar_tile.unwrap().0 as f32;
        if let Some(b) = g.boss.as_mut() {
            b.x = (tx_altar + 9.0) * TILE;
            b.y = (g.world.altar_tile.unwrap().1 as f32 + 1.0) * TILE - BOSS_H - 0.5;
            b.vx = 0.0;
            b.vy = 0.0;
            b.state = BossState::Idle;
            b.attack_cd = 0.0;
            b.next_attack = 1; // próximo ataque: Investida
            b.hit_cd = 99.0;
            b.facing = -1;
        }
        g.update(1.0 / 60.0, &Controls::default());
        assert_eq!(g.boss.as_ref().unwrap().state, BossState::ChargeWindup);
        let x0 = g.boss.as_ref().unwrap().x;
        let mut saw_charge = false;
        let mut max_speed = 0.0f32;
        let mut ends_stunned = false;
        for _ in 0..150 {
            g.update(1.0 / 60.0, &Controls::default());
            let b = g.boss.as_ref().unwrap();
            if b.state == BossState::Charge {
                saw_charge = true;
                max_speed = max_speed.max(b.vx.abs());
            }
            if saw_charge && b.state == BossState::Stunned {
                ends_stunned = true;
                break;
            }
        }
        assert!(saw_charge, "deveria entrar na investida");
        assert!(max_speed >= 350.0, "investida avança rápido: {max_speed}");
        assert!(ends_stunned, "bater na parede atordoa o chefe");
        let x1 = g.boss.as_ref().unwrap().x;
        assert!((x1 - x0).abs() > 60.0, "avançou horizontalmente: {x0} -> {x1}");

        // 4) Fúria com pouca vida: fica mais agressivo (ataques mais rápidos/fortes)
        if let Some(b) = g.boss.as_mut() {
            b.hp = 260; // 33% de 780
            b.state = BossState::Idle;
            b.attack_cd = 0.0;
            b.next_attack = 0;
            b.vx = 0.0;
            b.hit_cd = 99.0;
            b.intro_t = 0.0;
        }
        g.update(1.0 / 60.0, &Controls::default());
        let b = g.boss.as_ref().unwrap();
        assert!(b.rage, "deveria estar furioso com pouca vida");
        assert!(g.toasts.iter().any(|t| t.text.contains("furioso")));
        assert_eq!(b.state, BossState::Roots);
        assert!(b.state_t <= 1.05, "fúria encurta a duração do ataque: {}", b.state_t);
        let rage_roots = g.boss_projs.iter().filter(|p| p.kind == BossProjKind::Root).count();
        assert!(rage_roots >= 5, "fúria aumenta a quantidade de raízes: {rage_roots}");

        // se o jogador foge muito, o chefe recua e some
        if let Some(b) = g.boss.as_mut() {
            b.state = BossState::Idle;
        }
        g.player.x = (g.boss.as_ref().unwrap().cx() + 80.0 * TILE).min((g.world.w as f32 - 2.0) * TILE);
        g.update(1.0 / 60.0, &Controls::default());
        assert!(g.boss.is_none(), "chefe recua quando o jogador foge");
        assert!(g.toasts.iter().any(|t| t.text.contains("recuou")));
        assert!(g.boss_projs.is_empty());
    }

    #[test]
    fn derrotar_o_arauto_da_recompensas_e_arma_especial() {
        let mut g = setup_altar_combat(2024);
        g.inv.add(&g.data, "ancient_seed", 1);
        assert!(g.interact().is_none());
        let (ax, ay) = g.world.altar_tile.unwrap();
        if let Some(b) = g.boss.as_mut() {
            b.intro_t = 0.0;
            b.state = BossState::Idle;
            b.attack_cd = 99.0;
            b.hp = 1;
            b.facing = -1;
            b.x = g.player.x + 18.0;
            b.y = g.player.y;
            b.vx = 0.0;
            b.vy = 0.0;
            b.hit_swing = 0;
        }
        // golpe de espada com a Lâmina das Raízes
        g.inv.slots[0] = Some(Stack::new("root_blade", 1));
        g.selected = 0;
        g.player.facing = 1;
        g.player.swing_dir = 1;
        g.player.swing_t = SWING_TIME;
        g.player.swing_id = g.player.swing_id.wrapping_add(1);
        g.resolve_swing(35);
        assert!(g.boss.is_none(), "o chefe deveria ter sido derrotado");
        assert_eq!(g.stats.bosses_killed, 1);
        assert!(g.boss_projs.is_empty());
        let drop_sum = |g: &Game, item: &str| -> u32 {
            g.drops.iter().filter(|d| d.item == item).map(|d| d.count).sum()
        };
        // recompensas caem no chão: madeira, núcleo, acessório e essência
        assert!(drop_sum(&g, "corrupted_wood") >= 14, "madeira corrompida");
        assert!(drop_sum(&g, "root_core") >= 1, "núcleo de raiz");
        assert!(drop_sum(&g, "root_heart") >= 1, "acessório coração de raiz");
        assert!(drop_sum(&g, "root_essence") >= 2, "material da arma especial");
        assert!(g.toasts.iter().any(|t| t.text.contains("derrotado")));
        assert!(g.texts.iter().any(|t| t.text.contains("Derrotado")));

        // recolhe tudo (ímã) e forja a Lâmina das Raízes na bancada
        for _ in 0..150 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let total = |g: &Game, item: &str| -> u32 {
            g.inv.count(item) + g.drops.iter().filter(|d| d.item == item).map(|d| d.count).sum::<u32>()
        };
        assert!(total(&g, "corrupted_wood") >= 14);
        assert!(total(&g, "root_heart") == 1);
        assert!(total(&g, "root_essence") >= 2);
        assert!(total(&g, "root_core") >= 1);
        // limpa o inventário para a receita usar só as recompensas do chefe
        g.inv.slots = vec![None; crate::inventory::SLOTS];
        g.inv.add(&g.data, "corrupted_wood", 14);
        g.inv.add(&g.data, "root_essence", 2);
        g.inv.add(&g.data, "root_core", 1);
        // bancada por perto (dentro do alcance de estação: 6 blocos)
        g.player.x = (ax as f32 + 2.0) * TILE;
        g.player.y = (ay as f32 + 1.0) * TILE - PH;
        let (wx, wy) = (ax as i32 + 3, ay as i32);
        assert_eq!(g.world.tile_i(wx, wy), AIR);
        g.world.set(wx as usize, wy as usize, WORKBENCH);
        assert!(g.stations().contains(&"workbench"));
        let idx = g.data.recipes.iter().position(|r| r.out == "root_blade").expect("receita da Lâmina das Raízes");
        assert!(g.craft(idx).is_ok(), "deveria forjar a Lâmina das Raízes");
        assert_eq!(g.inv.count("root_blade"), 1);
        assert_eq!(g.inv.count("corrupted_wood"), 14 - 6);
        assert_eq!(g.inv.count("root_essence"), 0);
        assert_eq!(g.inv.count("root_core"), 0);
        // a Madeira Corrompida também é um bloco colocável
        let def = g.data.item("corrupted_wood").unwrap().clone();
        assert!(def.is_placeable());
        assert_eq!(tile_by_name(def.tile.as_deref().unwrap()), Some(DEAD_WOOD));
    }

    #[test]
    fn receita_do_invocador_so_libera_depois_de_matar_o_arauto() {
        let mut g = new_game(2024);
        g.npcs.clear();
        g.enemies.clear();
        let (x0, fy) = (60usize, 200usize);
        carve_floor(&mut g, x0, 16, fy);
        g.player.x = (x0 + 4) as f32 * TILE;
        g.player.y = fy as f32 * TILE - PH - 0.5;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        g.player.on_ground = true;
        g.player.invuln = 9999.0;
        g.world.set(x0 + 6, fy - 1, WORKBENCH);
        assert!(g.stations().contains(&"workbench"));
        g.inv.add(&g.data, "corrupted_wood", 4);
        g.inv.add(&g.data, "root_essence", 1);
        g.inv.add(&g.data, "mushroom", 2);
        let idx = g.data.recipes.iter().position(|r| r.out == "ancient_seed").expect("receita de invocação");
        let recipe = g.data.recipes[idx].clone();
        assert_eq!(recipe.unlock.as_deref(), Some("boss_kill"));
        // antes de matar o chefe: bloqueada, não consome nada
        assert!(!g.recipe_unlocked(&recipe));
        assert!(g.recipe_lock_text(&recipe).unwrap().contains("Arauto das Raízes"));
        let err = g.craft(idx).expect_err("receita deveria estar bloqueada");
        assert!(err.contains("Arauto das Raízes"), "mensagem de bloqueio: {err}");
        assert_eq!(g.inv.count("ancient_seed"), 0);
        assert_eq!(g.inv.count("corrupted_wood"), 4);
        assert_eq!(g.inv.count("root_essence"), 1);
        assert_eq!(g.inv.count("mushroom"), 2);
        // depois de derrotar o chefe uma vez: liberada e cria a Semente Antiga
        g.stats.bosses_killed = 1;
        assert!(g.recipe_unlocked(&recipe));
        assert!(g.recipe_lock_text(&recipe).is_none());
        assert!(g.craft(idx).is_ok(), "deveria criar a Semente Antiga");
        assert_eq!(g.inv.count("ancient_seed"), 1);
        assert_eq!(g.inv.count("corrupted_wood"), 0);
        assert_eq!(g.inv.count("root_essence"), 0);
        assert_eq!(g.inv.count("mushroom"), 0);
        // e a semente criada pode ser usada no altar para invocar de novo
        g.inv.add(&g.data, "ancient_seed", 0);
        assert_eq!(g.inv.count("ancient_seed"), 1);
        // outras receitas continuam liberadas desde o início
        assert!(g.data.recipes.iter().filter(|r| r.out != "ancient_seed").all(|r| g.recipe_unlocked(r)));
    }

    #[test]
    fn armaduras_tem_espacos_defesa_e_reduzem_dano() {
        let mut g = new_game(2024);
        g.npcs.clear();
        g.enemies.clear();
        let (x0, fy) = (60usize, 200usize);
        carve_floor(&mut g, x0, 16, fy);
        g.player.x = (x0 + 4) as f32 * TILE;
        g.player.y = fy as f32 * TILE - PH - 0.5;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        g.player.on_ground = true;
        g.player.invuln = 0.0;
        g.player.hp = 100.0;
        g.world.set(x0 + 6, fy - 1, WORKBENCH);

        // cada armadura só vai no espaço certo; acessório só nos dois de acessório
        assert!(g.equip_fits("copper_helmet", 0));
        assert!(g.equip_fits("copper_chestplate", 1));
        assert!(g.equip_fits("copper_leggings", 2));
        assert!(g.equip_fits("root_heart", 3));
        assert!(g.equip_fits("root_heart", 4));
        assert!(!g.equip_fits("copper_helmet", 1));
        assert!(!g.equip_fits("copper_helmet", 3));
        assert!(!g.equip_fits("root_heart", 0));
        assert!(!g.equip_fits("copper_pickaxe", 3));
        assert!(!g.equip_fits("wood", 0));
        assert!(g.is_equippable("gold_chestplate"));
        assert!(g.is_equippable("root_heart"));
        assert!(!g.is_equippable("root_blade"));
        assert_eq!(g.find_free_equip_slot("iron_helmet"), Some(0));
        assert_eq!(g.find_free_equip_slot("root_heart"), Some(3));

        // crafta o conjunto de cobre na bancada
        g.inv.slots = vec![None; crate::inventory::SLOTS];
        g.inv.add(&g.data, "copper_bar", 24);
        for id in ["copper_helmet", "copper_chestplate", "copper_leggings"] {
            let idx = g.data.recipes.iter().position(|r| r.out == id).unwrap_or_else(|| panic!("receita {id}"));
            assert!(g.craft(idx).is_ok(), "craftar {id}");
        }
        assert_eq!(g.inv.count("copper_helmet"), 1);
        assert_eq!(g.inv.count("copper_chestplate"), 1);
        assert_eq!(g.inv.count("copper_leggings"), 1);
        assert_eq!(g.inv.count("copper_bar"), 0);

        // sem armadura: dano cheio
        assert_eq!(g.armor_defense(), 0);
        g.hurt(20, g.player.cx() - 10.0);
        assert_eq!(g.player.hp, 80.0);
        // conjunto de cobre: defesa 1 + 2 + 1 = 4
        g.player.hp = 100.0;
        g.player.invuln = 0.0;
        g.player.equipment.set_slot(0, Some("copper_helmet".into()));
        g.player.equipment.set_slot(1, Some("copper_chestplate".into()));
        g.player.equipment.set_slot(2, Some("copper_leggings".into()));
        assert_eq!(g.armor_defense(), 4);
        g.hurt(20, g.player.cx() - 10.0);
        assert_eq!(g.player.hp, 84.0, "dano 20 - defesa 4");
        // dano mínimo de 1
        g.player.invuln = 0.0;
        g.player.hp = 50.0;
        g.hurt(2, g.player.cx() - 10.0);
        assert_eq!(g.player.hp, 49.0, "armadura forte não zera o dano");
        // ferro: 2 + 4 + 2 = 8; ouro: 3 + 5 + 3 = 11
        g.player.equipment.set_slot(0, Some("iron_helmet".into()));
        g.player.equipment.set_slot(1, Some("iron_chestplate".into()));
        g.player.equipment.set_slot(2, Some("iron_leggings".into()));
        assert_eq!(g.armor_defense(), 8);
        g.player.equipment.set_slot(0, Some("gold_helmet".into()));
        g.player.equipment.set_slot(1, Some("gold_chestplate".into()));
        g.player.equipment.set_slot(2, Some("gold_leggings".into()));
        assert_eq!(g.armor_defense(), 11);
        g.player.invuln = 0.0;
        g.player.hp = 100.0;
        g.hurt(20, g.player.cx() + 10.0);
        assert_eq!(g.player.hp, 91.0, "dano 20 - defesa 11 = 9 (100 - 9 = 91)");
        // dois espaços de acessório: ambos aceitam root_heart
        g.player.equipment.set_slot(EQUIP_ACC1, Some("root_heart".into()));
        assert!(g.player.equipment.has_accessory("root_heart"));
        assert_eq!(g.find_free_equip_slot("root_heart"), Some(EQUIP_ACC2));
        g.player.equipment.set_slot(EQUIP_ACC2, Some("root_heart".into()));
        assert_eq!(g.find_free_equip_slot("root_heart"), None);
        assert!(g.player.equipment.remove_accessory("root_heart"));
        assert_eq!(g.find_free_equip_slot("root_heart"), Some(EQUIP_ACC1));
    }

    #[test]
    fn craft_pela_estacao_proxima() {
        let mut g = new_game(12);
        for _ in 0..30 {
            g.update(1.0 / 60.0, &Controls::default());
        }
        let idx = g.data.recipes.iter().position(|r| r.out == "planks").unwrap();
        g.inv.add(&g.data, "wood", 2);
        assert!(g.craft(idx).is_ok());
        assert_eq!(g.inv.count("planks"), 2);
        // fornalha exige bancada por perto
        let fidx = g.data.recipes.iter().position(|r| r.out == "furnace").unwrap();
        g.inv.add(&g.data, "stone", 20);
        g.inv.add(&g.data, "torch", 3);
        g.inv.add(&g.data, "wood", 4);
        assert!(g.craft(fidx).is_err());
        // coloca uma bancada ao lado
        let tx = (g.player.cx() / TILE).floor() as i32 + 2;
        let ty = (g.player.feet() / TILE).floor() as i32 - 1;
        // procura tile de ar
        let mut placed = false;
        for dy in -3..=1 {
            if g.world.tile_i(tx, ty + dy) == AIR {
                g.world.set(tx as usize, (ty + dy) as usize, WORKBENCH);
                placed = true;
                break;
            }
        }
        assert!(placed);
        assert!(g.stations().contains(&"workbench"));
        assert!(g.craft(fidx).is_ok());
        assert_eq!(g.inv.count("furnace"), 1);
    }

    #[test]
    fn npc_se_muda_quando_condicao_e_atingida() {
        let mut g = new_game(21);
        assert_eq!(g.npcs.len(), 1);
        assert_eq!(g.npcs[0].id, "guide");
        g.inv.add(&g.data, "silver_coin", 10);
        g.npc_check_t = 0.0;
        g.update(1.0 / 60.0, &Controls::default());
        assert!(g.npcs.iter().any(|n| n.id == "merchant"), "mercador deveria ter chegado");
        assert!(g.toasts.iter().any(|t| t.text.contains("Mercador")));
        g.stats.life_crystals = 2;
        g.npc_check_t = 0.0;
        g.update(1.0 / 60.0, &Controls::default());
        assert!(g.npcs.iter().any(|n| n.id == "cleric"));
    }

    /// Cava um corredor reto em (x0..x0+largura, fy-5..=fy) com piso sólido em fy.
    fn carve_floor(g: &mut Game, x0: usize, largura: usize, fy: usize) {
        for x in x0..x0 + largura {
            for y in fy - 5..fy {
                g.world.set(x, y, AIR);
            }
            g.world.set(x, fy, STONE);
            for y in fy + 1..=fy + 3 {
                g.world.set(x, y, STONE);
            }
        }
    }

    #[test]
    fn moveis_sao_atravessaveis_e_da_para_subir_em_cima() {
        let mut g = new_game(4242);
        let (x0, fy) = (60usize, 200usize);
        carve_floor(&mut g, x0, 30, fy);
        // espaço livre extra acima do corredor para o pulo de teste não
        // esbarrar em rocha gerada pelo mundo
        for x in x0..x0 + 30 {
            for y in fy - 12..fy {
                g.world.set(x, y, AIR);
            }
        }
        // bancada e baú no piso do corredor
        let (wx, cx_chest) = (x0 + 8, x0 + 10);
        g.world.set(wx, fy - 1, WORKBENCH);
        g.world.set(cx_chest, fy - 1, CHEST);
        let floor_y = fy as f32 * TILE;
        let dt = 1.0 / 60.0;

        // 1) anda na horizontal através dos móveis sem bater
        let mut x = (x0 + 4) as f32 * TILE;
        let y = floor_y - PH;
        let mut hit = false;
        for _ in 0..60 {
            let r = move_body(&g.world, x, y, PW, PH, 135.0, 0.0, dt);
            x = r.x;
            hit |= r.hit_x;
            assert!(r.on_ground);
        }
        assert!(!hit, "não deveria colidir com móveis na horizontal");
        assert!(x > (cx_chest as f32 + 1.5) * TILE, "atravessou bancada e baú: x={}", x / TILE);

        // 2) caindo de cima, para em cima do móvel (topo em (fy-1)*TILE)
        for &tx in &[wx, cx_chest] {
            let mut x = tx as f32 * TILE + (TILE - PW) * 0.5;
            let mut y = (fy - 5) as f32 * TILE;
            let mut vy = 0.0;
            for _ in 0..90 {
                vy = (vy + 900.0 * dt).min(720.0);
                let r = move_body(&g.world, x, y, PW, PH, 0.0, vy, dt);
                x = r.x;
                y = r.y;
                vy = r.vy;
            }
            let top = (fy - 1) as f32 * TILE;
            assert!(y + PH <= top + 0.2, "deveria parar em cima do móvel: bottom={} topo={top}", y + PH);
            assert!((y + PH - top).abs() < 0.2, "em pé sobre o móvel: bottom={} topo={top}", y + PH);
        }

        // 3) pula de baixo para cima através de um móvel no ar (sem parar nele)
        g.world.set(wx, fy - 3, WORKBENCH);
        let mut x = wx as f32 * TILE + 0.5;
        let mut y = floor_y - PH;
        for i in 0..12 {
            let r = move_body(&g.world, x, y, PW, PH, 0.0, -300.0, dt);
            x = r.x;
            y = r.y;
            assert!(r.vy < 0.0, "quadro {i}: subir através do móvel não pode colidir (y={y})");
        }
        assert!(y + PH < (fy - 3) as f32 * TILE - 0.5, "deveria ter passado por cima do móvel no ar: bottom={}", y + PH);

        // 4) blocos comuns continuam sólidos na horizontal
        g.world.set(x0 + 14, fy - 1, STONE);
        let r = move_body(&g.world, (x0 + 12) as f32 * TILE, floor_y - PH, PW, PH, 135.0, 0.0, 0.1);
        assert!(r.hit_x && r.vx == 0.0, "pedra continua bloqueando");
        assert!(r.x + PW <= (x0 + 14) as f32 * TILE + 0.01, "parou antes da pedra: x={}", r.x);
    }

    #[test]
    fn bau_craftavel_guarda_itens_e_volta_ao_quebrar() {
        let mut g = new_game(77);
        let recipe = g.data.recipes.iter().find(|r| r.out == "chest").expect("receita de baú").clone();
        assert_eq!(recipe.station.as_deref(), Some("workbench"));
        assert!(recipe.needs.iter().any(|n| n.item == "planks") && recipe.needs.iter().any(|n| n.item == "iron_bar"));

        let (x0, fy) = (60usize, 200usize);
        carve_floor(&mut g, x0, 12, fy);
        let tx = (x0 + 5) as i32;
        let ty = (fy - 1) as i32;
        // jogador ao lado, longe dos NPCs da vila
        g.player.x = (x0 + 3) as f32 * TILE;
        g.player.y = (fy - 3) as f32 * TILE;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        g.npcs.clear();

        g.inv.slots = vec![None; crate::inventory::SLOTS];
        g.inv.add(&g.data, "chest", 1);
        let def = g.data.item("chest").cloned().unwrap();
        g.try_place((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE, &def);
        assert_eq!(g.world.tile_i(tx, ty), CHEST, "baú colocado");
        assert_eq!(g.inv.count("chest"), 0);
        let chest = g.world.chests.get(&(tx, ty)).expect("baú registrado no mundo");
        assert!(chest.items.is_empty(), "baú novo começa vazio");

        // guarda madeira dentro do baú e interage (E) perto dele
        g.world.chests.get_mut(&(tx, ty)).unwrap().items.push(Stack::new("wood", 5));
        g.player.x = tx as f32 * TILE;
        g.player.y = (ty - 1) as f32 * TILE;
        assert_eq!(g.interact(), None);
        assert_eq!(g.pending_chest, Some((tx, ty)), "E perto do baú pede para abrir");

        // quebrar o baú devolve o item baú e o conteúdo
        g.break_tile(tx, ty);
        assert_eq!(g.world.tile_i(tx, ty), AIR);
        assert!(!g.world.chests.contains_key(&(tx, ty)));
        assert_eq!(g.inv.count("chest"), 1, "baú volta para o inventário");
        let wood = g.inv.count("wood") + g.drops.iter().filter(|d| d.item == "wood").map(|d| d.count).sum::<u32>();
        assert_eq!(wood, 5, "conteúdo do baú é preservado");
    }

    #[test]
    fn aberto_para_ceu_e_salvavel() {
        let g = new_game(33);
        let dir = std::env::temp_dir().join(format!("mortalha-save-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::save::save_game(&dir, &g).unwrap();
        let g2 = crate::save::load_game(&dir).unwrap().expect("save deveria existir");
        assert_eq!(g.world.tiles, g2.world.tiles);
        assert_eq!(g.world.seed, g2.world.seed);
        assert_eq!(g.player.max_hp, g2.player.max_hp);
        assert_eq!(g.inv.slots.len(), g2.inv.slots.len());
        assert_eq!(g.world.chests.len(), g2.world.chests.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── Água: integração com mineração e construção ───────────────────────

    /// Cava uma sala retangular isolada por paredes de pedra dentro do mundo.
    fn caixa_isolada(g: &mut Game, x0: usize, y0: usize, w: usize, h: usize) {
        for x in x0 - 1..=x0 + w {
            for y in y0 - 1..=y0 + h {
                g.world.set(x, y, STONE);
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
    }

    fn simular_agua(g: &mut Game, passos: usize, fx: i32, fy: i32) {
        for _ in 0..passos {
            g.world.update_liquids(1.0 / 30.0, fx, fy);
        }
    }

    #[test]
    fn agua_flui_apos_minerar_bloco() {
        let mut g = new_game(2024);
        g.npcs.clear();
        g.enemies.clear();
        let (x0, y0, w, h) = (100usize, 180usize, 18usize, 12usize);
        caixa_isolada(&mut g, x0, y0, w, h);
        let yf = y0 + h - 1; // última linha interna, apoiada no piso de pedra
        let xp = x0 + 8; // parede divisória
        for y in yf - 6..=yf {
            g.world.set(xp, y, STONE);
        }
        // reservatório cheio à esquerda da divisória
        for x in x0..xp {
            g.world.set_water(x, yf, WATER_MAX);
        }
        let total = g.world.total_water();
        let fx = (xp as i32) - 2;
        let fy = (yf as i32) - 2;
        simular_agua(&mut g, 60, fx, fy);
        let direita_antes: u32 = (xp + 1..x0 + w).map(|x| g.world.water_level(x, yf) as u32).sum();
        assert_eq!(direita_antes, 0, "com a divisória intacta a direita fica seca");
        // minera o bloco de baixo da divisória: a água encontra um novo caminho
        g.break_tile(xp as i32, yf as i32);
        assert_eq!(g.world.tile_i(xp as i32, yf as i32), AIR, "bloco minerado");
        simular_agua(&mut g, 500, fx, fy);
        assert_eq!(g.world.total_water(), total, "conservação após minerar");
        let direita_depois: u32 = (xp + 1..x0 + w).map(|x| g.world.water_level(x, yf) as u32).sum();
        assert!(direita_depois > 0, "água deveria atravessar a passagem aberta");
        assert!(g.world.water_level(xp, yf) > 0, "a própria passagem recebe água");
        assert!(g.world.water_level(x0, yf) > 0, "o reservatório continua com água");
    }

    #[test]
    fn agua_respeita_blocos_construidos() {
        let mut g = new_game(2024);
        g.npcs.clear();
        g.enemies.clear();
        let (x0, y0, w, h) = (100usize, 180usize, 14usize, 10usize);
        caixa_isolada(&mut g, x0, y0, w, h);
        let yf = y0 + h - 1;
        let xb = x0 + 8; // bloco que será construído no caminho da água
        // posiciona o jogador ao alcance, em pé no piso da sala
        let piso = (yf + 1) as f32 * TILE;
        g.player.x = (x0 as f32 + 4.5) * TILE - PW * 0.5;
        g.player.y = piso - PH - 0.01;
        g.player.vx = 0.0;
        g.player.vy = 0.0;
        g.player.on_ground = true;
        g.inv.slots = vec![None; crate::inventory::SLOTS];
        g.inv.add(&g.data, "stone", 1);
        let def = g.data.item("stone").cloned().expect("item pedra");
        g.try_place((xb as f32 + 0.5) * TILE, (yf as f32 + 0.5) * TILE, &def);
        assert_eq!(g.world.tile_i(xb as i32, yf as i32), STONE, "bloco construído pelo jogador");
        assert_eq!(g.inv.count("stone"), 0, "bloco consumido do inventário");
        // água no lado esquerdo, restrita pelo bloco recém-construído
        g.world.set_water(x0 + 1, yf, WATER_MAX);
        g.world.set_water(x0 + 2, yf, WATER_MAX);
        let total = g.world.total_water();
        simular_agua(&mut g, 700, (x0 + 4) as i32, (yf - 2) as i32);
        assert_eq!(g.world.total_water(), total, "conservação com bloco construído");
        assert_eq!(g.world.tile_i(xb as i32, yf as i32), STONE, "bloco permanece sólido");
        assert!(g.world.water_level(xb - 1, yf) > 0, "água se acumula de encontro ao bloco");
        for x in xb..x0 + w {
            for y in y0..=yf {
                assert_eq!(g.world.water_level(x, y), 0, "água não pode atravessar o bloco em ({x},{y})");
            }
        }
    }

}
