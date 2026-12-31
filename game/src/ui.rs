//! Interface do jogo: menu principal, HUD, inventário/criação, diálogo, pausa e morte.

use crate::data::Data;
use crate::game::Game;
use crate::inventory::{Stack, HOTBAR};
use crate::render::{self, paint_item};
use crate::sprites::Atlas;
use crate::theme::*;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Order, Rect,
    RichText, Sense, Stroke, Ui,
};

// Estado da interface --------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Dialogue {
    pub npc_id: String,
    pub npc_name: String,
    pub lines: Vec<String>,
    pub line: usize,
    pub char_t: f32,
}

pub const CHEST_SLOTS: usize = 20;

/// Baú aberto: posição no mundo e os 20 espaços (sincronizados com `World::chests`).
#[derive(Clone, Debug)]
pub struct ChestUi {
    pub tx: i32,
    pub ty: i32,
    pub slots: Vec<Option<Stack>>,
}

#[derive(Default)]
pub struct UiState {
    pub inventory_open: bool,
    pub pause_open: bool,
    pub dialogue: Option<Dialogue>,
    pub seed_input: String,
    pub hotbar_pulse: f32,
    pub inventory_anim: f32,
    /// Pilha "na mão" do cursor dentro do inventário.
    pub held: Option<Stack>,
    /// Slot de onde a pilha foi pega (para soltar ao arrastar e soltar).
    pub inv_drag_from: Option<usize>,
    /// Baú aberto para guardar/pegar itens (tecla E perto de um baú).
    pub chest: Option<ChestUi>,
}

impl UiState {
    /// Devolve a pilha segurada ao inventário; se não couber, joga no chão.
    pub fn return_held(&mut self, g: &mut Game) {
        self.inv_drag_from = None;
        let Some(st) = self.held.take() else {
            return;
        };
        let left = g.inv.add(&g.data, &st.item, st.count);
        if left > 0 {
            let x = g.player.cx() + g.player.facing as f32 * 70.0;
            let y = g.player.cy() - 10.0;
            g.spawn_drop(&st.item, left, x, y);
        }
    }

    /// Joga no chão a pilha segurada (soltar fora do painel do inventário).
    pub fn drop_held(&mut self, g: &mut Game) {
        self.inv_drag_from = None;
        if let Some(st) = self.held.take() {
            let x = g.player.cx() + g.player.facing as f32 * 70.0;
            let y = g.player.cy() - 10.0;
            g.spawn_drop(&st.item, st.count, x, y);
        }
    }

    /// Abre o baú em (tx, ty) para guardar/pegar itens.
    pub fn open_chest(&mut self, g: &mut Game, tx: i32, ty: i32) {
        self.return_held(g);
        let items = g.world.chests.get(&(tx, ty)).map(|c| c.items.clone()).unwrap_or_default();
        let mut slots = vec![None; CHEST_SLOTS];
        for (i, st) in items.into_iter().take(CHEST_SLOTS).enumerate() {
            slots[i] = Some(st);
        }
        self.inv_drag_from = None;
        self.chest = Some(ChestUi { tx, ty, slots });
    }

    /// Fecha o baú e devolve o item que estava na mão.
    pub fn close_chest(&mut self, g: &mut Game) {
        self.chest = None;
        self.return_held(g);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Play(usize),
    AskDelete(usize),
    CancelDelete,
    Delete(usize),
    NewWorld,
    Skins,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseAction {
    None,
    Resume,
    Save,
    SaveQuit,
    Skins,
}

/// Estado da tela de Skins (botão no menu e na pausa).
#[derive(Default)]
pub struct SkinsUi {
    pub open: bool,
    pub path_input: String,
    pub name_input: String,
    pub error: Option<String>,
    pub info: Option<String>,
    pub confirm_remove: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkinsAction {
    None,
    Use(String),
    Import { path: String, name: String },
    Remove(String),
    OpenFolder,
    Close,
}

fn hf(i: u32) -> f32 {
    let mut r = crate::world::Rng::new(i as u64 * 0x9E37_79B9 + 101);
    r.f32()
}

fn panel_border(a: f32) -> Stroke {
    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xe7, 0xbf, 0x76, (a * 255.0) as u8))
}

fn fill_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn dim_screen(ctx: &egui::Context, alpha: f32, tint: Color32) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("dim_layer"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            ui.painter().rect_filled(Rect::from_min_size(screen.min, screen.size()), 0.0, fill_alpha(tint, alpha));
        });
}

// Botões -------------------------------------------------------------------------

pub fn styled_button(ui: &mut Ui, text: &str, primary: bool, size: eframe::egui::Vec2, font: FontId) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let (fill, fill_h, border, text_col) = if primary {
        (
            Color32::from_rgb(0x8e, 0x26, 0x33),
            Color32::from_rgb(0xbd, 0x36, 0x44),
            GOLD_BRIGHT,
            Color32::from_rgb(0xff, 0xf3, 0xde),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0x1a, 0x16, 0x29, 240),
            Color32::from_rgb(0x2b, 0x23, 0x42),
            fill_alpha(GOLD, if hovered { 0.75 } else { 0.28 }),
            if hovered { GOLD_BRIGHT } else { TEXT },
        )
    };
    let fill = if pressed {
        Color32::from_rgb(fill.r().saturating_sub(22), fill.g().saturating_sub(22), fill.b().saturating_sub(22))
    } else if hovered {
        fill_h
    } else {
        fill
    };
    let p = ui.painter();
    if hovered || primary {
        let glow = Rect::from_min_size(rect.min + vec2(3.0, 5.0), rect.size());
        p.rect_filled(glow, CornerRadius::same(9), Color32::from_rgba_unmultiplied(0, 0, 0, if hovered { 90 } else { 60 }));
    }
    p.rect_filled(rect, CornerRadius::same(8), fill);
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(if hovered { 1.8 } else { 1.0 }, border), egui::StrokeKind::Inside);
    p.rect_filled(
        Rect::from_min_max(pos2(rect.left() + 3.0, rect.top() + 1.5), pos2(rect.right() - 3.0, rect.top() + 3.0)),
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 28 } else { 12 }),
    );
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, text_col);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

// Menu principal -----------------------------------------------------------------

