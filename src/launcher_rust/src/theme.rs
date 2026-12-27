//! Design tokens, fonts, text helpers and shape helpers for the redesigned launcher UI.
//! All visual values are expressed in the 1535-wide reference coordinate space.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter,
    Pos2, Rect, Stroke, StrokeKind, TextureHandle,
};
use std::sync::Arc;

// ---------- Palette (sampled from the reference design) ----------

pub const BG: Color32 = Color32::from_rgb(14, 15, 22); // #0e0f16
pub const PANEL: Color32 = Color32::from_rgb(22, 23, 31); // #16171f
pub const INNER: Color32 = Color32::from_rgb(17, 19, 26); // #11131a
pub const INPUT_BG: Color32 = Color32::from_rgb(21, 23, 31); // #15171f
pub const BORDER: Color32 = Color32::from_rgb(43, 45, 56); // #2b2d38
pub const BORDER_SOFT: Color32 = Color32::from_rgb(35, 37, 48); // #232530
pub const INPUT_BORDER: Color32 = Color32::from_rgb(52, 54, 66); // #343642

pub const BTN_BG: Color32 = Color32::from_rgb(35, 36, 46); // #23242e
pub const BTN_BORDER: Color32 = Color32::from_rgb(49, 51, 63); // #31333f
pub const BTN_HOVER: Color32 = Color32::from_rgb(45, 47, 60);
pub const BTN_DARK_BG: Color32 = Color32::from_rgb(19, 20, 27); // #13141b
pub const BTN_DARK_BORDER: Color32 = Color32::from_rgb(62, 64, 77); // #3e404d

pub const ACCENT: Color32 = Color32::from_rgb(154, 150, 244); // lavender icon accent
pub const ACCENT_LINE: Color32 = Color32::from_rgb(143, 138, 240);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(176, 170, 246); // tinted icon inside dark button
pub const PRIMARY: Color32 = Color32::from_rgb(119, 115, 207); // #7773cf
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(136, 132, 224);
pub const PRIMARY_PRESSED: Color32 = Color32::from_rgb(108, 104, 192);
pub const PRIMARY_DISABLED: Color32 = Color32::from_rgb(49, 50, 70);
pub const PRIMARY_TEXT: Color32 = Color32::from_rgb(19, 18, 38);
pub const PRIMARY_TEXT_DISABLED: Color32 = Color32::from_rgb(116, 118, 138);

pub const TEXT: Color32 = Color32::from_rgb(245, 245, 248);
pub const LABEL: Color32 = Color32::from_rgb(236, 237, 243);
pub const TAB_TEXT: Color32 = Color32::from_rgb(201, 202, 213);
pub const MUTED: Color32 = Color32::from_rgb(170, 172, 186);
pub const MUTED_TEXT: Color32 = Color32::from_rgb(178, 180, 194);
pub const MUTED_DIM: Color32 = Color32::from_rgb(140, 142, 157);
pub const FAINT: Color32 = Color32::from_rgb(100, 102, 117);
pub const ICON_GRAY: Color32 = Color32::from_rgb(148, 150, 168);
pub const ICON_DIM: Color32 = Color32::from_rgb(78, 80, 95);

pub const TAB_ACTIVE_TOP: Color32 = Color32::from_rgb(37, 38, 60);
pub const TAB_ACTIVE_BOTTOM: Color32 = Color32::from_rgb(28, 29, 46);

pub const OK: Color32 = Color32::from_rgb(111, 191, 115);
pub const ERR: Color32 = Color32::from_rgb(224, 108, 117);
pub const WARN: Color32 = Color32::from_rgb(224, 176, 96);

// ---------- Fonts (DIN Next LT Arabic Heavy) ----------

