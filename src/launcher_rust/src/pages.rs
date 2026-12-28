//! Page bodies for the redesigned launcher (Host, Join, Settings).
//!
//! Every coordinate is local to the scrollable content area whose origin is the
//! top-left corner of the viewport just below the header (global y = local y + 176).

use crate::glyphs::Glyph;
use crate::lan::Player;
use crate::theme;
use crate::ui::{LauncherApp, Tab};
use crate::view::{self, BTN_BASE, BTN_DARK, BTN_SMALL};
use eframe::egui::{
    self, Align, Color32, Margin, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, Ui, UiBuilder,
};
use std::sync::Arc;

pub const CARD_X: f32 = 35.0;
pub const CARD_W: f32 = 1467.0;

pub fn page_height(app: &LauncherApp) -> f32 {
    match app.tab {
        Tab::Host => 733.0,
        Tab::Join => 1133.0,
        Tab::Settings => 984.0,
    }
}

// ---------- Shared page helpers ----------

fn card(p: &Painter, o: Pos2, y: f32, h: f32) -> Rect {
    let rect = view::r(o, CARD_X, y, CARD_W, h);
    theme::panel(p, rect);
    rect
}

fn heading(p: &Painter, x: f32, cy: f32, text: &str, size: f32) {
    view::left(p, x, cy, text, theme::medium(size), view::TEXT_BRIGHT);
}

/// Heading label placed relative to the page origin.
fn page_heading(p: &Painter, o: Pos2, x: f32, cy: f32, text: &str, size: f32) {
    heading(p, o.x + x, o.y + cy, text, size);
}

fn icon_at(app: &LauncherApp, p: &Painter, rect: Rect, key: &str, target: Color32) {
    if let Some(icon) = app.icons.get(key) {
        view::paint_icon(p, icon, rect, theme::icon_tint(target));
    }
}

fn icon_centered(app: &LauncherApp, p: &Painter, center: Pos2, size: egui::Vec2, key: &str, target: Color32, flip_x: bool) {
    if let Some(icon) = app.icons.get(key) {
        let rect = Rect::from_center_size(center, size);
        view::paint_icon_ex(p, icon, rect, theme::icon_tint(target), flip_x);
    }
}

fn field_label(p: &Painter, o: Pos2, x: f32, cy: f32, text: &str) {
    view::left(p, o.x + x, o.y + cy, text, theme::medium(16.0), view::LABEL_WHITE);
}

fn status_line(p: &Painter, o: Pos2, dot_x: f32, cy: f32, text_x: f32, ok: bool, msg: &str) {
    let color = if ok { theme::OK } else { theme::ERR };
    if msg.is_empty() {
        return;
    }
    p.circle_filled(egui::pos2(o.x + dot_x, o.y + cy), 4.0, color);
    view::left(p, o.x + text_x, o.y + cy, msg, theme::regular(15.0), color);
}

/// Chat text field (slightly lighter border than form inputs, no placeholder).
fn chat_input(ui: &mut Ui, rect: Rect, id: &'static str, value: &mut String, font_size: f32, pad_left: f32) -> egui::Response {
    let p = ui.painter().clone();
    let hovered = ui.rect_contains_pointer(rect);
    p.rect_filled(rect, 10, theme::INPUT_BG);
    p.rect_stroke(
        rect,
        10,
        Stroke::new(1.0, if hovered { view::CHAT_INPUT_BORDER_HOVER } else { view::CHAT_INPUT_BORDER }),
        StrokeKind::Inside,
    );
    let inner = Rect::from_min_max(
        egui::pos2(rect.left() + pad_left, rect.top()),
        egui::pos2(rect.right() - 12.0, rect.bottom()),
    );
    let edit = TextEdit::singleline(value)
        .id_salt(id)
        .frame(egui::Frame::NONE)
        .margin(Margin::ZERO)
        .font(theme::regular(font_size))
        .text_color(view::TEXT_BRIGHT)
        .desired_width(inner.width().max(20.0))
        .align(egui::Align2::LEFT_CENTER)
        .clip_text(true);
    let resp = ui.put(inner, edit);
    if resp.has_focus() {
        p.rect_stroke(rect, 10, Stroke::new(1.4, view::INPUT_BORDER_FOCUS), StrokeKind::Inside);
    }
    resp
}

