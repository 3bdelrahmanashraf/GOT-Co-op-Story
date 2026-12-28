use crate::config::Config;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc::Sender, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const PROTOCOL_VERSION: u32 = 1;
pub const DISCOVER_MAGIC: &str = "GOTCOOP_DISCOVER";
const LINE_MAX: usize = 65536;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub ready: bool,
    pub muted: bool,
    pub is_host: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInfo {
    #[serde(default, rename = "type")]
    pub proto_type: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub players: usize,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Event {
    RoomCreated { name: String, port: u16 },
    RoomClosed,
    Roster(Vec<Player>),
    Chat { sender: String, text: String },
    Rooms(Vec<RoomInfo>),
    Connected { room: String },
    Disconnected,
    Error(String),
    Start { host: String, host_port: Option<u16>, players: Vec<Player> },
    Status(String),
    State { payload: serde_json::Value },
}

fn send_json(stream: &mut TcpStream, msg: &serde_json::Value) -> std::io::Result<()> {
    let line = format!("{}\n", serde_json::to_string(msg).unwrap_or_default());
    stream.write_all(line.as_bytes())
}

fn read_message<R: BufRead>(reader: &mut R, buf: &mut String) -> Option<serde_json::Value> {
    loop {
        buf.clear();
        match reader.read_line(buf) {
            Ok(0) => return None,
            Ok(n) => {
                if n > LINE_MAX {
                    return None;
                }
                match serde_json::from_str::<serde_json::Value>(buf.trim()) {
                    Ok(v) => return Some(v),
                    Err(_) => continue,
                }
            }
            Err(_) => return None,
        }
    }
}

pub fn local_ipv4_addresses() -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();
    if let Ok(hostname) = std::env::var("COMPUTERNAME") {
        if let Ok(addrs) = format!("{hostname}:0").to_socket_addrs() {
            for a in addrs {
                if let IpAddr::V4(v4) = a.ip() {
                    if !v4.is_loopback() && !ips.contains(&v4.to_string()) {
                        ips.push(v4.to_string());
                    }
                }
            }
        }
    }
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(SocketAddr::V4(addr)) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
    }
    fn rank(ip: &str) -> u8 {
        match ip.parse::<Ipv4Addr>() {
            Ok(_) if ip.starts_with("192.168.") => 2, // local LAN - lower priority for Radmin/VPN
            Ok(_) if ip.starts_with("10.") => 1,
            Ok(v) if v.is_private() => 0, // 172.16/12 - prefer for virtual adapters (Radmin, VPN)
            Ok(v) if v.is_loopback() || v.is_link_local() => 4,
            Ok(_) => 3,
            Err(_) => 5,
        }
    }
    ips.sort_by_key(|ip| (rank(ip), ip.clone()));
    ips
}

pub fn discover_rooms(port: u16, timeout: Duration) -> Vec<RoomInfo> {
    let sock = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    if sock.send_to(DISCOVER_MAGIC.as_bytes(), ("255.255.255.255", port)).is_err() {
        return Vec::new();
    }
    let mut rooms: HashMap<(String, u16), RoomInfo> = HashMap::new();
    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        if let Ok((n, addr)) = sock.recv_from(&mut buf) {
            if let Ok(info) = serde_json::from_slice::<RoomInfo>(&buf[..n]) {
                if info.proto_type != "room" || info.version != PROTOCOL_VERSION {
                    continue;
                }
                let address = info
                    .addresses
                    .first()
                    .cloned()
                    .unwrap_or_else(|| addr.ip().to_string());
                let key = (address.clone(), info.port);
                let mut info = info;
                info.address = address;
                rooms.insert(key, info);
            }
        }
    }
    let mut out: Vec<RoomInfo> = rooms.into_values().collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

struct Guest {
    id: String,
    name: String,
    key: String,
    ready: bool,
    muted: bool,
    stream: TcpStream,
}

struct HostState {
    name: String,
    password: String,
    host_ready: bool,
    players: HashMap<String, Guest>,
}

