use crate::config::Config;
use crate::inject::launch_game;
use crate::lan::{self, ClientConnection, Event, HostRoom, Player, RoomInfo};
use crate::theme;
use eframe::egui::{self, RichText, Stroke, TextureHandle, ViewportCommand};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// Scenery-only header artwork (UI elements are in-painted out; every control is drawn live).
const HEADER_BYTES: &[u8] = include_bytes!("../assets/header_clean.png");
const FOOTER_BYTES: &[u8] = include_bytes!("../assets/footer.png");
const LOGO_BYTES: &[u8] = include_bytes!("../assets/logo.png");

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Tab {
    Host,
    Join,
    Settings,
}

/// A resolved icon texture with its tight alpha-bounds UV rect and pixel aspect ratio.
#[derive(Clone, Copy)]
pub struct IconRef {
    pub id: egui::TextureId,
    pub uv: egui::Rect,
    pub aspect: f32,
}

pub struct IconHandle {
    tex: TextureHandle,
    uv: egui::Rect,
    aspect: f32,
}

/// Named icons loaded from src/launcher_rust/assets/icons (embedded into the exe).
#[derive(Default)]
pub struct IconSet {
    host: Option<IconHandle>,
    join: Option<IconHandle>,
    settings: Option<IconHandle>,
    create_room: Option<IconHandle>,
    close_room: Option<IconHandle>,
    send: Option<IconHandle>,
    room_chat: Option<IconHandle>,
    players: Option<IconHandle>,
    moderation: Option<IconHandle>,
    ready: Option<IconHandle>,
    play: Option<IconHandle>,
}

pub struct LauncherApp {
    pub(crate) cfg: Arc<Mutex<Config>>,
    pub(crate) tx: Sender<Event>,
    pub(crate) rx: Receiver<Event>,
    pub(crate) room: Option<HostRoom>,
    pub(crate) client: ClientConnection,
    pub(crate) tab: Tab,
    pub(crate) host_ready: bool,
    pub(crate) guest_ready: bool,
    pub(crate) connected: bool,
    pub(crate) connecting: bool,
    pub(crate) host_roster: Vec<Player>,
    pub(crate) host_chat: Vec<String>,
    pub(crate) guest_chat: Vec<String>,
    pub(crate) rooms: Vec<RoomInfo>,
    pub(crate) status: String,
    pub(crate) error_dialog: Option<String>,
    pub(crate) header: Option<TextureHandle>,
    pub(crate) footer: Option<TextureHandle>,
    pub(crate) logo: Option<TextureHandle>,
    pub(crate) icons: IconSet,
    // Editable fields.
    pub(crate) username: String,
    pub(crate) save_path: String,
    pub(crate) exe_path: String,
    pub(crate) room_name: String,
    pub(crate) room_password: String,
    pub(crate) join_addr: String,
    pub(crate) join_port: String,
    pub(crate) join_password: String,
    pub(crate) cfg_port: String,
    pub(crate) cfg_disc: String,
    pub(crate) host_chat_input: String,
    pub(crate) join_chat_input: String,
    pub(crate) selected_ban: Option<usize>,
    pub(crate) selected_room: Option<usize>,
}