/// Read-only chat transcript inside `box_rect`, wrapped, sticking to the bottom.
fn chat_log(ui: &mut Ui, p: &Painter, box_rect: Rect, lines: &[String], id: &'static str) {
    let inner = box_rect.shrink2(egui::vec2(8.0, 8.0));
    let wrap_w = (box_rect.width() - 30.0).max(80.0);
    let galleys: Vec<Arc<egui::Galley>> = lines
        .iter()
        .map(|line| {
            let color = if line.starts_with("[system]") {
                Color32::from_rgb(150, 152, 168)
            } else {
                Color32::from_rgb(232, 233, 241)
            };
            p.layout(line.clone(), theme::regular(14.0), color, wrap_w)
        })
        .collect();
    let gap = 7.0_f32;
    let total: f32 = galleys.iter().map(|g| g.size().y + gap).sum();
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(Align::LEFT)));
    view::style_scroll(&mut child, view::ScrollKind::List);
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut child, |ui| {
            let (content, _) = ui.allocate_exact_size(egui::vec2(inner.width(), total.max(1.0)), Sense::hover());
            let cp = ui.painter();
            let mut y = content.top() + 2.0;
            for g in &galleys {
                let h = g.size().y;
                cp.galley(egui::pos2(content.left() + 8.0, y), g.clone(), Color32::WHITE);
                y += h + gap;
            }
        });
}

fn chat_send_button(app: &LauncherApp, ui: &mut Ui, p: &Painter, o: Pos2, rect: Rect, id: &'static str, enabled: bool) -> egui::Response {
    // Visuals stay in the mock's idle style even when the input is empty; the button is
    // only interactive when `enabled` (non-empty text and an active room/connection).
    let resp = view::button(ui, id, rect, enabled, &view::BTN_SEND_IDLE);
    icon_centered(
        app,
        p,
        egui::pos2(rect.left() + 31.0, rect.center().y),
        egui::vec2(25.0, 23.0),
        "send",
        theme::ACCENT_SOFT,
        false,
    );
    view::left(p, rect.left() + 62.0, rect.center().y + 0.8, "Send", theme::regular(17.0), view::TEXT_BRIGHT);
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let _ = o;
    resp
}

// ---------- Host ----------