pub struct HostRoom {
    state: Arc<Mutex<HostState>>,
    cfg: Arc<Mutex<Config>>,
    events: Sender<Event>,
    stop: Arc<AtomicBool>,
    local_port: u16,
    discovery_port: u16,
    _threads: Vec<thread::JoinHandle<()>>,
}

impl HostRoom {
    pub fn start(
        cfg: Arc<Mutex<Config>>,
        name: String,
        password: String,
        events: Sender<Event>,
    ) -> std::io::Result<Self> {
        let (port, discovery_port) = {
            let c = cfg.lock().unwrap();
            (c.port, c.discovery_port)
        };
        let server = TcpListener::bind(("0.0.0.0", port))?;
        server.set_nonblocking(true)?;
        let discovery = UdpSocket::bind(("0.0.0.0", discovery_port))?;
        let _ = discovery.set_broadcast(true);
        discovery.set_read_timeout(Some(Duration::from_millis(300)))?;

        let room_name = if name.trim().is_empty() { "Co-op Room".to_owned() } else { name.trim().to_owned() };
        let state = Arc::new(Mutex::new(HostState {
            name: room_name.clone(),
            password,
            host_ready: true,
            players: HashMap::new(),
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();
        let cfg_d = cfg.clone();
        let cfg_accept = cfg.clone();

        let st = state.clone();
        let ev = events.clone();
        let stop_accept = stop.clone();
        threads.push(thread::spawn(move || {
            while !stop_accept.load(Ordering::Relaxed) {
                match server.accept() {
                    Ok((stream, addr)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
                        let st = st.clone();
                        let ev = ev.clone();
                        let cfg = cfg_accept.clone();
                        let stop_c = stop_accept.clone();
                        let required_password = state_password(&st);
                        thread::spawn(move || {
                            client_loop(stream, addr, st, cfg, ev, stop_c, required_password);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(150));
                    }
                    Err(_) => break,
                }
            }
        }));

        let st = state.clone();
        let stop_d = stop.clone();
        threads.push(thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while !stop_d.load(Ordering::Relaxed) {
                if let Ok((n, addr)) = discovery.recv_from(&mut buf) {
                    if !String::from_utf8_lossy(&buf[..n]).contains(DISCOVER_MAGIC) {
                        continue;
                    }
                    let mut info = {
                        let s = st.lock().unwrap();
                        let c = cfg_d.lock().unwrap();
                        RoomInfo {
                            proto_type: "room".into(),
                            version: PROTOCOL_VERSION,
                            name: s.name.clone(),
                            host: if c.username.trim().is_empty() { "Host".into() } else { c.username.trim().to_owned() },
                            port: c.port,
                            players: s.players.len() + 1,
                            locked: !s.password.is_empty(),
                            address: String::new(),
                            addresses: local_ipv4_addresses(),
                        }
                    };
                    info.proto_type = "room".into();
                    info.version = PROTOCOL_VERSION;
                    if let Ok(bytes) = serde_json::to_vec(&info) {
                        let _ = discovery.send_to(&bytes, addr);
                    }
                }
            }
        }));

        let _ = events.send(Event::RoomCreated { name: room_name, port });
        let initial = roster_of(&state.lock().unwrap(), &cfg.lock().unwrap().username);
        let _ = events.send(Event::Roster(initial));
        Ok(Self {
            state,
            cfg,
            events,
            stop,
            local_port: port,
            discovery_port,
            _threads: threads,
        })
    }

    pub fn port(&self) -> u16 {
        self.local_port
    }
    pub fn discovery_port(&self) -> u16 {
        self.discovery_port
    }

    pub fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut s) = self.state.lock() {
            for (_, g) in s.players.drain() {
                let _ = g.stream.shutdown(std::net::Shutdown::Both);
            }
        }
        let _ = self.events.send(Event::Roster(Vec::new()));
        let _ = self.events.send(Event::RoomClosed);
    }