pub const F_REGULAR: &str = "DINNextLTArabic-Heavy2-2";
pub const F_MEDIUM: &str = "DINNextLTArabic-Heavy2-2";
pub const F_SEMIBOLD: &str = "DINNextLTArabic-Heavy2-2";
pub const F_BOLD: &str = "DINNextLTArabic-Heavy2-2";

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, key: &str, bytes: &[u8]| {
        fonts.font_data.insert(
            key.to_owned(),
            Arc::new(FontData::from_owned(bytes.to_vec())),
        );
    };
    // Single DIN Next LT Arabic Heavy font used for every weight.
    add(
        &mut fonts,
        "DINNextArabicHeavy",
        include_bytes!("../assets/fonts/DINNextLTArabic-Heavy2-2.ttf"),
    );

    // All style families point at the same DIN font data.
    fonts
        .families
        .insert(FontFamily::Name(F_REGULAR.into()), vec!["DINNextArabicHeavy".into()]);
    fonts
        .families
        .insert(FontFamily::Name(F_MEDIUM.into()), vec!["DINNextArabicHeavy".into()]);
    fonts
        .families
        .insert(FontFamily::Name(F_SEMIBOLD.into()), vec!["DINNextArabicHeavy".into()]);
    fonts
        .families
        .insert(FontFamily::Name(F_BOLD.into()), vec!["DINNextArabicHeavy".into()]);

    // Make DIN Next LT Arabic Heavy the default proportional face while keeping egui's
    // symbol/emoji fallbacks.
    if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
        fam.insert(0, "DINNextArabicHeavy".to_owned());
    }
    if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
        fam.insert(0, "DINNextArabicHeavy".to_owned());
    }
    ctx.set_fonts(fonts);
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_REGULAR.into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_MEDIUM.into()))
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_SEMIBOLD.into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(F_BOLD.into()))
}

// ---------- Text helpers ----------

pub fn text_width(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x
}

/// Draws a single line of text and returns the screen-space rect it occupies.
pub fn draw_text(p: &Painter, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32) -> Rect {
    p.text(pos, align, text, font, color)
}

/// Compensating tint so that the supplied light-lavender icon PNGs (base ~ 227,229,254)
/// render at the requested target color.
pub fn icon_tint(target: Color32) -> Color32 {
    fn f(v: u8, base: f32) -> u8 {
        ((v as f32) * 255.0 / base).round().clamp(0.0, 255.0) as u8
    }
    Color32::from_rgb(f(target.r(), 227.0), f(target.g(), 229.0), f(target.b(), 254.0))
}

// ---------- Textures ----------

pub fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR))
}

/// Draws a texture cover-scaled into `rect` (preserving aspect ratio, centered, clipped).
pub fn paint_cover(p: &Painter, tex: &TextureHandle, rect: Rect, tint: Color32) {
    let tex_size = tex.size_vec2();
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return;
    }
    let scale = (rect.width() / tex_size.x).max(rect.height() / tex_size.y);
    let draw_size = egui::vec2(tex_size.x * scale, tex_size.y * scale);
    let draw_rect = Rect::from_center_size(rect.center(), draw_size);
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    p.image(tex.id(), draw_rect, uv, tint);
}

// ---------- Card / panel shapes ----------

pub fn panel(p: &Painter, rect: Rect) {
    p.rect_filled(rect, 14, PANEL);
    p.rect_stroke(rect, 14, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

pub fn inner_box(p: &Painter, rect: Rect) {
    p.rect_filled(rect, 10, INNER);
    p.rect_stroke(rect, 10, Stroke::new(1.0, BORDER_SOFT), StrokeKind::Inside);
}

/// Vertical gradient fill inside a rect with the given corner radius.
pub fn vertical_gradient(p: &Painter, rect: Rect, radius: CornerRadius, top: Color32, bottom: Color32, steps: usize) {
    let steps = steps.max(1);
    p.rect_filled(rect, radius, bottom);
    let top_radius = CornerRadius { nw: radius.nw, ne: radius.ne, sw: 0, se: 0 };
    let h = rect.height() / steps as f32;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let c = top.lerp_to_gamma(bottom, t);
        let y0 = rect.top() + h * i as f32;
        let y1 = if i + 1 == steps { rect.bottom() } else { y0 + h + 0.5 };
        let band = Rect::from_min_max(egui::pos2(rect.left(), y0), egui::pos2(rect.right(), y1));
        let rad = if i == 0 { top_radius } else { CornerRadius::ZERO };
        p.rect_filled(band, rad, c);
    }
}