pub fn draw_menu(
    ctx: &egui::Context,
    worlds: &[crate::save::WorldInfo],
    confirm_delete: Option<usize>,
    name: &mut String,
    seed: &mut String,
    version: &str,
    t: f32,
    error: Option<&str>,
) -> MenuAction {
    let mut action = MenuAction::None;

    egui::CentralPanel::default().frame(Frame::new().fill(BG_DEEP)).show(ctx, |ui| {
        let rect = ui.max_rect();
        let p = ui.painter().clone();

        // gradiente de fundo
        let bands = 56;
        let bh = rect.height() / bands as f32;
        for i in 0..bands {
            let f = i as f32 / (bands - 1) as f32;
            let c = mix(Color32::from_rgb(0x06, 0x05, 0x0c), Color32::from_rgb(0x20, 0x11, 0x25), f * f * (3.0 - 2.0 * f));
            p.rect_filled(Rect::from_min_size(pos2(rect.left(), rect.top() + i as f32 * bh), vec2(rect.width(), bh + 0.6)), 0.0, c);
        }
        // brilho avermelhado atrás do título
        let glow_c = pos2(rect.center().x, rect.top() + rect.height() * 0.26);
        for i in (1..=9).rev() {
            let r = Rect::from_center_size(glow_c, vec2(200.0 + i as f32 * 84.0, 90.0 + i as f32 * 40.0));
            p.rect_filled(r, CornerRadius::same(90), Color32::from_rgba_unmultiplied(0xc2, 0x38, 0x46, 6));
        }
        // estrelas
        for i in 0..110u32 {
            let x = rect.left() + hf(i * 3 + 1) * rect.width();
            let y = rect.top() + hf(i * 3 + 2) * rect.height() * 0.72;
            let ph = hf(i * 3 + 3) * 6.28;
            let tw = 0.45 + 0.55 * (t * 1.6 + ph).sin() * 0.5 + 0.275;
            let sz = if i % 13 == 0 { 3.2 } else if i % 4 == 0 { 2.4 } else { 1.8 };
            let a = (tw.clamp(0.0, 1.0) * if i % 5 == 0 { 0.85 } else { 0.5 }) as f32;
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(sz, sz)), 0.0, Color32::from_rgba_unmultiplied(0xdf, 0xe8, 0xff, (a * 255.0) as u8));
        }
        // luas / sol poente estilizado
        let moon_c = pos2(rect.right() - 170.0, rect.top() + 118.0);
        for i in (1..=4).rev() {
            p.rect_filled(Rect::from_center_size(moon_c, vec2(60.0 + i as f32 * 24.0, 60.0 + i as f32 * 24.0)), CornerRadius::same(40), Color32::from_rgba_unmultiplied(0xbf, 0xd4, 0xff, 7));
        }
        p.rect_filled(Rect::from_center_size(moon_c, vec2(64.0, 64.0)), CornerRadius::same(4), Color32::from_rgb(0xe4, 0xea, 0xf5));
        p.rect_filled(Rect::from_center_size(moon_c + vec2(-16.0, -12.0), vec2(14.0, 14.0)), CornerRadius::same(2), Color32::from_rgb(0xc4, 0xce, 0xe0));
        p.rect_filled(Rect::from_center_size(moon_c + vec2(14.0, 12.0), vec2(18.0, 18.0)), CornerRadius::same(2), Color32::from_rgb(0xcf, 0xd8, 0xe8));
        p.rect_filled(Rect::from_center_size(moon_c + vec2(22.0, -20.0), vec2(50.0, 50.0)), CornerRadius::same(4), Color32::from_rgb(0x0b, 0x08, 0x16));

        // montanhas em camadas
        let layers: [(Color32, f32, f32, u64, f32); 4] = [
            (Color32::from_rgb(0x24, 0x1c, 0x38), 0.68, 0.004, 0x41, 130.0),
            (Color32::from_rgb(0x1a, 0x14, 0x2c), 0.78, 0.006, 0x42, 95.0),
            (Color32::from_rgb(0x11, 0x0d, 0x1f), 0.88, 0.010, 0x43, 62.0),
            (Color32::from_rgb(0x08, 0x06, 0x11), 0.96, 0.017, 0x44, 30.0),
        ];
        for (col, base_f, freq, salt, amp) in layers {
            let base = rect.top() + rect.height() * base_f;
            let mut sx = rect.left();
            while sx < rect.right() + 10.0 {
                let n = crate::world::noise1(sx * freq, salt) * 0.65 + crate::world::noise1(sx * freq * 2.7 + 5.0, salt ^ 0x99) * 0.35;
                let peak = base - amp * n;
                p.rect_filled(Rect::from_min_max(pos2(sx, peak), pos2(sx + 11.0, rect.bottom())), 0.0, col);
                // pinheiros estilizados nas camadas mais próximas
                if salt >= 0x43 && ((sx / 46.0) as i32 * 7 + salt as i32) % 5 == 0 {
                    let tree_h = 34.0 + hf((sx as i32) as u32 + salt as u32) * 26.0;
                    p.rect_filled(Rect::from_min_max(pos2(sx + 4.0, peak + 2.0), pos2(sx + 7.0, peak + 2.0 + tree_h)), 0.0, col);
                    for k in 0..4 {
                        let w = 9.0 + k as f32 * 6.0;
                        let y0 = peak + 2.0 + tree_h * 0.28 - k as f32 * -tree_h * 0.17;
                        p.rect_filled(Rect::from_min_max(pos2(sx + 5.5 - w, y0), pos2(sx + 5.5 + w, y0 + 5.0)), 0.0, col);
                    }
                }
                sx += 10.0;
            }
        }
        // brasas subindo
        for i in 0..46u32 {
            let x0 = hf(i * 5 + 1);
            let y0 = hf(i * 5 + 2);
            let sp = 18.0 + hf(i * 5 + 3) * 46.0;
            let y = rect.bottom() - (y0 * rect.height() + t * sp).rem_euclid(rect.height());
            let x = rect.left() + x0 * rect.width() + (t * 0.6 + i as f32 * 1.3).sin() * 16.0;
            let sz = 2.0 + hf(i * 5 + 4) * 3.0;
            let a = (0.25 + 0.5 * ((t * 1.9 + i as f32).sin() * 0.5 + 0.5)) * (0.4 + 0.6 * y0);
            let c = if i % 4 == 0 { Color32::from_rgb(0xff, 0xd7, 0x5e) } else if i % 3 == 0 { Color32::from_rgb(0xe9, 0x57, 0x60) } else { Color32::from_rgb(0xf0, 0x8a, 0x3c) };
            p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(sz, sz)), 0.0, fill_alpha(c, a));
        }
        // vinheta inferior
        for i in 0..8 {
            let a = 5 + i * 4;
            let h = 28.0;
            p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - (8 - i) as f32 * h), pos2(rect.right(), rect.bottom() - (7 - i) as f32 * h)), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, a));
        }
    });

    // conteúdo central
    egui::Area::new(egui::Id::new("menu_content"))
        .anchor(Align2::CENTER_CENTER, [0.0, -14.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(620.0);
            ui.vertical_centered(|ui| {
                // título
                let (r, _) = ui.allocate_exact_size(vec2(620.0, 128.0), Sense::hover());
                let p = ui.painter();
                p.text(r.center() + vec2(5.0, 7.0), Align2::CENTER_CENTER, "MORTALHA", f_title(104.0), Color32::from_rgba_unmultiplied(0, 0, 0, 200));
                p.text(r.center() + vec2(3.0, 4.0), Align2::CENTER_CENTER, "MORTALHA", f_title(104.0), Color32::from_rgb(0x55, 0x12, 0x1e));
                p.text(r.center(), Align2::CENTER_CENTER, "MORTALHA", f_title(104.0), Color32::from_rgb(0xf4, 0xda, 0x9e));
                // ornamento
                let cy = r.bottom() - 4.0;
                let cx = r.center().x;
                for side in [-1.0f32, 1.0] {
                    p.rect_filled(Rect::from_min_max(pos2(cx + side * 34.0, cy - 0.75), pos2(cx + side * 250.0, cy + 0.75)), 0.0, fill_alpha(GOLD, 0.55));
                    p.rect_filled(Rect::from_center_size(pos2(cx + side * 258.0, cy), vec2(6.0, 6.0)), CornerRadius::same(1), fill_alpha(GOLD, 0.75));
                }
                p.add(egui::Shape::convex_polygon(
                    vec![pos2(cx, cy - 7.0), pos2(cx + 7.0, cy), pos2(cx, cy + 7.0), pos2(cx - 7.0, cy)],
                    GOLD_BRIGHT,
                    Stroke::new(1.0, Color32::from_rgb(0x60, 0x2a, 0x18)),
                ));

                ui.add_space(6.0);
                ui.label(RichText::new("Cave, construa, forje e sobreviva até o Inferno.").font(f_text(17.5)).color(MUTED));
                ui.add_space(18.0);

                // ── Seletor de mundos ────────────────────────────────────────
                if !worlds.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 520.0).max(0.0) * 0.5);
                        ui.label(RichText::new("SEUS MUNDOS").font(f_semi(13.0)).color(GOLD));
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("menu_worlds_scroll")
                        .max_height(196.0)
                        .show(ui, |ui| {
                            ui.set_width(520.0);
                            for w in worlds {
                                Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(0x0f, 0x0c, 0x1a, 225))
                                    .stroke(Stroke::new(1.0, fill_alpha(GOLD, if w.playable() { 0.30 } else { 0.14 })))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(14, 9))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.set_width(280.0);
                                                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                                    let title = if w.playable() {
                                                        w.name.clone()
                                                    } else {
                                                        format!("{} (indisponível)", w.name)
                                                    };
                                                    ui.label(
                                                        RichText::new(title)
                                                            .font(f_title_semi(17.0))
                                                            .color(if w.playable() { GOLD_BRIGHT } else { MUTED }),
                                                    );
                                                    ui.label(
                                                        RichText::new(w.summary())
                                                            .font(f_medium(12.0))
                                                            .color(if w.playable() { MUTED } else { BAD }),
                                                    );
                                                });
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if confirm_delete == Some(w.slot) {
                                                    if styled_button(ui, "Confirmar", true, vec2(96.0, 34.0), f_semi(13.5)).clicked() {
                                                        action = MenuAction::Delete(w.slot);
                                                    }
                                                    if styled_button(ui, "Cancelar", false, vec2(86.0, 34.0), f_semi(13.5)).clicked() {
                                                        action = MenuAction::CancelDelete;
                                                    }
                                                } else {
                                                    if styled_button(ui, "Apagar", false, vec2(78.0, 34.0), f_semi(13.5)).clicked() {
                                                        action = MenuAction::AskDelete(w.slot);
                                                    }
                                                    if w.playable()
                                                        && styled_button(ui, "Jogar", true, vec2(90.0, 34.0), f_title_semi(15.5)).clicked()
                                                    {
                                                        action = MenuAction::Play(w.slot);
                                                    }
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(7.0);
                            }
                        });
                    ui.add_space(12.0);
                }

                // ── Novo mundo ───────────────────────────────────────────────
                ui.label(RichText::new("NOVO MUNDO").font(f_semi(13.0)).color(GOLD));
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    let row_w = 520.0;
                    ui.add_space((ui.available_width() - row_w).max(0.0) * 0.5);
                    ui.label(RichText::new("Nome").font(f_semi(13.0)).color(MUTED));
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 235))
                        .stroke(Stroke::new(1.0, fill_alpha(GOLD, 0.25)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(name)
                                    .id(egui::Id::new("menu_name_input"))
                                    .font(f_medium(14.0))
                                    .text_color(TEXT)
                                    .background_color(Color32::TRANSPARENT)
                                    .frame(false)
                                    .desired_width(170.0)
                                    .hint_text(RichText::new("ex.: Mundo do amigo").font(f_text(13.0)).color(FAINT)),
                            );
                        });
                    ui.add_space(14.0);
                    ui.label(RichText::new("Semente").font(f_semi(13.0)).color(MUTED));
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 235))
                        .stroke(Stroke::new(1.0, fill_alpha(GOLD, 0.25)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(seed)
                                    .id(egui::Id::new("menu_seed_input"))
                                    .font(f_medium(14.0))
                                    .text_color(TEXT)
                                    .background_color(Color32::TRANSPARENT)
                                    .frame(false)
                                    .desired_width(130.0)
                                    .hint_text(RichText::new("sortear").font(f_text(13.0)).color(FAINT)),
                            );
                        });
                });
                ui.add_space(10.0);
                let primary_new = worlds.is_empty();
                if styled_button(
                    ui,
                    "Novo mundo",
                    primary_new,
                    vec2(360.0, if primary_new { 54.0 } else { 46.0 }),
                    f_title_semi(if primary_new { 21.0 } else { 18.0 }),
                )
                .clicked()
                {
                    action = MenuAction::NewWorld;
                }
                ui.add_space(10.0);
                if styled_button(ui, "Skins", false, vec2(360.0, 46.0), f_title_semi(18.0)).clicked() {
                    action = MenuAction::Skins;
                }
                ui.add_space(10.0);
                if styled_button(ui, "Sair", false, vec2(360.0, 46.0), f_title_semi(18.0)).clicked() {
                    action = MenuAction::Quit;
                }

                if let Some(err) = error {
                    ui.add_space(10.0);
                    ui.label(RichText::new(err).font(f_medium(13.5)).color(BAD));
                }
            });
        });

    // rodapé
    egui::Area::new(egui::Id::new("menu_footer_l"))
        .anchor(Align2::LEFT_BOTTOM, [24.0, -16.0])
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            ui.label(RichText::new(format!("Mortalha {version}  ·  Rust + Lua")).font(f_medium(12.5)).color(FAINT));
        });
    egui::Area::new(egui::Id::new("menu_footer_r"))
        .anchor(Align2::RIGHT_BOTTOM, [-24.0, -16.0])
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                ui.label(RichText::new("A/D mover · Espaço pular · Mouse esquerdo usar · Direito colocar bloco").font(f_text(12.0)).color(FAINT));
                ui.label(RichText::new("1–0 atalho · I inventário e criação · E interagir · F5 salvar · Esc pausar").font(f_text(12.0)).color(FAINT));
            });
        });

    action
}