pub fn host_page(app: &mut LauncherApp, ui: &mut Ui, o: Pos2) {
    let p = ui.painter().clone();

    // ===== Room Setup card =====
    card(&p, o, 25.0, 166.0);
    icon_at(app, &p, view::r(o, 64.5, 47.0, 30.0, 26.0), "join", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 61.0, "Room Setup", 21.5);

    field_label(&p, o, 69.5, 104.8, "Room name");
    field_label(&p, o, 512.0, 104.8, "Password (optional)");

    view::text_input_padded(ui, view::r(o, 68.0, 123.0, 413.0, 50.0), "room_name", &mut app.room_name, "Enter room name...", 17.0, false, 19.5);
    view::text_input_padded(ui, view::r(o, 512.0, 123.0, 376.0, 50.0), "room_password", &mut app.room_password, "Optional password...", 17.0, true, 19.5);

    let can_create = app.room.is_none();
    let can_close = app.room.is_some();

    let create_rect = view::r(o, 915.0, 123.0, 195.0, 50.0);
    let create = view::button(ui, "create_room", create_rect, can_create, &BTN_BASE);
    icon_centered(app, &p, egui::pos2(create_rect.left() + 33.5, create_rect.center().y + 0.5), egui::vec2(24.0, 24.0), "create_room", if can_create { theme::ACCENT } else { theme::FAINT }, false);
    view::left(&p, create_rect.left() + 64.5, create_rect.center().y + 0.8, "Create Room", theme::medium(16.5), if can_create { view::TEXT_BRIGHT } else { view::DIM_TEXT });

    let close_rect = view::r(o, 1128.0, 123.0, 184.0, 50.0);
    let close = view::button(ui, "close_room", close_rect, can_close, &BTN_DARK);
    icon_centered(app, &p, egui::pos2(close_rect.left() + 34.5, close_rect.center().y + 0.5), egui::vec2(23.0, 24.0), "close_room", if can_close { theme::ICON_GRAY } else { theme::FAINT }, false);
    view::left(&p, close_rect.left() + 64.5, close_rect.center().y + 0.8, "Close Room", theme::regular(16.5), if can_close { Color32::from_rgb(224, 225, 233) } else { view::DIM_TEXT });

    if can_create && create.clicked() {
        app.host_create();
    }
    if can_close && close.clicked() {
        app.host_close();
    }

    // ===== Players panel =====
    let players_rect = view::r(o, 35.0, 222.0, 600.0, 477.0);
    theme::panel(&p, players_rect);
    icon_at(app, &p, view::r(o, 65.0, 243.0, 30.0, 26.0), "join", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 256.5, "Players", 19.5);

    let inner = view::r(o, 46.0, 287.0, 581.0, 401.0);
    theme::inner_box(&p, inner);

    // Table header.
    Glyph::User.paint(&p, view::r(o, 77.0, 309.0, 18.0, 18.0), view::TABLE_ICON);
    view::left(&p, o.x + 116.0, o.y + 318.0, "Player", theme::regular(16.0), view::TABLE_HEAD);
    p.circle_filled(egui::pos2(o.x + 300.5, o.y + 317.5), 5.0, view::TABLE_ICON);
    view::left(&p, o.x + 326.0, o.y + 318.0, "Ready", theme::regular(16.0), view::TABLE_HEAD);
    icon_at(app, &p, view::r(o, 466.0, 309.0, 17.0, 18.0), "moderation", view::TABLE_ICON);
    view::left(&p, o.x + 503.0, o.y + 318.0, "Moderation", theme::regular(16.0), view::TABLE_HEAD);
    p.line_segment(
        [egui::pos2(inner.left(), o.y + 347.0), egui::pos2(inner.right(), o.y + 347.0)],
        Stroke::new(1.0, Color32::from_rgb(35, 37, 48)),
    );

    let roster: Vec<Player> = app.host_roster.clone();
    let has_guests = roster.iter().any(|pl| !pl.is_host);
    if !has_guests {
        // Empty state (no one has joined the room yet).
        icon_at(app, &p, view::r(o, 307.0, 448.0, 74.0, 49.0), "players", view::EMPTY_ICON);
        view::center(&p, o.x + 344.0, o.y + 528.8, "No players yet", theme::medium(16.5), view::EMPTY_TITLE);
        view::center(&p, o.x + 344.0, o.y + 562.0, "Share the room details with friends", theme::regular(16.0), view::EMPTY_SUB);
        view::center(&p, o.x + 344.0, o.y + 586.5, "to get started!", theme::regular(15.0), view::EMPTY_SUB2);
    } else {
        let body = Rect::from_min_max(
            egui::pos2(inner.left() + 1.0, o.y + 348.0),
            egui::pos2(inner.right() - 1.0, inner.bottom() - 2.0),
        );
        let row_h = 42.0;
        let gap = 6.0;
        let rows_h = roster.len() as f32 * (row_h + gap) + 8.0;
        let mut action: Option<(u8, String, bool)> = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(Align::LEFT)));
        view::style_scroll(&mut child, view::ScrollKind::List);
        ScrollArea::vertical()
            .id_salt("players_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(&mut child, |ui| {
                let (content, _) = ui.allocate_exact_size(egui::vec2(body.width(), rows_h.max(body.height())), Sense::hover());
                let cp = ui.painter().clone();
                for (i, pl) in roster.iter().enumerate() {
                    let rr = Rect::from_min_size(
                        content.min + egui::vec2(8.0, 4.0 + i as f32 * (row_h + gap)),
                        egui::vec2(content.width() - 20.0, row_h),
                    );
                    cp.rect_filled(rr, 8, Color32::from_rgb(24, 26, 35));
                    cp.rect_stroke(rr, 8, Stroke::new(1.0, view::ROW_BORDER), StrokeKind::Inside);
                    view::left(&cp, rr.left() + 24.0, rr.center().y + 0.5, &pl.name, theme::medium(15.5), view::TEXT_BRIGHT);

                    let dot_col = if pl.ready { theme::OK } else { theme::ICON_DIM };
                    cp.circle_filled(egui::pos2(o.x + 300.0, rr.center().y), 5.0, dot_col);
                    view::left(
                        &cp,
                        o.x + 326.0,
                        rr.center().y + 0.5,
                        if pl.ready { "Ready" } else { "Not Ready" },
                        theme::regular(15.0),
                        if pl.ready { Color32::from_rgb(214, 216, 226) } else { view::DIM_TEXT },
                    );

                    if pl.is_host {
                        view::right(&cp, rr.right() - 18.0, rr.center().y + 0.5, "HOST", theme::semibold(14.5), theme::ACCENT);
                    } else {
                        let btn_h = 28.0;
                        let ban_r = Rect::from_min_size(
                            egui::pos2(rr.right() - 12.0 - 56.0, rr.center().y - btn_h * 0.5),
                            egui::vec2(56.0, btn_h),
                        );
                        let mute_label = if pl.muted { "Unmute" } else { "Mute" };
                        let mw = if pl.muted { 74.0 } else { 60.0 };
                        let mute_r = Rect::from_min_size(
                            egui::pos2(ban_r.left() - 6.0 - mw, rr.center().y - btn_h * 0.5),
                            egui::vec2(mw, btn_h),
                        );
                        let kick_r = Rect::from_min_size(
                            egui::pos2(mute_r.left() - 6.0 - 54.0, rr.center().y - btn_h * 0.5),
                            egui::vec2(54.0, btn_h),
                        );
                        let btn_text = Color32::from_rgb(214, 216, 228);
                        let kick = view::button(ui, ("kick", pl.id.as_str()), kick_r, true, &BTN_SMALL);
                        view::center(ui.painter(), kick_r.center().x, kick_r.center().y + 0.3, "Kick", theme::medium(13.0), btn_text);
                        let mute = view::button(ui, ("mute", pl.id.as_str()), mute_r, true, &BTN_SMALL);
                        view::center(ui.painter(), mute_r.center().x, mute_r.center().y + 0.3, mute_label, theme::medium(13.0), btn_text);
                        let ban_btn = view::button(ui, ("ban", pl.id.as_str()), ban_r, true, &BTN_SMALL);
                        view::center(
                            ui.painter(),
                            ban_r.center().x,
                            ban_r.center().y + 0.3,
                            "Ban",
                            theme::medium(13.0),
                            if ban_btn.hovered() { Color32::from_rgb(255, 186, 186) } else { btn_text },
                        );
                        if kick.clicked() {
                            action = Some((0, pl.id.clone(), false));
                        }
                        if mute.clicked() {
                            action = Some((1, pl.id.clone(), !pl.muted));
                        }
                        if ban_btn.clicked() {
                            action = Some((2, pl.id.clone(), false));
                        }
                    }
                }
            });
        if let Some((kind, pid, flag)) = action {
            if let Some(room) = &app.room {
                match kind {
                    0 => room.kick(&pid),
                    1 => room.mute(&pid, flag),
                    _ => {
                        room.ban(&pid);
                        app.selected_ban = None;
                    }
                }
            }
        }
    }

    // ===== Room Chat panel =====
    let chat_rect = view::r(o, 651.0, 222.0, 851.0, 477.0);
    theme::panel(&p, chat_rect);
    icon_at(app, &p, view::r(o, 681.0, 244.0, 28.0, 26.0), "room_chat", view::HEADING_ICON);
    page_heading(&p, o, 733.0, 257.65, "Room Chat", 19.5);

    let msg_box = view::r(o, 663.0, 287.0, 826.0, 329.0);
    theme::inner_box(&p, msg_box);
    chat_log(ui, &p, msg_box, &app.host_chat, "host_chat_scroll");

    let input_rect = view::r(o, 663.0, 629.0, 691.0, 53.0);
    let input_resp = chat_input(ui, input_rect, "host_chat_input", &mut app.host_chat_input, 14.0, 19.5);
    let send_enabled = app.room.is_some() && !app.host_chat_input.trim().is_empty();
    let send_rect = view::r(o, 1366.0, 629.0, 124.0, 53.0);
    let send = chat_send_button(app, ui, &p, o, send_rect, "host_send", send_enabled);
    let enter = input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if send_enabled && (send.clicked() || enter) {
        app.host_send_chat();
        if enter {
            input_resp.request_focus();
        }
        ui.ctx().request_repaint();
    }
}