    fn emit_roster(&self) {
        let players = self.roster();
        let _ = self.events.send(Event::Roster(players.clone()));
        let msg = json_msg("roster", serde_json::json!({ "players": players }));
        let guests: Vec<TcpStream> = self
            .state
            .lock()
            .unwrap()
            .players
            .values()
            .map(|g| g.stream.try_clone())
            .flatten()
            .collect();
        for mut s in guests {
            let _ = send_json(&mut s, &msg);
        }
    }

    fn broadcast_chat(&self, text: &str, sender: &str, system: bool, exclude: Option<&str>) {
        let who = if system { "[system]" } else { sender };
        let msg = json_msg("chat", serde_json::json!({ "sender": who, "text": text }));
        let guests: Vec<(String, TcpStream)> = self
            .state
            .lock()
            .unwrap()
            .players
            .iter()
            .filter(|(id, _)| exclude.map_or(true, |e| e != id.as_str()))
            .filter_map(|(id, g)| g.stream.try_clone().ok().map(|s| (id.clone(), s)))
            .collect();
        for (_, mut s) in guests {
            let _ = send_json(&mut s, &msg);
        }
        if system {
            let _ = self.events.send(Event::Chat { sender: who.into(), text: text.into() });
        }
    }

    pub fn roster(&self) -> Vec<Player> {
        roster_of(&self.state.lock().unwrap(), &self.cfg.lock().unwrap().username)
    }

    pub fn set_host_ready(&self, ready: bool) {
        self.state.lock().unwrap().host_ready = ready;
        self.emit_roster();
    }

    pub fn send_chat(&self, text: &str) {
        let text: String = text.trim().chars().take(500).collect();
        if text.is_empty() {
            return;
        }
        let sender = {
            let c = self.cfg.lock().unwrap();
            if c.username.trim().is_empty() { "Host".into() } else { c.username.trim().to_owned() }
        };
        let _ = self.events.send(Event::Chat { sender: sender.clone(), text: text.clone() });
        self.broadcast_chat(&text, &sender, false, None);
    }

    pub fn kick(&self, pid: &str) {
        let removed = self.state.lock().unwrap().players.remove(pid);
        if let Some(g) = removed {
            let mut s = g.stream.try_clone().unwrap_or(g.stream);
            let _ = send_json(&mut s, &json_msg("kicked", serde_json::json!({ "reason": "Kicked by host" })));
            let _ = s.shutdown(std::net::Shutdown::Both);
            self.emit_roster();
            let notice = format!("{} was kicked", g.name);
            self.broadcast_chat(&notice, "", true, None);
        }
    }

    pub fn mute(&self, pid: &str, muted: bool) {
        let name = {
            let mut st = self.state.lock().unwrap();
            if let Some(g) = st.players.get_mut(pid) {
                g.muted = muted;
                Some(g.name.clone())
            } else {
                None
            }
        };
        if let Some(name) = name {
            self.emit_roster();
            let notice = format!("{} {}", name, if muted { "muted" } else { "unmuted" });
            self.broadcast_chat(&notice, "", true, None);
        }
    }

    pub fn ban(&self, pid: &str) {
        let target = self.state.lock().unwrap().players.get(pid).map(|g| (g.key.clone(), g.name.clone()));
        if let Some((key, name)) = target {
            {
                let mut c = self.cfg.lock().unwrap();
                c.add_ban(&key);
                c.add_ban(&name.to_ascii_lowercase());
            }
            let notice = format!("{name} was banned");
            self.kick(pid);
            self.broadcast_chat(&notice, "", true, None);
        }
    }

    pub fn start_session(&self) -> Vec<Player> {
        let roster = self.roster();
        let host = {
            let c = self.cfg.lock().unwrap();
            if c.username.trim().is_empty() { "Host".into() } else { c.username.trim().to_owned() }
        };
        let msg = json_msg("start", serde_json::json!({
            "room": self.state.lock().unwrap().name,
            "host": host,
            "players": roster,
            "host_port": self.local_port,
        }));
        let guests: Vec<TcpStream> = self
            .state
            .lock()
            .unwrap()
            .players
            .values()
            .map(|g| g.stream.try_clone())
            .flatten()
            .collect();
        for mut s in guests {
            let _ = send_json(&mut s, &msg);
        }
        let _ = self.events.send(Event::Start { host, host_port: Some(self.local_port), players: roster.clone() });
        roster
    }

