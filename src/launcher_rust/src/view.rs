//! Root layout, header, footer and shared drawing helpers for the redesigned launcher.
//!
//! Everything is laid out in the 1535px-wide reference space sampled from the target design.
//! `App::logic` pins the egui zoom factor so the logical width is always 1535px, which keeps
//! every measurement below pixel-accurate at any window size.

use crate::glyphs::Glyph;
use crate::pages;
use crate::theme;
use crate::ui::{IconRef, LauncherApp, Tab};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Painter, Pos2,
    Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, ViewportCommand,
};

pub const REF_W: f32 = 1535.0;
pub const HEADER_H: f32 = 176.0;
pub const FOOTER_ZONE: f32 = 116.0;

// ---------- Design colours ----------

pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(246, 246, 250);
pub const LABEL_WHITE: Color32 = Color32::from_rgb(242, 243, 248);
pub const PLACEHOLDER: Color32 = Color32::from_rgb(154, 156, 173);
pub const TAB_INACTIVE: Color32 = Color32::from_rgb(214, 215, 224);
pub const TAB_ICON_INACTIVE: Color32 = Color32::from_rgb(156, 158, 174);
pub const HEADING_ICON: Color32 = Color32::from_rgb(228, 229, 238);
pub const HEADER_LINE: Color32 = Color32::from_rgb(44, 46, 56);
pub const TABLE_HEAD: Color32 = Color32::from_rgb(218, 219, 228);
pub const TABLE_ICON: Color32 = Color32::from_rgb(156, 158, 172);
pub const EMPTY_ICON: Color32 = Color32::from_rgb(88, 90, 104);
pub const EMPTY_TITLE: Color32 = Color32::from_rgb(186, 187, 198);
pub const EMPTY_SUB: Color32 = Color32::from_rgb(160, 161, 172);
pub const EMPTY_SUB2: Color32 = Color32::from_rgb(150, 151, 162);
pub const FOOTER_FILL: Color32 = Color32::from_rgb(21, 23, 31);
pub const FOOTER_BORDER: Color32 = Color32::from_rgb(42, 44, 56);
pub const FOOTER_HINT: Color32 = Color32::from_rgb(203, 205, 218);
pub const FOOTER_ICON: Color32 = Color32::from_rgb(154, 155, 173);
pub const INPUT_BORDER_FOCUS: Color32 = Color32::from_rgb(124, 120, 224);
pub const INPUT_BORDER_HOVER: Color32 = Color32::from_rgb(70, 73, 92);
pub const CHAT_INPUT_BORDER: Color32 = Color32::from_rgb(67, 69, 90);
pub const CHAT_INPUT_BORDER_HOVER: Color32 = Color32::from_rgb(84, 87, 114);
pub const ROW_BG: Color32 = Color32::from_rgb(27, 29, 39);
pub const ROW_BORDER: Color32 = Color32::from_rgb(42, 44, 58);
pub const DIM_TEXT: Color32 = Color32::from_rgb(118, 120, 138);

// ---------- Button skins ----------

#[derive(Clone, Copy)]
pub struct ButtonSkin {
    pub bg: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub disabled_bg: Color32,
    pub disabled_border: Color32,
    pub radius: u8,
}

/// "Create Room" / secondary dark button with a light fill.
pub const BTN_BASE: ButtonSkin = ButtonSkin {
    bg: Color32::from_rgb(36, 38, 48),
    hover: Color32::from_rgb(46, 48, 64),
    press: Color32::from_rgb(29, 31, 41),
    border: Color32::from_rgb(49, 51, 63),
    border_hover: Color32::from_rgb(72, 75, 96),
    disabled_bg: Color32::from_rgb(25, 26, 34),
    disabled_border: Color32::from_rgb(36, 38, 49),
    radius: 10,
};

/// "Close Room" / "Leave": darker fill with a clearer outline.
pub const BTN_DARK: ButtonSkin = ButtonSkin {
    bg: Color32::from_rgb(20, 21, 28),
    hover: Color32::from_rgb(29, 31, 42),
    press: Color32::from_rgb(16, 17, 23),
    border: Color32::from_rgb(62, 64, 77),
    border_hover: Color32::from_rgb(88, 91, 112),
    disabled_bg: Color32::from_rgb(18, 19, 25),
    disabled_border: Color32::from_rgb(32, 34, 44),
    radius: 10,
};