impl IconSet {
    fn one(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<IconHandle> {
        let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let raw = rgba.as_raw();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
        for y in 0..h {
            for x in 0..w {
                let a = raw[((y * w + x) * 4 + 3) as usize];
                if a > 40 {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if max_x < min_x || max_y < min_y {
            return None;
        }
        // One pixel of padding keeps bilinear filtering clean at the crop edge.
        let u0 = min_x.saturating_sub(1) as f32 / w as f32;
        let v0 = min_y.saturating_sub(1) as f32 / h as f32;
        let u1 = (max_x + 2).min(w) as f32 / w as f32;
        let v1 = (max_y + 2).min(h) as f32 / h as f32;
        let uv = egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1));
        let bw = (u1 - u0) * w as f32;
        let bh = (v1 - v0) * h as f32;
        let color_image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], raw);
        let tex = ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR);
        Some(IconHandle {
            tex,
            uv,
            aspect: bw / bh.max(1.0),
        })
    }

    pub fn load(ctx: &egui::Context) -> Self {
        Self {
            host: Self::one(ctx, "host", include_bytes!("../assets/icons/host.png")),
            join: Self::one(ctx, "join", include_bytes!("../assets/icons/join.png")),
            settings: Self::one(ctx, "settings", include_bytes!("../assets/icons/settings.png")),
            create_room: Self::one(ctx, "create_room", include_bytes!("../assets/icons/create_room.png")),
            close_room: Self::one(ctx, "close_room", include_bytes!("../assets/icons/close_room.png")),
            send: Self::one(ctx, "send", include_bytes!("../assets/icons/send.png")),
            room_chat: Self::one(ctx, "room_chat", include_bytes!("../assets/icons/room_chat.png")),
            players: Self::one(ctx, "players", include_bytes!("../assets/icons/players.png")),
            moderation: Self::one(ctx, "moderation", include_bytes!("../assets/icons/moderation.png")),
            ready: Self::one(ctx, "ready", include_bytes!("../assets/icons/ready.png")),
            play: Self::one(ctx, "play", include_bytes!("../assets/icons/play.png")),
        }
    }

    pub fn get(&self, key: &str) -> Option<IconRef> {
        let h = match key {
            "host" => self.host.as_ref(),
            "join" => self.join.as_ref(),
            "settings" => self.settings.as_ref(),
            "create_room" => self.create_room.as_ref(),
            "close_room" => self.close_room.as_ref(),
            "send" => self.send.as_ref(),
            "room_chat" => self.room_chat.as_ref(),
            "players" => self.players.as_ref(),
            "moderation" => self.moderation.as_ref(),
            "ready" => self.ready.as_ref(),
            "play" => self.play.as_ref(),
            _ => None,
        }?;
        Some(IconRef {
            id: h.tex.id(),
            uv: h.uv,
            aspect: h.aspect,
        })
    }
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Arc::new(Mutex::new(Config::load()));
        let (tx, rx) = mpsc::channel::<Event>();
        let (cfg_port, cfg_disc, join_port, username, save_path, exe_path) = {
            let c = cfg.lock().unwrap();
            (
                c.port.to_string(),
                c.discovery_port.to_string(),
                c.port.to_string(),
                c.username.clone(),
                c.save_path.clone(),
                c.exe_path.clone(),
            )
        };
        let header = theme::load_texture(&cc.egui_ctx, "header_clean", HEADER_BYTES);
        let footer = theme::load_texture(&cc.egui_ctx, "footer", FOOTER_BYTES);
        let logo = theme::load_texture(&cc.egui_ctx, "logo", LOGO_BYTES);
        let icons = IconSet::load(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = theme::BG;
        visuals.panel_fill = theme::BG;
        visuals.extreme_bg_color = theme::INPUT_BG;
        visuals.faint_bg_color = theme::PANEL;
        visuals.widgets.noninteractive.bg_fill = theme::PANEL;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme::BORDER);
        visuals.widgets.inactive.bg_fill = theme::BTN_BG;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme::BTN_BORDER);
        visuals.widgets.hovered.bg_fill = theme::BTN_HOVER;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme::BORDER);
        visuals.widgets.active.bg_fill = theme::PANEL;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme::ACCENT);
        visuals.selection.bg_fill = egui::Color32::from_rgb(64, 62, 122);
        visuals.selection.stroke = Stroke::new(1.0, theme::ACCENT);
        visuals.text_cursor.stroke = Stroke::new(1.6, theme::ACCENT);
        visuals.window_corner_radius = egui::CornerRadius::same(14);
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        cc.egui_ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.tessellation_options_mut(|t| {
            t.feathering = true;
            t.feathering_size_in_pixels = 1.25;
        });

        Self {
            client: ClientConnection::new(tx.clone()),
            cfg,
            tx,
            rx,
            room: None,
            tab: Tab::Host,
            host_ready: true,
            guest_ready: false,
            connected: false,
            connecting: false,
            host_roster: Vec::new(),
            host_chat: Vec::new(),
            guest_chat: Vec::new(),
            rooms: Vec::new(),
            status: String::new(),
            error_dialog: None,
            header,
            footer,
            logo,
            icons,
            username,
            save_path,
            exe_path,
            room_name: "Tsushima Co-op".into(),
            room_password: String::new(),
            join_addr: String::new(),
            join_port,
            join_password: String::new(),
            cfg_port,
            cfg_disc,
            host_chat_input: String::new(),
            join_chat_input: String::new(),
            selected_ban: None,
            selected_room: None,
        }
    }

    fn set_status(&mut self, text: impl Into<String>) {
        self.status = text.into();
    }

    fn status_cb(&self) -> impl Fn(String) + Send + 'static {
        let tx = self.tx.clone();
        move |text: String| {
            let _ = tx.send(Event::Status(text));
        }
    }

    pub(crate) fn sync_setting(&self, key: &str, value: String) {
        let mut c = self.cfg.lock().unwrap();
        match key {
            "username" => c.username = value,
            "save_path" => c.save_path = value,
            "exe_path" => c.exe_path = value,
            _ => {}
        }
    }

    pub(crate) fn browse_save(&mut self) {
        if let Some(path) = rfd::FileDialog::new().set_title("Select save folder").pick_folder() {
            let val = path.to_string_lossy().into_owned();
            self.sync_setting("save_path", val.clone());
            self.set_status(format!("Save location: {val}"));
        }
    }

    pub(crate) fn browse_exe(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select GhostOfTsushima.exe")
            .add_filter("Executable", &["exe"])
            .pick_file()
        {
            let val = path.to_string_lossy().into_owned();
            self.sync_setting("exe_path", val);
        }
    }

    pub(crate) fn save_settings(&mut self) {
        let port = match self.cfg_port.trim().parse::<u16>() {
            Ok(v) if v > 0 => v,
            _ => {
                self.error_dialog = Some("Ports must be numbers (1-65535)".into());
                return;
            }
        };
        let disc = match self.cfg_disc.trim().parse::<u16>() {
            Ok(v) if v > 0 => v,
            _ => {
                self.error_dialog = Some("Ports must be numbers (1-65535)".into());
                return;
            }
        };
        let mut c = self.cfg.lock().unwrap();
        c.port = port;
        c.discovery_port = disc;
        c.username = c.username.trim().to_owned();
        c.save_path = c.save_path.trim().to_owned();
        c.exe_path = c.exe_path.trim().to_owned();
        match c.save() {
            Ok(()) => {
                drop(c);
                self.set_status("Settings saved");
            }
            Err(e) => {
                self.error_dialog = Some(format!("Could not save settings: {e}"));
            }
        }
    }

    pub(crate) fn host_create(&mut self) {
        let ok = self.cfg.lock().unwrap().settings_ok();
        if !ok.0 {
            self.error_dialog = Some(format!("Cannot host: {}", ok.1));
            return;
        }
        let _ = self.cfg.lock().unwrap().save();
        match HostRoom::start(
            self.cfg.clone(),
            self.room_name.clone(),
            self.room_password.clone(),
            self.tx.clone(),
        ) {
            Ok(room) => {
                room.set_host_ready(self.host_ready);
                self.room = Some(room);
                self.set_status("Room created");
            }
            Err(e) => {
                self.error_dialog = Some(format!("Cannot create room: {e}"));
            }
        }
    }

    pub(crate) fn host_close(&mut self) {
        if let Some(room) = self.room.take() {
            room.close();
        }
        self.host_roster.clear();
        self.set_status("Room closed");
    }

    pub(crate) fn host_send_chat(&mut self) {
        let text = self.host_chat_input.trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.host_chat_input.clear();
        if let Some(room) = &self.room {
            room.send_chat(&text);
        }
    }

    pub(crate) fn join_refresh(&mut self) {
        let port = self.cfg.lock().unwrap().discovery_port;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rooms = lan::discover_rooms(port, Duration::from_millis(1200));
            let _ = tx.send(Event::Rooms(rooms));
        });
    }

    pub(crate) fn join_room(&mut self) {
        self.join_connect();
    }

    pub(crate) fn join_connect(&mut self) {
        let (id_ok, id_msg) = self.cfg.lock().unwrap().identity_ok();
        if !id_ok {
            self.error_dialog = Some(format!("Cannot join: {id_msg}"));
            return;
        }
        let (save_ok, save_msg) = self.cfg.lock().unwrap().save_ok();
        if !save_ok {
            self.error_dialog = Some(format!("Cannot join: {save_msg}"));
            return;
        }
        let addr = self.join_addr.trim().to_owned();
        if addr.is_empty() {
            self.error_dialog = Some("Cannot join: Select a LAN room or enter an address".into());
            return;
        }
        let port = self
            .join_port
            .trim()
            .parse::<u16>()
            .unwrap_or_else(|_| self.cfg.lock().unwrap().port);
        let username = self.cfg.lock().unwrap().username.trim().to_owned();
        let _ = self.cfg.lock().unwrap().save();
        match self.client.connect(&addr, port, &username, &self.join_password) {
            Ok(()) => {
                self.connecting = true;
                self.set_status(format!("Connecting to {addr}:{port}..."));
            }
            Err(e) => {
                self.error_dialog = Some(format!("Connection failed: {e}"));
                self.connecting = false;
            }
        }
    }

    pub(crate) fn join_leave(&mut self) {
        self.client.close();
        self.connected = false;
        self.connecting = false;
        self.guest_ready = false;
        self.set_status("Disconnected from room");
    }

    pub(crate) fn join_send_chat(&mut self) {
        let text = self.join_chat_input.trim().to_owned();
        if text.is_empty() || !self.connected {
            return;
        }
        self.join_chat_input.clear();
        self.client.send_chat(&text);
    }

    pub(crate) fn action_enabled(&self) -> bool {
        let ok = self.cfg.lock().unwrap().settings_ok().0;
        match self.tab {
            Tab::Host => {
                let roster = self.room.as_ref().map(|r| r.roster()).unwrap_or_default();
                ok && self.room.is_some() && !roster.is_empty() && roster.iter().all(|p| p.ready)
            }
            Tab::Join => {
                let c = self.cfg.lock().unwrap();
                self.connected && c.identity_ok().0 && c.save_ok().0
            }
            Tab::Settings => false,
        }
    }

    pub(crate) fn footer_hint(&self) -> String {
        match self.tab {
            Tab::Host => {
                let roster = self.room.as_ref().map(|r| r.roster()).unwrap_or_default();
                if self.room.is_some() && roster.is_empty() {
                    "Room active - No players".into()
                } else if self.action_enabled() {
                    "Room active - all players ready".into()
                } else {
                    "Play requires valid settings, an active room, and every player Ready".into()
                }
            }
            Tab::Join => {
                if self.guest_ready {
                    "Ready to join when host presses Play".into()
                } else {
                    "Connect to a room with valid save to toggle Ready".into()
                }
            }
            Tab::Settings => "Configure save location and game executable".into(),
        }
    }

    pub(crate) fn on_action(&mut self) {
        match self.tab {
            Tab::Host => {
                if let Some(room) = &self.room {
                    room.start_session();
                    let exe = self.cfg.lock().unwrap().exe_path.clone();
                    launch_game(&exe, "host", self.status_cb(), 150.0);
                }
            }
            Tab::Join => {
                self.guest_ready = !self.guest_ready;
                self.client.set_ready(self.guest_ready);
            }
            Tab::Settings => {}
        }
    }

    fn poll_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::RoomCreated { name, port } => {
                    self.set_status(format!("Room '{name}' active on TCP port {port}"));
                }
                Event::RoomClosed => {}
                Event::Roster(players) => {
                    if self.room.is_some() {
                        self.host_roster = players;
                    }
                }
                Event::Chat { sender, text } => {
                    let line = format!("{sender}: {text}");
                    let target = if self.tab == Tab::Host { &mut self.host_chat } else { &mut self.guest_chat };
                    target.push(line);
                    if target.len() > 400 {
                        target.remove(0);
                    }
                }
                Event::Rooms(rooms) => {
                    self.rooms = rooms;
                }
                Event::Connected { room } => {
                    self.connected = true;
                    self.connecting = false;
                    self.set_status(format!("Connected to {room}"));
                }
                Event::Disconnected => {
                    self.connected = false;
                    self.connecting = false;
                    self.guest_ready = false;
                    self.set_status("Disconnected from room");
                }
                Event::Error(msg) => {
                    self.set_status(msg.clone());
                    let lower = msg.to_ascii_lowercase();
                    if lower.contains("banned") || lower.contains("password") {
                        self.error_dialog = Some(msg);
                    }
                }
                Event::Start { .. } => {
                    self.set_status("Host started the session - launching game...");
                    if self.tab == Tab::Join {
                        let exe = self.cfg.lock().unwrap().exe_path.clone();
                        launch_game(&exe, "guest", self.status_cb(), 150.0);
                    }
                }
                Event::Status(text) => self.set_status(text),
                Event::State { .. } => {}
            }
        }
    }

    fn error_overlay(&mut self, ctx: &egui::Context) {
        if let Some(msg) = self.error_dialog.clone() {
            let frame = egui::Frame::new()
                .fill(theme::PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(14)
                .inner_margin(egui::Margin::same(22))
                .shadow(egui::epaint::Shadow::NONE);
            egui::Window::new("Notice")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(frame)
                .show(ctx, |ui| {
                    ui.set_min_width(400.0);
                    ui.set_max_width(460.0);
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    ui.label(RichText::new("Notice").font(theme::semibold(18.0)).color(theme::TEXT));
                    ui.add_space(4.0);
                    ui.label(RichText::new(&msg).font(theme::regular(15.0)).color(theme::MUTED_TEXT));
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(112.0, 40.0), egui::Sense::hover());
                        let resp = crate::view::button(ui, "notice_ok", rect, true, &crate::view::BTN_BASE);
                        crate::view::center(
                            ui.painter(),
                            rect.center().x,
                            rect.center().y,
                            "OK",
                            theme::semibold(15.5),
                            theme::TEXT,
                        );
                        if resp.clicked() {
                            self.error_dialog = None;
                        }
                    });
                });
        }
    }
}

impl eframe::App for LauncherApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        // Pin the logical width to the 1535px design space so the layout scales as one unit.
        let zoom = ctx.zoom_factor();
        let logical_width = ctx.input(|i| i.content_rect().width());
        if logical_width > 1.0 && zoom > 0.0 {
            let target = ((logical_width * zoom) / crate::view::REF_W).clamp(0.3, 5.0);
            if (target - zoom).abs() > 0.0005 {
                ctx.set_zoom_factor(target);
                ctx.request_repaint();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::view::draw(self, ui);
        self.error_overlay(ui.ctx());
    }
}