    pub fn broadcast_state(&self, payload: serde_json::Value) {
        let msg = json_msg("state", payload.clone());
        let guests: Vec<TcpStream> = self
            .state
            .lock()
            .unwrap()
            .players
            .values()
            .map(|g| g.stream.try_clone())
            .flatten()
            .collect();
        for mut s in guests {
            let _ = send_json(&mut s, &msg);
        }
        let _ = self.events.send(Event::State { payload });
    }
}

impl Drop for HostRoom {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn json_msg(typ: &str, fields: serde_json::Value) -> serde_json::Value {
    let mut obj = serde_json::json!({ "type": typ });
    if let Some(map) = fields.as_object() {
        for (k, v) in map {
            obj[k.clone()] = v.clone();
        }
    }
    obj
}

fn state_password(s: &Arc<Mutex<HostState>>) -> String {
    s.lock().unwrap().password.clone()
}

fn roster_of(s: &HostState, host_name: &str) -> Vec<Player> {
    let mut out = vec![Player {
        id: "host".into(),
        name: if host_name.trim().is_empty() { "Host".into() } else { host_name.trim().to_owned() },
        ready: s.host_ready,
        muted: false,
        is_host: true,
    }];
    for g in s.players.values() {
        out.push(Player {
            id: g.id.clone(),
            name: g.name.clone(),
            ready: g.ready,
            muted: g.muted,
            is_host: false,
        });
    }
    out
}

fn client_loop(
    mut stream: TcpStream,
    addr: SocketAddr,
    state: Arc<Mutex<HostState>>,
    cfg: Arc<Mutex<Config>>,
    events: Sender<Event>,
    stop: Arc<AtomicBool>,
    required_password: String,
) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut buf = String::new();
    let first = match read_message(&mut reader, &mut buf) {
        Some(v) => v,
        None => return,
    };
    if first.get("type").and_then(|v| v.as_str()) != Some("join") {
        eprintln!("[host] client {} sent non-join message, dropping", addr);
        return;
    }
    let raw_name = first.get("username").and_then(|v| v.as_str()).unwrap_or("Guest").trim();
    let name: String = raw_name.chars().take(24).collect();
    let name = if name.is_empty() { "Guest".to_owned() } else { name };
    let password = first.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let key = addr.ip().to_string();
    eprintln!("[host] client {} (name='{}') sent join request", addr, name);
    {
        let c = cfg.lock().unwrap();
        if c.is_banned(&key) || c.is_banned(&name.to_ascii_lowercase()) {
            let _ = send_json(&mut stream, &json_msg("error", serde_json::json!({ "message": "You are banned from this host" })));
            return;
        }
    }
    if !required_password.is_empty() && password != required_password {
        let _ = send_json(&mut stream, &json_msg("error", serde_json::json!({ "message": "Incorrect room password" })));
        return;
    }

    let pid = format!("{:08x}", next_id());
    {
        let mut s = state.lock().unwrap();
        s.players.insert(pid.clone(), Guest {
            id: pid.clone(),
            name: name.clone(),
            key: key.clone(),
            ready: false,
            muted: false,
            stream: stream.try_clone().unwrap_or_else(|_| stream.try_clone().unwrap()),
        });
    }
    let room_name = state.lock().unwrap().name.clone();
    eprintln!("[host] sending welcome to {} (pid={})", addr, pid);
    let _ = send_json(&mut stream, &json_msg("welcome", serde_json::json!({ "id": pid, "room": room_name })));
    let host_name = cfg.lock().unwrap().username.clone();
    let _ = events.send(Event::Roster(roster_of(&state.lock().unwrap(), &host_name)));
    let notice = format!("{name} joined the room");
    let msg = json_msg("chat", serde_json::json!({ "sender": "[system]", "text": notice }));
    let _ = events.send(Event::Chat { sender: "[system]".into(), text: notice });
    let guests: Vec<TcpStream> = state
        .lock()
        .unwrap()
        .players
        .iter()
        .filter(|(id, _)| id.as_str() != pid)
        .map(|(_, g)| g.stream.try_clone())
        .flatten()
        .collect();
    for mut s in guests {
        let _ = send_json(&mut s, &msg);
    }

