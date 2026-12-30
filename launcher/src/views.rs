//! Páginas de conteúdo: Início, Novidades, Configurações e Registros.
//!
//! Tudo é desenhado com o painter (visual sob medida), com interação feita
//! por `ui.interact`/`ui.put` em cima dos retângulos calculados.

use crate::app::{App, Busy, CheckState, LogTab, Page, CONTENT_PAD};
use crate::icons::{self, Icon};
use crate::model::NormalizedRelease;
use crate::theme;
use crate::updater::UpdatePhase;
use crate::util;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Galley, Layout, Painter,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
};
use std::f32::consts::{FRAC_PI_2, PI};
use std::hash::Hash;
use std::sync::Arc;

// ─────────────────────────────────────────────────────────────────────────────
// Utilidades de texto
// ─────────────────────────────────────────────────────────────────────────────

/// Substitui `{0}`, `{1}`, ... pelos argumentos (mesma regra do Lua).
pub fn fmt(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'}' {
                if let Ok(idx) = template[i + 1..j].parse::<usize>() {
                    if let Some(v) = args.get(idx) {
                        out.push_str(v);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        // Mantém o caractere (UTF-8) intacto.
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Corta um texto longo com reticências.
pub fn elide(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "…".into();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// Corta o texto até caber em `max_w` com a fonte indicada (reticências no fim).
fn fit_text(painter: &Painter, text: &str, font: FontId, max_w: f32) -> String {
    if painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max_w
    {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        let w = painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

fn text_w(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font, Color32::WHITE)
        .size()
        .x
}

// ─────────────────────────────────────────────────────────────────────────────
// Pintura: brilhos, gradientes arredondados, botões
// ─────────────────────────────────────────────────────────────────────────────

/// Brilho radial suave (camadas de círculos com alfa decrescente).
pub fn paint_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let layers = 9;
    let a = color.a() as f32 / 255.0;
    for i in 0..layers {
        let t = (i as f32 + 1.0) / layers as f32; // 0..1
        let r = radius * t;
        let alpha = a * 0.45 * (1.0 - t).powf(1.6);
        if alpha > 0.002 {
            painter.circle_filled(center, r, theme::alpha(color, alpha));
        }
    }
}

/// Contorno de um retângulo arredondado (pontos no sentido horário).
fn rounded_outline(rect: Rect, radius: f32, seg: usize) -> Vec<Pos2> {
    let r = radius.max(0.0).min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut pts = Vec::with_capacity(4 * (seg + 1));
    if r <= 0.01 {
        pts.extend_from_slice(&[rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()]);
        return pts;
    }
    let corners = [
        (rect.right() - r, rect.top() + r, -FRAC_PI_2, 0.0),
        (rect.right() - r, rect.bottom() - r, 0.0, FRAC_PI_2),
        (rect.left() + r, rect.bottom() - r, FRAC_PI_2, PI),
        (rect.left() + r, rect.top() + r, PI, PI + FRAC_PI_2),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=seg {
            let a = a0 + (a1 - a0) * (i as f32) / (seg as f32);
            pts.push(pos2(cx + a.cos() * r, cy + a.sin() * r));
        }
    }
    pts
}

/// Retângulo arredondado com gradiente vertical (topo → base).
fn rounded_gradient(painter: &Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let outline = rounded_outline(rect, radius, 6);
    let mut mesh = egui::Mesh::default();
    let color_at = |y: f32| -> Color32 {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        theme::mix(top, bottom, t)
    };
    let c = rect.center();
    mesh.colored_vertex(c, color_at(c.y));
    for p in &outline {
        mesh.colored_vertex(*p, color_at(p.y));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// Pequeno arco girando (indicador de atividade).
fn paint_spinner(painter: &Painter, center: Pos2, radius: f32, color: Color32, width: f32, now: f64) {
    let start = (now * 4.2) as f32;
    let sweep = 4.4f32;
    let seg = 22;
    let mut pts = Vec::with_capacity(seg + 1);
    for i in 0..=seg {
        let a = start + sweep * (i as f32) / (seg as f32);
        pts.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    // desenha em pedaços para o alfa crescer ao longo do arco
    for i in 0..seg {
        let t = (i as f32 + 1.0) / seg as f32;
        painter.line_segment(
            [pts[i], pts[i + 1]],
            Stroke::new(width, theme::alpha(color, t)),
        );
    }
}

fn status_color(tone: &str) -> Color32 {
    match tone {
        "ok" => theme::OK,
        "warn" => theme::WARN,
        "bad" => theme::BAD,
        "info" => theme::INFO,
        _ => theme::FAINT,
    }
}

fn status_icon(tone: &str) -> Icon {
    match tone {
        "ok" => Icon::Check,
        "warn" => Icon::Clock,
        "bad" => Icon::Alert,
        "info" => Icon::Refresh,
        _ => Icon::Clock,
    }
}

/// Estilo visual de um chip/botão pequeno.
#[derive(Clone, Copy)]
struct ChipStyle {
    bg: Color32,
    bg_hover: Color32,
    border: Color32,
    border_hover: Color32,
    fg: Color32,
    fg_hover: Color32,
}

fn chip_gold() -> ChipStyle {
    ChipStyle {
        bg: theme::alpha(theme::GOLD, 0.16),
        bg_hover: theme::alpha(theme::GOLD, 0.26),
        border: theme::alpha(theme::GOLD, 0.45),
        border_hover: theme::alpha(theme::GOLD_BRIGHT, 0.85),
        fg: theme::GOLD_BRIGHT,
        fg_hover: Color32::WHITE,
    }
}

fn chip_neutral() -> ChipStyle {
    ChipStyle {
        bg: theme::PANEL_2,
        bg_hover: theme::PANEL_3,
        border: theme::BORDER,
        border_hover: theme::BORDER_STRONG,
        fg: theme::mix(theme::TEXT, theme::MUTED, 0.25),
        fg_hover: theme::TEXT,
    }
}

fn paint_chip(
    ui: &Ui,
    rect: Rect,
    key: impl Hash,
    label: &str,
    icon: Option<Icon>,
    style: ChipStyle,
    enabled: bool,
    bold: bool,
) -> Response {
    let resp = ui.interact(
        rect,
        ui.id().with(&key),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(("chip_anim", &key)), resp.hovered() && enabled, 0.10);
    let bg = theme::mix(style.bg, style.bg_hover, t);
    let border = theme::mix(style.border, style.border_hover, t);
    let fg = if enabled {
        theme::mix(style.fg, style.fg_hover, t)
    } else {
        theme::FAINT
    };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(10), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let font = if bold { theme::f_semi(13.0) } else { theme::f_medium(12.5) };
    let g = p.layout_no_wrap(label.to_string(), font.clone(), fg);
    let icon_w = if icon.is_some() { 20.0 } else { 0.0 };
    let content_w = icon_w + g.size().x;
    let mut x = rect.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        let ir = Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(16.0, 16.0));
        icons::paint(p, ic, ir, fg, 1.65);
        x += 20.0;
    }
    let pos = pos2(x, rect.center().y - g.size().y * 0.5);
    p.galley(pos, g, fg);
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Mede e aloca um chip dentro do layout atual.
fn chip_button(
    ui: &mut Ui,
    key: impl Hash,
    label: &str,
    icon: Option<Icon>,
    style: ChipStyle,
    enabled: bool,
    bold: bool,
) -> Response {
    let font = if bold { theme::f_semi(13.0) } else { theme::f_medium(12.5) };
    let w = text_w(ui.painter(), label, font) + 26.0 + if icon.is_some() { 20.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
    paint_chip(ui, rect, key, label, icon, style, enabled, bold)
}

fn chip_width(painter: &Painter, label: &str, icon: Option<Icon>, bold: bool) -> f32 {
    let font = if bold { theme::f_semi(13.0) } else { theme::f_medium(12.5) };
    text_w(painter, label, font) + 26.0 + if icon.is_some() { 20.0 } else { 0.0 }
}

// ─────────────────────────────────────────────────────────────────────────────
// Entrada / saída da pintura
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Default, Clone, Copy, Debug)]
pub struct ContentOut {
    pub primary_clicked: bool,
    pub banner_clicked: bool,
    pub refresh_clicked: bool,
}

fn scroll_body<R>(ui: &mut Ui, body: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(
        UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)),
        |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let out = add(ui);
                    ui.add_space(10.0);
                    out
                })
                .inner
        },
    )
    .inner
}

pub fn paint_content(app: &mut App, ui: &mut Ui, content: Rect, now: f64) -> ContentOut {
    let mut out = ContentOut::default();
    let pad = CONTENT_PAD;
    let header_h = 98.0;
    let header_rect = Rect::from_min_size(
        pos2(content.left() + pad, content.top() + 16.0),
        vec2((content.width() - 2.0 * pad).max(200.0), header_h),
    );
    let show_refresh = matches!(app.page, Page::Home | Page::News);
    out.refresh_clicked = paint_header(app, ui, header_rect, show_refresh);

    let body = Rect::from_min_max(
        pos2(content.left() + pad, header_rect.bottom()),
        pos2(content.right() - pad, content.bottom() - 12.0),
    );
    if body.height() < 40.0 || body.width() < 200.0 {
        return out;
    }

    match app.page {
        Page::Home => {
            let r = scroll_body(ui, body, |ui| page_home(app, ui, now));
            out.primary_clicked = r.primary_clicked;
            out.banner_clicked = r.banner_clicked;
        }
        Page::News => {
            scroll_body(ui, body, |ui| page_news(app, ui, body.width(), now));
        }
        Page::Settings => {
            scroll_body(ui, body, |ui| page_settings(app, ui, now));
        }
        Page::Logs => {
            page_logs(app, ui, body, now);
        }
    }
    out
}

/// Cabeçalho da página (sobrancelha, título, subtítulo) + botão de verificar.
fn paint_header(app: &mut App, ui: &Ui, rect: Rect, show_refresh: bool) -> bool {
    let s = &app.strings;
    let painter = ui.painter().clone();
    let (eyebrow, title, sub) = match app.page {
        Page::Home => (&s.page_home_eyebrow, &s.page_home_title, &s.page_home_sub),
        Page::News => (&s.page_news_eyebrow, &s.page_news_title, &s.page_news_sub),
        Page::Settings => (
            &s.page_settings_eyebrow,
            &s.page_settings_title,
            &s.page_settings_sub,
        ),
        Page::Logs => (&s.page_logs_eyebrow, &s.page_logs_title, &s.page_logs_sub),
    };
    painter.text(
        pos2(rect.left(), rect.top()),
        Align2::LEFT_TOP,
        eyebrow,
        theme::f_pixel(11.5),
        theme::GOLD,
    );
    painter.text(
        pos2(rect.left() - 1.0, rect.top() + 15.0),
        Align2::LEFT_TOP,
        title,
        theme::f_title(31.0),
        theme::TEXT,
    );
    painter.text(
        pos2(rect.left(), rect.top() + 60.0),
        Align2::LEFT_TOP,
        sub,
        theme::f_text(13.5),
        theme::MUTED,
    );

    let mut clicked = false;
    if show_refresh {
        let checking = app.check_state == CheckState::Checking;
        let label = if checking { s.checking.clone() } else { s.check_updates.clone() };
        let icon = if checking { Icon::Refresh } else { Icon::Refresh };
        let style = chip_neutral();
        let w = chip_width(&painter, &label, Some(icon), false);
        let btn = Rect::from_min_size(pos2(rect.right() - w, rect.top() + 26.0), vec2(w, 36.0));
        let resp = paint_chip(ui, btn, "header_refresh", &label, Some(icon), style, !checking, false);
        if resp.clicked() {
            clicked = true;
        }
        if let Some(at) = app.checked_at {
            if app.check_state == CheckState::Done {
                let txt = fmt(&s.checked_at, &[&util::utc_hm(at)]);
                painter.text(
                    pos2(rect.right(), btn.bottom() + 6.0),
                    Align2::RIGHT_TOP,
                    txt,
                    theme::f_text(11.5),
                    theme::FAINT,
                );
            }
        }
        // pequeno indicador animado durante a verificação
        if checking {
            let p = ui.ctx().input(|i| i.time);
            let c = pos2(btn.left() + 22.0, btn.center().y);
            paint_spinner(&painter, c, 6.5, theme::GOLD, 1.8, p);
        }
    }
    clicked
}

// ─────────────────────────────────────────────────────────────────────────────
// Página inicial
// ─────────────────────────────────────────────────────────────────────────────

fn page_home(app: &mut App, ui: &mut Ui, now: f64) -> ContentOut {
    let mut out = ContentOut::default();
    let w = ui.available_width();
    let decision = app.decision.clone();
    let strings = app.strings.clone();

    // 1) Aviso de launcher desatualizado
    if !decision.banner.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 48.0), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect(
            rect,
            CornerRadius::same(12),
            theme::alpha(theme::GOLD, 0.08),
            Stroke::new(1.0_f32, theme::alpha(theme::GOLD, 0.35)),
            StrokeKind::Inside,
        );
        let ic = Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), vec2(18.0, 18.0));
        icons::paint(&painter, Icon::Sparkles, ic, theme::GOLD_BRIGHT, 1.6);
        let can_update = decision.banner_action == "update_launcher";
        let mut text_right = rect.right() - 18.0;
        if can_update {
            let label = &strings.banner_update_launcher;
            let bw = text_w(&painter, label, theme::f_semi(12.5)) + 28.0;
            let btn = Rect::from_min_size(pos2(rect.right() - 10.0 - bw, rect.center().y - 16.0), vec2(bw, 32.0));
            let resp = paint_chip(ui, btn, "banner_update", label, Some(Icon::Download), chip_gold(), true, true);
            if resp.clicked() {
                out.banner_clicked = true;
            }
            text_right = btn.left() - 12.0;
        }
        let g = painter.layout(
            decision.banner.clone(),
            theme::f_medium(13.0),
            theme::TEXT,
            (text_right - rect.left() - 46.0).max(40.0),
        );
        painter.galley(
            pos2(rect.left() + 44.0, rect.center().y - g.size().y * 0.5),
            g,
            theme::TEXT,
        );
        ui.add_space(12.0);
    }

    // 2) Cartão principal com a arte
    let hero_h = (w * 0.40).clamp(322.0, 392.0);
    let (hero, _) = ui.allocate_exact_size(vec2(w, hero_h), Sense::hover());
    paint_hero(app, ui, hero, &decision, &strings, now, &mut out);

    ui.add_space(16.0);

    // 3) Cartões de informação
    let gap = 14.0;
    let card_w = ((w - 2.0 * gap) / 3.0).floor();
    let card_h = 114.0;
    let (row, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
    let c1 = Rect::from_min_size(row.min, vec2(card_w, card_h));
    let c2 = c1.translate(vec2(card_w + gap, 0.0));
    let c3 = Rect::from_min_size(pos2(row.right() - card_w, row.top()), vec2(card_w, card_h));
    {
        let p = ui.painter_at(row);
        paint_info_card(
            &p,
            c1,
            Icon::Clock,
            theme::GOLD,
            &strings.card_installed,
            &decision.version_installed,
            &decision.card_installed_sub,
            theme::TEXT,
            true,
        );
        paint_info_card(
            &p,
            c2,
            Icon::DownloadCloud,
            theme::INFO,
            &strings.card_latest,
            &decision.version_latest,
            &decision.card_latest_sub,
            theme::TEXT,
            true,
        );
        let sc = status_color(&decision.status_tone);
        paint_info_card(
            &p,
            c3,
            status_icon(&decision.status_tone),
            sc,
            &strings.card_status,
            &decision.status_text,
            &decision.card_status_sub,
            sc,
            false,
        );
    }

    ui.add_space(16.0);

    // 4) Novidades da versão mais recente
    let latest: Option<NormalizedRelease> = app.releases.first().cloned();
    let card_pad = 22.0;
    let inner_w = w - card_pad * 2.0;
    let painter = ui.painter().clone();
    let mut notes: Vec<NoteLine> = Vec::new();
    let mut empty_note: Option<Arc<Galley>> = None;
    match &latest {
        Some(rel) => {
            notes = layout_notes(&painter, &rel.sections, inner_w, 8);
            if notes.is_empty() {
                empty_note = Some(painter.layout(
                    strings.latest_notes_empty.clone(),
                    theme::f_text(13.5),
                    theme::MUTED,
                    inner_w,
                ));
            }
        }
        None => {
            let msg = if app.check_state == CheckState::Checking {
                strings.status_checking_sub.clone()
            } else if app.check_state == CheckState::Error {
                strings.hint_offline_retry.clone()
            } else {
                strings.news_empty_text.clone()
            };
            empty_note = Some(painter.layout(msg, theme::f_text(13.5), theme::MUTED, inner_w));
        }
    }
    let notes_h = if let Some(g) = &empty_note { g.size().y } else { notes_height(&notes) };
    let head_h = 24.0;
    let card_h2 = card_pad + head_h + 12.0 + notes_h + card_pad;
    let (card, _) = ui.allocate_exact_size(vec2(w, card_h2), Sense::hover());
    {
        let p = ui.painter_at(card);
        p.rect(card, CornerRadius::same(14), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        p.text(
            pos2(card.left() + card_pad, card.top() + card_pad),
            Align2::LEFT_TOP,
            &decision.latest_notes_title,
            theme::f_pixel(12.0),
            theme::GOLD,
        );
        // link "ver todas as novidades"
        let link_label = &strings.see_all_news;
        let font = theme::f_medium(12.5);
        let lw = text_w(&p, link_label, font.clone()) + 24.0;
        let link = Rect::from_min_size(
            pos2(card.right() - card_pad - lw, card.top() + card_pad - 6.0),
            vec2(lw, 30.0),
        );
        let resp = ui.interact(link, ui.id().with("home_see_news"), Sense::click());
        let t = ui
            .ctx()
            .animate_bool_with_time(ui.id().with("home_see_news_h"), resp.hovered(), 0.1);
        let col = theme::mix(theme::GOLD, theme::GOLD_BRIGHT, t);
        let g = p.layout_no_wrap(link_label.clone(), font, col);
        let tx = link.left() + 4.0;
        p.galley(pos2(tx, link.center().y - g.size().y * 0.5), g.clone(), col);
        icons::paint(
            &p,
            Icon::ChevronRight,
            Rect::from_center_size(pos2(tx + g.size().x + 12.0, link.center().y), vec2(14.0, 14.0)),
            col,
            1.8,
        );
        if t > 0.01 {
            p.line_segment(
                [
                    pos2(tx, link.center().y + 9.0),
                    pos2(tx + g.size().x * t, link.center().y + 9.0),
                ],
                Stroke::new(1.0_f32, theme::alpha(col, 0.6)),
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            app.set_page(Page::News, now);
        }

        let y0 = card.top() + card_pad + head_h + 12.0;
        if let Some(g) = &empty_note {
            let h = g.size().y;
            p.galley(pos2(card.left() + card_pad, y0), g.clone(), theme::MUTED);
            let _ = h;
        } else {
            paint_notes(&p, card.left() + card_pad, y0, &notes);
        }
    }

    ui.add_space(18.0);
    // 5) Rodapé
    let (foot, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
    let p = ui.painter_at(foot);
    p.text(
        pos2(foot.center().x, foot.top() + 4.0),
        Align2::CENTER_TOP,
        &strings.footer_made,
        theme::f_text(11.5),
        theme::FAINT,
    );
    out
}

#[allow(clippy::too_many_arguments)]
fn paint_hero(
    app: &mut App,
    ui: &mut Ui,
    rect: Rect,
    decision: &crate::model::Decision,
    strings: &crate::model::Strings,
    now: f64,
    out: &mut ContentOut,
) {
    let painter = ui.painter_at(rect);
    let radius = 18.0f32;

    // imagem de fundo (cobre o cartão, recorte central levemente puxado para baixo)
    let img_aspect = 1816.0 / 720.0;
    let rect_aspect = rect.width() / rect.height();
    let uv = if rect_aspect > img_aspect {
        let vh = img_aspect / rect_aspect;
        let top = (1.0 - vh) * 0.35;
        Rect::from_min_max(pos2(0.0, top), pos2(1.0, top + vh))
    } else {
        let vw = rect_aspect / img_aspect;
        Rect::from_min_max(pos2((1.0 - vw) * 0.5, 0.0), pos2(0.5 + vw * 0.5, 1.0))
    };
    painter.image(
        app.tex_hero.id(),
        rect,
        uv,
        Color32::WHITE,
    );

    // escurecimento inferior para leitura do texto
    {
        let mut mesh = egui::Mesh::default();
        let steps = 10;
        let y0 = rect.top() + rect.height() * 0.40;
        let y1 = rect.bottom();
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let y = y0 + (y1 - y0) * t;
            let a = (t * t * 0.90).clamp(0.0, 0.90);
            let c = theme::alpha(theme::BG_DEEP, a);
            mesh.colored_vertex(pos2(rect.left(), y), c);
            mesh.colored_vertex(pos2(rect.right(), y), c);
            if i > 0 {
                let base = (i as u32 - 1) * 2;
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    // selo (badge) no canto superior esquerdo
    if !decision.badge.is_empty() {
        let font = theme::f_pixel(11.5);
        let g = painter.layout_no_wrap(decision.badge.clone(), font, theme::GOLD_BRIGHT);
        let chip = Rect::from_min_size(
            pos2(rect.left() + 22.0, rect.top() + 20.0),
            vec2(g.size().x + 26.0, 28.0),
        );
        painter.rect(
            chip,
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(0x12, 0x0c, 0x16, 215),
            Stroke::new(1.0_f32, theme::alpha(theme::GOLD, 0.55)),
            StrokeKind::Inside,
        );
        let dot_col = if decision.badge.starts_with("NOVA") || decision.badge.starts_with("NEW") {
            theme::CRIMSON_BRIGHT
        } else {
            theme::GOLD
        };
        painter.circle_filled(pos2(chip.left() + 13.0, chip.center().y), 3.0, dot_col);
        painter.galley(
            pos2(chip.left() + 21.0, chip.center().y - g.size().y * 0.5),
            g,
            theme::GOLD_BRIGHT,
        );
    }

    // título + subtítulo (canto inferior esquerdo)
    let btn_w = 330.0f32.min(rect.width() * 0.40);
    let btn_h = 84.0f32;
    let btn = Rect::from_min_size(
        pos2(rect.right() - 22.0 - btn_w, rect.bottom() - 22.0 - btn_h),
        vec2(btn_w, btn_h),
    );
    let text_w_max = (btn.left() - rect.left() - 46.0).clamp(140.0, rect.width() * 0.58);
    let sub_font = theme::f_text(14.0);
    let sub_g = painter.layout(decision.hero_subtitle.clone(), sub_font, theme::MUTED, text_w_max);
    let sub_y = rect.bottom() - 24.0 - sub_g.size().y;
    let title_font = theme::f_title(33.0);
    let title_g = painter.layout(decision.hero_title.clone(), title_font, theme::TEXT, text_w_max);
    let title_y = sub_y - 8.0 - title_g.size().y;

    // sombra do título
    let shadow = theme::alpha(Color32::BLACK, 0.55);
    painter.galley(pos2(rect.left() + 25.0, title_y + 2.0), title_g.clone(), shadow);
    painter.galley(pos2(rect.left() + 24.0, title_y), title_g, theme::TEXT);
    painter.galley(pos2(rect.left() + 24.0, sub_y), sub_g, theme::MUTED);

    // coluna direita: dica ou progresso, acima do botão
    let col_top = rect.top() + 66.0;
    let col_bottom = btn.top() - 12.0;
    if app.busy.is_some() {
        paint_progress_block(app, &painter, strings, Rect::from_min_max(pos2(btn.left() - 6.0, col_bottom - 66.0), pos2(btn.right(), col_bottom)), now);
    } else if !decision.hint.is_empty() && col_bottom - col_top > 24.0 {
        let g = painter.layout(
            decision.hint.clone(),
            theme::f_medium(12.5),
            theme::WARN,
            btn_w + 12.0,
        );
        let y = (col_bottom - g.size().y).max(col_top);
        painter.galley(pos2(btn.right() - g.size().x, y), g, theme::WARN);
    }

    // botão principal
    let clicked = paint_action_button(ui, btn, "hero_primary", decision, now);
    if clicked && decision.enabled {
        out.primary_clicked = true;
    }

    // contorno sutil por cima da imagem
    let _ = radius;
}

fn paint_progress_block(app: &App, painter: &Painter, strings: &crate::model::Strings, rect: Rect, now: f64) {
    let phase = &app.progress.phase;
    let lang = &app.settings.language;
    let asset_label = |asset: &str| -> String {
        // "mortalha-linux-x64.tar.gz" → "mortalha-linux-x64.tar.gz" (mantém o nome do arquivo)
        let _ = asset;
        asset.to_string()
    };
    let is_launcher = matches!(app.busy, Some(Busy::Launcher));
    let (label, bytes_line, frac): (String, Option<String>, Option<f32>) = match phase {
        UpdatePhase::Starting => (strings.progress_starting.clone(), None, None),
        UpdatePhase::Downloading { asset, done, total } => {
            let name = asset_label(asset);
            let label = if is_launcher {
                let ver = app.launcher_update.as_ref().map(|u| u.version.clone()).unwrap_or_default();
                fmt(&strings.progress_downloading_launcher, &[&ver])
            } else {
                fmt(&strings.progress_downloading, &[&name])
            };
            let bytes = if *total > 0 {
                fmt(
                    &strings.progress_bytes,
                    &[&util::bytes_label(*done, lang), &util::bytes_label(*total, lang)],
                )
            } else {
                util::bytes_label(*done, lang)
            };
            let f = if *total > 0 {
                Some((*done as f32 / *total as f32).clamp(0.0, 1.0))
            } else {
                None
            };
            (label, Some(bytes), f)
        }
        UpdatePhase::Verifying => (strings.progress_verifying.clone(), None, None),
        UpdatePhase::Extracting => (strings.progress_extracting.clone(), None, None),
        UpdatePhase::Finishing => (strings.progress_finishing.clone(), None, None),
    };

    let p = painter.with_clip_rect(rect.expand2(vec2(4.0, 4.0)));
    p.rect(
        rect,
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(0x0d, 0x0b, 0x15, 225),
        Stroke::new(1.0_f32, theme::BORDER),
        StrokeKind::Inside,
    );
    let label_g = p.layout(
        fit_text(&p, &label, theme::f_medium(12.5), rect.width() - 20.0),
        theme::f_medium(12.5),
        theme::TEXT,
        rect.width() - 20.0,
    );
    p.galley(pos2(rect.left() + 12.0, rect.top() + 9.0), label_g, theme::TEXT);

    let bar = Rect::from_min_size(pos2(rect.left() + 12.0, rect.bottom() - 24.0), vec2(rect.width() - 24.0, 6.0));
    p.rect_filled(bar, CornerRadius::same(3), theme::PANEL_3);
    if let Some(f) = frac {
        if f > 0.0 {
            let fill = Rect::from_min_size(bar.min, vec2((bar.width() * f).max(6.0), bar.height()));
            rounded_gradient(&p, fill, 3.0, theme::GOLD_BRIGHT, theme::EMBER);
        }
    } else {
        // barra indeterminada: um brilho que percorre a barra
        let t = ((now * 1.15) % 1.0) as f32;
        let seg_w = bar.width() * 0.30;
        let x = bar.left() - seg_w + (bar.width() + seg_w) * t;
        let fill = Rect::from_min_max(pos2(x, bar.top()), pos2((x + seg_w).min(bar.right()), bar.bottom()));
        if fill.width() > 1.0 {
            rounded_gradient(&p, fill, 3.0, theme::GOLD, theme::CRIMSON);
        }
    }
    if let Some(b) = &bytes_line {
        p.text(
            pos2(rect.right() - 12.0, rect.top() + 11.0),
            Align2::RIGHT_CENTER,
            b,
            theme::f_text(11.5),
            theme::MUTED,
        );
    }
}

/// Cores do botão principal conforme o tom decidido pelo Lua.
fn button_palette(tone: &str, enabled: bool) -> (Color32, Color32, Color32, Color32) {
    // (topo, base, texto, brilho)
    if !enabled {
        return (theme::PANEL_2, theme::mix(theme::PANEL_2, theme::PANEL, 0.7), theme::MUTED, Color32::TRANSPARENT);
    }
    match tone {
        "play" => (
            Color32::from_rgb(0xea, 0x5c, 0x62),
            Color32::from_rgb(0xa3, 0x23, 0x33),
            Color32::from_rgb(0xff, 0xfa, 0xf4),
            theme::CRIMSON_BRIGHT,
        ),
        "update" => (
            Color32::from_rgb(0xf7, 0xd2, 0x88),
            Color32::from_rgb(0xbf, 0x89, 0x34),
            Color32::from_rgb(0x1c, 0x12, 0x06),
            theme::GOLD_BRIGHT,
        ),
        "danger" => (
            Color32::from_rgb(0x44, 0x1d, 0x27),
            Color32::from_rgb(0x2c, 0x14, 0x1c),
            Color32::from_rgb(0xff, 0xc2, 0xc4),
            theme::CRIMSON_BRIGHT,
        ),
        _ => (
            theme::PANEL_2,
            theme::mix(theme::PANEL_2, theme::PANEL, 0.7),
            theme::TEXT,
            Color32::TRANSPARENT,
        ),
    }
}

fn paint_action_button(ui: &Ui, rect: Rect, key: &'static str, decision: &crate::model::Decision, now: f64) -> bool {
    let enabled = decision.enabled;
    let resp = ui.interact(
        rect,
        ui.id().with(key),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with((key, "hover")), resp.hovered() && enabled, 0.12);
    let pressed = resp.is_pointer_button_down_on() && enabled;
    let (top, bot, txt, glow) = button_palette(&decision.tone, enabled);
    let radius = 16.0f32;
    let p = ui.painter();

    // brilho externo
    if enabled && glow != Color32::TRANSPARENT {
        let grow = 5.0 + 4.0 * t;
        rounded_gradient(
            p,
            rect.expand2(vec2(grow, grow + 2.0)),
            radius + grow,
            theme::alpha(glow, 0.10 + 0.10 * t),
            theme::alpha(glow, 0.02 + 0.04 * t),
        );
    }
    // sombra
    p.rect_filled(
        rect.translate(vec2(0.0, 6.0)).expand2(vec2(1.0, 0.0)),
        CornerRadius::same(16),
        Color32::from_black_alpha(70),
    );

    let body = if pressed { rect.translate(vec2(0.0, 1.5)) } else { rect };
    let top_h = theme::mix(top, Color32::WHITE, 0.10 * t);
    let bot_h = theme::mix(bot, Color32::WHITE, 0.04 * t);
    rounded_gradient(p, body, radius, top_h, bot_h);

    // contorno interno claro + brilho no topo
    let border = if enabled {
        theme::mix(theme::alpha(Color32::WHITE, 0.24), theme::alpha(Color32::WHITE, 0.42), t)
    } else {
        theme::BORDER
    };
    p.rect_stroke(body, CornerRadius::same(16), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    if enabled {
        // faixa de vidro na metade superior
        let glass = Rect::from_min_max(
            pos2(body.left() + 10.0, body.top() + 2.0),
            pos2(body.right() - 10.0, body.top() + body.height() * 0.48),
        );
        rounded_gradient(
            p,
            glass,
            12.0,
            theme::alpha(Color32::WHITE, 0.12 + 0.05 * t),
            theme::alpha(Color32::WHITE, 0.0),
        );
    }

    // conteúdo
    let cy = body.center().y;
    let icon_center = pos2(body.left() + 40.0, cy);
    let has_sub = !decision.primary_sub.is_empty();
    let busy_wait = decision.primary == "wait" || decision.primary == "running";
    // círculo do ícone
    let circle_fill = if enabled {
        if decision.tone == "update" {
            Color32::from_rgba_unmultiplied(0x1c, 0x12, 0x06, 40)
        } else if decision.tone == "play" {
            Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 36)
        } else {
            Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 22)
        }
    } else {
        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 14)
    };
    p.circle_filled(icon_center, 21.0, circle_fill);
    if decision.primary == "wait" {
        paint_spinner(p, icon_center, 9.0, txt, 2.3, now);
    } else if decision.primary == "running" {
        // aro pulsante
        let pulse = 0.55 + 0.45 * ((now * 3.0).sin() * 0.5 + 0.5) as f32;
        p.circle_stroke(icon_center, 21.0, Stroke::new(1.5_f32, theme::alpha(theme::GOLD, pulse)));
        let ir = Rect::from_center_size(icon_center, vec2(18.0, 18.0));
        icons::paint(p, Icon::Play, ir, theme::GOLD_BRIGHT, 1.6);
    } else {
        let icon = match decision.primary.as_str() {
            "play" => Some(Icon::Play),
            "install" => Some(Icon::Download),
            "update" => Some(Icon::DownloadCloud),
            "retry" => Some(Icon::Refresh),
            "unavailable" => Some(Icon::Alert),
            _ => None,
        };
        if let Some(ic) = icon {
            let ir = Rect::from_center_size(icon_center, vec2(19.0, 19.0));
            icons::paint(p, ic, ir, txt, 2.0);
        }
    }
    let _ = busy_wait;

    let text_x = body.left() + 74.0;
    let max_w = (body.right() - 14.0 - text_x).max(40.0);
    let label = fit_text(p, &decision.primary_label, theme::f_semi(18.5), max_w);
    let label_g = p.layout_no_wrap(label, theme::f_semi(18.5), txt);
    let sub_col = if enabled {
        theme::alpha(txt, 0.80)
    } else {
        theme::FAINT
    };
    if has_sub {
        let sub = fit_text(p, &decision.primary_sub, theme::f_medium(12.0), max_w);
        let sub_g = p.layout_no_wrap(sub, theme::f_medium(12.0), sub_col);
        p.galley(pos2(text_x, cy - 9.0 - label_g.size().y * 0.5), label_g, txt);
        p.galley(pos2(text_x, cy + 11.0 - sub_g.size().y * 0.5), sub_g, sub_col);
    } else {
        p.galley(pos2(text_x, cy - label_g.size().y * 0.5), label_g, txt);
    }

    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked() && enabled
}

#[allow(clippy::too_many_arguments)]
fn paint_info_card(
    p: &Painter,
    rect: Rect,
    icon: Icon,
    accent: Color32,
    label: &str,
    value: &str,
    sub: &str,
    value_color: Color32,
    value_pixel: bool,
) {
    p.rect(rect, CornerRadius::same(14), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
    let box_rect = Rect::from_min_size(pos2(rect.left() + 16.0, rect.top() + 20.0), vec2(40.0, 40.0));
    p.rect_filled(box_rect, CornerRadius::same(11), theme::alpha(accent, 0.14));
    p.rect_stroke(
        box_rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, theme::alpha(accent, 0.28)),
        StrokeKind::Inside,
    );
    icons::paint(p, icon, box_rect.shrink(10.5), accent, 1.9);

    let tx = box_rect.right() + 13.0;
    let max_w = (rect.right() - 16.0 - tx).max(40.0);
    let label_txt = fit_text(p, label, theme::f_semi(10.5), max_w);
    p.galley(
        pos2(tx, rect.top() + 21.0),
        p.layout_no_wrap(label_txt, theme::f_semi(10.5), theme::FAINT),
        theme::FAINT,
    );

    // valor: ajusta o tamanho para caber
    if value_pixel {
        let size = if text_w(p, value, theme::f_pixel(31.0)) <= max_w { 31.0 } else { 25.0 };
        let txt = fit_text(p, value, theme::f_pixel(size), max_w);
        p.galley(
            pos2(tx - 1.0, rect.top() + 37.0),
            p.layout_no_wrap(txt, theme::f_pixel(size), value_color),
            value_color,
        );
    } else {
        let mut size = 21.0;
        for s in [21.0f32, 19.0, 17.0, 15.5, 14.0] {
            size = s;
            if text_w(p, value, theme::f_title_semi(s)) <= max_w {
                break;
            }
        }
        let txt = fit_text(p, value, theme::f_title_semi(size), max_w);
        p.galley(
            pos2(tx, rect.top() + 39.0 + (21.0 - size) * 0.35),
            p.layout_no_wrap(txt, theme::f_title_semi(size), value_color),
            value_color,
        );
    }

    let sub_txt = fit_text(p, sub, theme::f_text(12.0), max_w + 20.0);
    p.galley(
        pos2(rect.left() + 18.0, rect.bottom() - 16.0 - 16.0),
        p.layout_no_wrap(sub_txt, theme::f_text(12.0), theme::MUTED),
        theme::MUTED,
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Notas de atualização
// ─────────────────────────────────────────────────────────────────────────────

enum NoteLine {
    Section(Arc<Galley>),
    Item(Arc<Galley>),
}

fn layout_notes(painter: &Painter, sections: &[crate::model::NotesSection], width: f32, max_items: usize) -> Vec<NoteLine> {
    let mut out = Vec::new();
    let mut count = 0usize;
    for sec in sections {
        if count >= max_items {
            break;
        }
        let title = painter.layout(
            sec.title.clone(),
            theme::f_semi(12.5),
            theme::GOLD,
            width,
        );
        out.push(NoteLine::Section(title));
        for item in &sec.items {
            if count >= max_items {
                break;
            }
            let g = painter.layout(item.clone(), theme::f_text(13.5), theme::TEXT, (width - 18.0).max(60.0));
            out.push(NoteLine::Item(g));
            count += 1;
        }
    }
    out
}

fn notes_height(lines: &[NoteLine]) -> f32 {
    let mut h = 0.0f32;
    let mut first = true;
    let mut last_was_section = false;
    for line in lines {
        match line {
            NoteLine::Section(g) => {
                if !first {
                    h += 12.0;
                }
                h += g.size().y + 6.0;
                last_was_section = true;
            }
            NoteLine::Item(g) => {
                h += g.size().y + 6.0;
                last_was_section = false;
            }
        }
        first = false;
    }
    if last_was_section {
        h -= 6.0;
    }
    h
}

fn paint_notes(painter: &Painter, x: f32, y0: f32, lines: &[NoteLine]) {
    let mut y = y0;
    let mut first = true;
    for line in lines {
        match line {
            NoteLine::Section(g) => {
                if !first {
                    y += 12.0;
                }
                painter.galley(pos2(x, y), g.clone(), theme::GOLD);
                y += g.size().y + 6.0;
            }
            NoteLine::Item(g) => {
                let dot = pos2(x + 4.0, y + 9.0);
                painter.circle_filled(dot, 2.2, theme::CRIMSON_BRIGHT);
                painter.galley(pos2(x + 18.0, y), g.clone(), theme::TEXT);
                y += g.size().y + 6.0;
            }
        }
        first = false;
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Novidades
// ─────────────────────────────────────────────────────────────────────────────

fn page_news(app: &mut App, ui: &mut Ui, full_w: f32, _now: f64) {
    let w = full_w.min(ui.available_width());
    let s = app.strings.clone();
    let releases = app.releases.clone();

    // aviso de modo offline com dados em cache
    if app.check_state == CheckState::Error && !releases.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(
            rect,
            CornerRadius::same(11),
            theme::alpha(theme::WARN, 0.08),
            Stroke::new(1.0_f32, theme::alpha(theme::WARN, 0.30)),
            StrokeKind::Inside,
        );
        icons::paint(
            &p,
            Icon::Alert,
            Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(17.0, 17.0)),
            theme::WARN,
            1.7,
        );
        let msg = fit_text(&p, &s.offline_news, theme::f_medium(13.0), rect.width() - 62.0);
        p.galley(
            pos2(rect.left() + 42.0, rect.center().y - 9.0),
            p.layout_no_wrap(msg, theme::f_medium(13.0), theme::WARN),
            theme::WARN,
        );
        ui.add_space(12.0);
    }

    if releases.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(w, 286.0), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(16), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        let icon_center = pos2(rect.center().x, rect.top() + 74.0);
        p.circle_filled(icon_center, 34.0, theme::alpha(theme::GOLD, 0.10));
        p.circle_stroke(icon_center, 34.0, Stroke::new(1.0_f32, theme::alpha(theme::GOLD, 0.30)));
        icons::paint(
            &p,
            Icon::News,
            Rect::from_center_size(icon_center, vec2(30.0, 30.0)),
            theme::GOLD,
            1.9,
        );
        p.text(
            pos2(rect.center().x, rect.top() + 128.0),
            Align2::CENTER_TOP,
            &s.news_empty_title,
            theme::f_title(25.0),
            theme::TEXT,
        );
        let msg_w = (rect.width() * 0.66).clamp(260.0, 520.0);
        let g = p.layout(s.news_empty_text.clone(), theme::f_text(14.0), theme::MUTED, msg_w);
        p.galley(
            pos2(rect.center().x - g.size().x * 0.5, rect.top() + 170.0),
            g,
            theme::MUTED,
        );
        if app.check_state == CheckState::Error && !app.check_error.is_empty() {
            let err = p.layout(app.check_error.clone(), theme::f_text(12.5), theme::BAD, msg_w);
            p.galley(
                pos2(rect.center().x - err.size().x * 0.5, rect.top() + 222.0),
                err,
                theme::BAD,
            );
        } else if app.check_state == CheckState::Checking {
            let g = p.layout_no_wrap(s.checking.clone(), theme::f_text(12.5), theme::FAINT);
            p.galley(
                pos2(rect.center().x - g.size().x * 0.5, rect.top() + 222.0),
                g,
                theme::FAINT,
            );
        }
        return;
    }

    let pad = 24.0;
    let inner_w = w - pad * 2.0;
    for (i, rel) in releases.iter().take(12).enumerate() {
        let p = ui.painter().clone();
        // cabeçalho
        let title_font = theme::f_title(24.0);
        let title_g = p.layout(rel.title.clone(), title_font, theme::TEXT, inner_w - 170.0);
        let meta_h = 26.0;
        let notes = layout_notes(&p, &rel.sections, inner_w, 200);
        let notes_h = if notes.is_empty() {
            p.layout(s.news_notes_empty.clone(), theme::f_text(13.5), theme::MUTED, inner_w)
                .size()
                .y
        } else {
            notes_height(&notes)
        };
        let card_h = pad + title_g.size().y + 8.0 + meta_h + 14.0 + notes_h + pad + 4.0;
        let (card, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
        let p = ui.painter_at(card);
        p.rect(card, CornerRadius::same(16), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        if i == 0 {
            // filete dourado no topo do cartão atual
            let accent = Rect::from_min_max(pos2(card.left() + 22.0, card.top() + 1.0), pos2(card.left() + 22.0 + 86.0, card.top() + 4.0));
            p.rect_filled(accent, CornerRadius::same(2), theme::GOLD);
        }
        let y = card.top() + pad;
        p.galley(pos2(card.left() + pad, y), title_g.clone(), theme::TEXT);

        // botão "abrir no github" no canto superior direito
        if !rel.url.is_empty() {
            let label = &s.news_open_github;
            let bw = chip_width(&p, label, Some(Icon::ChevronRight), false);
            let btn = Rect::from_min_size(
                pos2(card.right() - pad - bw, y + 4.0),
                vec2(bw, 34.0),
            );
            let resp = paint_chip(ui, btn, ("news_open", i), label, Some(Icon::ChevronRight), chip_neutral(), true, false);
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(rel.url.clone()));
            }
        }

        // linha de metadados: versão, data, selos
        let mut x = card.left() + pad;
        let my = y + title_g.size().y + 8.0 + meta_h * 0.5;
        let chip_font = theme::f_pixel(12.0);
        let ver_txt = format!("v{}", rel.version);
        let vg = p.layout_no_wrap(ver_txt, chip_font, theme::GOLD_BRIGHT);
        let vrect = Rect::from_min_size(pos2(x, my - 12.0), vec2(vg.size().x + 18.0, 24.0));
        p.rect(
            vrect,
            CornerRadius::same(7),
            theme::alpha(theme::GOLD, 0.14),
            Stroke::new(1.0_f32, theme::alpha(theme::GOLD, 0.35)),
            StrokeKind::Inside,
        );
        p.galley(pos2(vrect.left() + 9.0, my - vg.size().y * 0.5), vg.clone(), theme::GOLD_BRIGHT);
        x = vrect.right() + 12.0;

        if !rel.date.is_empty() {
            let ir = Rect::from_center_size(pos2(x + 7.0, my), vec2(14.0, 14.0));
            icons::paint(&p, Icon::Clock, ir, theme::FAINT, 1.5);
            let dg = p.layout_no_wrap(rel.date.clone(), theme::f_text(12.5), theme::MUTED);
            p.galley(pos2(x + 18.0, my - dg.size().y * 0.5), dg.clone(), theme::MUTED);
            x += 18.0 + dg.size().x + 12.0;
        }
        if i == 0 {
            let tag = &s.news_current;
            let tg = p.layout_no_wrap(tag.clone(), theme::f_pixel(11.0), Color32::from_rgb(0xff, 0xc4, 0xc6));
            let trect = Rect::from_min_size(pos2(x, my - 11.0), vec2(tg.size().x + 16.0, 22.0));
            p.rect(
                trect,
                CornerRadius::same(7),
                theme::alpha(theme::CRIMSON, 0.24),
                Stroke::new(1.0_f32, theme::alpha(theme::CRIMSON_BRIGHT, 0.5)),
                StrokeKind::Inside,
            );
            p.galley(pos2(trect.left() + 8.0, my - tg.size().y * 0.5), tg, Color32::from_rgb(0xff, 0xc4, 0xc6));
            x = trect.right() + 8.0;
        }
        if rel.prerelease {
            let tag = &s.news_prerelease;
            let tg = p.layout_no_wrap(tag.clone(), theme::f_pixel(11.0), theme::INFO);
            let trect = Rect::from_min_size(pos2(x, my - 11.0), vec2(tg.size().x + 16.0, 22.0));
            p.rect(
                trect,
                CornerRadius::same(7),
                theme::alpha(theme::INFO, 0.16),
                Stroke::new(1.0_f32, theme::alpha(theme::INFO, 0.4)),
                StrokeKind::Inside,
            );
            p.galley(pos2(trect.left() + 8.0, my - tg.size().y * 0.5), tg, theme::INFO);
        }

        // notas
        let ny = y + title_g.size().y + 8.0 + meta_h + 14.0;
        if notes.is_empty() {
            let g = p.layout(s.news_notes_empty.clone(), theme::f_text(13.5), theme::MUTED, inner_w);
            p.galley(pos2(card.left() + pad, ny), g, theme::MUTED);
        } else {
            paint_notes(&p, card.left() + pad, ny, &notes);
        }
        ui.add_space(14.0);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Configurações
// ─────────────────────────────────────────────────────────────────────────────

fn section_label(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 2.0, rect.bottom() - 5.0),
        Align2::LEFT_BOTTOM,
        text,
        theme::f_pixel(11.5),
        theme::GOLD,
    );
}

fn paint_switch(painter: &Painter, rect: Rect, t: f32, accent: Color32) {
    let track_off = theme::PANEL_3;
    let track_on = accent;
    let track = theme::mix(track_off, track_on, t);
    painter.rect_filled(rect, CornerRadius::same(13), track);
    painter.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0_f32, theme::alpha(Color32::WHITE, 0.10 + 0.10 * t)),
        StrokeKind::Inside,
    );
    let knob_x = rect.left() + 13.0 + (rect.width() - 26.0) * t;
    let knob_c = pos2(knob_x, rect.center().y);
    painter.circle_filled(
        knob_c + vec2(0.0, 1.0),
        9.5,
        Color32::from_black_alpha(60),
    );
    let knob_col = if t > 0.5 {
        Color32::from_rgb(0x1a, 0x14, 0x0c)
    } else {
        theme::mix(theme::MUTED, theme::TEXT, 0.4)
    };
    let kc = theme::mix(theme::mix(theme::MUTED, theme::TEXT, 0.4), knob_col, t);
    painter.circle_filled(knob_c, 9.5, kc);
}

fn page_settings(app: &mut App, ui: &mut Ui, now: f64) {
    let w = ui.available_width();
    let s = app.strings.clone();

    // ── GERAL ────────────────────────────────────────────────────────────────
    section_label(ui, &s.settings_section_general);
    ui.add_space(6.0);

    let langs = app.cfg.app.languages.clone();
    let row_h = 72.0;
    let gen_h = row_h * 2.0 + 86.0 + 16.0;
    let (gen, _) = ui.allocate_exact_size(vec2(w, gen_h), Sense::hover());
    {
        let p = ui.painter_at(gen);
        p.rect(gen, CornerRadius::same(14), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        let x0 = gen.left() + 20.0;
        let tx = x0 + 44.0;
        let right = gen.right() - 20.0;

        // linha 1: idioma
        let row1 = Rect::from_min_size(pos2(gen.left() + 8.0, gen.top() + 8.0), vec2(gen.width() - 16.0, 86.0));
        p.text(pos2(tx, row1.top() + 16.0), Align2::LEFT_TOP, &s.settings_language, theme::f_medium(14.5), theme::TEXT);
        p.galley(
            pos2(tx, row1.top() + 38.0),
            p.layout(s.settings_language_hint.clone(), theme::f_text(12.5), theme::MUTED, row1.width() - 48.0 - 230.0),
            theme::MUTED,
        );
        // seletor segmentado
        let seg_h = 34.0;
        let gap = 6.0;
        let labels: Vec<(String, String)> = langs
            .iter()
            .map(|l| (l.clone(), language_label(l).to_string()))
            .collect();
        let widths: Vec<f32> = labels
            .iter()
            .map(|(_, lab)| text_w(&p, lab, theme::f_semi(13.0)) + 28.0)
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + gap * (labels.len().saturating_sub(1)) as f32;
        let mut sx = right - total;
        let sy = row1.center().y - seg_h * 0.5;
        for ((code, lab), cw) in labels.iter().zip(widths.iter()) {
            let r = Rect::from_min_size(pos2(sx, sy), vec2(*cw, seg_h));
            let selected = *code == app.settings.language;
            let style = if selected { chip_gold() } else { chip_neutral() };
            let resp = paint_chip(ui, r, ("lang", code.clone()), lab, None, style, true, selected);
            if resp.clicked() && !selected {
                app.set_language(code, now);
            }
            sx += cw + gap;
        }

        // linha 2 e 3: interruptores
        let toggles: [(&str, &str, bool, &'static str); 2] = [
            (&s.settings_check_on_start, &s.settings_check_on_start_hint, app.settings.check_on_start, "tg_check"),
            (&s.settings_minimize, &s.settings_minimize_hint, app.settings.minimize_on_play, "tg_min"),
        ];
        for (i, (title, hint, value, key)) in toggles.iter().enumerate() {
            let ry = gen.top() + 8.0 + 86.0 + row_h * i as f32;
            let row = Rect::from_min_size(pos2(gen.left() + 8.0, ry), vec2(gen.width() - 16.0, row_h));
            let resp = ui.interact(row, ui.id().with(key), Sense::click());
            let t = ui
                .ctx()
                .animate_bool_with_time(ui.id().with((key, "sw")), *value, 0.14);
            if resp.hovered() {
                p.rect_filled(row, CornerRadius::same(10), theme::alpha(Color32::WHITE, 0.028));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            // ícone
            let icon_box = Rect::from_center_size(pos2(x0 + 20.0, row.center().y), vec2(38.0, 38.0));
            p.rect_filled(icon_box, CornerRadius::same(10), theme::alpha(theme::GOLD, 0.10));
            icons::paint(
                &p,
                if i == 0 { Icon::Refresh } else { Icon::Minimize },
                icon_box.shrink(10.0),
                theme::GOLD,
                1.8,
            );
            p.text(pos2(tx, row.center().y - 18.0), Align2::LEFT_CENTER, *title, theme::f_medium(14.5), theme::TEXT);
            let hint_txt = fit_text(&p, hint, theme::f_text(12.5), row.width() - 48.0 - 30.0 - 64.0);
            p.text(pos2(tx, row.center().y + 9.0), Align2::LEFT_CENTER, hint_txt, theme::f_text(12.5), theme::MUTED);
            let sw = Rect::from_min_size(pos2(right - 46.0, row.center().y - 13.0), vec2(46.0, 26.0));
            paint_switch(&p, sw, t, theme::GOLD);
            if resp.clicked() {
                match i {
                    0 => app.settings.check_on_start = !app.settings.check_on_start,
                    _ => app.settings.minimize_on_play = !app.settings.minimize_on_play,
                }
                app.save_settings_now(now);
            }
        }
        // divisórias
        for y in [gen.top() + 8.0 + 86.0, gen.top() + 8.0 + 86.0 + row_h] {
            p.line_segment(
                [pos2(gen.left() + 24.0, y), pos2(gen.right() - 24.0, y)],
                Stroke::new(1.0_f32, theme::BORDER_SOFT),
            );
        }
    }

    ui.add_space(22.0);

    // ── JOGO E INSTALAÇÃO ────────────────────────────────────────────────────
    section_label(ui, &s.settings_section_game);
    ui.add_space(6.0);

    let pad = 20.0;
    let inner = w - pad * 2.0;
    let probe = ui.painter().clone();
    let hint_font = theme::f_text(12.5);
    let hint_args = probe.layout(s.settings_extra_args_hint.clone(), hint_font.clone(), theme::MUTED, inner);
    let hint_folder = probe.layout(s.settings_folder_hint.clone(), hint_font.clone(), theme::MUTED, inner);
    let block_args = 22.0 + 4.0 + hint_args.size().y + 12.0 + 44.0 + 10.0 + 16.0;
    let block_folder = 22.0 + 4.0 + hint_folder.size().y + 12.0 + 42.0;
    let sep_h = 25.0;
    let game_h = pad + block_args + sep_h + block_folder + pad;
    let (game, _) = ui.allocate_exact_size(vec2(w, game_h), Sense::hover());
    {
        let p = ui.painter_at(game);
        p.rect(game, CornerRadius::same(14), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        let x0 = game.left() + pad;
        let mut y = game.top() + pad;

        // argumentos extras
        p.text(pos2(x0, y), Align2::LEFT_TOP, &s.settings_extra_args, theme::f_medium(14.5), theme::TEXT);
        y += 22.0 + 4.0;
        p.galley(pos2(x0, y), hint_args.clone(), theme::MUTED);
        y += hint_args.size().y + 12.0;
        let field = Rect::from_min_size(pos2(x0, y), vec2(inner, 44.0));
        let focused = ui.memory(|m| m.has_focus(egui::Id::new("extra_args_field")));
        p.rect(
            field,
            CornerRadius::same(10),
            theme::INPUT,
            Stroke::new(if focused { 1.5_f32 } else { 1.0_f32 }, if focused { theme::alpha(theme::GOLD, 0.75) } else { theme::BORDER }),
            StrokeKind::Inside,
        );
        let max_len = app.cfg.limits.extra_args;
        let hint_text = RichText::new(s.settings_extra_args_placeholder.clone())
            .color(theme::FAINT)
            .font(theme::f_text(14.0));
        let resp = ui.place(
            field.shrink2(vec2(1.0, 1.0)),
            egui::TextEdit::singleline(&mut app.extra_args_buf)
                .id(egui::Id::new("extra_args_field"))
                .font(theme::f_text(14.0))
                .text_color(theme::TEXT)
                .background_color(theme::INPUT)
                .frame(false)
                .vertical_align(Align::Center)
                .margin(egui::Margin::symmetric(12, 8))
                .char_limit(max_len)
                .hint_text(hint_text),
        );
        if resp.changed() {
            app.settings.extra_args = app.extra_args_buf.clone();
            app.save_settings_now(now);
        }
        if resp.lost_focus() {
            app.extra_args_buf = app.settings.extra_args.clone();
        }
        // contador de caracteres + estado salvo
        let count = app.extra_args_buf.chars().count();
        let counter = format!("{count}/{max_len}");
        p.text(
            pos2(field.right() - 2.0, field.bottom() + 11.0),
            Align2::RIGHT_CENTER,
            counter,
            theme::f_text(11.0),
            theme::FAINT,
        );
        if now < app.settings_saved_until {
            let a = ((app.settings_saved_until - now) / 2.4).clamp(0.0, 1.0) as f32;
            let col = theme::alpha(theme::OK, (a * 0.35 + 0.65).min(1.0));
            icons::paint(
                &p,
                Icon::Check,
                Rect::from_center_size(pos2(field.left() + 9.0, field.bottom() + 11.0), vec2(12.0, 12.0)),
                col,
                1.6,
            );
            p.text(
                pos2(field.left() + 20.0, field.bottom() + 11.0),
                Align2::LEFT_CENTER,
                &s.settings_saved,
                theme::f_text(11.0),
                col,
            );
        } else {
            p.text(
                pos2(field.left() + 2.0, field.bottom() + 11.0),
                Align2::LEFT_CENTER,
                &s.settings_saved_hint,
                theme::f_text(11.0),
                theme::FAINT,
            );
        }
        y += 44.0 + 10.0 + 16.0 + sep_h * 0.5;
        p.line_segment([pos2(game.left() + 24.0, y), pos2(game.right() - 24.0, y)], Stroke::new(1.0_f32, theme::BORDER_SOFT));
        y += sep_h * 0.5;

        // pasta de instalação
        p.text(pos2(x0, y), Align2::LEFT_TOP, &s.settings_folder, theme::f_medium(14.5), theme::TEXT);
        y += 22.0 + 4.0;
        p.galley(pos2(x0, y), hint_folder.clone(), theme::MUTED);
        y += hint_folder.size().y + 12.0;

        let path_str = app.paths.versions_dir().display().to_string();
        let open_label = &s.settings_open_folder;
        let copy_label = &s.settings_copy_path;
        let open_w = chip_width(&p, open_label, Some(Icon::Folder), false);
        let copy_w = chip_width(&p, copy_label, Some(Icon::Copy), false);
        let btns_total = open_w + copy_w + 8.0;
        let path_box = Rect::from_min_size(pos2(x0, y), vec2((inner - btns_total - 12.0).max(80.0), 42.0));
        p.rect(
            path_box,
            CornerRadius::same(10),
            theme::INPUT,
            Stroke::new(1.0_f32, theme::BORDER),
            StrokeKind::Inside,
        );
        let mono = FontId::new(12.0, FontFamily::Monospace);
        let path_txt = fit_text(&p, &path_str, mono.clone(), path_box.width() - 24.0);
        let pg = p.layout_no_wrap(path_txt, mono, theme::mix(theme::TEXT, theme::MUTED, 0.15));
        p.galley(pos2(path_box.left() + 12.0, path_box.center().y - pg.size().y * 0.5), pg, theme::TEXT);

        let open_rect = Rect::from_min_size(pos2(path_box.right() + 12.0, path_box.center().y - 17.0), vec2(open_w, 34.0));
        let copy_rect = Rect::from_min_size(pos2(open_rect.right() + 8.0, path_box.center().y - 17.0), vec2(copy_w, 34.0));
        if paint_chip(ui, open_rect, "open_folder", open_label, Some(Icon::Folder), chip_neutral(), true, false).clicked() {
            match util::open_folder(&app.paths.data_dir) {
                Ok(()) => {}
                Err(e) => {
                    let msg = fmt(&s.toast_folder_open_failed, &[&e]);
                    app.toast(msg, crate::app::ToastTone::Error, now);
                }
            }
        }
        if paint_chip(ui, copy_rect, "copy_path", copy_label, Some(Icon::Copy), chip_neutral(), true, false).clicked() {
            ui.ctx().copy_text(path_str.clone());
            app.toast(s.toast_copied.clone(), crate::app::ToastTone::Ok, now);
        }
    }

    ui.add_space(22.0);

    // ── SOBRE ────────────────────────────────────────────────────────────────
    section_label(ui, &s.settings_section_about);
    ui.add_space(6.0);

    let about_h = 124.0;
    let (about, _) = ui.allocate_exact_size(vec2(w, about_h), Sense::hover());
    {
        let p = ui.painter_at(about);
        p.rect(about, CornerRadius::same(14), theme::PANEL, Stroke::new(1.0_f32, theme::BORDER), StrokeKind::Inside);
        let x0 = about.left() + 20.0;
        let right = about.right() - 20.0;
        p.text(pos2(x0, about.top() + 18.0), Align2::LEFT_TOP, "Mortalha Launcher", theme::f_medium(15.0), theme::TEXT);
        let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
        let vg = p.layout_no_wrap(ver, theme::f_pixel(14.0), theme::GOLD_BRIGHT);
        p.galley(pos2(right - vg.size().x, about.top() + 18.0), vg, theme::GOLD_BRIGHT);
        let y1 = about.top() + 52.0;
        p.line_segment([pos2(about.left() + 20.0, y1), pos2(right, y1)], Stroke::new(1.0_f32, theme::BORDER_SOFT));
        p.text(pos2(x0, y1 + 17.0), Align2::LEFT_CENTER, &s.repo_label, theme::f_text(13.0), theme::MUTED);
        let mono = FontId::new(12.0, FontFamily::Monospace);
        let repo = fit_text(&p, &app.cfg.app.repo, mono.clone(), about.width() - 140.0);
        p.text(pos2(right, y1 + 17.0), Align2::RIGHT_CENTER, repo, mono, theme::TEXT);
        let y2 = y1 + 34.0;
        p.line_segment([pos2(about.left() + 20.0, y2), pos2(right, y2)], Stroke::new(1.0_f32, theme::BORDER_SOFT));
        p.text(pos2(x0, y2 + 19.0), Align2::LEFT_CENTER, &s.footer_made, theme::f_text(12.0), theme::FAINT);
    }
}

fn language_label(code: &str) -> &str {
    match code {
        "pt-BR" => "Português (BR)",
        "en" => "English",
        other => other,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Registros
// ─────────────────────────────────────────────────────────────────────────────

fn log_color(line: &str) -> Color32 {
    if line.contains("] ERRO") || line.contains("[ERRO") || line.starts_with("ERRO") {
        theme::BAD
    } else if line.contains("] AVISO") || line.contains("[AVISO") {
        theme::WARN
    } else if line.contains("] OK") {
        theme::OK
    } else if line.to_lowercase().contains("error") || line.to_lowercase().contains("panic") {
        theme::BAD
    } else if line.to_lowercase().contains("warn") {
        theme::WARN
    } else {
        Color32::from_rgb(0xd6, 0xd0, 0xc8)
    }
}

fn page_logs(app: &mut App, ui: &mut Ui, body: Rect, now: f64) {
    let s = app.strings.clone();
    let toolbar_h = 38.0;
    let info_h = 26.0;
    let panel_rect = Rect::from_min_max(
        pos2(body.left(), body.top() + toolbar_h + info_h + 4.0),
        pos2(body.right(), body.bottom() - 2.0),
    );

    // barra de ferramentas
    let tool_rect = Rect::from_min_size(body.min, vec2(body.width(), toolbar_h));
    ui.scope_builder(
        UiBuilder::new().max_rect(tool_rect).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let tabs: [(LogTab, &str); 2] = [
                (LogTab::Launcher, &s.logs_tab_launcher),
                (LogTab::Game, &s.logs_tab_game),
            ];
            for (tab, label) in tabs {
                let active = app.log_tab == tab;
                let resp = chip_button(
                    ui,
                    ("logtab", active as u8, label),
                    label,
                    None,
                    if active { chip_gold() } else { chip_neutral() },
                    true,
                    active,
                );
                if resp.clicked() {
                    app.log_tab = tab;
                }
                ui.add_space(6.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip_button(ui, "logs_clear", &s.logs_clear, Some(Icon::Trash), chip_neutral(), true, false).clicked() {
                    match app.log_tab {
                        LogTab::Launcher => app.logs_launcher.clear(),
                        LogTab::Game => app.logs_game.clear(),
                    }
                }
                ui.add_space(6.0);
                if chip_button(ui, "logs_open", &s.logs_open_folder, Some(Icon::Folder), chip_neutral(), true, false).clicked() {
                    match util::open_folder(&app.paths.logs_dir()) {
                        Ok(()) => {}
                        Err(e) => {
                            let msg = fmt(&s.toast_folder_open_failed, &[&e]);
                            app.toast(msg, crate::app::ToastTone::Error, now);
                        }
                    }
                }
                ui.add_space(6.0);
                if chip_button(ui, "logs_copy", &s.logs_copy, Some(Icon::Copy), chip_neutral(), true, false).clicked() {
                    let lines: Vec<String> = match app.log_tab {
                        LogTab::Launcher => app.logs_launcher.iter().cloned().collect(),
                        LogTab::Game => app.logs_game.iter().cloned().collect(),
                    };
                    ui.ctx().copy_text(lines.join("\n"));
                    app.toast(s.toast_copied.clone(), crate::app::ToastTone::Ok, now);
                }
            });
        },
    );

    // linha de informações
    let info_rect = Rect::from_min_size(pos2(body.left(), body.top() + toolbar_h), vec2(body.width(), info_h));
    {
        let count = match app.log_tab {
            LogTab::Launcher => app.logs_launcher.len(),
            LogTab::Game => app.logs_game.len(),
        };
        let p = ui.painter_at(info_rect);
        let hint = match app.log_tab {
            LogTab::Launcher => format!("launcher.log  •  {}", app.paths.logs_dir().display()),
            LogTab::Game => s.logs_game_hint.clone(),
        };
        let hint = fit_text(&p, &hint, theme::f_text(12.0), info_rect.width() - 110.0);
        p.text(
            pos2(info_rect.left() + 2.0, info_rect.center().y + 2.0),
            Align2::LEFT_CENTER,
            hint,
            theme::f_text(12.0),
            theme::FAINT,
        );
        p.text(
            pos2(info_rect.right() - 2.0, info_rect.center().y + 2.0),
            Align2::RIGHT_CENTER,
            fmt(&s.logs_lines, &[&count.to_string()]),
            theme::f_text(12.0),
            theme::MUTED,
        );
    }

    // painel de log
    let p = ui.painter_at(panel_rect);
    p.rect(
        panel_rect,
        CornerRadius::same(12),
        theme::BG_DEEP,
        Stroke::new(1.0_f32, theme::BORDER),
        StrokeKind::Inside,
    );
    let inner = panel_rect.shrink(1.0);
    let lines: Vec<(String, Color32)> = match app.log_tab {
        LogTab::Launcher => app
            .logs_launcher
            .iter()
            .map(|l| (l.clone(), log_color(l)))
            .collect(),
        LogTab::Game => app.logs_game.iter().map(|l| (l.clone(), log_color(l))).collect(),
    };
    if lines.is_empty() {
        let empty = match app.log_tab {
            LogTab::Launcher => &s.logs_empty_launcher,
            LogTab::Game => &s.logs_empty_game,
        };
        let g = p.layout(empty.clone(), theme::f_text(13.5), theme::FAINT, (panel_rect.width() - 60.0).max(120.0));
        p.galley(
            pos2(panel_rect.center().x - g.size().x * 0.5, panel_rect.center().y - g.size().y * 0.5),
            g,
            theme::FAINT,
        );
        return;
    }

    ui.scope_builder(
        UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)),
        |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                    ui.add_space(8.0);
                    for (line, color) in &lines {
                        ui.add_space(1.5);
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            ui.label(RichText::new(line).font(FontId::new(12.5, FontFamily::Monospace)).color(*color));
                        });
                    }
                    ui.add_space(8.0);
                });
        },
    );
}