// ---------- Join ----------

fn ellipsize(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_owned()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn join_page(app: &mut LauncherApp, ui: &mut Ui, o: Pos2) {
    let p = ui.painter().clone();

    // ===== LAN Rooms card =====
    card(&p, o, 25.0, 385.0);
    icon_at(app, &p, view::r(o, 62.0, 47.0, 28.0, 24.0), "join", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 61.0, "LAN Rooms", 21.0);

    let refresh_rect = view::r(o, 1342.0, 38.0, 140.0, 46.0);
    let refresh = view::button(ui, "join_refresh", refresh_rect, true, &BTN_BASE);
    Glyph::Refresh.paint(&p, Rect::from_center_size(egui::pos2(refresh_rect.left() + 24.0, refresh_rect.center().y), egui::vec2(17.0, 17.0)), view::TAB_ICON_INACTIVE);
    view::left(&p, refresh_rect.left() + 40.0, refresh_rect.center().y + 0.8, "Refresh", theme::semibold(15.5), view::TEXT_BRIGHT);
    if refresh.clicked() {
        app.join_refresh();
    }

    let inner = view::r(o, 46.0, 100.0, 1445.0, 285.0);
    theme::inner_box(&p, inner);

    // Table header.
    let cols = [78.0_f32, 460.0, 700.0, 850.0];
    let heads = ["Room", "Host", "Players", "Password"];
    for (cx, label) in cols.iter().zip(heads.iter()) {
        view::left(&p, o.x + cx, o.y + 126.0, label, theme::medium(15.0), view::TABLE_HEAD);
    }
    p.line_segment(
        [egui::pos2(inner.left(), o.y + 148.0), egui::pos2(inner.right(), o.y + 148.0)],
        Stroke::new(1.0, Color32::from_rgb(35, 37, 48)),
    );

    let rooms = app.rooms.clone();
    if rooms.is_empty() {
        Glyph::Radio.paint(
            &p,
            Rect::from_center_size(egui::pos2(o.x + 768.5, o.y + 246.0), egui::vec2(44.0, 44.0)),
            Color32::from_rgb(92, 94, 114),
        );
        view::center(&p, o.x + 768.5, o.y + 292.0, "No LAN rooms found", theme::medium(16.5), view::EMPTY_TITLE);
        view::center(&p, o.x + 768.5, o.y + 318.0, "Click Refresh to scan for rooms on your network", theme::regular(15.0), view::EMPTY_SUB);
        app.selected_room = None;
    } else if app.selected_room.map_or(false, |i| i >= rooms.len()) {
        app.selected_room = None;
    }
    if !rooms.is_empty() {
        let body = Rect::from_min_max(
            egui::pos2(inner.left() + 1.0, o.y + 150.0),
            egui::pos2(inner.right() - 1.0, inner.bottom() - 2.0),
        );
        let row_h = 38.0;
        let gap = 4.0;
        let rows_h = rooms.len() as f32 * (row_h + gap) + 8.0;
        let mut pick: Option<usize> = None;
        let selected = app.selected_room;
        let mut child = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(Align::LEFT)));
        view::style_scroll(&mut child, view::ScrollKind::List);
        ScrollArea::vertical()
            .id_salt("rooms_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(&mut child, |ui| {
                let (content, _) = ui.allocate_exact_size(egui::vec2(body.width(), rows_h.max(body.height())), Sense::hover());
                let cp = ui.painter().clone();
                for (i, room) in rooms.iter().enumerate() {
                    let rr = Rect::from_min_size(
                        content.min + egui::vec2(8.0, 4.0 + i as f32 * (row_h + gap)),
                        egui::vec2(content.width() - 20.0, row_h),
                    );
                    let resp = ui.interact(rr, ui.scope_id().with(("room_row", i)), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let is_sel = selected == Some(i);
                    let (fill, border) = if is_sel {
                        (Color32::from_rgb(34, 36, 54), Color32::from_rgb(92, 88, 158))
                    } else if resp.hovered() {
                        (Color32::from_rgb(29, 31, 43), Color32::from_rgb(58, 60, 78))
                    } else {
                        (view::ROW_BG, view::ROW_BORDER)
                    };
                    cp.rect_filled(rr, 8, fill);
                    cp.rect_stroke(rr, 8, Stroke::new(1.0, border), StrokeKind::Inside);
                    let cy = rr.center().y + 0.5;
                    let base = Color32::from_rgb(224, 225, 235);
                    view::left(&cp, o.x + cols[0], cy, &ellipsize(&room.name, 38), theme::medium(15.0), view::TEXT_BRIGHT);
                    view::left(&cp, o.x + cols[1], cy, &ellipsize(&room.host, 24), theme::regular(15.0), base);
                    view::left(&cp, o.x + cols[2], cy, &room.players.to_string(), theme::regular(15.0), base);
                    view::left(&cp, o.x + cols[3], cy, if room.locked { "Yes" } else { "No" }, theme::regular(15.0), base);
                    // Add a Join button in each row
                    let join_btn_rect = egui::Rect::from_min_size(
                        egui::pos2(rr.right() - 100.0, rr.top() + 4.0),
                        egui::vec2(80.0, row_h - 8.0),
                    );
                    let join_btn = egui::Button::new("Join")
                        .min_size(egui::vec2(80.0, row_h - 8.0))
                        .fill(if is_sel { Color32::from_rgb(34, 36, 54) } else { view::ROW_BG })
                        .stroke(Stroke::new(1.0, if is_sel { Color32::from_rgb(92, 88, 158) } else { view::ROW_BORDER }));
                    let join_resp = ui.put(join_btn_rect, join_btn);
                    if join_resp.clicked() {
                        // Directly join the room
                        let addr = if !room.address.is_empty() {
                            room.address.clone()
                        } else {
                            room.addresses.first().cloned().unwrap_or_default()
                        };
                        app.join_addr = addr;
                        app.join_port = room.port.to_string();
                        if !room.locked {
                            app.join_password.clear();
                        }
                        app.selected_room = Some(i);
                        app.join_room();
                    }
                    if resp.clicked() {
                        pick = Some(i);
                    }
                }
            });
        if let Some(i) = pick {
            if let Some(room) = app.rooms.get(i) {
                let addr = if !room.address.is_empty() {
                    room.address.clone()
                } else {
                    room.addresses.first().cloned().unwrap_or_default()
                };
                app.join_addr = addr;
                app.join_port = room.port.to_string();
                if !room.locked {
                    app.join_password.clear();
                }
                app.selected_room = Some(i);
            }
        }
    }

    // ===== Manual Connection card =====
    card(&p, o, 436.0, 170.0);
    Glyph::Radio.paint(&p, view::r(o, 63.0, 458.0, 24.0, 24.0), view::HEADING_ICON);
    page_heading(&p, o, 118.0, 472.0, "Manual Connection", 21.0);

    field_label(&p, o, 69.5, 516.0, "Address");
    field_label(&p, o, 680.5, 516.0, "Port");
    field_label(&p, o, 870.5, 516.0, "Password (optional)");

    view::text_input_padded(ui, view::r(o, 68.0, 534.0, 592.0, 50.0), "join_addr", &mut app.join_addr, "Enter host address...", 17.0, false, 19.5);
    view::text_input_padded(ui, view::r(o, 680.0, 534.0, 170.0, 50.0), "join_port", &mut app.join_port, "Port", 17.0, false, 19.5);
    view::text_input_padded(ui, view::r(o, 870.0, 534.0, 360.0, 50.0), "join_password", &mut app.join_password, "Optional password...", 17.0, true, 19.5);

    let can_join = !app.connected && !app.connecting;
    let can_leave = app.connected || app.connecting;
    let join_rect = view::r(o, 1250.0, 534.0, 142.0, 50.0);
    let join = view::button(ui, "join_connect", join_rect, can_join, &BTN_BASE);
    icon_centered(app, &p, egui::pos2(join_rect.left() + 30.0, join_rect.center().y), egui::vec2(19.0, 19.0), "join", if can_join { theme::ACCENT } else { theme::FAINT }, false);
    view::left(&p, join_rect.left() + 47.0, join_rect.center().y + 0.8, "Join Room", theme::semibold(15.0), if can_join { view::TEXT_BRIGHT } else { view::DIM_TEXT });

    let leave_rect = view::r(o, 1410.0, 534.0, 82.0, 50.0);
    let leave = view::button(ui, "join_leave", leave_rect, can_leave, &BTN_DARK);
    view::center(&p, leave_rect.center().x, leave_rect.center().y + 0.8, "Leave", theme::medium(15.5), if can_leave { Color32::from_rgb(226, 226, 233) } else { view::DIM_TEXT });

    if can_join && join.clicked() {
        app.join_connect();
    }
    if can_leave && leave.clicked() {
        app.join_leave();
    }

    // ===== Room Chat card =====
    card(&p, o, 632.0, 477.0);
    icon_at(app, &p, view::r(o, 64.0, 654.0, 28.0, 22.0), "room_chat", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 665.65, "Room Chat", 19.0);

    let msg_box = view::r(o, 46.0, 697.0, 1445.0, 330.0);
    theme::inner_box(&p, msg_box);
    chat_log(ui, &p, msg_box, &app.guest_chat, "join_chat_scroll");

    let input_rect = view::r(o, 46.0, 1040.0, 1309.0, 53.0);
    let input_resp = chat_input(ui, input_rect, "join_chat_input", &mut app.join_chat_input, 14.0, 19.5);
    let send_enabled = app.connected && !app.join_chat_input.trim().is_empty();
    let send_rect = view::r(o, 1367.0, 1040.0, 124.0, 53.0);
    let send = chat_send_button(app, ui, &p, o, send_rect, "join_send", send_enabled);
    let enter = input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if send_enabled && (send.clicked() || enter) {
        app.join_send_chat();
        if enter {
            input_resp.request_focus();
        }
        ui.ctx().request_repaint();
    }
}