    while !stop.load(Ordering::Relaxed) {
        let m = match read_message(&mut reader, &mut buf) {
            Some(v) => v,
            None => break,
        };
        match m.get("type").and_then(|v| v.as_str()) {
            Some("ready") => {
                let ready = m.get("ready").and_then(|v| v.as_bool()).unwrap_or(false);
                if let Some(g) = state.lock().unwrap().players.get_mut(&pid) {
                    g.ready = ready;
                }
                let host_name = cfg.lock().unwrap().username.clone();
                let players = roster_of(&state.lock().unwrap(), &host_name);
                let _ = events.send(Event::Roster(players.clone()));
                let msg = json_msg("roster", serde_json::json!({ "players": players }));
                let guests: Vec<TcpStream> = state
                    .lock()
                    .unwrap()
                    .players
                    .values()
                    .map(|g| g.stream.try_clone())
                    .flatten()
                    .collect();
                for mut s in guests {
                    let _ = send_json(&mut s, &msg);
                }
            }
            Some("chat") => {
                let text: String = m.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().chars().take(500).collect();
                if text.is_empty() {
                    continue;
                }
                let (sender, muted) = {
                    let st = state.lock().unwrap();
                    match st.players.get(&pid) {
                        Some(g) => (g.name.clone(), g.muted),
                        None => break,
                    }
                };
                if muted {
                    continue;
                }
                let msg = json_msg("chat", serde_json::json!({ "sender": sender, "text": text }));
                let _ = events.send(Event::Chat { sender: sender.clone(), text: text.clone() });
                let guests: Vec<TcpStream> = state
                    .lock()
                    .unwrap()
                    .players
                    .iter()
                    .filter(|(id, _)| id.as_str() != pid)
                    .map(|(_, g)| g.stream.try_clone())
                    .flatten()
                    .collect();
                for mut s in guests {
                    let _ = send_json(&mut s, &msg);
                }
            }
            Some("state") => {
                let payload = m.clone();
                let _ = events.send(Event::State { payload: payload.clone() });
                let guests: Vec<TcpStream> = state
                    .lock()
                    .unwrap()
                    .players
                    .iter()
                    .filter(|(id, _)| id.as_str() != pid)
                    .map(|(_, g)| g.stream.try_clone())
                    .flatten()
                    .collect();
                let msg = json_msg("state", payload);
                for mut s in guests {
                    let _ = send_json(&mut s, &msg);
                }
            }
            Some("leave") => break,
            _ => {}
        }
    }

    eprintln!("[host] client {} (pid={}) disconnected", addr, pid);
    let removed = state.lock().unwrap().players.remove(&pid);
    let _ = stream.shutdown(std::net::Shutdown::Both);
    if let Some(g) = removed {
        let host_name = cfg.lock().unwrap().username.clone();
        let _ = events.send(Event::Roster(roster_of(&state.lock().unwrap(), &host_name)));
        let notice = format!("{} left the room", g.name);
        let msg = json_msg("chat", serde_json::json!({ "sender": "[system]", "text": notice }));
        let _ = events.send(Event::Chat { sender: "[system]".into(), text: notice });
        let guests: Vec<TcpStream> = state
            .lock()
            .unwrap()
            .players
            .values()
            .map(|g| g.stream.try_clone())
            .flatten()
            .collect();
        for mut s in guests {
            let _ = send_json(&mut s, &msg);
        }
    }
}

fn next_id() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    (nanos ^ (std::process::id() as u64).wrapping_mul(0x9E3779B97F4A7C15)) ^ seq.wrapping_mul(0xBF58476D1CE4E5B9)
}