// HUD ----------------------------------------------------------------------------

fn depth_pt(label: &str) -> &'static str {
    match label {
        "surface" => "Superfície",
        "underground" => "Subsolo",
        "cavern" => "Cavernas",
        "hell" => "Inferno",
        _ => "",
    }
}

pub fn draw_slot(p: &egui::Painter, atlas: &Atlas, data: &Data, rect: Rect, stack: Option<&Stack>, selected: bool, hovered: bool, number: Option<usize>) {
    let bg = if selected {
        Color32::from_rgb(0x2e, 0x23, 0x3f)
    } else if hovered {
        Color32::from_rgb(0x23, 0x1d, 0x35)
    } else {
        Color32::from_rgba_unmultiplied(0x16, 0x12, 0x24, 240)
    };
    p.rect_filled(rect, CornerRadius::same(8), bg);
    let border = if selected {
        GOLD_BRIGHT
    } else if hovered {
        fill_alpha(GOLD, 0.6)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    };
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(if selected { 2.2 } else { 1.0 }, border), egui::StrokeKind::Inside);
    if selected {
        p.rect_stroke(rect.shrink(3.0), CornerRadius::same(6), Stroke::new(1.0, fill_alpha(GOLD_BRIGHT, 0.35)), egui::StrokeKind::Inside);
    }
    if let Some(st) = stack {
        let icon = Rect::from_center_size(rect.center() + vec2(0.0, -1.0), vec2(rect.width() * 0.62, rect.height() * 0.62));
        paint_item(p, atlas, data, &st.item, icon, Color32::WHITE);
        if st.count > 1 {
            let t = format!("{}", st.count);
            let pos = pos2(rect.right() - 6.0, rect.bottom() - 4.0);
            p.text(pos + vec2(1.0, 1.0), Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgba_unmultiplied(0, 0, 0, 220));
            p.text(pos, Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgb(0xf4, 0xef, 0xe6));
        }
    }
    if let Some(n) = number {
        p.text(rect.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, format!("{n}"), f_pixel(11.0), Color32::from_rgba_unmultiplied(255, 255, 255, 95));
    }
}

fn item_tooltip(ui: &mut Ui, data: &Data, item: &str) {
    if let Some(def) = data.item(item) {
        let kind = match def.kind.as_str() {
            "pickaxe" => "Picareta",
            "sword" => "Arma",
            "block" => "Bloco",
            "torch" => "Iluminação",
            "station" => "Estação de criação",
            "material" => "Material",
            "life" => "Vida",
            "heal" => "Cura",
            "mirror" => "Item mágico",
            "accessory" => "Acessório",
            "armor" => "Armadura",
            _ => "",
        };
        ui.set_max_width(260.0);
        ui.label(RichText::new(&def.name).font(f_semi(15.0)).color(GOLD_BRIGHT));
        if !kind.is_empty() {
            ui.label(RichText::new(kind).font(f_medium(11.5)).color(FAINT));
        }
        if !def.desc.is_empty() {
            ui.label(RichText::new(&def.desc).font(f_text(13.0)).color(TEXT));
        }
        if def.is_tool() && def.kind == "pickaxe" {
            ui.label(RichText::new(format!("Poder de mineração: {:.1}", def.power)).font(f_medium(12.5)).color(INFO));
        }
        if def.kind == "sword" {
            ui.label(RichText::new(format!("Dano: {}", def.damage)).font(f_medium(12.5)).color(INFO));
        }
        if def.kind == "armor" {
            let slot_name = match def.slot.as_deref() {
                Some("helmet") => "Capacete",
                Some("chest") => "Peitoral",
                Some("legs") => "Grevas",
                _ => "Armadura",
            };
            ui.label(RichText::new(format!("Defesa: {}  ·  Espaço: {}", def.defense, slot_name)).font(f_medium(12.5)).color(INFO));
        }
    }
}

pub fn draw_hud(ctx: &egui::Context, g: &mut Game, atlas: &Atlas, ui_state: &mut UiState, prompt: Option<&str>) {
    let (day_len, night_len) = (g.data.config.day_length, g.data.config.night_length);
    let (daylight, is_night) = g.world.daylight(day_len, night_len);
    let _ = daylight;

    // painel de status (canto superior esquerdo)
    egui::Area::new(egui::Id::new("hud_status"))
        .anchor(Align2::LEFT_TOP, [16.0, 16.0])
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(284.0, 94.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(12), Color32::from_rgba_unmultiplied(0x10, 0x0d, 0x18, 218));
            p.rect_stroke(rect, CornerRadius::same(12), panel_border(0.24), egui::StrokeKind::Inside);
            // coração / cristal
            let heart = Rect::from_min_size(rect.min + vec2(11.0, 10.0), vec2(34.0, 34.0));
            render::draw_uv(p, atlas, atlas.get("item:life_crystal"), heart, Color32::WHITE, false);
            // barra de vida
            let bar = Rect::from_min_size(rect.min + vec2(52.0, 15.0), vec2(218.0, 22.0));
            p.rect_filled(bar, CornerRadius::same(6), Color32::from_rgb(0x2a, 0x10, 0x16));
            let frac = (g.player.hp / g.player.max_hp.max(1) as f32).clamp(0.0, 1.0);
            if frac > 0.0 {
                let fill = Rect::from_min_size(bar.min + vec2(2.0, 2.0), vec2((bar.width() - 4.0) * frac, bar.height() - 4.0));
                p.rect_filled(fill, CornerRadius::same(4), Color32::from_rgb(0xd9, 0x3f, 0x4c));
                p.rect_filled(Rect::from_min_max(fill.min + vec2(1.0, 1.0), pos2(fill.right() - 1.0, fill.top() + 4.0)), CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 46));
            }
            p.rect_stroke(bar, CornerRadius::same(6), panel_border(0.4), egui::StrokeKind::Inside);
            let hp_txt = format!("{} / {}", g.player.hp.ceil().max(0.0) as i32, g.player.max_hp);
            p.text(bar.center() + vec2(1.0, 1.0), Align2::CENTER_CENTER, &hp_txt, f_pixel(17.0), Color32::from_rgba_unmultiplied(0, 0, 0, 200));
            p.text(bar.center(), Align2::CENTER_CENTER, &hp_txt, f_pixel(17.0), Color32::WHITE);

            // profundidade e dia
            let ptx = (g.player.cx() / crate::world::TILE).floor() as i32;
            let pty = (g.player.cy() / crate::world::TILE).floor() as i32;
            let depth = depth_pt(g.world.depth_label(ptx, pty, &g.data));
            p.text(pos2(rect.left() + 16.0, rect.top() + 58.0), Align2::LEFT_CENTER, depth, f_pixel(18.0), GOLD_BRIGHT);
            let phase = if is_night { "Noite" } else { "Dia" };
            let day_txt = format!("{} {}  ·  {}", if is_night { "Lua" } else { "Sol" }, g.world.day, phase);
            p.text(pos2(rect.right() - 14.0, rect.top() + 58.0), Align2::RIGHT_CENTER, day_txt, f_pixel(15.0), MUTED);
            // terceira linha: estatísticas
            let stats = if g.stats.bosses_killed > 0 {
                format!("Cristais {}  ·  Abates {}  ·  Baús {}  ·  Chefes {}", g.stats.life_crystals, g.stats.enemies_killed, g.stats.chests_looted, g.stats.bosses_killed)
            } else {
                format!("Cristais {}  ·  Abates {}  ·  Baús {}", g.stats.life_crystals, g.stats.enemies_killed, g.stats.chests_looted)
            };
            p.text(pos2(rect.left() + 16.0, rect.top() + 78.0), Align2::LEFT_CENTER, stats, f_medium(11.5), FAINT);
        });

    // barra de vida do chefe (topo central, abaixo dos avisos)
    if let Some(b) = &g.boss {
        egui::Area::new(egui::Id::new("hud_boss"))
            .anchor(Align2::CENTER_TOP, [0.0, 96.0])
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(468.0, 50.0), Sense::hover());
                let p = ui.painter();
                let border = if b.rage { Color32::from_rgb(0xd9, 0x3f, 0x4c) } else { GOLD };
                p.rect_filled(rect, CornerRadius::same(10), Color32::from_rgba_unmultiplied(0x10, 0x0d, 0x18, 232));
                p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.2, fill_alpha(border, 0.65)), egui::StrokeKind::Inside);
                let title = if b.rage {
                    format!("{}  —  FÚRIA!", crate::game::BOSS_NAME)
                } else {
                    crate::game::BOSS_NAME.to_string()
                };
                p.text(
                    pos2(rect.center().x, rect.top() + 14.0),
                    Align2::CENTER_CENTER,
                    title,
                    f_pixel(17.0),
                    if b.rage { Color32::from_rgb(0xff, 0x8a, 0x6a) } else { GOLD_BRIGHT },
                );
                let bar = Rect::from_min_size(rect.min + vec2(16.0, 28.0), vec2(rect.width() - 32.0, 13.0));
                p.rect_filled(bar, CornerRadius::same(5), Color32::from_rgb(0x2a, 0x10, 0x16));
                let frac = (b.hp as f32 / b.max_hp.max(1) as f32).clamp(0.0, 1.0);
                if frac > 0.0 {
                    let fill = Rect::from_min_size(bar.min + vec2(2.0, 2.0), vec2((bar.width() - 4.0) * frac, bar.height() - 4.0));
                    let col = if b.rage { Color32::from_rgb(0xf2, 0x6a, 0x2e) } else { Color32::from_rgb(0xc9, 0x3a, 0x3a) };
                    p.rect_filled(fill, CornerRadius::same(3), col);
                    p.rect_filled(Rect::from_min_max(fill.min + vec2(1.0, 1.0), pos2(fill.right() - 1.0, fill.top() + 3.0)), CornerRadius::same(2), Color32::from_rgba_unmultiplied(255, 255, 255, 52));
                }
                p.rect_stroke(bar, CornerRadius::same(5), panel_border(0.4), egui::StrokeKind::Inside);
                let txt = format!("{} / {}", b.hp.max(0), b.max_hp);
                p.text(bar.center() + vec2(1.0, 1.0), Align2::CENTER_CENTER, &txt, f_pixel(13.0), Color32::from_rgba_unmultiplied(0, 0, 0, 210));
                p.text(bar.center(), Align2::CENTER_CENTER, &txt, f_pixel(13.0), Color32::WHITE);
            });
    }

    // avisos (topo central)
    if !g.toasts.is_empty() {
        egui::Area::new(egui::Id::new("hud_toasts"))
            .anchor(Align2::CENTER_TOP, [0.0, 16.0])
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                ui.vertical_centered(|ui| {
                    for t in g.toasts.iter().rev().take(3).rev() {
                        let a = (t.ttl / 0.6).clamp(0.0, 1.0);
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, (a * 225.0) as u8))
                            .stroke(Stroke::new(1.0, fill_alpha(GOLD, 0.35 * a)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 7))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&t.text).font(f_medium(13.5)).color(fill_alpha(TEXT, a)));
                            });
                        ui.add_space(4.0);
                    }
                });
            });
    }

    // dica de interação
    if let Some(prompt) = prompt {
        if ui_state.dialogue.is_none() {
            egui::Area::new(egui::Id::new("hud_prompt"))
                .anchor(Align2::CENTER_BOTTOM, [0.0, -104.0])
                .order(Order::Foreground)
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 225))
                        .stroke(panel_border(0.4))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 6))
                        .show(ui, |ui| {
                            ui.label(RichText::new(prompt).font(f_pixel(17.0)).color(GOLD_BRIGHT));
                        });
                });
        }
    }

    // barra de atalhos
    if ui_state.dialogue.is_some() {
        return;
    }
    let slot = 54.0;
    let gap = 6.0;
    let mut clicked: Option<usize> = None;
    egui::Area::new(egui::Id::new("hud_hotbar"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -14.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x0b, 0x09, 0x12, 205))
                .stroke(panel_border(0.28))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for i in 0..HOTBAR {
                            let (r, resp) = ui.allocate_exact_size(vec2(slot, slot), Sense::click());
                            let stack = g.inv.slots.get(i).and_then(|s| s.as_ref());
                            draw_slot(ui.painter(), atlas, &g.data, r, stack, g.selected == i, resp.hovered(), Some(if i == 9 { 0 } else { i + 1 }));
                            if resp.clicked() {
                                clicked = Some(i);
                            }
                            if let Some(st) = stack {
                                let item = st.item.clone();
                                resp.on_hover_ui(|ui| item_tooltip(ui, &g.data, &item));
                            }
                        }
                    });
                });
        });
    if let Some(i) = clicked {
        if g.selected != i {
            g.selected = i;
            ui_state.hotbar_pulse = 0.0;
        }
    }

    // nome do item selecionado (aparece ao trocar)
    if ui_state.hotbar_pulse < 2.8 {
        if let Some(def) = g.selected_def() {
            let a = ((2.8 - ui_state.hotbar_pulse) / 0.6).clamp(0.0, 1.0);
            let name = def.name.clone();
            egui::Area::new(egui::Id::new("hud_selname"))
                .anchor(Align2::CENTER_BOTTOM, [0.0, -96.0])
                .order(Order::Foreground)
                .interactable(false)
                .show(ctx, |ui| {
                    // sem largura máxima e sem quebra de linha: o nome aparece
                    // escrito na horizontal, de uma vez só
                    ui.add(
                        egui::Label::new(
                            RichText::new(name).font(f_pixel(20.0)).color(fill_alpha(GOLD_BRIGHT, a)),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .selectable(false),
                    );
                });
        }
    }
}

