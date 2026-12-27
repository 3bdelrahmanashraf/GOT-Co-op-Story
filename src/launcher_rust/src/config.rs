use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "GOTCoopStory";
pub const DEFAULT_PORT: u16 = 47778;
pub const DEFAULT_DISCOVERY_PORT: u16 = 47777;
pub const GAME_SAVE_DIRNAME: &str = "Ghost of Tsushima DIRECTOR'S CUT";
pub const GAME_EXE_NAME: &str = "GhostOfTsushima.exe";
pub const AUTH_LAUNCHER_NAME: &str = "EOSAuthLauncher.exe";

pub fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."))
        .to_path_buf()
}

pub fn config_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("GOT_COOP_CONFIG_DIR") {
        return PathBuf::from(override_dir);
    }
    project_root().join("data").join(APP_NAME)
}

pub fn config_path() -> PathBuf {
    config_dir().join("launcher.json")
}

pub fn default_save_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))?;
    let candidate = home.join("Documents").join(GAME_SAVE_DIRNAME);
    candidate.is_dir().then_some(candidate)
}

pub fn validate_save_path(raw: &str) -> (bool, String) {
    let p = Path::new(raw.trim());
    if raw.trim().is_empty() {
        return (false, "Save location is empty".into());
    }
    if !p.exists() {
        return (false, "Save path does not exist".into());
    }
    if p.is_file() {
        if !p.extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("sav")) {
            return (false, "Selected file is not a .sav file".into());
        }
        match fs::metadata(p) {
            Ok(m) if m.len() >= 1024 => {}
            Ok(_) => return (false, "Save file is too small or unreadable".into()),
            Err(e) => return (false, format!("Cannot read save file: {e}")),
        }
        if fs::File::open(p).is_err() {
            return (false, "Cannot read save file".into());
        }
        return (true, format!("Valid save file ({})", p.file_name().unwrap_or_default().to_string_lossy()));
    }
    if !p.is_dir() {
        return (false, "Invalid save path".into());
    }
    let saves = match collect_savs(p) {
        Ok(v) => v,
        Err(e) => return (false, format!("Cannot read save directory: {e}")),
    };
    if saves.is_empty() {
        return (false, "No .sav files found in this folder".into());
    }
    let known = saves.iter().any(|s| {
        let n = s.file_name().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
        n == "user.sav" || n == "auto.sav" || n.starts_with("manual_")
    });
    if !known {
        return (false, "Folder has .sav files but no recognizable Ghost of Tsushima save".into());
    }
    (true, format!("Valid save folder ({} .sav files)", saves.len()))
}

fn collect_savs(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            out.extend(collect_savs(&path)?);
        } else if path.extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("sav")) {
            out.push(path);
        }
    }
    Ok(out)
}

pub fn validate_exe_path(raw: &str) -> (bool, String) {
    let p = Path::new(raw.trim());
    if raw.trim().is_empty() {
        return (false, "Game executable is not set".into());
    }
    if !p.is_file() {
        return (false, "Game executable does not exist".into());
    }
    if !p.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.eq_ignore_ascii_case(GAME_EXE_NAME)) {
        return (false, format!("Expected {GAME_EXE_NAME}").into());
    }
    let mut magic = [0u8; 2];
    match fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic)) {
        Ok(()) if &magic == b"MZ" => (true, "Valid game executable".into()),
        Ok(_) => (false, "Not a Windows PE executable".into()),
        Err(e) => (false, format!("Cannot read executable: {e}")),
    }
}

pub fn default_exe_candidates() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for drive in ["C:", "D:", "E:", "F:"] {
        let base = PathBuf::from(format!("{drive}\\"));
        if !base.exists() {
            continue;
        }
        for leaf in [
            "Ghost of Tsushima DIRECTORS CUT",
            "Ghost of Tsushima DIRECTOR'S CUT",
            "Ghost of Tsushima",
            "GhostOfTsushima",
        ] {
            for sub in [base.join(leaf), base.join("Games").join(leaf)] {
                let exe = sub.join(GAME_EXE_NAME);
                if exe.is_file() {
                    found.push(exe);
                }
            }
        }
    }
    found
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub username: String,
    pub save_path: String,
    pub exe_path: String,
    pub port: u16,
    pub discovery_port: u16,
    pub bans: Vec<String>,
    #[serde(skip)]
    pub muted: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            username: String::new(),
            save_path: default_save_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            exe_path: String::new(),
            port: DEFAULT_PORT,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            bans: Vec::new(),
            muted: Vec::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        if path.is_file() {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<Self>(&text) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        fs::rename(&tmp, &path)
    }

    pub fn identity_ok(&self) -> (bool, String) {
        let name = self.username.trim();
        if name.is_empty() {
            // Username is optional: no "required" message, no blocking.
            (true, "".into())
        } else if name.chars().count() > 24 {
            (false, "Username too long (max 24 characters)".into())
        } else {
            (true, "Username OK".into())
        }
    }

    pub fn save_ok(&self) -> (bool, String) {
        validate_save_path(&self.save_path)
    }

    pub fn exe_ok(&self) -> (bool, String) {
        validate_exe_path(&self.exe_path)
    }

    pub fn settings_ok(&self) -> (bool, String) {
        for (ok, msg) in [self.identity_ok(), self.save_ok(), self.exe_ok()] {
            if !ok {
                return (false, msg);
            }
        }
        (true, "Settings valid".into())
    }

    pub fn is_banned(&self, key: &str) -> bool {
        self.bans.iter().any(|b| b == key)
    }

    pub fn add_ban(&mut self, key: &str) {
        if !self.is_banned(key) {
            self.bans.push(key.to_owned());
            let _ = self.save();
        }
    }

    pub fn remove_ban(&mut self, key: &str) {
        if let Some(pos) = self.bans.iter().position(|b| b == key) {
            self.bans.remove(pos);
            let _ = self.save();
        }
    }
}