/// "Send": elevated fill, lighter border.
pub const BTN_SEND: ButtonSkin = ButtonSkin {
    bg: Color32::from_rgb(40, 41, 53),
    hover: Color32::from_rgb(51, 53, 70),
    press: Color32::from_rgb(33, 34, 45),
    border: Color32::from_rgb(67, 69, 90),
    border_hover: Color32::from_rgb(92, 95, 124),
    disabled_bg: Color32::from_rgb(27, 29, 38),
    disabled_border: Color32::from_rgb(38, 40, 53),
    radius: 10,
};

/// Send button kept in its idle (mock) look while the input is empty.
pub const BTN_SEND_IDLE: ButtonSkin = ButtonSkin {
    bg: Color32::from_rgb(40, 41, 53),
    hover: Color32::from_rgb(40, 41, 53),
    press: Color32::from_rgb(40, 41, 53),
    border: Color32::from_rgb(67, 69, 90),
    border_hover: Color32::from_rgb(67, 69, 90),
    disabled_bg: Color32::from_rgb(40, 41, 53),
    disabled_border: Color32::from_rgb(67, 69, 90),
    radius: 10,
};

/// Small moderation / row actions.
pub const BTN_SMALL: ButtonSkin = ButtonSkin {
    bg: Color32::from_rgb(28, 30, 40),
    hover: Color32::from_rgb(40, 42, 57),
    press: Color32::from_rgb(23, 25, 34),
    border: Color32::from_rgb(44, 46, 60),
    border_hover: Color32::from_rgb(76, 79, 100),
    disabled_bg: Color32::from_rgb(23, 24, 32),
    disabled_border: Color32::from_rgb(33, 35, 46),
    radius: 8,
};

// ---------- Geometry & paint helpers ----------

#[inline]
pub fn r(origin: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(w, h))
}

/// Draws an icon fitted (aspect preserved) inside `rect`, using its tight alpha bounds.
pub fn paint_icon(p: &Painter, icon: IconRef, rect: Rect, tint: Color32) {
    paint_icon_ex(p, icon, rect, tint, false);
}

/// Same as [`paint_icon`], optionally mirroring the image horizontally.
pub fn paint_icon_ex(p: &Painter, icon: IconRef, rect: Rect, tint: Color32, flip_x: bool) {
    let ra = rect.width() / rect.height().max(1.0);
    let fitted = if ra > icon.aspect {
        let w = rect.height() * icon.aspect;
        Rect::from_center_size(rect.center(), egui::vec2(w, rect.height()))
    } else {
        let h = rect.width() / icon.aspect.max(0.01);
        Rect::from_center_size(rect.center(), egui::vec2(rect.width(), h))
    };
    let uv = if flip_x {
        egui::Rect::from_min_max(
            egui::pos2(icon.uv.max.x, icon.uv.min.y),
            egui::pos2(icon.uv.min.x, icon.uv.max.y),
        )
    } else {
        icon.uv
    };
    p.image(icon.id, fitted, uv, tint);
}

#[inline]
pub fn left(p: &Painter, x: f32, cy: f32, text: &str, font: FontId, color: Color32) {
    p.text(egui::pos2(x, cy), Align2::LEFT_CENTER, text, font, color);
}

#[inline]
pub fn center(p: &Painter, cx: f32, cy: f32, text: &str, font: FontId, color: Color32) {
    p.text(egui::pos2(cx, cy), Align2::CENTER_CENTER, text, font, color);
}

#[inline]
pub fn right(p: &Painter, x: f32, cy: f32, text: &str, font: FontId, color: Color32) {
    p.text(egui::pos2(x, cy), Align2::RIGHT_CENTER, text, font, color);
}