// Diálogo ------------------------------------------------------------------------

pub fn advance_dialogue(ui_state: &mut UiState) {
    let Some(d) = ui_state.dialogue.as_mut() else {
        return;
    };
    let total = d.lines.get(d.line).map(|l| l.chars().count()).unwrap_or(0) as f32;
    if d.char_t * 55.0 < total {
        d.char_t = total / 55.0 + 1.0;
    } else if d.line + 1 < d.lines.len() {
        d.line += 1;
        d.char_t = 0.0;
    } else {
        ui_state.dialogue = None;
    }
}

/// Desenha a caixa de diálogo. Devolve true se o botão de continuar foi clicado.
pub fn draw_dialogue(ctx: &egui::Context, atlas: &Atlas, d: &Dialogue) -> bool {
    let mut advance = false;
    egui::Area::new(egui::Id::new("dialogue_box"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -22.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 246))
                .stroke(Stroke::new(1.2, fill_alpha(GOLD, 0.5)))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(820.0);
                    ui.horizontal(|ui| {
                        let (prect, _) = ui.allocate_exact_size(vec2(92.0, 122.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(prect, CornerRadius::same(10), Color32::from_rgb(0x0d, 0x0b, 0x15));
                        p.rect_stroke(prect, CornerRadius::same(10), panel_border(0.3), egui::StrokeKind::Inside);
                        let key = format!("npc:{}", d.npc_id);
                        let uv = atlas.get(&key);
                        let icon = Rect::from_center_size(prect.center(), vec2(64.0, 100.0));
                        render::draw_uv(p, atlas, uv, icon, Color32::WHITE, false);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.set_width(690.0);
                            ui.label(RichText::new(&d.npc_name).font(f_title_semi(22.0)).color(GOLD_BRIGHT));
                            ui.add_space(4.0);
                            let line = d.lines.get(d.line).cloned().unwrap_or_default();
                            let total = line.chars().count();
                            let shown = ((d.char_t * 55.0) as usize).min(total);
                            let visible: String = line.chars().take(shown).collect();
                            ui.label(RichText::new(visible).font(f_text(17.0)).color(TEXT));
                            ui.add_space(8.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let label = if d.line + 1 >= d.lines.len() { "Fechar (E)" } else { "Continuar (E)" };
                                let btn = egui::Button::new(RichText::new(label).font(f_pixel(17.0)).color(GOLD_BRIGHT))
                                    .fill(Color32::from_rgb(0x26, 0x1e, 0x38))
                                    .stroke(panel_border(0.45))
                                    .corner_radius(CornerRadius::same(6));
                                if ui.add(btn).clicked() {
                                    advance = true;
                                }
                                if shown < total {
                                    ui.label(RichText::new("...").font(f_pixel(17.0)).color(GOLD));
                                }
                            });
                        });
                    });
                });
        });
    advance
}

// Inventário e criação ------------------------------------------------------------

/// Tenta colocar a pilha segurada pelo cursor no espaço de equipamento `eslot`.
/// Se já houver algo lá, o item antigo vai para a mão (troca, como nos slots).
fn try_equip_held(g: &mut Game, held: &mut Option<Stack>, eslot: usize) -> bool {
    let Some(st) = held.clone() else { return false };
    if st.count != 1 {
        g.toast("Itens empilhados não podem ser equipados.");
        return false;
    }
    if !g.equip_fits(&st.item, eslot) {
        g.toast("Este item não vai nesse espaço de equipamento.");
        return false;
    }
    let old = g.player.equipment.slot(eslot).map(str::to_string);
    g.player.equipment.set_slot(eslot, Some(st.item.clone()));
    *held = old.map(|id| Stack::new(&id, 1));
    g.equip_feedback(&st.item);
    true
}

