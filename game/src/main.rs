//! Mortalha — jogo (Rust + Lua).
//! Ponto de entrada: linha de comando, janela (eframe/egui), laço principal,
//! entrada do jogador e modo de captura de telas (`--capture <dir>`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod data;
mod game;
mod inventory;
mod render;
mod save;
mod skins;
mod sprites;
mod theme;
mod ui;
mod world;

use game::{Controls, Game};
use render::Camera;
use sprites::Atlas;
use std::path::PathBuf;
use std::time::Instant;
use ui::{Dialogue, UiState};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const GAME_TITLE: &str = "Mortalha";

// ─────────────────────────────────────────────────────────────────────────────
// Linha de comando
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Default)]
struct Args {
    help: bool,
    version: bool,
    capture_dir: Option<PathBuf>,
    seed: Option<u64>,
    save_dir: Option<PathBuf>,
    error: Option<String>,
}

fn help_text() -> String {
    format!(
        "Mortalha {VERSION} — jogo de aventura e sobrevivência 2D (Rust + Lua)\n\
         \n\
         USO:\n\
         \x20 mortalha [OPÇÕES]\n\
         \n\
         OPÇÕES:\n\
         \x20 -h, --help            mostra esta ajuda e sai\n\
         \x20 -V, --version         mostra a versão e sai\n\
         \x20 --capture <dir>       gera capturas de tela automaticamente em <dir> e sai\n\
         \x20 --seed <n>            semente do mundo no modo de captura (padrão: 2024)\n\
         \x20 --save-dir <dir>      diretório de saves (ou variável MORTALHA_SAVE_DIR)\n\
         \n\
         CONTROLES:\n\
         \x20 A / D ou setas         andar\n\
         \x20 Espaço / W / seta cima pular\n\
         \x20 Mouse esquerdo         minerar (picareta), atacar (espada) ou usar (poção/cristal)\n\
         \x20 Mouse direito          colocar bloco ou tocha\n\
         \x20 1–0 / roda do mouse    selecionar item do atalho\n\
         \x20 I / Tab                inventário e criação\n\
         \x20 E                      conversar / abrir baú / avançar diálogo\n\
         \x20 F5                     salvar rapidamente\n\
         \x20 Esc                    pausar / fechar janelas\n\
         \n\
         SAVES:\n\
         \x20 $MORTALHA_SAVE_DIR  →  $MORTALHA_HOME/data/save  →  ~/.local/share/mortalha/save\n"
    )
}

fn parse_args<I: IntoIterator<Item = String>>(it: I) -> Args {
    let mut a = Args::default();
    let mut it = it.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => a.help = true,
            "-V" | "--version" => a.version = true,
            "--capture" => match it.next() {
                Some(v) if !v.starts_with("--") => a.capture_dir = Some(PathBuf::from(v)),
                _ => a.error = Some("--capture exige um diretório".into()),
            },
            "--seed" => match it.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(v) => a.seed = Some(v),
                None => a.error = Some("--seed exige um número inteiro".into()),
            },
            "--save-dir" => match it.next() {
                Some(v) if !v.starts_with("--") => a.save_dir = Some(PathBuf::from(v)),
                _ => a.error = Some("--save-dir exige um diretório".into()),
            },
            // O launcher repassa a própria versão ao iniciar o jogo; é só informativo.
            "--launcher-version" => {
                let _ = it.next();
            }
            other => {
                if other.starts_with("--capture=") {
                    a.capture_dir = Some(PathBuf::from(&other["--capture=".len()..]));
                } else if other.starts_with("--seed=") {
                    match other["--seed=".len()..].parse::<u64>() {
                        Ok(v) => a.seed = Some(v),
                        Err(_) => a.error = Some("--seed exige um número inteiro".into()),
                    }
                } else if other.starts_with("--save-dir=") {
                    a.save_dir = Some(PathBuf::from(&other["--save-dir=".len()..]));
                } else if other.starts_with("--launcher-version=") {
                    // informativo: o launcher avisa qual versão dele iniciou o jogo
                } else {
                    a.error = Some(format!("opção desconhecida: {other} (use --help)"));
                }
            }
        }
    }
    a
}

fn main() {
    let args = parse_args(std::env::args().skip(1));
    if let Some(err) = &args.error {
        eprintln!("erro: {err}");
        std::process::exit(2);
    }
    if args.help {
        print!("{}", help_text());
        return;
    }
    if args.version {
        println!("mortalha {VERSION}");
        return;
    }
    if let Some(dir) = &args.save_dir {
        std::env::set_var("MORTALHA_SAVE_DIR", dir);
    }
    if let Err(e) = run_gui(args) {
        eprintln!("erro: {e}");
        std::process::exit(1);
    }
}