pub struct ClientConnection {
    stream: Arc<Mutex<Option<TcpStream>>>,
    stop: Arc<AtomicBool>,
    events: Sender<Event>,
    pub id: Option<String>,
    pub room_name: String,
    pub players: Vec<Player>,
}

impl ClientConnection {
    pub fn new(events: Sender<Event>) -> Self {
        Self {
            stream: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
            events,
            id: None,
            room_name: String::new(),
            players: Vec::new(),
        }
    }

    pub fn connect(&mut self, address: &str, port: u16, username: &str, password: &str) -> std::io::Result<()> {
        self.close();
        let mut stream = TcpStream::connect_timeout(
            &(address, port).to_socket_addrs()?.next().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::AddrNotAvailable, "Could not resolve host address")
            })?,
            Duration::from_secs(5),
        )?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
        send_json(&mut stream, &json_msg("join", serde_json::json!({
            "username": username, "password": password
        })))?;
        let shared = self.stream.clone();
        *shared.lock().unwrap() = Some(stream.try_clone()?);
        self.stop.store(false, Ordering::Relaxed);
        let stop = self.stop.clone();
        let events = self.events.clone();
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut buf = String::new();
            while !stop.load(Ordering::Relaxed) {
                let m = match read_message(&mut reader, &mut buf) {
                    Some(v) => v,
                    None => break,
                };
                match m.get("type").and_then(|v| v.as_str()) {
                    Some("welcome") => {
                        let _ = events.send(Event::Connected { room: m.get("room").and_then(|v| v.as_str()).unwrap_or("").into() });
                    }
                    Some("roster") => {
                        if let Ok(players) = serde_json::from_value::<Vec<Player>>(m.get("players").cloned().unwrap_or_default()) {
                            let _ = events.send(Event::Roster(players));
                        }
                    }
                    Some("chat") => {
                        let _ = events.send(Event::Chat {
                            sender: m.get("sender").and_then(|v| v.as_str()).unwrap_or("").into(),
                            text: m.get("text").and_then(|v| v.as_str()).unwrap_or("").into(),
                        });
                    }
                    Some("start") => {
                        let _ = events.send(Event::Start {
                            host: m.get("host").and_then(|v| v.as_str()).unwrap_or("").into(),
                            host_port: m.get("host_port").and_then(|v| v.as_u64()).map(|v| v as u16),
                            players: serde_json::from_value(m.get("players").cloned().unwrap_or_default()).unwrap_or_default(),
                        });
                    }
                    Some("state") => {
                        let _ = events.send(Event::State { payload: m.clone() });
                    }
                    Some("error") => {
                        let _ = events.send(Event::Error(m.get("message").and_then(|v| v.as_str()).unwrap_or("Room error").into()));
                    }
                    Some("kicked") => {
                        let _ = events.send(Event::Error(m.get("reason").and_then(|v| v.as_str()).unwrap_or("Kicked").into()));
                        break;
                    }
                    _ => {}
                }
            }
            *shared.lock().unwrap() = None;
            let _ = events.send(Event::Disconnected);
        });
        Ok(())
    }

    fn send(&self, msg: serde_json::Value) {
        if let Some(mut s) = self.stream.lock().unwrap().as_ref().and_then(|s| s.try_clone().ok()) {
            let _ = send_json(&mut s, &msg);
        }
    }

    pub fn set_ready(&self, ready: bool) {
        self.send(json_msg("ready", serde_json::json!({ "ready": ready })));
    }

    pub fn send_chat(&self, text: &str) {
        let text: String = text.trim().chars().take(500).collect();
        if text.is_empty() {
            return;
        }
        self.send(json_msg("chat", serde_json::json!({ "text": text })));
        let _ = self.events.send(Event::Chat { sender: "[you]".into(), text: text.into() });
    }

    pub fn send_state(&self, payload: serde_json::Value) {
        self.send(json_msg("state", payload));
    }

    pub fn close(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(s) = self.stream.lock().unwrap().take() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        self.id = None;
        self.room_name.clear();
    }
}