pub fn draw_inventory(ctx: &egui::Context, g: &mut Game, atlas: &Atlas, ui_state: &mut UiState) -> bool {
    let mut close = false;
    let mut clicked_recipe: Option<usize> = None;
    let mut slot_rects: Vec<Rect> = vec![Rect::NOTHING; crate::inventory::SLOTS];
    let mut equip_rects: Vec<Rect> = vec![Rect::NOTHING; crate::game::EQUIP_SLOTS];
    let holding = ui_state.held.is_some();
    let screen = ctx.screen_rect();
    dim_screen(ctx, 0.66, Color32::from_rgb(4, 3, 9));
    let panel_w = (screen.width() - 84.0).clamp(860.0, 1070.0);
    let list_h = (screen.height() - 280.0).clamp(220.0, 400.0);

    let panel_rect = egui::Area::new(egui::Id::new("inv_panel"))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 248))
                .stroke(Stroke::new(1.2, fill_alpha(GOLD, 0.45)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(panel_w);
                    // cabeçalho
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Inventário").font(f_title(25.0)).color(GOLD_BRIGHT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let btn = egui::Button::new(RichText::new("Fechar (Esc)").font(f_pixel(16.0)).color(MUTED))
                                .fill(Color32::TRANSPARENT)
                                .stroke(panel_border(0.2))
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(btn).clicked() {
                                close = true;
                            }
                            ui.label(RichText::new("Clique: pegar/soltar · Direito: metade/1 · Shift: atalho ↔ mochila/equipar · Arraste para os espaços de equipamento · Fora: chão").font(f_medium(11.0)).color(FAINT));
                        });
                    });
                    ui.add_space(8.0);

                    let gap = 24.0;
                    let left_w = 540.0;
                    let right_w = panel_w - left_w - gap;
                    ui.horizontal_top(|ui| {
                        // ── coluna esquerda: grade de espaços ──────────────────
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            // ── equipamento: 3 armaduras + 2 acessórios ────────────
                            Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 205))
                                .stroke(panel_border(0.2))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(left_w - 22.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let labels = [("Capacete", 0usize), ("Peitoral", 1), ("Grevas", 2), ("Acess. 1", 3), ("Acess. 2", 4)];
                                        for (label, idx) in labels {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.label(RichText::new(label).font(f_medium(10.5)).color(FAINT));
                                                let (r, resp) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::click());
                                                equip_rects[idx] = r;
                                                let item = g.player.equipment.slot(idx).map(|id| Stack::new(id, 1));
                                                draw_slot(ui.painter(), atlas, &g.data, r, item.as_ref(), false, resp.hovered(), None);
                                                let edge = if idx >= 3 { Color32::from_rgb(0x9a, 0x74, 0xd0) } else { fill_alpha(GOLD, 0.45) };
                                                ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, if resp.hovered() { fill_alpha(GOLD_BRIGHT, 0.8) } else { fill_alpha(edge, 0.35) }), egui::StrokeKind::Inside);
                                                if let Some(st) = item {
                                                    if !holding {
                                                        let item_id = st.item.clone();
                                                        resp.on_hover_ui(|ui| {
                                                            item_tooltip(ui, &g.data, &item_id);
                                                            ui.label(RichText::new("Clique para retirar  ·  Direito: vai para a mochila").font(f_medium(11.5)).color(FAINT));
                                                        });
                                                    }
                                                }
                                            });
                                        }
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 3.0;
                                            ui.label(RichText::new("Equipamento").font(f_semi(13.5)).color(GOLD_BRIGHT));
                                            ui.label(RichText::new(format!("Defesa total: {}", g.armor_defense())).font(f_medium(12.5)).color(INFO));
                                            let accs: Vec<String> = [3usize, 4]
                                                .iter()
                                                .filter_map(|&i| g.player.equipment.slot(i))
                                                .map(|id| g.data.item(id).map(|d| d.name.clone()).unwrap_or_else(|| id.to_string()))
                                                .collect();
                                            ui.label(RichText::new(format!("Acessórios: {}", if accs.is_empty() { "Nenhum".to_string() } else { accs.join(", ") })).font(f_medium(11.5)).color(MUTED));
                                            ui.label(RichText::new("Arraste ou Shift+clique para vestir.").font(f_medium(10.5)).color(FAINT));
                                        });
                                    });
                                });
                            ui.add_space(8.0);

                            let slot = 48.0;
                            let sgap = 6.0;
                            for row in 0..4usize {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = sgap;
                                    for col in 0..10usize {
                                        let i = row * 10 + col;
                                        let (r, resp) = ui.allocate_exact_size(vec2(slot, slot), Sense::click());
                                        slot_rects[i] = r;
                                        let stack = g.inv.slots.get(i).and_then(|s| s.clone());
                                        let selected = g.selected == i;
                                        let number = if i < HOTBAR { Some(if i == 9 { 0 } else { i + 1 }) } else { None };
                                        draw_slot(ui.painter(), atlas, &g.data, r, stack.as_ref(), selected, resp.hovered(), number);
                                        if i >= HOTBAR && resp.hovered() && !holding {
                                            ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.4, fill_alpha(GOLD_BRIGHT, 0.6)), egui::StrokeKind::Inside);
                                        }
                                        if let Some(st) = stack {
                                            if !holding {
                                                let item = st.item.clone();
                                                resp.on_hover_ui(|ui| item_tooltip(ui, &g.data, &item));
                                            }
                                        }
                                    }
                                });
                                ui.add_space(sgap);
                            }
                            ui.add_space(2.0);
                            ui.label(RichText::new("Primeira linha: atalho (teclas 1-0)  ·  Demais linhas: mochila").font(f_medium(12.0)).color(FAINT));
                            ui.add_space(10.0);
                            // detalhes do item selecionado
                            if let Some(st) = g.inv.slots.get(g.selected).and_then(|s| s.clone()) {
                                if let Some(def) = g.data.item(&st.item).cloned() {
                                    Frame::new()
                                        .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 205))
                                        .stroke(panel_border(0.2))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::same(10))
                                        .show(ui, |ui| {
                                            ui.set_width(left_w - 22.0);
                                            ui.horizontal(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
                                                paint_item(ui.painter(), atlas, &g.data, &st.item, ir.shrink(2.0), Color32::WHITE);
                                                ui.vertical(|ui| {
                                                    ui.label(RichText::new(format!("{}  x{}", def.name, st.count)).font(f_semi(15.0)).color(GOLD_BRIGHT));
                                                    ui.label(RichText::new(&def.desc).font(f_text(12.5)).color(MUTED));
                                                });
                                            });
                                        });
                                }
                            }
                        });

                        ui.add_space(6.0);
                        // divisor vertical
                        let (dr, _) = ui.allocate_exact_size(vec2(1.0, 392.0), Sense::hover());
                        ui.painter().rect_filled(dr, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
                        ui.add_space(6.0);

                        // ── coluna direita: criação ────────────────────────────
                        ui.vertical(|ui| {
                            ui.set_width(right_w);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Criação").font(f_title(25.0)).color(GOLD_BRIGHT));
                            });
                            let stations = g.stations();
                            let st_txt = if stations.is_empty() {
                                "Nenhuma".to_string()
                            } else {
                                stations.iter().map(|s| crate::inventory::station_label(s)).collect::<Vec<_>>().join(", ")
                            };
                            ui.label(RichText::new(format!("Estações por perto: {st_txt}")).font(f_medium(12.5)).color(if stations.is_empty() { FAINT } else { OK }));
                            ui.add_space(6.0);

                            let unlocked: Vec<bool> = g.data.recipes.iter().map(|r| g.recipe_unlocked(r)).collect();
                            let has_all: Vec<bool> = g.data.recipes.iter().map(|r| g.inv.can_craft(r, &stations)).collect();
                            let craftable: Vec<bool> = (0..g.data.recipes.len()).map(|i| unlocked[i] && has_all[i]).collect();
                            let mut order: Vec<usize> = (0..g.data.recipes.len()).collect();
                            order.sort_by_key(|&i| (!craftable[i], !unlocked[i], i));
                            let n_ready = craftable.iter().filter(|&&c| c).count();

                            egui::ScrollArea::vertical()
                                .id_salt("craft_scroll")
                                .max_height(list_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(right_w - 14.0);
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    let row_w = right_w - 16.0;
                                    for &idx in &order {
                                        let recipe = &g.data.recipes[idx];
                                        let can = craftable[idx];
                                        let is_unlocked = unlocked[idx];
                                        let lock_txt = g.recipe_lock_text(recipe);
                                        let (r, resp) = ui.allocate_exact_size(vec2(row_w, 54.0), Sense::click());
                                        let hovered = resp.hovered();
                                        let p = ui.painter();
                                        let bg = if can {
                                            if hovered { Color32::from_rgb(0x2d, 0x25, 0x38) } else { Color32::from_rgba_unmultiplied(0x1e, 0x1a, 0x2a, 240) }
                                        } else if hovered {
                                            Color32::from_rgba_unmultiplied(0x1c, 0x17, 0x29, 230)
                                        } else {
                                            Color32::from_rgba_unmultiplied(0x15, 0x12, 0x1f, 190)
                                        };
                                        p.rect_filled(r, CornerRadius::same(8), bg);
                                        let bcol = if can {
                                            fill_alpha(GOLD, if hovered { 0.85 } else { 0.38 })
                                        } else if !is_unlocked {
                                            Color32::from_rgba_unmultiplied(217, 63, 76, if hovered { 130 } else { 50 })
                                        } else {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 34 } else { 16 })
                                        };
                                        p.rect_stroke(r, CornerRadius::same(8), Stroke::new(if hovered && can { 1.6 } else { 1.0 }, bcol), egui::StrokeKind::Inside);
                                        // faixa lateral verde/dourada para craftáveis
                                        if can {
                                            p.rect_filled(Rect::from_min_max(pos2(r.left() + 1.0, r.top() + 8.0), pos2(r.left() + 4.0, r.bottom() - 8.0)), CornerRadius::same(2), Color32::from_rgb(0x74, 0xd0, 0x8c));
                                        }
                                        let icon = Rect::from_min_size(r.min + vec2(10.0, 9.0), vec2(36.0, 36.0));
                                        let tint = if can { Color32::WHITE } else if !is_unlocked { Color32::from_rgba_unmultiplied(190, 170, 190, 85) } else { Color32::from_rgba_unmultiplied(205, 205, 215, 120) };
                                        paint_item(p, atlas, &g.data, &recipe.out, icon, tint);
                                        let name = g.data.item(&recipe.out).map(|d| d.name.clone()).unwrap_or_else(|| recipe.out.clone());
                                        p.text(pos2(r.left() + 54.0, r.top() + 17.0), Align2::LEFT_CENTER, format!("{name}  x{}", recipe.count), f_semi(14.5), if can { TEXT } else if !is_unlocked { Color32::from_rgb(0xcf, 0xa8, 0xb2) } else { Color32::from_rgb(0xb6, 0xae, 0xc0) });
                                        if let Some(lock) = &lock_txt {
                                            p.text(pos2(r.right() - 9.0, r.top() + 16.0), Align2::RIGHT_CENTER, lock, f_medium(10.5), Color32::from_rgb(0xf0, 0x8a, 0x8a));
                                        } else if let Some(st) = &recipe.station {
                                            let owned = stations.iter().any(|s| s == st);
                                            p.text(pos2(r.right() - 9.0, r.top() + 16.0), Align2::RIGHT_CENTER, crate::inventory::station_label(st), f_medium(11.0), if owned { OK } else { WARN });
                                        }
                                        // materiais
                                        let mut x = r.left() + 54.0;
                                        let max_x = r.right() - 8.0;
                                        let mut truncated = false;
                                        for n in &recipe.needs {
                                            let have = g.inv.count(&n.item);
                                            let ok = have >= n.count;
                                            let short = g.data.item(&n.item).map(|d| d.name.clone()).unwrap_or_else(|| n.item.clone());
                                            let txt = format!("{}/{} {}", have.min(n.count), n.count, short);
                                            let galley = p.layout_no_wrap(txt, f_medium(11.5), if ok { Color32::from_rgb(0x9f, 0xbb, 0x9d) } else { BAD });
                                            let w = galley.size().x;
                                            if x + w > max_x {
                                                truncated = true;
                                                break;
                                            }
                                            p.galley(pos2(x, r.top() + 28.5), galley, Color32::WHITE);
                                            x += w + 9.0;
                                        }
                                        if truncated {
                                            p.text(pos2(max_x, r.top() + 36.0), Align2::RIGHT_CENTER, "...", f_medium(11.5), FAINT);
                                        }
                                        if hovered && can {
                                            ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.4, fill_alpha(GOLD_BRIGHT, 0.5)), egui::StrokeKind::Inside);
                                        }
                                        if resp.clicked() {
                                            clicked_recipe = Some(idx);
                                        }
                                        // tooltip com detalhes completos
                                        resp.on_hover_ui(|ui| {
                                            ui.set_max_width(280.0);
                                            ui.label(RichText::new(&name).font(f_semi(15.0)).color(GOLD_BRIGHT));
                                            if let Some(def) = g.data.item(&recipe.out) {
                                                if !def.desc.is_empty() {
                                                    ui.label(RichText::new(&def.desc).font(f_text(12.5)).color(MUTED));
                                                }
                                            }
                                            ui.add_space(4.0);
                                            ui.label(RichText::new("Materiais:").font(f_semi(12.5)).color(TEXT));
                                            for n in &recipe.needs {
                                                let have = g.inv.count(&n.item);
                                                let ok = have >= n.count;
                                                let short = g.data.item(&n.item).map(|d| d.name.clone()).unwrap_or_else(|| n.item.clone());
                                                ui.label(RichText::new(format!("• {} {}/{}", short, have.min(n.count), n.count)).font(f_medium(12.5)).color(if ok { OK } else { BAD }));
                                            }
                                            if let Some(lock) = &lock_txt {
                                                ui.label(RichText::new(format!("Bloqueada: {lock}")).font(f_medium(12.5)).color(Color32::from_rgb(0xf0, 0x8a, 0x8a)));
                                            } else if let Some(st) = &recipe.station {
                                                let owned = stations.iter().any(|s| s == st);
                                                ui.label(RichText::new(format!("Estação: {} {}", crate::inventory::station_label(st), if owned { "(por perto)" } else { "(ausente)" })).font(f_medium(12.5)).color(if owned { OK } else { WARN }));
                                            }
                                            let hint = if can {
                                                "Clique para criar"
                                            } else if let Some(lock) = &lock_txt {
                                                lock.as_str()
                                            } else {
                                                "Materiais ou estação insuficientes"
                                            };
                                            ui.label(RichText::new(hint).font(f_medium(12.0)).color(if can { GOLD } else if !is_unlocked { Color32::from_rgb(0xf0, 0x8a, 0x8a) } else { FAINT }));
                                        });
                                    }
                                });
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("{n_ready} receita(s) pronta(s) para criar  ·  I / Esc fecha")).font(f_medium(12.0)).color(FAINT));
                        });
                    });
                });
        })
        .response
        .rect;

    // ── movimentação livre dos itens (estilo Minecraft/Terraria) ───────────
    let (pointer_pos, primary_pressed, primary_released, secondary_pressed, secondary_released, shift) = ctx.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.secondary_pressed(),
            i.pointer.secondary_released(),
            i.modifiers.shift,
        )
    });
    if let Some(pos) = pointer_pos {
        let hovered_slot = slot_rects.iter().position(|r| r.contains(pos));
        let hovered_equip = equip_rects.iter().position(|r| r.contains(pos));
        if primary_pressed || secondary_pressed {
            let right = secondary_pressed && !primary_pressed;
            if let Some(eslot) = hovered_equip {
                if ui_state.held.is_none() {
                    if right {
                        // botão direito no espaço equipado: devolve direto para a mochila
                        if let Some(item) = g.player.equipment.slot(eslot).map(str::to_string) {
                            if g.inv.add(&g.data, &item, 1) == 0 {
                                g.player.equipment.set_slot(eslot, None);
                                if let Some(def) = g.data.item(&item) {
                                    g.toast(format!("{} desequipado.", def.name));
                                }
                            } else {
                                g.toast("Inventário cheio! Use o clique esquerdo para segurar o item.");
                            }
                        }
                    } else if let Some(item) = g.player.equipment.slot(eslot).map(str::to_string) {
                        // clique esquerdo tira o item equipado para a mão
                        g.player.equipment.set_slot(eslot, None);
                        ui_state.held = Some(Stack::new(&item, 1));
                        ui_state.inv_drag_from = None;
                    }
                } else if !right {
                    try_equip_held(g, &mut ui_state.held, eslot);
                    ui_state.inv_drag_from = None;
                }
            } else if let Some(slot) = hovered_slot {
                let mut equipped_direct = false;
                if ui_state.held.is_none() && shift && !right {
                    // Shift+clique em armadura/acessório veste direto no espaço livre
                    if let Some(st) = g.inv.slots.get(slot).and_then(|s| s.clone()) {
                        if st.count == 1 && g.is_equippable(&st.item) {
                            if let Some(eslot) = g.find_free_equip_slot(&st.item) {
                                g.inv.slots[slot] = None;
                                g.player.equipment.set_slot(eslot, Some(st.item.clone()));
                                g.equip_feedback(&st.item);
                                equipped_direct = true;
                            }
                        }
                    }
                }
                if !equipped_direct {
                    if ui_state.held.is_none() {
                        g.inv.interact_slot(&g.data, &mut ui_state.held, slot, right, shift);
                        ui_state.inv_drag_from = if ui_state.held.is_some() { Some(slot) } else { None };
                    } else {
                        g.inv.interact_slot(&g.data, &mut ui_state.held, slot, right, false);
                        ui_state.inv_drag_from = None;
                    }
                }
            } else if !panel_rect.contains(pos) && ui_state.held.is_some() {
                ui_state.drop_held(g);
            }
        }
        if primary_released || secondary_released {
            if let Some(origin) = ui_state.inv_drag_from.take() {
                let right = secondary_released && !primary_released;
                if let Some(eslot) = hovered_equip {
                    if !right && ui_state.held.is_some() {
                        try_equip_held(g, &mut ui_state.held, eslot);
                    }
                } else if let Some(slot) = hovered_slot {
                    if slot != origin && ui_state.held.is_some() {
                        g.inv.interact_slot(&g.data, &mut ui_state.held, slot, right, false);
                    }
                } else if !panel_rect.contains(pos) && ui_state.held.is_some() {
                    ui_state.drop_held(g);
                }
            }
        }
    }

    // pilha segurada desenhada junto ao cursor
    if let Some(st) = ui_state.held.clone() {
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, egui::Id::new("held_item_layer")));
            let r = Rect::from_min_size(pos + vec2(10.0, 10.0), vec2(42.0, 42.0));
            paint_item(&p, atlas, &g.data, &st.item, r.shrink(3.0), Color32::WHITE);
            if st.count > 1 {
                let t = format!("{}", st.count);
                let tp = pos2(r.right() - 3.0, r.bottom() - 1.0);
                p.text(tp + vec2(1.0, 1.0), Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgba_unmultiplied(0, 0, 0, 230));
                p.text(tp, Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgb(0xf4, 0xef, 0xe6));
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }

    if let Some(idx) = clicked_recipe {
        if let Err(e) = g.craft(idx) {
            g.toast(e);
        }
    }
    if close {
        ui_state.return_held(g);
    }
    close
}