// ---------- Settings ----------

pub fn settings_page(app: &mut LauncherApp, ui: &mut Ui, o: Pos2) {
    let p = ui.painter().clone();

    // ===== Identity & Paths card =====
    card(&p, o, 25.0, 404.0);
    icon_at(app, &p, view::r(o, 64.0, 48.0, 24.0, 24.0), "settings", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 61.0, "Identity & Paths", 21.0);

    // Username
    field_label(&p, o, 69.5, 117.0, "Username");
    let r_user = view::text_input_padded(
        ui,
        view::r(o, 68.0, 128.0, 692.0, 50.0),
        "username",
        &mut app.username,
        "Enter username",
        17.0,
        false,
        19.5,
    );
    if r_user.changed() {
        let v = app.username.clone();
        app.sync_setting("username", v);
    }

    // Save location
    field_label(&p, o, 69.5, 219.0, "Save location");
    let r_save = view::text_input_padded(
        ui,
        view::r(o, 68.0, 230.0, 692.0, 50.0),
        "save_path",
        &mut app.save_path,
        "Path to Ghost of Tsushima save folder",
        17.0,
        false,
        19.5,
    );
    if r_save.changed() {
        let v = app.save_path.clone();
        app.sync_setting("save_path", v);
    }
    let browse_save_rect = view::r(o, 778.0, 230.0, 150.0, 50.0);
    let browse_save = view::button(ui, "browse_save", browse_save_rect, true, &BTN_BASE);
    view::center(&p, browse_save_rect.center().x, browse_save_rect.center().y + 0.8, "Browse...", theme::semibold(15.5), view::TEXT_BRIGHT);

    // Game executable
    field_label(&p, o, 69.5, 335.0, "Game executable");
    let r_exe = view::text_input_padded(
        ui,
        view::r(o, 68.0, 346.0, 692.0, 50.0),
        "exe_path",
        &mut app.exe_path,
        "Path to GhostOfTsushima.exe",
        17.0,
        false,
        19.5,
    );
    if r_exe.changed() {
        let v = app.exe_path.clone();
        app.sync_setting("exe_path", v);
    }
    let browse_exe_rect = view::r(o, 778.0, 346.0, 150.0, 50.0);
    let browse_exe = view::button(ui, "browse_exe", browse_exe_rect, true, &BTN_BASE);
    view::center(&p, browse_exe_rect.center().x, browse_exe_rect.center().y + 0.8, "Browse...", theme::semibold(15.5), view::TEXT_BRIGHT);

    if browse_save.clicked() {
        app.browse_save();
        let path = app.cfg.lock().unwrap().save_path.clone();
        app.save_path = path;
    }
    if browse_exe.clicked() {
        app.browse_exe();
        let path = app.cfg.lock().unwrap().exe_path.clone();
        app.exe_path = path;
    }

    // Inline validation status.
    let (u_ok, u_msg) = { app.cfg.lock().unwrap().identity_ok() };
    let (s_ok, s_msg) = { app.cfg.lock().unwrap().save_ok() };
    let (e_ok, e_msg) = { app.cfg.lock().unwrap().exe_ok() };
    status_line(&p, o, 784.0, 153.0, 796.0, u_ok, &u_msg);
    status_line(&p, o, 952.0, 255.0, 964.0, s_ok, &s_msg);
    status_line(&p, o, 952.0, 371.0, 964.0, e_ok, &e_msg);

    // ===== Network card =====
    card(&p, o, 455.0, 182.0);
    Glyph::Radio.paint(&p, view::r(o, 63.0, 478.0, 24.0, 24.0), view::HEADING_ICON);
    page_heading(&p, o, 118.0, 490.5, "Network", 21.0);

    field_label(&p, o, 69.5, 536.0, "Room TCP port");
    field_label(&p, o, 319.5, 536.0, "Discovery UDP port");
    view::text_input_padded(ui, view::r(o, 68.0, 554.0, 220.0, 50.0), "cfg_port", &mut app.cfg_port, "", 17.0, false, 19.5);
    view::text_input_padded(ui, view::r(o, 318.0, 554.0, 220.0, 50.0), "cfg_disc", &mut app.cfg_disc, "", 17.0, false, 19.5);

    let save_rect = view::r(o, 1259.0, 554.0, 232.0, 50.0);
    let save = view::button(ui, "save_settings", save_rect, true, &BTN_BASE);
    icon_centered(app, &p, egui::pos2(save_rect.left() + 34.0, save_rect.center().y), egui::vec2(20.0, 20.0), "settings", theme::ACCENT, false);
    view::left(&p, save_rect.left() + 58.0, save_rect.center().y + 0.8, "Save Settings", theme::semibold(16.0), view::TEXT_BRIGHT);
    if save.clicked() {
        app.save_settings();
        let (u, s, e) = {
            let c = app.cfg.lock().unwrap();
            (c.username.clone(), c.save_path.clone(), c.exe_path.clone())
        };
        app.username = u;
        app.save_path = s;
        app.exe_path = e;
    }

    // ===== Banned Players card =====
    card(&p, o, 663.0, 297.0);
    icon_at(app, &p, view::r(o, 64.0, 684.0, 20.0, 24.0), "moderation", view::HEADING_ICON);
    page_heading(&p, o, 118.0, 697.5, "Banned Players", 21.0);

    let bans: Vec<String> = app.cfg.lock().unwrap().bans.clone();
    if let Some(i) = app.selected_ban {
        if i >= bans.len() {
            app.selected_ban = None;
        }
    }
    let can_unban = app.selected_ban.is_some();
    let unban_rect = view::r(o, 1341.0, 678.0, 150.0, 46.0);
    let unban = view::button(ui, "unban", unban_rect, can_unban, &BTN_BASE);
    view::center(
        &p,
        unban_rect.center().x,
        unban_rect.center().y + 0.8,
        "Unban",
        theme::semibold(15.5),
        if can_unban { view::TEXT_BRIGHT } else { view::DIM_TEXT },
    );

    let inner = view::r(o, 46.0, 737.0, 1445.0, 190.0);
    theme::inner_box(&p, inner);
    if bans.is_empty() {
        view::center(&p, inner.center().x, inner.center().y + 0.5, "No banned players", theme::regular(15.5), theme::FAINT);
    } else {
        let body = Rect::from_min_max(
            egui::pos2(inner.left() + 1.0, inner.top() + 2.0),
            egui::pos2(inner.right() - 1.0, inner.bottom() - 2.0),
        );
        let row_h = 36.0;
        let gap = 4.0;
        let rows_h = bans.len() as f32 * (row_h + gap) + 8.0;
        let selected = app.selected_ban;
        let mut pick: Option<usize> = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(Align::LEFT)));
        view::style_scroll(&mut child, view::ScrollKind::List);
        ScrollArea::vertical()
            .id_salt("bans_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(&mut child, |ui| {
                let (content, _) = ui.allocate_exact_size(egui::vec2(body.width(), rows_h.max(body.height())), Sense::hover());
                let cp = ui.painter().clone();
                for (i, key) in bans.iter().enumerate() {
                    let rr = Rect::from_min_size(
                        content.min + egui::vec2(8.0, 4.0 + i as f32 * (row_h + gap)),
                        egui::vec2(content.width() - 20.0, row_h),
                    );
                    let resp = ui.interact(rr, ui.scope_id().with(("ban_row", i)), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let is_sel = selected == Some(i);
                    let (fill, border) = if is_sel {
                        (Color32::from_rgb(34, 36, 54), Color32::from_rgb(92, 88, 158))
                    } else if resp.hovered() {
                        (Color32::from_rgb(29, 31, 43), Color32::from_rgb(58, 60, 78))
                    } else {
                        (view::ROW_BG, view::ROW_BORDER)
                    };
                    cp.rect_filled(rr, 8, fill);
                    cp.rect_stroke(rr, 8, Stroke::new(1.0, border), StrokeKind::Inside);
                    view::left(&cp, rr.left() + 16.0, rr.center().y + 0.5, key, theme::medium(15.0), view::TEXT_BRIGHT);
                    if resp.clicked() {
                        pick = Some(i);
                    }
                }
            });
        if let Some(i) = pick {
            app.selected_ban = Some(i);
        }
    }
    if can_unban && unban.clicked() {
        if let Some(i) = app.selected_ban {
            if let Some(key) = bans.get(i) {
                app.cfg.lock().unwrap().remove_ban(key);
                app.selected_ban = None;
            }
        }
    }
}