fn run_gui(args: Args) -> Result<(), String> {
    let capture_dir = args.capture_dir.clone();
    let capture_seed = args.seed.unwrap_or(2024);

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(GAME_TITLE)
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 600.0])
        .with_resizable(true)
        .with_app_id("mortalha");
    if capture_dir.is_some() {
        viewport = viewport.with_position([0.0, 0.0]);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        centered: capture_dir.is_none(),
        ..Default::default()
    };

    eframe::run_native(
        GAME_TITLE,
        native_options,
        Box::new(move |cc| {
            let app = App::new(&cc.egui_ctx, capture_dir, capture_seed);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("falha ao abrir a janela: {e}"))?;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// Modo de captura de tela
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CapStage {
    Menu,
    Skins,
    StartNew,
    Gameplay,
    InventoryPrep,
    DialoguePrep,
    HellPrep,
    CavePrep,
    PausePrep,
    ChestPrep,
    SwordPrep,
    MinePrep,
    AltarPrep,
    BossPrep,
    AguaPrep,
    AguaFluindo,
    AguaFluxo,
    Done,
}

struct Capture {
    dir: PathBuf,
    seed: u64,
    stage: CapStage,
    entered: f32,
    shot_pending: bool,
    pending_name: Option<&'static str>,
    after_shot: Option<CapStage>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Aplicação
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Menu,
    Playing,
}

struct App {
    atlas: Atlas,
    screen: Screen,
    game: Option<Game>,
    cam: Option<Camera>,
    ui_state: UiState,
    skins: skins::Skins,
    skins_ui: ui::SkinsUi,
    seed_input: String,
    name_input: String,
    menu_error: Option<String>,
    save_dir: PathBuf,
    worlds: Vec<save::WorldInfo>,
    confirm_delete: Option<usize>,
    current_slot: usize,
    world_name: String,
    time: f32,
    last: Instant,
    capture: Option<Capture>,
    capture_controls: Option<Controls>,
    /// Local (tile x, y) da cena de água na caverna durante o modo de captura.
    water_demo: Option<(i32, i32)>,
}

fn make_dialogue(g: &Game, npc_idx: usize) -> Option<Dialogue> {
    let npc = g.npcs.get(npc_idx)?;
    let def = g.data.npc(&npc.id)?;
    let mut lines: Vec<String> = Vec::new();
    if !def.greeting.is_empty() {
        lines.push(def.greeting.clone());
    }
    lines.extend(def.dialogue.iter().cloned());
    if lines.is_empty() {
        lines.push("...".into());
    }
    Some(Dialogue {
        npc_id: def.id.clone(),
        npc_name: def.name.clone(),
        lines,
        line: 0,
        char_t: 0.0,
    })
}

/// Escolhe o baú de caverna usado nas capturas (mesmo critério em todas as cenas).
fn cave_chest_spot(g: &Game) -> Option<(i32, i32)> {
    let mut spots: Vec<(i32, i32)> = g
        .world
        .chests
        .keys()
        .copied()
        .filter(|&(tx, ty)| {
            ty > 150
                && ty < (world::HELL_Y as i32 - 8)
                && tx > 12
                && (tx as usize) < g.world.w - 12
                && g.world.tile_i(tx, ty) == world::CHEST
        })
        .collect();
    spots.sort();
    if spots.is_empty() {
        spots = g
            .world
            .chests
            .keys()
            .copied()
            .filter(|&(tx, ty)| ty < world::HELL_Y as i32 - 4 && g.world.tile_i(tx, ty) == world::CHEST)
            .collect();
        spots.sort();
    }
    spots.get(spots.len() / 2).copied()
}

impl App {
    fn new(ctx: &eframe::egui::Context, capture_dir: Option<PathBuf>, capture_seed: u64) -> Self {
        theme::setup(ctx);
        let skins = skins::Skins::load(skins::skins_dir());
        let atlas = Atlas::build_with(ctx, &skins.atlas_sprites());
        let save_dir = save::save_dir();
        let mut app = App {
            atlas,
            screen: Screen::Menu,
            game: None,
            cam: None,
            ui_state: UiState::default(),
            skins,
            skins_ui: ui::SkinsUi::default(),
            seed_input: String::new(),
            name_input: String::new(),
            menu_error: None,
            save_dir,
            worlds: Vec::new(),
            confirm_delete: None,
            current_slot: 1,
            world_name: "Mundo 1".to_string(),
            time: 0.0,
            last: Instant::now(),
            capture: capture_dir.map(|dir| Capture {
                dir,
                seed: capture_seed,
                stage: CapStage::Menu,
                entered: 0.0,
                shot_pending: false,
                pending_name: None,
                after_shot: None,
            }),
            capture_controls: None,
            water_demo: None,
        };
        app.refresh_worlds();
        app
    }

    fn refresh_worlds(&mut self) {
        // arquiva saves de formato antigo (mundo de tamanho antigo) para não
        // ficarem como um mundo quebrado no seletor
        let mut archived: Option<String> = None;
        for w in save::list_worlds(&self.save_dir) {
            if let Some(err) = &w.error {
                if err.starts_with(save::OLD_SAVE_PREFIX) {
                    if let Some(b) = save::archive_old_slot(&self.save_dir, w.slot) {
                        archived = Some(b.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                    }
                }
            }
        }
        if let Some(name) = archived {
            self.menu_error = Some(format!(
                "Seu save de uma versão anterior foi guardado como {name}; o mundo mudou nesta atualização, comece um mundo novo."
            ));
        }
        self.worlds = save::list_worlds(&self.save_dir);
    }

    fn snap_camera(&mut self, ctx: &eframe::egui::Context) {
        if let Some(g) = self.game.as_ref() {
            let rect = ctx.screen_rect();
            self.cam = Some(Camera::new(g, rect));
        }
    }

    fn start_new_game(&mut self, seed: u64, name: &str, ctx: &eframe::egui::Context) {
        let slot = save::next_slot(&self.save_dir);
        let g = Game::new(seed);
        let clean = name.trim();
        self.world_name = if clean.is_empty() { format!("Mundo {slot}") } else { clean.to_string() };
        self.current_slot = slot;
        if let Err(e) = save::save_game_slot(&self.save_dir, slot, &g, Some(&self.world_name)) {
            self.menu_error = Some(format!("Não foi possível salvar o novo mundo: {e}"));
        }
        self.game = Some(g);
        self.screen = Screen::Playing;
        self.ui_state = UiState::default();
        self.menu_error = None;
        self.confirm_delete = None;
        self.name_input.clear();
        self.seed_input.clear();
        self.snap_camera(ctx);
    }

    fn play_world(&mut self, slot: usize, ctx: &eframe::egui::Context) -> Result<(), String> {
        match save::load_world(&self.save_dir, slot)? {
            Some((g, name)) => {
                self.current_slot = slot;
                self.world_name = name
                    .map(|n| n.trim().to_string())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("Mundo {slot}"));
                self.game = Some(g);
                self.screen = Screen::Playing;
                self.ui_state = UiState::default();
                self.menu_error = None;
                self.confirm_delete = None;
                self.snap_camera(ctx);
                Ok(())
            }
            None => Err(format!("Mundo {slot} não encontrado")),
        }
    }

    fn save_current(&self) -> Result<(), String> {
        match self.game.as_ref() {
            Some(g) => save::save_game_slot(&self.save_dir, self.current_slot, g, Some(&self.world_name)),
            None => Ok(()),
        }
    }

    fn save_now(&mut self, show_toast: bool) {
        let res = self.save_current();
        match res {
            Ok(()) => {
                if show_toast {
                    if let Some(g) = self.game.as_mut() {
                        let msg = g.data.s("saved").to_string();
                        g.toast(msg);
                    }
                }
                self.refresh_worlds();
            }
            Err(e) => {
                if let Some(g) = self.game.as_mut() {
                    g.toast(format!("Erro ao salvar: {e}"));
                }
            }
        }
    }

    fn back_to_menu(&mut self) {
        self.screen = Screen::Menu;
        self.game = None;
        self.cam = None;
        self.ui_state = UiState::default();
        self.confirm_delete = None;
        self.refresh_worlds();
    }

    fn prompt_for(g: &Game) -> Option<String> {
        let px = g.player.cx();
        let py = g.player.cy();
        for n in &g.npcs {
            let d = (((n.x + n.w * 0.5) - px).powi(2) + ((n.y + n.h * 0.5) - py).powi(2)).sqrt();
            if d < 44.0 {
                return Some(g.data.s("npc_talk").to_string());
            }
        }
        let ptx = (px / world::TILE).floor() as i32;
        let pty = (py / world::TILE).floor() as i32;
        // Altar das Raízes (chefe)
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (tx, ty) = (ptx + dx, pty + dy);
                if g.world.tile_i(tx, ty) == world::ALTAR {
                    let d = (((tx as f32 + 0.5) * world::TILE - px).powi(2)
                        + ((ty as f32 + 0.5) * world::TILE - py).powi(2))
                    .sqrt();
                    if d < 44.0 {
                        let key = if g.boss.is_some() {
                            "altar_active"
                        } else if g.inv.count("ancient_seed") > 0 {
                            "altar_awaken"
                        } else {
                            "altar_dormant"
                        };
                        return Some(g.data.s(key).to_string());
                    }
                }
            }
        }
        for dy in -2..=2 {
            for dx in -2..=2 {
                if g.world.tile_i(ptx + dx, pty + dy) == world::CHEST {
                    let d = (((ptx + dx) as f32 + 0.5) * world::TILE - px).powi(2)
                        + (((pty + dy) as f32 + 0.5) * world::TILE - py).powi(2);
                    if d.sqrt() < 42.0 {
                        return Some(g.data.s("chest_open").to_string());
                    }
                }
            }
        }
        None
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Capturas de tela
    // ─────────────────────────────────────────────────────────────────────────

    fn on_screenshot(&mut self, image: &eframe::egui::ColorImage) {
        let Some(cap) = self.capture.as_mut() else {
            return;
        };
        if !cap.shot_pending {
            return;
        }
        cap.shot_pending = false;
        let name = cap.pending_name.take().unwrap_or("captura.png");
        let path = cap.dir.join(name);
        let _ = std::fs::create_dir_all(&cap.dir);
        let [w, h] = image.size;
        let mut buf = Vec::with_capacity(w * h * 4);
        for px in &image.pixels {
            buf.extend_from_slice(&px.to_array());
        }
        let _ = image::save_buffer(&path, &buf, w as u32, h as u32, image::ExtendedColorType::Rgba8);
    }

    fn on_cap_enter(&mut self, stage: CapStage, ctx: &eframe::egui::Context) {
        match stage {
            CapStage::Skins => {
                self.skins_ui.open = true;
                self.skins_ui.error = None;
                self.skins_ui.info = None;
            }
            CapStage::StartNew => {
                self.skins_ui.open = false;
                let seed = self.capture.as_ref().map(|c| c.seed).unwrap_or(2024);
                self.start_new_game(seed, "", ctx);
            }
            CapStage::InventoryPrep => {
                if let Some(g) = self.game.as_mut() {
                    let grants: [(&str, u32); 34] = [
                        ("wood", 24),
                        ("planks", 30),
                        ("sand", 12),
                        ("glass", 8),
                        ("iron_ore", 16),
                        ("gold_ore", 8),
                        ("hellstone_ore", 6),
                        ("copper_bar", 6),
                        ("iron_bar", 5),
                        ("gold_bar", 3),
                        ("hellstone_bar", 2),
                        ("gel", 14),
                        ("mushroom", 4),
                        ("herb", 3),
                        ("silver_coin", 14),
                        ("healing_potion", 2),
                        ("life_crystal", 1),
                        ("iron_pickaxe", 1),
                        ("gold_sword", 1),
                        ("molten_pickaxe", 1),
                        ("molten_sword", 1),
                        ("magic_mirror", 1),
                        ("copper_ore", 24),
                        ("corrupted_wood", 14),
                        ("ancient_seed", 1),
                        ("root_core", 1),
                        ("root_essence", 2),
                        ("root_blade", 1),
                        ("iron_helmet", 1),
                        ("iron_chestplate", 1),
                        ("iron_leggings", 1),
                        ("gold_helmet", 1),
                        ("gold_chestplate", 1),
                        ("gold_leggings", 1),
                    ];
                    for (item, n) in grants {
                        if g.data.item(item).is_some() {
                            g.inv.add(&g.data, item, n);
                        }
                    }
                    g.selected = 0;
                    // deixa o conjunto de cobre vestido e o acessório equipado na foto
                    g.player.equipment = game::Equipment::new();
                    g.player.equipment.set_slot(0, Some("copper_helmet".into()));
                    g.player.equipment.set_slot(1, Some("copper_chestplate".into()));
                    g.player.equipment.set_slot(2, Some("copper_leggings".into()));
                    g.player.equipment.set_slot(game::EQUIP_ACC1, Some("root_heart".into()));
                }
                self.ui_state.inventory_open = true;
            }
            CapStage::DialoguePrep => {
                self.ui_state.inventory_open = false;
                if let Some(g) = self.game.as_mut() {
                    if let Some(npc) = g.npcs.iter().find(|n| n.id == "guide").cloned() {
                        g.player.x = npc.x - 24.0;
                        g.player.y = npc.y;
                        g.player.vx = 0.0;
                        g.player.vy = 0.0;
                        g.player.facing = 1;
                        g.player.on_ground = true;
                        g.player.fall_peak = g.player.y;
                        g.player.invuln = 9999.0;
                    }
                }
                self.snap_camera(ctx);
                if let Some(g) = self.game.as_mut() {
                    let idx = g.interact();
                    if let Some(i) = idx {
                        let mut d = make_dialogue(g, i);
                        if let Some(d) = d.as_mut() {
                            // pula a saudação e mostra uma dica completa
                            if d.lines.len() > 1 {
                                d.line = 1;
                            }
                            d.char_t = 0.0;
                        }
                        self.ui_state.dialogue = d;
                    }
                }
            }
            CapStage::HellPrep => {
                self.ui_state.dialogue = None;
                self.ui_state.inventory_open = false;
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    // torre de tijolos de obsidiana no Inferno: baú no centro (x0+4, base-1)
                    let mut tower: Option<(i32, i32)> = None;
                    for &(tx, ty) in g.world.chests.keys() {
                        if ty >= world::HELL_Y as i32 && g.world.tile_i(tx, ty) == world::CHEST {
                            if tower.map(|t| (ty, tx) < (t.1, t.0)).unwrap_or(true) {
                                tower = Some((tx, ty));
                            }
                        }
                    }
                    if let Some((cx, cy)) = tower {
                        let base = (cy + 1) as usize;
                        let x0 = (cx - 4) as usize;
                        let w = g.world.w;
                        let h = g.world.h;
                        // tochas nas paredes internas e no chão
                        for (tx, ty, tile) in [
                            (x0 + 1, base - 3, world::TORCH),
                            (x0 + 7, base - 3, world::TORCH),
                            (x0 + 7, base - 1, world::TORCH),
                        ] {
                            if tx < w && ty < h && g.world.get(tx, ty) == world::AIR {
                                g.world.set(tx, ty, tile);
                            }
                        }
                        g.player.x = (x0 + 6) as f32 * world::TILE + 2.0;
                        g.player.y = base as f32 * world::TILE - game::PH - 0.5;
                        g.player.vx = 0.0;
                        g.player.vy = 0.0;
                        g.player.facing = -1;
                        g.player.on_ground = true;
                        g.player.fall_peak = g.player.y;
                        g.player.invuln = 9999.0;
                        g.player.dead = false;
                        g.player.hp = g.player.max_hp as f32;
                        g.enemies.clear();
                        g.world.recompute_light();
                    }
                    equip(&mut g.inv.slots, 1, "molten_sword");
                    g.selected = 1;
                }
                self.snap_camera(ctx);
            }
            CapStage::CavePrep => {
                self.ui_state.dialogue = None;
                if let Some(g) = self.game.as_mut() {
                    let mut spots: Vec<(i32, i32)> = g
                        .world
                        .chests
                        .keys()
                        .copied()
                        .filter(|&(tx, ty)| {
                            ty > 150
                                && ty < (world::HELL_Y as i32 - 8)
                                && tx > 12
                                && (tx as usize) < g.world.w - 12
                                && g.world.tile_i(tx, ty) == world::CHEST
                        })
                        .collect();
                    spots.sort();
                    if spots.is_empty() {
                        // fallback: qualquer baú fora do Inferno
                        spots = g
                            .world
                            .chests
                            .keys()
                            .copied()
                            .filter(|&(tx, ty)| ty < world::HELL_Y as i32 - 4 && g.world.tile_i(tx, ty) == world::CHEST)
                            .collect();
                        spots.sort();
                    }
                    if let Some(&(tx, ty)) = spots.get(spots.len() / 2) {
                        let w = g.world.w;
                        let h = g.world.h;
                        // abre uma pequena gruta ao redor do baú
                        for dy in -4..=0 {
                            for dx in -6..=6 {
                                let (x, y) = (tx + dx, ty + dy);
                                if x < 1 || y < 1 || x as usize >= w - 1 || y as usize >= h - 1 {
                                    continue;
                                }
                                if (x, y) != (tx, ty) && g.world.tile_i(x, y) != world::CHEST {
                                    g.world.set(x as usize, y as usize, world::AIR);
                                }
                            }
                        }
                        // garante chão sólido
                        for dx in -6..=6i32 {
                            let (x, y) = (tx + dx, ty + 1);
                            if x >= 1 && y >= 1 && (x as usize) < w - 1 && (y as usize) < h - 1 {
                                let t = g.world.tile_i(x, y);
                                if t == world::AIR || t == world::WATER || t == world::LAVA {
                                    g.world.set(x as usize, y as usize, world::STONE);
                                }
                            }
                        }
                        // tochas no chão
                        for dx in [-4i32, 3] {
                            let (x, y) = (tx + dx, ty);
                            if x >= 1 && (x as usize) < w - 1 && (ty as usize) < h && g.world.tile_i(x, y) == world::AIR {
                                g.world.set(x as usize, ty as usize, world::TORCH);
                            }
                        }
                        g.player.x = (tx as f32 - 1.5) * world::TILE;
                        g.player.y = (ty + 1) as f32 * world::TILE - game::PH - 0.5;
                        g.player.vx = 0.0;
                        g.player.vy = 0.0;
                        g.player.facing = 1;
                        g.player.on_ground = true;
                        g.player.fall_peak = g.player.y;
                        g.player.invuln = 9999.0;
                        g.player.dead = false;
                        g.player.hp = (g.player.max_hp as f32 * 0.72).max(1.0);
                        g.enemies.clear();
                        g.world.recompute_light();
                    }
                    equip(&mut g.inv.slots, 0, "iron_pickaxe");
                    g.selected = 0;
                }
                self.snap_camera(ctx);
            }
            CapStage::AltarPrep => {
                // vista da estrutura na superfície: árvore morta + raízes enormes
                self.ui_state.dialogue = None;
                self.ui_state.inventory_open = false;
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    g.enemies.clear();
                    g.boss = None;
                    g.boss_projs.clear();
                    if g.world.altar_tile.is_none() {
                        g.world.find_altar_in_tiles();
                    }
                    if let Some((ax, _ay)) = g.world.altar_tile {
                        let tx = (ax + 3).min(g.world.w - 3);
                        let sy = g.world.surface_at[tx];
                        let mut ty = sy;
                        while ty + 3 < g.world.h {
                            let here = world::tile_def(g.world.tile_i(tx as i32, ty as i32)).solid;
                            // raízes decorativas (ROOT) não são sólidas e podem passar por cima do chão
                            let up1 = !world::tile_def(g.world.tile_i(tx as i32, ty as i32 - 1)).solid;
                            let up2 = !world::tile_def(g.world.tile_i(tx as i32, ty as i32 - 2)).solid;
                            if here && up1 && up2 {
                                break;
                            }
                            ty += 1;
                        }
                        g.player.x = tx as f32 * world::TILE + world::TILE * 0.5 - game::PW * 0.5;
                        g.player.y = ty as f32 * world::TILE - game::PH - 0.5;
                        g.player.vx = 0.0;
                        g.player.vy = 0.0;
                        g.player.facing = -1;
                        g.player.on_ground = true;
                        g.player.fall_peak = 0.0;
                        g.player.invuln = 9999.0;
                        g.player.dead = false;
                        g.player.hp = g.player.max_hp as f32;
                        equip(&mut g.inv.slots, 0, "iron_pickaxe");
                        g.selected = 0;
                        g.world.recompute_light();
                    }
                }
                self.snap_camera(ctx);
            }
            CapStage::BossPrep => {
                self.ui_state.dialogue = None;
                self.ui_state.inventory_open = false;
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    if g.world.altar_tile.is_none() {
                        g.world.find_altar_in_tiles();
                    }
                    if let Some((ax, ay)) = g.world.altar_tile {
                        let floor_y = (ay as f32 + 1.0) * world::TILE;
                        // tochas para iluminar a câmara do altar na foto
                        for dx in [-12i32, -6, 5, 12] {
                            let tx = ax as i32 + dx;
                            let ty = ay as i32;
                            if tx > 1 && ty > 1 && (tx as usize) < g.world.w - 1 && g.world.tile_i(tx, ty) == world::AIR {
                                g.world.set(tx as usize, ty as usize, world::TORCH);
                            }
                        }
                        g.player.x = (ax as f32 - 2.0) * world::TILE;
                        g.player.y = floor_y - game::PH - 0.5;
                        g.player.vx = 0.0;
                        g.player.vy = 0.0;
                        g.player.facing = 1;
                        g.player.on_ground = true;
                        g.player.fall_peak = 0.0;
                        g.player.invuln = 9999.0;
                        g.player.dead = false;
                        g.player.hp = g.player.max_hp as f32;
                        g.enemies.clear();
                        g.summon_boss(ax as i32, ay as i32);
                        if let Some(b) = g.boss.as_mut() {
                            // posiciona o chefe um pouco mais perto e olhando para o jogador
                            b.state = game::BossState::Roots;
                            b.intro_t = 0.0;
                            b.facing = -1;
                            b.attack_cd = 1.0;
                        }
                        g.boss_capture_attacks();
                        equip(&mut g.inv.slots, 1, "root_blade");
                        g.selected = 1;
                        g.world.recompute_light();
                    }
                }
                self.snap_camera(ctx);
            }
            CapStage::PausePrep => {
                self.ui_state.pause_open = true;
            }
            CapStage::ChestPrep => {
                self.ui_state.pause_open = false;
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    // procura um tile de ar apoiado em sólido perto do jogador para o baú
                    let ptx = (g.player.cx() / world::TILE).floor() as i32;
                    let pty = (g.player.feet() / world::TILE).floor() as i32;
                    let mut spot: Option<(i32, i32)> = None;
                    'procura: for dx in [-2i32, 2, -3, 3, -1, 1] {
                        for dy in [-1i32, -2, 0] {
                            let (tx, ty) = (ptx + dx, pty + dy);
                            if tx > 1
                                && ty > 1
                                && (tx as usize) < g.world.w - 1
                                && (ty as usize) < g.world.h - 2
                                && g.world.tile_i(tx, ty) == world::AIR
                                && world::tile_def(g.world.tile_i(tx, ty + 1)).solid
                            {
                                spot = Some((tx, ty));
                                break 'procura;
                            }
                        }
                    }
                    if let Some((tx, ty)) = spot {
                        g.world.set(tx as usize, ty as usize, world::CHEST);
                        g.world.chests.insert(
                            (tx, ty),
                            world::Chest {
                                items: vec![
                                    crate::inventory::Stack::new("wood", 24),
                                    crate::inventory::Stack::new("iron_bar", 5),
                                    crate::inventory::Stack::new("healing_potion", 2),
                                    crate::inventory::Stack::new("torch", 9),
                                ],
                            },
                        );
                        self.ui_state.open_chest(g, tx, ty);
                    }
                }
            }
            CapStage::SwordPrep => {
                if self.ui_state.chest.is_some() {
                    if let Some(g) = self.game.as_mut() {
                        self.ui_state.close_chest(g);
                    }
                }
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    // coloca uma espada no atalho para o golpe aparecer
                    let sword = g.inv.slots.iter().position(|s| {
                        s.as_ref()
                            .map(|st| g.data.item(&st.item).map(|d| d.kind == "sword").unwrap_or(false))
                            .unwrap_or(false)
                    });
                    if let Some(i) = sword {
                        if i >= inventory::HOTBAR {
                            g.inv.slots.swap(i, 1);
                            g.selected = 1;
                        } else {
                            g.selected = i;
                        }
                    }
                }
            }
            CapStage::MinePrep => {
                if let Some(g) = self.game.as_mut() {
                    // usa a picareta de cobre (mais lenta, dá tempo de capturar a animação)
                    if let Some(pi) = g.inv.slots.iter().position(|s| s.as_ref().map(|st| st.item == "copper_pickaxe").unwrap_or(false)) {
                        if pi >= inventory::HOTBAR {
                            g.inv.slots.swap(pi, 0);
                            g.selected = 0;
                        } else {
                            g.selected = pi;
                        }
                    }
                    let tx = (g.player.cx() / world::TILE).floor() as i32;
                    let ty = ((g.player.feet() + 2.0) / world::TILE).floor() as i32;
                    if tx > 0 && ty > 0 && (tx as usize) < g.world.w - 1 && (ty as usize) < g.world.h - 1 {
                        g.world.set(tx as usize, ty as usize, world::STONE);
                    }
                }
            }
            CapStage::AguaPrep => {
                // Demonstração em uma caverna real (mesma câmara do baú da
                // captura 06): reservatório elevado com superfície parcial,
                // represado por uma parede de pedra que será minerada.
                self.ui_state.dialogue = None;
                self.ui_state.inventory_open = false;
                self.ui_state.pause_open = false;
                self.ui_state.chest = None;
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                    g.enemies.clear();
                    g.boss = None;
                    g.boss_projs.clear();
                    let Some((tx, ty)) = cave_chest_spot(g) else { return };
                    self.water_demo = Some((tx, ty));
                    let w = g.world.w;
                    let h = g.world.h;
                    let ok = |x: i32, y: i32| x > 1 && y > 1 && (x as usize) < w - 1 && (y as usize) < h - 1;
                    // remove o baú e abre a câmara da bacia na caverna real
                    g.world.chests.remove(&(tx, ty));
                    for x in tx - 7..=tx + 3 {
                        for y in ty - 5..=ty {
                            if ok(x, y) {
                                g.world.set(x as usize, y as usize, world::AIR);
                            }
                        }
                    }
                    // piso contínuo e parede esquerda: a bacia é selada em
                    // todos os lados para a água não escoar para cavernas fundas
                    for x in tx - 8..=tx + 5 {
                        if ok(x, ty + 1) {
                            g.world.set(x as usize, (ty + 1) as usize, world::STONE);
                        }
                    }
                    for y in ty - 6..=ty + 1 {
                        if ok(tx - 8, y) {
                            g.world.set((tx - 8) as usize, y as usize, world::STONE);
                        }
                    }
                    // reservatório elevado: teto, prateleira e paredes (dique à direita)
                    for x in tx - 7..=tx - 2 {
                        if ok(x, ty - 6) {
                            g.world.set(x as usize, (ty - 6) as usize, world::STONE);
                        }
                        if ok(x, ty - 3) {
                            g.world.set(x as usize, (ty - 3) as usize, world::STONE);
                        }
                    }
                    for y in ty - 6..=ty - 3 {
                        if ok(tx - 7, y) {
                            g.world.set((tx - 7) as usize, y as usize, world::STONE);
                        }
                        if ok(tx - 2, y) {
                            g.world.set((tx - 2) as usize, y as usize, world::STONE);
                        }
                    }
                    // coluna de queda livre do dique até a bacia
                    for y in ty - 5..=ty {
                        if ok(tx - 1, y) {
                            g.world.set((tx - 1) as usize, y as usize, world::AIR);
                        }
                    }
                    // degrau seco à direita para o jogador assistir à água passar
                    for x in tx + 4..=tx + 5 {
                        if ok(x, ty) {
                            g.world.set(x as usize, ty as usize, world::STONE);
                        }
                        if ok(x, ty + 1) {
                            g.world.set(x as usize, (ty + 1) as usize, world::STONE);
                        }
                    }
                    // tochas acima do nível da poça (não bloqueiam o escoamento)
                    for (x, y) in [(tx - 4, ty - 2), (tx + 2, ty - 2)] {
                        if ok(x, y) {
                            g.world.set(x as usize, y as usize, world::TORCH);
                        }
                    }
                    // água: camada inferior cheia e superior com quantidade
                    // parcial (1800 unidades enchem ~64% da bacia de 11 tiles)
                    for x in tx - 6..=tx - 3 {
                        if ok(x, ty - 4) {
                            g.world.set_water(x as usize, (ty - 4) as usize, world::WATER_MAX);
                        }
                        if ok(x, ty - 5) {
                            g.world.set_water(x as usize, (ty - 5) as usize, 195);
                        }
                    }
                    // jogador em cima do degrau, olhando para a água
                    g.player.x = (tx as f32 + 4.5) * world::TILE - game::PW * 0.5;
                    g.player.y = ty as f32 * world::TILE - game::PH - 0.05;
                    g.player.vx = 0.0;
                    g.player.vy = 0.0;
                    g.player.facing = -1;
                    g.player.on_ground = true;
                    g.player.fall_peak = 0.0;
                    g.player.invuln = 9999.0;
                    g.player.dead = false;
                    g.player.hp = g.player.max_hp as f32;
                    equip(&mut g.inv.slots, 0, "iron_pickaxe");
                    g.selected = 0;
                    g.world.recompute_light();
                }
                self.snap_camera(ctx);
            }
            CapStage::AguaFluindo => {
                // Mina o bloco de baixo do dique: a água encontra o caminho,
                // cai em cascata e se espalha pelo piso da caverna.
                if let Some((tx, ty)) = self.water_demo {
                    if let Some(g) = self.game.as_mut() {
                        g.break_tile(tx - 2, ty - 4);
                        g.toasts.clear();
                        g.player.invuln = 9999.0;
                    }
                }
            }
            _ => {}
        }
    }

    fn capture_tick(&mut self, ctx: &eframe::egui::Context) {
        let Some(cap) = self.capture.as_ref() else {
            return;
        };
        if cap.shot_pending {
            return;
        }
        let (stage, entered, after) = (cap.stage, cap.entered, cap.after_shot);
        let now = self.time;
        if let Some(next) = after {
            if let Some(cap) = self.capture.as_mut() {
                cap.after_shot = None;
                cap.stage = next;
                cap.entered = now;
            }
            self.on_cap_enter(next, ctx);
            return;
        }
        let dt = now - entered;
        let mut request: Option<(&'static str, CapStage)> = None;
        let mut next: Option<CapStage> = None;
        let mut close = false;
        let mut ctrl: Option<Controls> = None;

        match stage {
            CapStage::Menu => {
                if dt > 0.9 {
                    request = Some(("01-menu.png", CapStage::Skins));
                }
            }
            CapStage::Skins => {
                if dt > 0.7 {
                    request = Some(("11-skins.png", CapStage::StartNew));
                }
            }
            CapStage::StartNew => {
                if dt > 0.15 {
                    next = Some(CapStage::Gameplay);
                }
            }
            CapStage::Gameplay => {
                // segura "direita" até a captura para o personagem aparecer andando
                ctrl = Some(Controls {
                    right: true,
                    ..Default::default()
                });
                if dt > 1.9 {
                    request = Some(("02-jogo.png", CapStage::InventoryPrep));
                }
            }
            CapStage::InventoryPrep => {
                if dt > 0.55 {
                    request = Some(("03-inventario.png", CapStage::DialoguePrep));
                }
            }
            CapStage::DialoguePrep => {
                if dt > 1.5 {
                    request = Some(("04-dialogo.png", CapStage::HellPrep));
                }
            }
            CapStage::HellPrep => {
                if dt > 1.3 {
                    request = Some(("05-inferno.png", CapStage::CavePrep));
                }
            }
            CapStage::CavePrep => {
                if dt > 1.3 {
                    request = Some(("06-caverna.png", CapStage::PausePrep));
                }
            }
            CapStage::PausePrep => {
                if dt > 0.45 {
                    request = Some(("07-pausa.png", CapStage::ChestPrep));
                }
            }
            CapStage::ChestPrep => {
                if dt > 0.55 {
                    request = Some(("08-bau.png", CapStage::SwordPrep));
                }
            }
            CapStage::SwordPrep => {
                // espada: golpe para a direita (aparece o quadro de ataque)
                if let Some(g) = self.game.as_ref() {
                    ctrl = Some(Controls {
                        primary: true,
                        primary_pressed: true,
                        mouse_world: Some((g.player.cx() + 28.0, g.player.cy())),
                        ..Default::default()
                    });
                }
                if dt > 0.2 {
                    request = Some(("09-espada.png", CapStage::MinePrep));
                }
            }
            CapStage::MinePrep => {
                // picareta: minerando o bloco de pedra logo abaixo dos pés
                if let Some(g) = self.game.as_ref() {
                    let tx = (g.player.cx() / world::TILE).floor() as i32;
                    let ty = ((g.player.feet() + 2.0) / world::TILE).floor() as i32;
                    ctrl = Some(Controls {
                        primary: true,
                        primary_pressed: true,
                        mouse_world: Some(((tx as f32 + 0.5) * world::TILE, (ty as f32 + 0.5) * world::TILE)),
                        ..Default::default()
                    });
                }
                if dt > 0.19 {
                    request = Some(("10-picareta.png", CapStage::AltarPrep));
                }
            }
            CapStage::AltarPrep => {
                if dt > 0.8 {
                    request = Some(("13-estrutura.png", CapStage::BossPrep));
                }
            }
            CapStage::BossPrep => {
                // chefe no ataque de Raízes com sementes no ar (foto de divulgação)
                if dt > 0.74 {
                    request = Some(("12-boss.png", CapStage::AguaPrep));
                }
            }
            CapStage::AguaPrep => {
                if dt > 0.5 {
                    request = Some(("14-agua-antes.png", CapStage::AguaFluindo));
                }
            }
            CapStage::AguaFluindo => {
                // captura a água no meio do fluxo: cascata ativa e poça se formando
                if dt > 1.1 {
                    request = Some(("15-agua-durante.png", CapStage::AguaFluxo));
                }
            }
            CapStage::AguaFluxo => {
                // deixa a água assentar e captura o resultado final
                if dt > 2.9 {
                    request = Some(("16-agua-depois.png", CapStage::Done));
                }
            }
            CapStage::Done => {
                if dt > 0.3 {
                    close = true;
                }
            }
        }

        self.capture_controls = ctrl;

        if let Some((name, after)) = request {
            // as capturas de jogo não devem mostrar avisos antigos (mudanças de NPC etc.)
            if matches!(name, "02-jogo.png" | "05-inferno.png" | "06-caverna.png" | "08-bau.png" | "09-espada.png" | "10-picareta.png" | "12-boss.png" | "13-estrutura.png" | "14-agua-antes.png" | "15-agua-durante.png" | "16-agua-depois.png") {
                if let Some(g) = self.game.as_mut() {
                    g.toasts.clear();
                }
            }
            if let Some(cap) = self.capture.as_mut() {
                cap.shot_pending = true;
                cap.pending_name = Some(name);
                cap.after_shot = Some(after);
            }
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Screenshot(eframe::egui::UserData::default()));
        }
        if let Some(stage) = next {
            if let Some(cap) = self.capture.as_mut() {
                cap.stage = stage;
                cap.entered = now;
            }
            self.on_cap_enter(stage, ctx);
        }
        if close {
            if let Some(cap) = self.capture.as_mut() {
                cap.stage = CapStage::Done;
            }
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Entrada do jogador
    // ─────────────────────────────────────────────────────────────────────────

    fn read_controls(&self, ctx: &eframe::egui::Context, rect: eframe::egui::Rect) -> Controls {
        use eframe::egui::{Key, Rect};
        let over_ui = ctx.is_pointer_over_area();
        let info = ctx.input(|i| {
            (
                i.key_down(Key::A) || i.key_down(Key::ArrowLeft),
                i.key_down(Key::D) || i.key_down(Key::ArrowRight),
                i.key_down(Key::Space) || i.key_down(Key::ArrowUp) || i.key_down(Key::W),
                i.key_down(Key::S) || i.key_down(Key::ArrowDown),
                i.pointer.hover_pos(),
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
            )
        });
        let (left, right, jump, down, hover, p_down, s_down, p_press, s_press) = info;
        let mouse_world = match (hover, self.cam) {
            (Some(pos), Some(cam)) => {
                let screen = Rect::from_min_size(rect.min, rect.size());
                if screen.contains(pos) && !over_ui {
                    Some(cam.to_world(rect, pos))
                } else {
                    None
                }
            }
            _ => None,
        };
        let allow = mouse_world.is_some();
        Controls {
            left,
            right,
            jump,
            down,
            mouse_world,
            primary: p_down && allow,
            secondary: s_down && allow,
            primary_pressed: p_press && allow,
            secondary_pressed: s_press && allow,
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // Laço principal
    // ─────────────────────────────────────────────────────────────────────────

    fn step_game(&mut self, ctx: &eframe::egui::Context, dt: f32, rect: eframe::egui::Rect) {
        use eframe::egui::Key;
        if self.game.is_none() {
            return;
        }

        // eventos de interface que não dependem de estar em jogo
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));

        // tela de skins aberta (pausa o jogo e ignora o resto da entrada)
        if self.skins_ui.open {
            if pressed(Key::Escape) {
                self.skins_ui.open = false;
            }
            return;
        }

        let modal_dialogue = self.ui_state.dialogue.is_some();
        let modal_inventory = self.ui_state.inventory_open;
        let modal_chest = self.ui_state.chest.is_some();
        let modal_pause = self.ui_state.pause_open;

        if modal_dialogue {
            let advance = pressed(Key::E) || pressed(Key::Enter) || pressed(Key::Space);
            let close = pressed(Key::Escape);
            if let Some(d) = self.ui_state.dialogue.as_mut() {
                d.char_t += dt;
            }
            if advance {
                ui::advance_dialogue(&mut self.ui_state);
            } else if close {
                self.ui_state.dialogue = None;
            }
            return;
        }

        if modal_inventory {
            if pressed(Key::Escape) || pressed(Key::I) || pressed(Key::Tab) {
                if let Some(g) = self.game.as_mut() {
                    self.ui_state.return_held(g);
                }
                self.ui_state.inventory_open = false;
            } else {
                // teclas 1-0 escolhem o espaço do atalho mesmo com o inventário aberto
                let digits = [
                    Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5,
                    Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0,
                ];
                for (i, k) in digits.iter().enumerate() {
                    if pressed(*k) {
                        if let Some(g) = self.game.as_mut() {
                            g.selected = i;
                            self.ui_state.hotbar_pulse = 0.0;
                        }
                    }
                }
            }
            return;
        }

        if modal_chest {
            if pressed(Key::Escape) || pressed(Key::E) || pressed(Key::I) || pressed(Key::Tab) {
                if let Some(g) = self.game.as_mut() {
                    self.ui_state.close_chest(g);
                }
            } else {
                let digits = [
                    Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5,
                    Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0,
                ];
                for (i, k) in digits.iter().enumerate() {
                    if pressed(*k) {
                        if let Some(g) = self.game.as_mut() {
                            g.selected = i;
                            self.ui_state.hotbar_pulse = 0.0;
                        }
                    }
                }
            }
            return;
        }

        if modal_pause {
            if pressed(Key::Escape) {
                self.ui_state.pause_open = false;
            }
            return;
        }

        // atalhos globais
        if pressed(Key::Escape) {
            self.ui_state.pause_open = true;
            return;
        }
        if pressed(Key::I) || pressed(Key::Tab) {
            self.ui_state.inventory_open = true;
            return;
        }
        if pressed(Key::F5) {
            self.save_now(true);
        }

        let over_ui = ctx.is_pointer_over_area();

        // seleção do atalho: teclas 1-0 e roda do mouse
        {
            let digits = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
                Key::Num0,
            ];
            let mut chosen: Option<usize> = None;
            for (i, k) in digits.iter().enumerate() {
                if pressed(*k) {
                    chosen = Some(i);
                }
            }
            // usa o delta bruto (um "clique" da roda = um evento só); o
            // smooth_scroll_delta se reparte por vários quadros e fazia a
            // hotbar dar a volta inteira com um único giro
            let scroll = ctx.input(|i| i.raw_scroll_delta.y);
            if chosen.is_none() && scroll.abs() > 0.4 && !over_ui {
                if let Some(g) = self.game.as_ref() {
                    let cur = g.selected % inventory::HOTBAR;
                    let next = if scroll < 0.0 {
                        (cur + 1) % inventory::HOTBAR
                    } else {
                        (cur + inventory::HOTBAR - 1) % inventory::HOTBAR
                    };
                    chosen = Some(next);
                }
            }
            if let Some(i) = chosen {
                let changed = self.game.as_ref().map(|g| g.selected != i).unwrap_or(false);
                if changed {
                    if let Some(g) = self.game.as_mut() {
                        g.selected = i;
                    }
                    self.ui_state.hotbar_pulse = 0.0;
                }
            }
        }

        // interagir (E): conversa com NPC ou abre o baú próximo
        if pressed(Key::E) {
            let mut open_chest: Option<(i32, i32)> = None;
            if let Some(g) = self.game.as_mut() {
                if g.player.dead {
                    return;
                }
                let idx = g.interact();
                if let Some(i) = idx {
                    let d = make_dialogue(g, i);
                    self.ui_state.dialogue = d;
                    return;
                }
                open_chest = g.pending_chest.take();
            }
            if let Some((tx, ty)) = open_chest {
                if let Some(g) = self.game.as_mut() {
                    if !g.world.chests.contains_key(&(tx, ty)) {
                        g.world.chests.insert((tx, ty), world::Chest { items: Vec::new() });
                    }
                    self.ui_state.open_chest(g, tx, ty);
                }
                return;
            }
        }

        // controles de movimento e mouse
        let controls = if self.capture.is_some() {
            self.capture_controls.take().unwrap_or_default()
        } else {
            self.read_controls(ctx, rect)
        };

        if let Some(g) = self.game.as_mut() {
            g.update(dt, &controls);
        }
        if let Some(cam) = self.cam.as_mut() {
            if let Some(g) = self.game.as_ref() {
                cam.follow(g, rect, dt);
            }
        }
        self.ui_state.hotbar_pulse += dt;
    }

    fn draw_playing(&mut self, ctx: &eframe::egui::Context, dt: f32) {
        use eframe::egui::{self, Frame};
        let rect = ctx.screen_rect();

        if self.cam.is_none() {
            self.snap_camera(ctx);
        }
        let Some(cam) = self.cam else {
            return;
        };
        let Some(g) = self.game.as_mut() else {
            return;
        };
        g.world.ensure_light();

        // cursor no mundo
        let cursor_world = if self.capture.is_some() {
            None
        } else {
            let over_ui = ctx.is_pointer_over_area();
            ctx.input(|i| i.pointer.hover_pos())
                .filter(|p| rect.contains(*p) && !over_ui)
                .map(|p| cam.to_world(rect, p))
        };

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::BG_DEEP))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let painter = ui.painter().clone();
                render::draw_world(&painter, r, g, &cam, &self.atlas, self.time, cursor_world, cursor_world.is_some(), self.skins.active_skin());
            });

        // dica de interação
        let prompt = if self.ui_state.dialogue.is_none() && !self.ui_state.pause_open && !g.player.dead {
            App::prompt_for(g)
        } else {
            None
        };

        // HUD
        if !self.ui_state.inventory_open && self.ui_state.chest.is_none() && self.ui_state.dialogue.is_none() {
            ui::draw_hud(ctx, g, &self.atlas, &mut self.ui_state, prompt.as_deref());
        }

        // morte
        if g.player.dead {
            ui::draw_death(ctx, g, self.time);
        }

        // diálogo
        let mut advance_dialog = false;
        if let Some(d) = self.ui_state.dialogue.as_ref() {
            if ui::draw_dialogue(ctx, &self.atlas, d) {
                advance_dialog = true;
            }
        }
        if advance_dialog {
            ui::advance_dialogue(&mut self.ui_state);
        }

        // inventário + criação
        if self.ui_state.inventory_open {
            if ui::draw_inventory(ctx, g, &self.atlas, &mut self.ui_state) {
                self.ui_state.inventory_open = false;
            }
        }

        // baú aberto (guardar/pegar itens)
        if self.ui_state.chest.is_some() {
            ui::draw_chest(ctx, g, &self.atlas, &mut self.ui_state);
        }

        // pausa
        if self.ui_state.pause_open {
            match ui::draw_pause(ctx, g) {
                ui::PauseAction::None => {}
                ui::PauseAction::Resume => self.ui_state.pause_open = false,
                ui::PauseAction::Skins => {
                    self.skins_ui.open = true;
                    self.skins_ui.error = None;
                    self.skins_ui.info = None;
                }
                ui::PauseAction::Save => {
                    let res = self.save_current();
                    match res {
                        Ok(()) => {
                            if let Some(g) = self.game.as_mut() {
                                let msg = g.data.s("saved").to_string();
                                g.toast(msg);
                            }
                            self.refresh_worlds();
                        }
                        Err(e) => {
                            if let Some(g) = self.game.as_mut() {
                                g.toast(format!("Erro ao salvar: {e}"));
                            }
                        }
                    }
                }
                ui::PauseAction::SaveQuit => {
                    self.ui_state.pause_open = false;
                    self.save_now(false);
                    self.back_to_menu();
                }
            }
        }
        // tela de skins por cima de tudo (aberta pela pausa)
        if self.skins_ui.open {
            let action = ui::draw_skins(ctx, &self.skins, &mut self.skins_ui, &self.atlas, self.time);
            self.handle_skins_action(ctx, action);
        }
        let _ = dt;
    }

    fn rebuild_atlas(&mut self, ctx: &eframe::egui::Context) {
        self.atlas = Atlas::build_with(ctx, &self.skins.atlas_sprites());
    }

    fn handle_skins_action(&mut self, ctx: &eframe::egui::Context, action: ui::SkinsAction) {
        use ui::SkinsAction;
        match action {
            SkinsAction::None => {}
            SkinsAction::Close => {
                self.skins_ui.open = false;
            }
            SkinsAction::Use(id) => match self.skins.set_active(&id) {
                Ok(()) => {
                    self.skins_ui.error = None;
                    self.skins_ui.info = Some(format!("Skin ativa: {}", self.skins.active_name()));
                }
                Err(e) => {
                    self.skins_ui.error = Some(e);
                    self.skins_ui.info = None;
                }
            },
            SkinsAction::Import { path, name } => {
                // .gif = animação de corrida aplicada à skin em uso;
                // .zip/.png/pasta = skin nova
                let clean = path.trim().trim_matches('"').trim();
                let is_gif = clean.to_ascii_lowercase().ends_with(".gif");
                let result = if is_gif {
                    let active = self.skins.active.clone();
                    self.skins.apply_run_gif(&active, &path)
                } else {
                    self.skins.import_from_input(&path, &name)
                };
                match result {
                    Ok(msg) => {
                        self.rebuild_atlas(ctx);
                        self.skins_ui.error = None;
                        self.skins_ui.info = Some(msg);
                        self.skins_ui.path_input.clear();
                        self.skins_ui.name_input.clear();
                        self.skins_ui.confirm_remove = None;
                    }
                    Err(e) => {
                        self.skins_ui.error = Some(e);
                        self.skins_ui.info = None;
                    }
                }
            }
            SkinsAction::Remove(id) => {
                self.skins_ui.confirm_remove = None;
                match self.skins.remove(&id) {
                    Ok(msg) => {
                        self.rebuild_atlas(ctx);
                        self.skins_ui.error = None;
                        self.skins_ui.info = Some(msg);
                    }
                    Err(e) => {
                        self.skins_ui.error = Some(e);
                        self.skins_ui.info = None;
                    }
                }
            }
            SkinsAction::OpenFolder => match self.skins.open_folder() {
                Ok(()) => {
                    self.skins_ui.error = None;
                    self.skins_ui.info = Some(format!("Pasta aberta: {}", self.skins.dir.display()));
                }
                Err(e) => {
                    self.skins_ui.error = Some(e);
                    self.skins_ui.info = None;
                }
            },
        }
    }
}