// Baú ---------------------------------------------------------------------------

/// Painel do baú: 20 espaços do baú + os 40 do inventário, com a mesma
/// movimentação livre (clique, arraste, botão direito, shift). Devolve true
/// quando o jogador pediu para fechar.
pub fn draw_chest(ctx: &egui::Context, g: &mut Game, atlas: &Atlas, ui_state: &mut UiState) -> bool {
    let mut close = false;
    let mut take_all = false;
    let Some(chest0) = ui_state.chest.clone() else {
        return false;
    };
    let holding = ui_state.held.is_some();
    let screen = ctx.screen_rect();
    dim_screen(ctx, 0.66, Color32::from_rgb(4, 3, 9));
    let slot = 46.0;
    let sgap = 6.0;
    let grid_w = 10.0 * slot + 9.0 * sgap;
    let panel_w = grid_w + 44.0;
    let total = crate::inventory::SLOTS + CHEST_SLOTS;
    let mut inv_view = crate::inventory::Inventory {
        slots: Vec::with_capacity(total),
    };
    inv_view.slots.extend(g.inv.slots.iter().cloned());
    inv_view.slots.extend(chest0.slots.iter().cloned());
    let mut slot_rects: Vec<Rect> = vec![Rect::NOTHING; total];

    let panel_rect = egui::Area::new(egui::Id::new("chest_panel"))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 248))
                .stroke(Stroke::new(1.2, fill_alpha(GOLD, 0.45)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(panel_w);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Baú").font(f_title(25.0)).color(GOLD_BRIGHT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let btn = egui::Button::new(RichText::new("Fechar (Esc)").font(f_pixel(16.0)).color(MUTED))
                                .fill(Color32::TRANSPARENT)
                                .stroke(panel_border(0.2))
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(btn).clicked() {
                                close = true;
                            }
                            let all = egui::Button::new(RichText::new("Pegar tudo").font(f_pixel(16.0)).color(GOLD_BRIGHT))
                                .fill(Color32::from_rgb(0x26, 0x1e, 0x38))
                                .stroke(panel_border(0.35))
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(all).clicked() {
                                take_all = true;
                            }
                        });
                    });
                    ui.label(RichText::new("Clique/arraste para mover  ·  Direito: metade/1  ·  Shift: move para o atalho").font(f_medium(11.5)).color(FAINT));
                    ui.add_space(8.0);

                    // grade do baú (2 linhas de 10)
                    for row in 0..2usize {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = sgap;
                            for col in 0..10usize {
                                let local = row * 10 + col;
                                let i = crate::inventory::SLOTS + local;
                                let (r, resp) = ui.allocate_exact_size(vec2(slot, slot), Sense::click());
                                slot_rects[i] = r;
                                let stack = inv_view.slots.get(i).and_then(|s| s.clone());
                                draw_slot(ui.painter(), atlas, &g.data, r, stack.as_ref(), false, resp.hovered(), None);
                                if resp.hovered() && !holding {
                                    ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.4, fill_alpha(GOLD_BRIGHT, 0.6)), egui::StrokeKind::Inside);
                                }
                                if let Some(st) = stack {
                                    if !holding {
                                        let item = st.item.clone();
                                        resp.on_hover_ui(|ui| item_tooltip(ui, &g.data, &item));
                                    }
                                }
                            }
                        });
                        ui.add_space(sgap);
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("Seu inventário").font(f_semi(14.0)).color(MUTED));
                    ui.add_space(4.0);
                    // inventário (4 linhas de 10: atalho + mochila)
                    for row in 0..4usize {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = sgap;
                            for col in 0..10usize {
                                let i = row * 10 + col;
                                let (r, resp) = ui.allocate_exact_size(vec2(slot, slot), Sense::click());
                                slot_rects[i] = r;
                                let stack = inv_view.slots.get(i).and_then(|s| s.clone());
                                let selected = g.selected == i;
                                let number = if i < HOTBAR { Some(if i == 9 { 0 } else { i + 1 }) } else { None };
                                draw_slot(ui.painter(), atlas, &g.data, r, stack.as_ref(), selected, resp.hovered(), number);
                                if i >= HOTBAR && resp.hovered() && !holding {
                                    ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.4, fill_alpha(GOLD_BRIGHT, 0.6)), egui::StrokeKind::Inside);
                                }
                                if let Some(st) = stack {
                                    if !holding {
                                        let item = st.item.clone();
                                        resp.on_hover_ui(|ui| item_tooltip(ui, &g.data, &item));
                                    }
                                }
                            }
                        });
                        ui.add_space(sgap);
                    }
                });
        })
        .response
        .rect;

    // ── movimentação livre dos itens (inventário + baú no mesmo espaço) ────
    let (pointer_pos, primary_pressed, primary_released, secondary_pressed, secondary_released, shift) = ctx.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.secondary_pressed(),
            i.pointer.secondary_released(),
            i.modifiers.shift,
        )
    });
    if let Some(pos) = pointer_pos {
        let hovered_slot = slot_rects.iter().position(|r| r.contains(pos));
        if primary_pressed || secondary_pressed {
            let right = secondary_pressed && !primary_pressed;
            if let Some(slot) = hovered_slot {
                if ui_state.held.is_none() {
                    inv_view.interact_slot(&g.data, &mut ui_state.held, slot, right, shift);
                    ui_state.inv_drag_from = if ui_state.held.is_some() { Some(slot) } else { None };
                } else {
                    inv_view.interact_slot(&g.data, &mut ui_state.held, slot, right, false);
                    ui_state.inv_drag_from = None;
                }
            } else if !panel_rect.contains(pos) && ui_state.held.is_some() {
                ui_state.drop_held(g);
            }
        }
        if primary_released || secondary_released {
            if let Some(origin) = ui_state.inv_drag_from.take() {
                let right = secondary_released && !primary_released;
                if let Some(slot) = hovered_slot {
                    if slot != origin && ui_state.held.is_some() {
                        inv_view.interact_slot(&g.data, &mut ui_state.held, slot, right, false);
                    }
                } else if !panel_rect.contains(pos) && ui_state.held.is_some() {
                    ui_state.drop_held(g);
                }
            }
        }
    }

    // "Pegar tudo": passa o que couber do baú para o inventário
    if take_all {
        for ci in 0..CHEST_SLOTS {
            let Some(st) = inv_view.slots[crate::inventory::SLOTS + ci].clone() else {
                continue;
            };
            let max = g.inv.max_stack(&g.data, &st.item);
            let mut left = st.count;
            for s in inv_view.slots[..crate::inventory::SLOTS].iter_mut().flatten() {
                if s.item == st.item && s.count < max && left > 0 {
                    let take = (max - s.count).min(left);
                    s.count += take;
                    left -= take;
                }
            }
            for idx in 0..crate::inventory::SLOTS {
                if left == 0 {
                    break;
                }
                if inv_view.slots[idx].is_none() {
                    let take = max.min(left);
                    inv_view.slots[idx] = Some(Stack::new(&st.item, take));
                    left -= take;
                }
            }
            let chest_idx = crate::inventory::SLOTS + ci;
            inv_view.slots[chest_idx] = if left == 0 { None } else { Some(Stack::new(&st.item, left)) };
        }
    }

    // pilha segurada junto ao cursor
    if let Some(st) = ui_state.held.clone() {
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, egui::Id::new("held_item_layer")));
            let r = Rect::from_min_size(pos + vec2(10.0, 10.0), vec2(42.0, 42.0));
            paint_item(&p, atlas, &g.data, &st.item, r.shrink(3.0), Color32::WHITE);
            if st.count > 1 {
                let t = format!("{}", st.count);
                let tp = pos2(r.right() - 3.0, r.bottom() - 1.0);
                p.text(tp + vec2(1.0, 1.0), Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgba_unmultiplied(0, 0, 0, 230));
                p.text(tp, Align2::RIGHT_BOTTOM, &t, f_pixel(15.0), Color32::from_rgb(0xf4, 0xef, 0xe6));
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }

    // grava de volta no inventário e no baú do mundo
    g.inv.slots = inv_view.slots[..crate::inventory::SLOTS].to_vec();
    let chest_slots: Vec<Option<Stack>> = inv_view.slots[crate::inventory::SLOTS..].to_vec();
    let chest_pos = (chest0.tx, chest0.ty);
    if let Some(c) = ui_state.chest.as_mut() {
        c.slots = chest_slots.clone();
    }
    if let Some(world_chest) = g.world.chests.get_mut(&chest_pos) {
        world_chest.items = chest_slots.into_iter().flatten().collect();
    }
    if close {
        ui_state.close_chest(g);
    }
    close
}

