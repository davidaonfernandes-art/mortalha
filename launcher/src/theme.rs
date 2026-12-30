//! Paleta e tipografia do launcher (visual dark fantasy pixel art).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

// Paleta
pub const BG: Color32 = Color32::from_rgb(0x0b, 0x09, 0x11);
pub const BG_DEEP: Color32 = Color32::from_rgb(0x07, 0x06, 0x0c);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0e, 0x0c, 0x15);
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x11, 0x1e);
pub const PANEL_2: Color32 = Color32::from_rgb(0x1b, 0x17, 0x28);
pub const PANEL_3: Color32 = Color32::from_rgb(0x25, 0x1f, 0x35);
pub const INPUT: Color32 = Color32::from_rgb(0x0d, 0x0b, 0x15);
pub const TEXT: Color32 = Color32::from_rgb(0xef, 0xe9, 0xe0);
pub const MUTED: Color32 = Color32::from_rgb(0xa3, 0x9a, 0xb3);
pub const FAINT: Color32 = Color32::from_rgb(0x6e, 0x66, 0x82);
pub const GOLD: Color32 = Color32::from_rgb(0xe7, 0xbf, 0x76);
pub const GOLD_BRIGHT: Color32 = Color32::from_rgb(0xff, 0xdc, 0x9a);
pub const CRIMSON: Color32 = Color32::from_rgb(0xc2, 0x38, 0x46);
pub const CRIMSON_BRIGHT: Color32 = Color32::from_rgb(0xe9, 0x57, 0x60);
pub const EMBER: Color32 = Color32::from_rgb(0xf0, 0x8a, 0x3c);
pub const OK: Color32 = Color32::from_rgb(0x74, 0xd0, 0x8c);
pub const WARN: Color32 = Color32::from_rgb(0xf0, 0xb8, 0x5a);
pub const BAD: Color32 = Color32::from_rgb(0xf2, 0x6f, 0x72);
pub const INFO: Color32 = Color32::from_rgb(0x82, 0xba, 0xe8);

// Cores já pré-multiplicadas (alfa 22, 12 e 46 de um branco levemente rosado).
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(22, 21, 22, 22);
pub const BORDER_SOFT: Color32 = Color32::from_rgba_premultiplied(12, 12, 12, 12);
pub const BORDER_STRONG: Color32 = Color32::from_rgba_premultiplied(46, 44, 46, 46);

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

// Tipografia
pub const FAM_TEXT: &str = "m-text";
pub const FAM_MEDIUM: &str = "m-medium";
pub const FAM_SEMI: &str = "m-semi";
pub const FAM_TITLE: &str = "m-title";
pub const FAM_TITLE_SEMI: &str = "m-title-semi";
pub const FAM_PIXEL: &str = "m-pixel";

pub fn f_text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_TEXT.into()))
}
pub fn f_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_MEDIUM.into()))
}
pub fn f_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_SEMI.into()))
}
pub fn f_title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_TITLE.into()))
}
pub fn f_title_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_TITLE_SEMI.into()))
}
pub fn f_pixel(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAM_PIXEL.into()))
}

/// Instala fontes e estilo global. Deve ser chamado uma vez ao criar o app.
pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    add("inter-medium", include_bytes!("../assets/fonts/Inter-Medium.ttf"));
    add("inter-semi", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add("cinzel", include_bytes!("../assets/fonts/Cinzel-Bold.ttf"));
    add("cinzel-semi", include_bytes!("../assets/fonts/Cinzel-SemiBold.ttf"));
    add("pixel", include_bytes!("../assets/fonts/PixelifySans-SemiBold.ttf"));

    let fam = |n: &str| FontFamily::Name(n.into());
    fonts.families.insert(fam(FAM_TEXT), vec!["inter".into()]);
    fonts.families.insert(fam(FAM_MEDIUM), vec!["inter-medium".into(), "inter".into()]);
    fonts.families.insert(fam(FAM_SEMI), vec!["inter-semi".into(), "inter".into()]);
    fonts.families.insert(fam(FAM_TITLE), vec!["cinzel".into(), "inter-semi".into()]);
    fonts
        .families
        .insert(fam(FAM_TITLE_SEMI), vec!["cinzel-semi".into(), "inter-semi".into()]);
    fonts.families.insert(fam(FAM_PIXEL), vec!["pixel".into(), "inter-medium".into()]);
    // Fonte padrão do egui (labels, botões etc.) também vira Inter.
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "inter".into());
    }
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = INPUT;
        style.visuals.faint_bg_color = PANEL_2;
        style.visuals.hyperlink_color = GOLD;
        style.visuals.selection.bg_fill = alpha(CRIMSON, 0.45);
        style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, GOLD);
        style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
        style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
        style.text_styles.insert(TextStyle::Body, f_text(14.5));
        style.text_styles.insert(TextStyle::Button, f_semi(14.0));
        style.text_styles.insert(TextStyle::Small, f_text(12.0));
        style.text_styles.insert(TextStyle::Heading, f_title(24.0));
        style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.window_margin = egui::Margin::same(0);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.animation_time = 0.12;
    });
}