/// Fills the four corner cut-outs of a rounded rect with `bg` (used after painting a
/// banded gradient inside the same rounded rect).
pub fn mask_round_corners(p: &Painter, rect: Rect, radius: u8, bg: Color32) {
    let rad = radius as f32;
    if rad <= 0.0 {
        return;
    }
    let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let steps = 8;
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push(egui::pos2(cx + rad * a.cos(), cy + rad * a.sin()));
        }
        pts
    };
    use std::f32::consts::PI;
    // top-left
    let mut pts = vec![egui::pos2(x0, y0)];
    pts.extend(arc(x0 + rad, y0 + rad, -PI / 2.0, -PI));
    p.add(Shape::convex_polygon(pts, bg, Stroke::NONE));
    // top-right
    let mut pts = vec![egui::pos2(x1, y0)];
    pts.extend(arc(x1 - rad, y0 + rad, 0.0, -PI / 2.0));
    p.add(Shape::convex_polygon(pts, bg, Stroke::NONE));
    // bottom-right
    let mut pts = vec![egui::pos2(x1, y1)];
    pts.extend(arc(x1 - rad, y1 - rad, PI / 2.0, 0.0));
    p.add(Shape::convex_polygon(pts, bg, Stroke::NONE));
    // bottom-left
    let mut pts = vec![egui::pos2(x0, y1)];
    pts.extend(arc(x0 + rad, y1 - rad, PI, PI / 2.0));
    p.add(Shape::convex_polygon(pts, bg, Stroke::NONE));
}

/// Vertical gradient inside a rounded rect. `parent_bg` must match the surface behind the corners.
pub fn paint_vgradient(
    p: &Painter,
    rect: Rect,
    radius: u8,
    top: Color32,
    bottom: Color32,
    parent_bg: Color32,
) {
    let steps = 14usize;
    let h = rect.height() / steps as f32;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let c = top.lerp_to_gamma(bottom, t);
        let y0 = rect.top() + h * i as f32;
        let y1 = (y0 + h + 0.6).min(rect.bottom());
        p.rect_filled(
            Rect::from_min_max(egui::pos2(rect.left(), y0), egui::pos2(rect.right(), y1)),
            0,
            c,
        );
    }
    mask_round_corners(p, rect, radius, parent_bg);
}

// ---------- Interactive helpers ----------

pub fn button(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rect: Rect,
    enabled: bool,
    skin: &ButtonSkin,
) -> Response {
    let resp = ui.interact(
        rect,
        ui.scope_id().with(id),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let (bg, bd) = if !enabled {
        (skin.disabled_bg, skin.disabled_border)
    } else if resp.is_pointer_button_down_on() {
        (skin.press, skin.border_hover)
    } else if resp.hovered() {
        (skin.hover, skin.border_hover)
    } else {
        (skin.bg, skin.border)
    };
    let p = ui.painter();
    p.rect_filled(rect, skin.radius, bg);
    p.rect_stroke(rect, skin.radius, Stroke::new(1.0, bd), StrokeKind::Inside);
    resp
}

/// Standard 50px-tall text field drawn in the target style. Returns the TextEdit response.
pub fn text_input(
    ui: &mut Ui,
    rect: Rect,
    id: &'static str,
    value: &mut String,
    hint: &str,
    font_size: f32,
    password: bool,
) -> Response {
    text_input_padded(ui, rect, id, value, hint, font_size, password, 19.5)
}

pub fn text_input_padded(
    ui: &mut Ui,
    rect: Rect,
    id: &'static str,
    value: &mut String,
    hint: &str,
    font_size: f32,
    password: bool,
    pad_left: f32,
) -> Response {
    let p = ui.painter().clone();
    let hovered = ui.rect_contains_pointer(rect);
    p.rect_filled(rect, 10, theme::INPUT_BG);
    p.rect_stroke(
        rect,
        10,
        Stroke::new(1.0, if hovered { INPUT_BORDER_HOVER } else { theme::INPUT_BORDER }),
        StrokeKind::Inside,
    );
    let inner = Rect::from_min_max(
        egui::pos2(rect.left() + pad_left, rect.top()),
        egui::pos2(rect.right() - 12.0, rect.bottom()),
    );
    let edit = TextEdit::singleline(value)
        .id_salt(id)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .font(theme::regular(font_size))
        .text_color(TEXT_BRIGHT)
        .password(password)
        .desired_width(inner.width().max(20.0))
        .align(egui::Align2::LEFT_CENTER)
        .clip_text(true);
    let resp = ui.put(inner, edit);
    let focused = resp.has_focus();
    if focused {
        p.rect_stroke(rect, 10, Stroke::new(1.4, INPUT_BORDER_FOCUS), StrokeKind::Inside);
    }
    if value.is_empty() && !hint.is_empty() && !focused {
        p.text(
            egui::pos2(rect.left() + pad_left, rect.center().y + 0.5),
            Align2::LEFT_CENTER,
            hint,
            theme::regular(font_size),
            PLACEHOLDER,
        );
    }
    resp
}

// ---------- Scroll styling ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScrollKind {
    Page,
    Panel,
    List,
}