// Pausa e morte ------------------------------------------------------------------

pub fn draw_pause(ctx: &egui::Context, g: &Game) -> PauseAction {
    let mut action = PauseAction::None;
    dim_screen(ctx, 0.62, Color32::from_rgb(4, 3, 9));
    egui::Area::new(egui::Id::new("pause_panel"))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 248))
                .stroke(Stroke::new(1.2, fill_alpha(GOLD, 0.45)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(26))
                .show(ui, |ui| {
                    ui.set_width(380.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Jogo pausado").font(f_title(36.0)).color(GOLD_BRIGHT));
                        ui.add_space(2.0);
                        let ptx = (g.player.cx() / crate::world::TILE).floor() as i32;
                        let pty = (g.player.cy() / crate::world::TILE).floor() as i32;
                        ui.label(
                            RichText::new(format!(
                                "Dia {}  ·  {}  ·  Vida {}/{}  ·  Abates {}",
                                g.world.day,
                                depth_pt(g.world.depth_label(ptx, pty, &g.data)),
                                g.player.hp.ceil().max(0.0) as i32,
                                g.player.max_hp,
                                g.stats.enemies_killed
                            ))
                            .font(f_medium(13.0))
                            .color(MUTED),
                        );
                        ui.add_space(22.0);
                        if styled_button(ui, "Continuar", true, vec2(330.0, 50.0), f_title_semi(19.0)).clicked() {
                            action = PauseAction::Resume;
                        }
                        ui.add_space(10.0);
                        if styled_button(ui, "Salvar jogo", false, vec2(330.0, 46.0), f_title_semi(18.0)).clicked() {
                            action = PauseAction::Save;
                        }
                        ui.add_space(10.0);
                        if styled_button(ui, "Skins", false, vec2(330.0, 46.0), f_title_semi(18.0)).clicked() {
                            action = PauseAction::Skins;
                        }
                        ui.add_space(10.0);
                        if styled_button(ui, "Salvar e sair", false, vec2(330.0, 46.0), f_title_semi(18.0)).clicked() {
                            action = PauseAction::SaveQuit;
                        }
                        ui.add_space(14.0);
                        ui.label(RichText::new("Dica: tochas afastam a escuridão — e slimes soltam gel para fazê-las.").font(f_text(12.0)).color(FAINT));
                    });
                });
        });
    action
}

pub fn draw_death(ctx: &egui::Context, g: &Game, t: f32) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("death_layer"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let p = ui.painter();
            let pulse = 0.5 + 0.5 * (t * 2.4).sin();
            p.rect_filled(Rect::from_min_size(screen.min, screen.size()), 0.0, Color32::from_rgba_unmultiplied(46, 6, 12, (150.0 + 20.0 * pulse) as u8));
        });
    egui::Area::new(egui::Id::new("death_text"))
        .anchor(Align2::CENTER_CENTER, [0.0, -20.0])
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_width(640.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(640.0, 90.0), Sense::hover());
                let p = ui.painter();
                p.text(r.center() + vec2(4.0, 5.0), Align2::CENTER_CENTER, "Você morreu", f_title(68.0), Color32::from_rgba_unmultiplied(0, 0, 0, 200));
                p.text(r.center(), Align2::CENTER_CENTER, "Você morreu", f_title(68.0), Color32::from_rgb(0xff, 0x7a, 0x7e));
                ui.add_space(8.0);
                ui.label(RichText::new("Renascendo na vila...").font(f_pixel(24.0)).color(TEXT));
                ui.add_space(14.0);
                let total = 2.8f32;
                let frac = (1.0 - g.player.respawn_t / total).clamp(0.0, 1.0);
                let (bar, _) = ui.allocate_exact_size(vec2(360.0, 14.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(bar, CornerRadius::same(5), Color32::from_rgba_unmultiplied(10, 6, 10, 200));
                let fill = Rect::from_min_size(bar.min + vec2(2.0, 2.0), vec2((bar.width() - 4.0) * frac, bar.height() - 4.0));
                p.rect_filled(fill, CornerRadius::same(3), Color32::from_rgb(0xe9, 0x57, 0x60));
                p.rect_stroke(bar, CornerRadius::same(5), panel_border(0.45), egui::StrokeKind::Inside);
                ui.add_space(10.0);
                ui.label(RichText::new("Seus itens continuam com você. Cuidado com a lava e com o Inferno.").font(f_text(13.5)).color(MUTED));
            });
        });
}

// Skins ---------------------------------------------------------------------------