/// Troca o item do espaço do atalho com o slot onde `item` estiver (se existir),
/// e seleciona o espaço.
fn equip(slots: &mut [Option<inventory::Stack>], slot: usize, item: &str) {
    if slots.get(slot).map(|s| s.as_ref().map(|s| s.item == item).unwrap_or(false)).unwrap_or(false) {
        return;
    }
    if let Some(idx) = slots.iter().position(|s| s.as_ref().map(|s| s.item == item).unwrap_or(false)) {
        if slot < slots.len() {
            slots.swap(slot, idx);
        }
    }
}

/// Converte o texto da semente em número: vazio sorteia; número vira ele mesmo;
/// qualquer outro texto vira uma semente determinística (hash FNV-1a).
fn seed_from_input(text: &str) -> u64 {
    let text = text.trim();
    if text.is_empty() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5EED);
        return nanos ^ 0x9E37_79B9_7F4A_7C15;
    }
    match text.parse::<u64>() {
        Ok(n) => n,
        Err(_) => {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in text.bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            h
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        let raw_dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let dt = raw_dt.clamp(0.0, 0.05);
        self.time += dt;

        // capturas recebidas do backend
        let shots: Vec<std::sync::Arc<eframe::egui::ColorImage>> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    eframe::egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
                .collect()
        });
        for img in &shots {
            self.on_screenshot(img);
        }

        // roteiro de captura
        if self.capture.is_some() {
            self.capture_tick(ctx);
        }

        let rect = ctx.screen_rect();

        match self.screen {
            Screen::Menu => {
                if self.skins_ui.open && ctx.input(|i| i.key_pressed(eframe::egui::Key::Escape)) {
                    self.skins_ui.open = false;
                }
                let mut name = self.name_input.clone();
                let mut seed = self.seed_input.clone();
                let action = ui::draw_menu(
                    ctx,
                    &self.worlds,
                    self.confirm_delete,
                    &mut name,
                    &mut seed,
                    VERSION,
                    self.time,
                    self.menu_error.as_deref(),
                );
                self.name_input = name;
                self.seed_input = seed;
                match action {
                    ui::MenuAction::None => {}
                    ui::MenuAction::Play(slot) => {
                        if let Err(e) = self.play_world(slot, ctx) {
                            self.menu_error = Some(format!("Não foi possível carregar o mundo: {e}"));
                            self.refresh_worlds();
                        }
                    }
                    ui::MenuAction::AskDelete(slot) => {
                        self.confirm_delete = Some(slot);
                    }
                    ui::MenuAction::CancelDelete => {
                        self.confirm_delete = None;
                    }
                    ui::MenuAction::Delete(slot) => {
                        self.confirm_delete = None;
                        match save::delete_world(&self.save_dir, slot) {
                            Ok(()) => {
                                if self.current_slot == slot {
                                    self.current_slot = 1;
                                }
                                self.menu_error = None;
                                self.refresh_worlds();
                            }
                            Err(e) => self.menu_error = Some(e),
                        }
                    }
                    ui::MenuAction::NewWorld => {
                        let seed = seed_from_input(&self.seed_input);
                        let name = self.name_input.trim().to_string();
                        self.start_new_game(seed, &name, ctx);
                    }
                    ui::MenuAction::Skins => {
                        self.skins_ui.open = true;
                        self.skins_ui.error = None;
                    }
                    ui::MenuAction::Quit => {
                        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                    }
                }
                if self.skins_ui.open {
                    let action = ui::draw_skins(ctx, &self.skins, &mut self.skins_ui, &self.atlas, self.time);
                    self.handle_skins_action(ctx, action);
                }
            }
            Screen::Playing => {
                self.step_game(ctx, dt, rect);
                self.draw_playing(ctx, dt);
            }
        }

        ctx.request_repaint();
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcoes_do_launcher_sao_aceitas() {
        let a = parse_args(["--launcher-version=0.1.0".to_string(), "--seed=7".into()]);
        assert!(a.error.is_none());
        assert_eq!(a.seed, Some(7));
        let b = parse_args(["--launcher-version".into(), "0.1.1".into()]);
        assert!(b.error.is_none());
        let c = parse_args(["--desconhecida".into()]);
        assert!(c.error.is_some());
        let d = parse_args(["--capture".into(), "/tmp/x".into(), "--save-dir".into(), "/tmp/s".into()]);
        assert!(d.error.is_none());
        assert!(d.capture_dir.is_some());
        assert!(d.save_dir.is_some());
    }

    #[test]
    fn semente_do_menu_e_deterministica() {
        assert_eq!(seed_from_input("123"), 123);
        assert_eq!(seed_from_input(" 123 "), 123);
        assert_eq!(seed_from_input("abc"), seed_from_input("abc"));
        assert_ne!(seed_from_input("abc"), seed_from_input("abd"));
    }
}