pub fn style_scroll(ui: &mut Ui, kind: ScrollKind) {
    let st = ui.style_mut();
    st.spacing.scroll = egui::style::ScrollStyle::floating();
    let sc = &mut st.spacing.scroll;
    sc.bar_width = 6.0;
    sc.floating_width = 6.0;
    sc.floating_allocated_width = 0.0;
    sc.handle_min_length = 30.0;
    sc.bar_inner_margin = 4.0;
    sc.bar_outer_margin = 0.0;
    sc.foreground_color = true;
    sc.fade = egui::style::ScrollFadeStyle { strength: 0.0, size: 0.0 };
    let (inactive, hovered, active, ext) = match kind {
        ScrollKind::Page => {
            sc.dormant_handle_opacity = 0.30;
            sc.active_handle_opacity = 0.80;
            sc.interact_handle_opacity = 1.0;
            sc.dormant_background_opacity = 0.0;
            sc.active_background_opacity = 0.35;
            sc.interact_background_opacity = 0.6;
            (
                Color32::from_rgb(66, 69, 96),
                Color32::from_rgb(108, 112, 150),
                theme::ACCENT,
                Color32::from_rgb(24, 26, 38),
            )
        }
        ScrollKind::Panel => {
            sc.dormant_handle_opacity = 1.0;
            sc.active_handle_opacity = 1.0;
            sc.interact_handle_opacity = 1.0;
            sc.dormant_background_opacity = 0.0;
            sc.active_background_opacity = 0.30;
            sc.interact_background_opacity = 0.55;
            (
                Color32::from_rgb(50, 53, 74),
                Color32::from_rgb(92, 96, 128),
                theme::ACCENT,
                Color32::from_rgb(24, 26, 38),
            )
        }
        ScrollKind::List => {
            sc.dormant_handle_opacity = 0.9;
            sc.active_handle_opacity = 1.0;
            sc.interact_handle_opacity = 1.0;
            sc.dormant_background_opacity = 0.0;
            sc.active_background_opacity = 0.20;
            sc.interact_background_opacity = 0.45;
            (
                Color32::from_rgb(45, 47, 60),
                Color32::from_rgb(74, 77, 98),
                theme::ACCENT,
                Color32::from_rgb(20, 22, 30),
            )
        }
    };
    let w = &mut st.visuals.widgets;
    w.inactive.fg_stroke.color = inactive;
    w.inactive.corner_radius = CornerRadius::same(3);
    w.hovered.fg_stroke.color = hovered;
    w.hovered.corner_radius = CornerRadius::same(3);
    w.active.fg_stroke.color = active;
    w.active.corner_radius = CornerRadius::same(3);
    st.visuals.extreme_bg_color = ext;
}

// ---------- Root ----------

pub fn draw(app: &mut LauncherApp, ui: &mut Ui) {
    let screen = ui.max_rect();
    let origin = screen.min;
    let p = ui.painter().clone();

    // Window backdrop + rounded app surface (soft rounded silhouette like the mockup).
    p.rect_filled(screen, 0, Color32::from_rgb(8, 9, 13));
    let surface = Rect::from_min_size(origin, egui::vec2(screen.width().max(REF_W), screen.height()));
    p.rect_filled(surface, 12, theme::BG);

    let footer_top = (screen.height() - FOOTER_ZONE).max(HEADER_H + 80.0);

    header(app, ui, origin);

    // Scrollable main content: fixed header above, fixed footer below.
    let viewport = Rect::from_min_size(
        origin + egui::vec2(0.0, HEADER_H),
        egui::vec2(screen.width().max(REF_W), (footer_top - HEADER_H).max(60.0)),
    );
    let content_h = pages::page_height(app);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(viewport)
            .layout(egui::Layout::top_down(Align::LEFT)),
        |ui| {
            style_scroll(ui, ScrollKind::Page);
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            let tab_key = match app.tab {
                Tab::Host => 0u8,
                Tab::Join => 1u8,
                Tab::Settings => 2u8,
            };
            ScrollArea::vertical()
                .id_salt(("main_scroll", tab_key))
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    let (content_rect, _) =
                        ui.allocate_exact_size(egui::vec2(REF_W, content_h), Sense::hover());
                    let corigin = content_rect.min;
                    match app.tab {
                        Tab::Host => pages::host_page(app, ui, corigin),
                        Tab::Join => pages::join_page(app, ui, corigin),
                        Tab::Settings => pages::settings_page(app, ui, corigin),
                    }
                });
        },
    );

    footer(app, ui, origin, footer_top);
}