fn draw_skin_preview(ui: &mut Ui, atlas: &Atlas, skin: &crate::skins::Skin, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(10, 8, 16, 255));
    p.rect_stroke(rect, CornerRadius::same(8), panel_border(0.25), egui::StrokeKind::Inside);
    let key = skin.atlas_key();
    let uv = atlas.get(&key);
    let (sw, sh) = atlas.size_of(&key);
    if sw > 0.0 && sh > 0.0 {
        let k = ((h - 14.0) / sh).min((w - 14.0) / sw);
        let dw = sw * k;
        let dh = sh * k;
        let dst = Rect::from_min_size(pos2(rect.center().x - dw * 0.5, rect.bottom() - 7.0 - dh), vec2(dw, dh));
        render::draw_uv(p, atlas, uv, dst, Color32::WHITE, false);
    }
}

pub fn draw_skins(
    ctx: &egui::Context,
    skins: &crate::skins::Skins,
    st: &mut SkinsUi,
    atlas: &Atlas,
    t: f32,
) -> SkinsAction {
    let mut action = SkinsAction::None;
    let screen = ctx.screen_rect();
    dim_screen(ctx, 0.72, Color32::from_rgb(4, 3, 9));

    // arrastar e soltar um .zip/.png na janela
    let dropped: Option<String> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .find_map(|f| f.path.as_ref().map(|p| p.display().to_string()))
    });
    let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if let Some(p) = dropped {
        action = SkinsAction::Import { path: p, name: st.name_input.clone() };
    }

    let panel_w = (screen.width() - 130.0).clamp(720.0, 840.0);
    let list_h = (screen.height() - 430.0).clamp(140.0, 330.0);
    let _ = t;

    egui::Area::new(egui::Id::new("skins_panel"))
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x12, 0x0f, 0x1b, 249))
                .stroke(Stroke::new(1.2, fill_alpha(GOLD, 0.45)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(panel_w);
                    // cabeçalho
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Skins").font(f_title(28.0)).color(GOLD_BRIGHT));
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("Em uso: {}", skins.active_name())).font(f_medium(13.0)).color(MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let btn = egui::Button::new(RichText::new("Fechar (Esc)").font(f_pixel(16.0)).color(MUTED))
                                .fill(Color32::TRANSPARENT)
                                .stroke(panel_border(0.2))
                                .corner_radius(CornerRadius::same(6));
                            if ui.add(btn).clicked() {
                                action = SkinsAction::Close;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.label(RichText::new("Escolha a aparência do personagem. Skins de imagem única ganham animação de balanço ao andar, pular, atacar e minerar.").font(f_medium(12.5)).color(FAINT));
                    ui.add_space(10.0);

                    egui::ScrollArea::vertical()
                        .id_salt("skins_scroll")
                        .max_height(list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for sk in &skins.list {
                                let in_use = sk.id == skins.active;
                                let card = Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(0x1b, 0x16, 0x29, 255))
                                    .stroke(Stroke::new(1.0, if in_use { fill_alpha(GOLD_BRIGHT, 0.65) } else { fill_alpha(GOLD, 0.18) }))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(12, 9));
                                card.show(ui, |ui| {
                                    let row_w = panel_w - 24.0;
                                    ui.set_width(row_w);
                                    ui.horizontal(|ui| {
                                        draw_skin_preview(ui, atlas, sk, 64.0, 80.0);
                                        ui.add_space(10.0);
                                        let text_w = (row_w - 64.0 - 10.0 - 210.0).max(180.0);
                                        ui.allocate_ui_with_layout(vec2(text_w, 80.0), Layout::top_down(Align::LEFT), |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(&sk.name).font(f_title_semi(19.0)).color(if in_use { GOLD_BRIGHT } else { TEXT }));
                                                ui.label(RichText::new(if sk.builtin { "EMBUTIDA" } else { "ADICIONADA" }).font(f_semi(10.5)).color(FAINT));
                                            });
                                            ui.add_space(2.0);
                                            ui.label(RichText::new(&sk.desc).font(f_medium(12.5)).color(MUTED));
                                            ui.add_space(2.0);
                                            let anim = if sk.sprite.is_none() {
                                                if sk.run.is_empty() {
                                                    "12 quadros próprios: parado, andar, pular, cair, espada e picareta.".to_string()
                                                } else {
                                                    format!("12 quadros animados + {} quadros próprios de corrida.", sk.run.len())
                                                }
                                            } else if !sk.run.is_empty() {
                                                format!("Imagem parada + {} quadros próprios de corrida (direita e esquerda) e animação procedural no resto.", sk.run.len())
                                            } else {
                                                "Imagem única com animação procedural (balanço, impulso e inclinação). Envie um .gif para ter corrida própria.".to_string()
                                            };
                                            ui.label(RichText::new(anim).font(f_text(12.0)).color(FAINT));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if in_use {
                                                ui.label(RichText::new("Em uso").font(f_title_semi(15.0)).color(GOLD_BRIGHT));
                                            } else if styled_button(ui, "Usar", true, vec2(84.0, 36.0), f_title_semi(15.0)).clicked() {
                                                action = SkinsAction::Use(sk.id.clone());
                                            }
                                            if !sk.builtin {
                                                if st.confirm_remove.as_deref() == Some(sk.id.as_str()) {
                                                    if styled_button(ui, "Confirmar", false, vec2(94.0, 34.0), f_semi(13.0)).clicked() {
                                                        action = SkinsAction::Remove(sk.id.clone());
                                                        st.confirm_remove = None;
                                                    }
                                                } else {
                                                    let btn = egui::Button::new(RichText::new("Remover").font(f_semi(13.0)).color(MUTED))
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(panel_border(0.2))
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(vec2(82.0, 34.0));
                                                    if ui.add(btn).clicked() {
                                                        st.confirm_remove = Some(sk.id.clone());
                                                    }
                                                }
                                            }
                                        });
                                    });
                                });
                                ui.add_space(8.0);
                            }
                        });

                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(RichText::new("ADICIONAR SKIN OU CORRIDA (.GIF)").font(f_semi(13.0)).color(GOLD));
                    ui.add_space(4.0);
                    let mut import_now = false;
                    let path_clean = st.path_input.trim().trim_matches('"').trim().to_ascii_lowercase();
                    let is_gif = path_clean.ends_with(".gif");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Arquivo").font(f_semi(12.5)).color(MUTED));
                        let r1 = Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 235))
                            .stroke(Stroke::new(1.0, fill_alpha(GOLD, 0.25)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut st.path_input)
                                        .id(egui::Id::new("skins_path_input"))
                                        .font(f_medium(13.5))
                                        .text_color(TEXT)
                                        .background_color(Color32::TRANSPARENT)
                                        .frame(false)
                                        .desired_width(300.0)
                                        .hint_text(RichText::new("ex.: ~/Downloads/minha-skin.zip ou .png").font(f_text(12.5)).color(FAINT)),
                                )
                            })
                            .inner;
                        if r1.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            import_now = true;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("Nome").font(f_semi(12.5)).color(MUTED));
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 235))
                            .stroke(Stroke::new(1.0, fill_alpha(GOLD, 0.25)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut st.name_input)
                                        .id(egui::Id::new("skins_name_input"))
                                        .font(f_medium(13.5))
                                        .text_color(TEXT)
                                        .background_color(Color32::TRANSPARENT)
                                        .frame(false)
                                        .desired_width(150.0)
                                        .hint_text(RichText::new("opcional").font(f_text(12.5)).color(FAINT)),
                                );
                            });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let add_label = if is_gif { "Aplicar corrida (.gif)" } else { "Adicionar skin" };
                        let add_w = if is_gif { 196.0 } else { 160.0 };
                        if styled_button(ui, add_label, true, vec2(add_w, 38.0), f_title_semi(15.5)).clicked() || import_now {
                            action = SkinsAction::Import { path: st.path_input.clone(), name: st.name_input.clone() };
                        }
                        ui.add_space(6.0);
                        if styled_button(ui, "Abrir pasta de skins", false, vec2(190.0, 38.0), f_semi(14.0)).clicked() {
                            action = SkinsAction::OpenFolder;
                        }
                        ui.add_space(6.0);
                        let hint = if hovering_file {
                            RichText::new("Solte o arquivo aqui para adicionar!").font(f_semi(12.5)).color(GOLD_BRIGHT)
                        } else {
                            RichText::new("ou arraste e solte .zip/.png (skin) ou .gif (corrida)").font(f_text(12.0)).color(FAINT)
                        };
                        ui.label(hint);
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new("Skin: .zip de export de personagem (Idle/rotations/east.png), .png transparente virado para a direita ou pasta.").font(f_text(11.5)).color(FAINT));
                    ui.label(RichText::new("Corrida: .gif (ex.: ..._east.gif) — aplica os quadros na skin em uso; arquivos com \"west\" no nome são espelhados.").font(f_text(11.5)).color(FAINT));
                    ui.label(RichText::new(format!("Pasta de skins: {}", skins.dir.display())).font(f_text(11.5)).color(FAINT));
                    if let Some(err) = &st.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).font(f_medium(13.0)).color(BAD));
                    }
                    if let Some(info) = &st.info {
                        ui.add_space(4.0);
                        ui.label(RichText::new(info).font(f_medium(13.0)).color(OK));
                    }
                });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abrir_bau_carrega_itens_e_fechar_devolve_a_mao() {
        let mut g = Game::new(5);
        g.world.chests.insert(
            (2, 2),
            crate::world::Chest {
                items: vec![Stack::new("wood", 10), Stack::new("torch", 4)],
            },
        );
        let mut st = UiState::default();
        st.open_chest(&mut g, 2, 2);
        {
            let c = st.chest.as_ref().expect("baú aberto");
            assert_eq!(c.slots.len(), CHEST_SLOTS);
            assert_eq!(c.slots[0], Some(Stack::new("wood", 10)));
            assert_eq!(c.slots[1], Some(Stack::new("torch", 4)));
            assert!(c.slots[2].is_none());
        }
        st.held = Some(Stack::new("gel", 3));
        st.close_chest(&mut g);
        assert!(st.chest.is_none());
        assert!(st.held.is_none());
        assert!(g.inv.count("gel") >= 3, "a pilha na mão volta para o inventário");
    }
}