// ---------- Header ----------

struct TabGeom {
    tab: Tab,
    cx: f32,
    icon_key: &'static str,
    icon_cx: f32,
    icon_cy: f32,
    icon_w: f32,
    icon_h: f32,
    label: &'static str,
    label_x: f32,
}

const TAB_BASE_HALF: f32 = 94.5;

fn half_at(ly: f32, top_y: f32, top_half: f32, base_half: f32, rad: f32, bottom_y: f32) -> f32 {
    if ly >= top_y + rad {
        let t = ((ly - (top_y + rad)) / (bottom_y - (top_y + rad))).clamp(0.0, 1.0);
        top_half + (base_half - top_half) * t
    } else {
        let dy = (top_y + rad - ly).clamp(-rad, rad);
        top_half - rad + (rad * rad - dy * dy).max(0.0).sqrt()
    }
}

fn paint_active_tab(p: &Painter, origin: Pos2, cx: f32) {
    let top_y = 111.0;
    let bottom_y = 176.0;
    let top_half = 77.0;
    let base_half = TAB_BASE_HALF;
    let rad = 10.0;

    // Body gradient as horizontal bands clipped to the trapezoid with rounded top corners.
    let bands = 40usize;
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let t1 = (i + 1) as f32 / bands as f32;
        let y0 = top_y + (bottom_y - top_y) * t0;
        let y1 = top_y + (bottom_y - top_y) * t1;
        let ym = 0.5 * (y0 + y1);

        let h0 = half_at(ym.min(y0 + 0.01), top_y, top_half, base_half, rad, bottom_y);
        let h1 = half_at(ym.max(y1 - 0.01), top_y, top_half, base_half, rad, bottom_y);
        let h0 = h0.max(half_at(y0, top_y, top_half, base_half, rad, bottom_y).min(h0));
        let _ = h0;
        let ha = half_at(y0, top_y, top_half, base_half, rad, bottom_y);
        let hb = half_at(y1, top_y, top_half, base_half, rad, bottom_y);

        let t = (ym - top_y) / (bottom_y - top_y);
        let c_top = Color32::from_rgb(41, 42, 64);
        let c_mid = Color32::from_rgb(31, 32, 49);
        let c_bot = Color32::from_rgb(36, 37, 58);
        let col = if t < 0.55 {
            c_top.lerp_to_gamma(c_mid, t / 0.55)
        } else {
            c_mid.lerp_to_gamma(c_bot, (t - 0.55) / 0.45)
        };
        let _ = h1;
        let pts = vec![
            egui::pos2(origin.x + cx - ha, origin.y + y0),
            egui::pos2(origin.x + cx + ha, origin.y + y0),
            egui::pos2(origin.x + cx + hb, origin.y + y1 + 0.5),
            egui::pos2(origin.x + cx - hb, origin.y + y1 + 0.5),
        ];
        p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
    }

    // Subtle outline along both slants, the top arcs and the top edge.
    let mut outline: Vec<Pos2> = Vec::new();
    let top_arc_cy = top_y + rad;
    let top_arc_cx = top_half - rad;
    outline.push(egui::pos2(origin.x + cx - base_half, origin.y + bottom_y));
    outline.push(egui::pos2(origin.x + cx - top_half, origin.y + top_arc_cy));
    for i in 1..=8 {
        let a = std::f32::consts::PI + (std::f32::consts::FRAC_PI_2) * (i as f32 / 8.0);
        outline.push(egui::pos2(
            origin.x + cx - top_arc_cx + rad * a.cos(),
            origin.y + top_arc_cy + rad * a.sin(),
        ));
    }
    for i in 1..=8 {
        let a = -std::f32::consts::FRAC_PI_2 + (std::f32::consts::FRAC_PI_2) * (i as f32 / 8.0);
        outline.push(egui::pos2(
            origin.x + cx + top_arc_cx + rad * a.cos(),
            origin.y + top_arc_cy + rad * a.sin(),
        ));
    }
    outline.push(egui::pos2(origin.x + cx + top_half, origin.y + top_arc_cy));
    outline.push(egui::pos2(origin.x + cx + base_half, origin.y + bottom_y));
    p.add(Shape::line(outline, Stroke::new(1.0, Color32::from_rgba_unmultiplied(170, 174, 232, 34))));

    // Accent underline bar.
    let bar = Rect::from_min_max(
        egui::pos2(origin.x + cx - 92.5, origin.y + 170.0),
        egui::pos2(origin.x + cx + 92.5, origin.y + bottom_y),
    );
    p.rect_filled(
        bar,
        CornerRadius { nw: 0, ne: 0, sw: 5, se: 5 },
        Color32::from_rgb(139, 134, 238),
    );
    p.line_segment(
        [
            egui::pos2(bar.left() + 8.0, bar.top() + 0.8),
            egui::pos2(bar.right() - 8.0, bar.top() + 0.8),
        ],
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(214, 211, 255, 70)),
    );
}

fn header(app: &mut LauncherApp, ui: &mut Ui, origin: Pos2) {
    let rect = r(origin, 0.0, 0.0, REF_W, HEADER_H);
    let p = ui.painter().clone();

    // Scenery artwork with rounded top corners.
    if let Some(tex) = app.header.as_ref() {
        let shape = egui::epaint::RectShape::filled(
            rect,
            CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 },
            Color32::WHITE,
        )
        .with_texture(tex.id(), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
        p.add(shape);
    } else {
        p.rect_filled(rect, CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }, theme::BG);
    }

    // Bottom separator (under the tabs).
    p.line_segment(
        [
            egui::pos2(origin.x, origin.y + 175.5),
            egui::pos2(origin.x + REF_W, origin.y + 175.5),
        ],
        Stroke::new(1.0, theme::BORDER_SOFT),
    );

    // Drag zone over the title strip (excludes the window controls and the tabs).
    let drag_rect = r(origin, 0.0, 0.0, 1290.0, 98.0);
    let drag = ui.interact(drag_rect, ui.scope_id().with("header_drag"), Sense::click_and_drag());
    if drag.dragged() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }

    // Brand mark: logo image on the left of the header.
    if let Some(tex) = app.logo.as_ref() {
        let logo_rect = r(origin, 33.0, 22.0, 64.0, 56.0);
        theme::paint_cover(&p, tex, logo_rect, Color32::WHITE);
    }
    let title_font = theme::semibold(23.0);
    let title_cy = origin.y + 48.5;
    let ts = "Ghost of Tsushima";
    let w_ts = theme::text_width(&p, ts, title_font.clone());
    left(&p, origin.x + 113.0, title_cy, ts, title_font.clone(), Color32::from_rgb(250, 250, 252));
    let slash_x = origin.x + 113.0 + w_ts + 6.0;
    left(&p, slash_x, title_cy, "/", title_font.clone(), Color32::from_rgb(244, 244, 248));
    let w_slash = theme::text_width(&p, "/", title_font.clone());
    left(&p, slash_x + w_slash + 6.0, title_cy, "Co-op Story", title_font, Color32::from_rgb(250, 250, 252));

    // Identity: show the user's name (right-aligned above the divider; hidden when empty).
    let name = app.cfg.lock().unwrap().username.trim().to_owned();
    if !name.is_empty() {
        right(
            &p,
            origin.x + 1502.0,
            origin.y + 77.5,
            &name,
            theme::regular(16.0),
            Color32::from_rgb(224, 225, 233),
        );
    }

    // Divider line.
    p.line_segment(
        [
            egui::pos2(origin.x + 33.0, origin.y + 98.5),
            egui::pos2(origin.x + 1502.0, origin.y + 98.5),
        ],
        Stroke::new(1.0, HEADER_LINE),
    );

    // Window controls (single set, thin vector glyphs).
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let controls: [(Glyph, f32, f32, f32, &str); 3] = [
        (Glyph::Minimize, 1345.0, 26.0, 24.0, "win_min"),
        (if maximized { Glyph::Restore } else { Glyph::Maximize }, 1417.5, 26.0, 22.0, "win_max"),
        (Glyph::Close, 1490.5, 25.5, 24.0, "win_close"),
    ];
    for (glyph, cx, cy, size, id) in controls {
        let hit = r(origin, cx - 21.0, cy - 18.0, 42.0, 36.0);
        let resp = ui.interact(hit, ui.scope_id().with(id), Sense::click());
        let is_close = id == "win_close";
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if is_close {
                p.rect_filled(hit, 8, Color32::from_rgb(196, 54, 64));
            } else {
                p.rect_filled(hit, 8, Color32::from_rgba_unmultiplied(255, 255, 255, 16));
            }
        }
        let glyph_rect = Rect::from_center_size(origin + egui::vec2(cx, cy), egui::vec2(size, size));
        let col = if resp.hovered() { Color32::from_rgb(255, 255, 255) } else { Color32::from_rgb(242, 242, 245) };
        glyph.paint(&p, glyph_rect, col);
        if resp.clicked() {
            match id {
                "win_min" => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                "win_max" => ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                "win_close" => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                _ => {}
            }
        }
    }

    // Navigation tabs (single set).
    let tabs = [
        TabGeom { tab: Tab::Host, cx: 125.5, icon_key: "host", icon_cx: 92.5, icon_cy: 140.5, icon_w: 26.0, icon_h: 25.0, label: "Host", label_x: 126.0 },
        TabGeom { tab: Tab::Join, cx: 311.5, icon_key: "join", icon_cx: 281.0, icon_cy: 141.0, icon_w: 29.0, icon_h: 22.0, label: "Join", label_x: 314.0 },
        TabGeom { tab: Tab::Settings, cx: 503.0, icon_key: "settings", icon_cx: 452.5, icon_cy: 141.0, icon_w: 27.0, icon_h: 26.0, label: "Settings", label_x: 486.0 },
    ];
    let mut new_tab: Option<Tab> = None;
    let mut hovered_tab: Option<Tab> = None;
    for t in &tabs {
        let hit = Rect::from_min_size(
            origin + egui::vec2(t.cx - TAB_BASE_HALF, 104.0),
            egui::vec2(TAB_BASE_HALF * 2.0, 72.0),
        );
        let resp = ui.interact(hit, ui.scope_id().with(("tab", t.label)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if t.tab != app.tab {
                hovered_tab = Some(t.tab);
            }
        }
        if resp.clicked() {
            new_tab = Some(t.tab);
        }
    }
    // Active tab background first, then the hover highlight, then icons + labels.
    let active_geom = tabs.iter().find(|t| t.tab == app.tab);
    if let Some(t) = active_geom {
        paint_active_tab(&p, origin, t.cx);
    }
    if let Some(h) = hovered_tab {
        if let Some(t) = tabs.iter().find(|t| t.tab == h) {
            p.rect_filled(r(origin, t.cx - 72.0, 116.0, 144.0, 44.0), 9, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
        }
    }
    for t in &tabs {
        let active = t.tab == app.tab;
        let hovered = hovered_tab == Some(t.tab);
        let icon_tint = if active {
            Color32::from_rgb(154, 150, 244)
        } else if hovered {
            Color32::from_rgb(198, 200, 214)
        } else {
            TAB_ICON_INACTIVE
        };
        if let Some(icon) = app.icons.get(t.icon_key) {
            let ir = Rect::from_center_size(
                origin + egui::vec2(t.icon_cx, t.icon_cy),
                egui::vec2(t.icon_w, t.icon_h),
            );
            paint_icon(&p, icon, ir, theme::icon_tint(icon_tint));
        }
        let label_col = if active {
            Color32::from_rgb(252, 252, 254)
        } else if hovered {
            Color32::from_rgb(238, 239, 246)
        } else {
            TAB_INACTIVE
        };
        let label_font = if active { theme::medium(20.5) } else { theme::regular(20.0) };
        let label_cy = if active { 141.3 } else { 141.0 };
        left(&p, origin.x + t.label_x, origin.y + label_cy, t.label, label_font, label_col);
    }
    if let Some(tab) = new_tab {
        app.tab = tab;
    }
}

// ---------- Footer ----------

fn footer(app: &mut LauncherApp, ui: &mut Ui, origin: Pos2, footer_top: f32) {
    let p = ui.painter().clone();
    let card = r(origin, 28.0, footer_top, 1479.0, 85.0);
    p.rect_filled(card, 16, FOOTER_FILL);
    p.rect_stroke(card, 16, Stroke::new(1.0, FOOTER_BORDER), StrokeKind::Inside);

    // Subtle decorative texture on the right side of the footer, with a fade
    // effect from the left (image emerges from a transparent left edge into
    // full opacity toward the right).
    if let Some(tex) = app.footer.as_ref() {
        let img_w = 590.0;
        let img_h = 71.0;
        let img_x = card.right() - img_w - 30.0;
        let img_y = card.top() + 7.0;
        let dest = Rect::from_min_size(egui::pos2(img_x, img_y), egui::vec2(img_w, img_h));
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.image(tex.id(), dest, uv, Color32::from_white_alpha(44));

        // Fade from the left: horizontal bands of the footer background color
        // over the left portion of the image, going from opaque (left) to
        // transparent (right) so the image gently emerges from the left.
        let fade_steps = 32usize;
        let fade_w = img_w * 0.62;
        for i in 0..fade_steps {
            let t0 = i as f32 / fade_steps as f32;
            let t1 = (i + 1) as f32 / fade_steps as f32;
            let a0 = (255.0 * (1.0 - t0)) as u8;
            let a1 = (255.0 * (1.0 - t1)) as u8;
            let x0 = img_x + fade_w * t0;
            let x1 = img_x + fade_w * t1;
            if x1 <= x0 {
                continue;
            }
            let band = Rect::from_min_max(
                egui::pos2(x0, img_y),
                egui::pos2(x1, img_y + img_h),
            );
            let a = ((a0 as u32 + a1 as u32) / 2) as u8;
            p.rect_filled(
                band,
                0,
                Color32::from_rgba_unmultiplied(FOOTER_FILL.r(), FOOTER_FILL.g(), FOOTER_FILL.b(), a),
            );
        }
    }

    // Info glyph.
    Glyph::Info.paint(&p, r(origin, 53.5, footer_top + 29.0, 26.0, 26.0), FOOTER_ICON);

    // Hint text (same neutral tone as the reference design; kept as the single status line).
    let ok = app.cfg.lock().unwrap().settings_ok();
    let hint = if !ok.0 { ok.1 } else { app.footer_hint() };
    left(&p, origin.x + 103.0, footer_top + 43.0, &hint, theme::regular(15.6), FOOTER_HINT);

    // Play button (fixed, always visible).
    let enabled = app.action_enabled();
    let join_ready = matches!(app.tab, Tab::Join) && app.guest_ready;
    let label = if join_ready { "Not Ready" } else { "Play" };
    let play_rect = r(origin, 1293.0, footer_top + 11.0, 202.0, 65.0);
    let resp = ui.interact(
        play_rect,
        ui.scope_id().with("play_btn"),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let (c_top, c_bot) = if !enabled {
        (Color32::from_rgb(54, 56, 84), Color32::from_rgb(45, 47, 72))
    } else if resp.is_pointer_button_down_on() {
        (Color32::from_rgb(103, 99, 188), Color32::from_rgb(98, 94, 182))
    } else if resp.hovered() {
        (Color32::from_rgb(134, 130, 226), Color32::from_rgb(124, 119, 214))
    } else {
        (Color32::from_rgb(122, 118, 211), Color32::from_rgb(115, 110, 202))
    };
    paint_vgradient(&p, play_rect, 12, c_top, c_bot, FOOTER_FILL);
    if enabled {
        p.line_segment(
            [
                egui::pos2(play_rect.left() + 16.0, play_rect.top() + 1.4),
                egui::pos2(play_rect.right() - 16.0, play_rect.top() + 1.4),
            ],
            Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 36)),
        );
    }
    let ink = if enabled {
        Color32::from_rgb(18, 19, 42)
    } else {
        Color32::from_rgb(118, 120, 142)
    };
    let label_font = theme::semibold(19.5);
    if label == "Play" {
        let tri = Rect::from_center_size(
            egui::pos2(play_rect.left() + 71.0, play_rect.center().y + 0.5),
            egui::vec2(30.0, 30.0),
        );
        Glyph::Play.paint(&p, tri, ink);
        left(&p, play_rect.left() + 102.0, play_rect.center().y - 1.4, label, label_font, ink);
    } else {
        let tw = theme::text_width(&p, label, label_font.clone());
        let total = 30.0 + 8.0 + tw;
        let start = play_rect.center().x - total * 0.5;
        let tri = Rect::from_center_size(
            egui::pos2(start + 15.0, play_rect.center().y + 0.5),
            egui::vec2(28.0, 28.0),
        );
        Glyph::Play.paint(&p, tri, ink);
        left(&p, start + 36.0, play_rect.center().y - 1.4, label, label_font, ink);
    }
    if enabled && resp.clicked() {
        app.on_action();
    }
}
