"""Launcher configuration, identity, and save/exe validation (stdlib only)."""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any, Dict, List, Optional

APP_NAME = "GOTCoopStory"
DEFAULT_PORT = 47778
DEFAULT_DISCOVERY_PORT = 47777
GAME_SAVE_DIRNAME = "Ghost of Tsushima DIRECTOR'S CUT"
GAME_EXE_NAME = "GhostOfTsushima.exe"
AUTH_LAUNCHER_NAME = "EOSAuthLauncher.exe"


def config_dir() -> Path:
    """Store launcher settings inside the project folder (never C: drive)."""
    override = os.environ.get("GOT_COOP_CONFIG_DIR")
    if override:
        return Path(override)
    return Path(__file__).resolve().parents[2] / "data" / APP_NAME


def config_path() -> Path:
    return config_dir() / "launcher.json"


def default_save_dir() -> Optional[Path]:
    """Auto-detect the default Ghost of Tsushima save folder."""
    docs = Path(os.environ.get("USERPROFILE") or Path.home()) / "Documents"
    candidate = docs / GAME_SAVE_DIRNAME
    return candidate if candidate.is_dir() else None


def validate_save_path(raw: str) -> tuple[bool, str]:
    """Validate a save folder (or a direct .sav file) for recognizable structure."""
    p = Path(raw.strip()) if raw.strip() else None
    if p is None:
        return False, "Save location is empty"
    if not p.exists():
        return False, "Save path does not exist"
    if p.is_file():
        if p.suffix.lower() != ".sav":
            return False, "Selected file is not a .sav file"
        if p.stat().st_size < 1024:
            return False, "Save file is too small or unreadable"
        try:
            with p.open("rb") as f:
                f.read(16)
        except OSError as e:
            return False, f"Cannot read save file: {e}"
        return True, f"Valid save file ({p.name})"
    if not p.is_dir():
        return False, "Invalid save path"
    try:
        saves = list(p.rglob("*.sav"))
    except OSError as e:
        return False, f"Cannot read save directory: {e}"
    if not saves:
        return False, "No .sav files found in this folder"
    known = {"user.sav", "auto.sav"}
    names = {s.name.lower() for s in saves}
    if not (names & known) and not any(n.startswith("manual_") for n in names):
        return False, "Folder has .sav files but no recognizable Ghost of Tsushima save"
    return True, f"Valid save folder ({len(saves)} .sav files)"


def validate_exe_path(raw: str) -> tuple[bool, str]:
    p = Path(raw.strip()) if raw.strip() else None
    if p is None:
        return False, "Game executable is not set"
    if not p.is_file():
        return False, "Game executable does not exist"
    if p.name.lower() != GAME_EXE_NAME.lower():
        return False, f"Expected {GAME_EXE_NAME}"
    try:
        with p.open("rb") as f:
            magic = f.read(2)
    except OSError as e:
        return False, f"Cannot read executable: {e}"
    if magic != b"MZ":
        return False, "Not a Windows PE executable"
    return True, "Valid game executable"


def default_exe_candidates() -> List[Path]:
    """Best-effort search for the game exe without a full disk scan."""
    found: List[Path] = []
    for base in (Path("C:"), Path("D:"), Path("E:"), Path("F:")):
        if not base.exists():
            continue
        for leaf in ("Ghost of Tsushima DIRECTORS CUT", "Ghost of Tsushima DIRECTOR'S CUT",
                     "Ghost of Tsushima", "GhostOfTsushima"):
            for sub in (base / leaf, base / "Games" / leaf):
                exe = sub / GAME_EXE_NAME
                if exe.is_file():
                    found.append(exe)
    return found


class Config:
    def __init__(self, data: Optional[Dict[str, Any]] = None):
        data = data or {}
        self.username: str = str(data.get("username", ""))
        self.save_path: str = str(data.get("save_path", ""))
        self.exe_path: str = str(data.get("exe_path", ""))
        self.port: int = int(data.get("port", DEFAULT_PORT))
        self.discovery_port: int = int(data.get("discovery_port", DEFAULT_DISCOVERY_PORT))
        self.bans: List[str] = list(data.get("bans", []))
        self.muted: List[str] = []
        if not self.save_path:
            auto = default_save_dir()
            if auto:
                self.save_path = str(auto)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "username": self.username,
            "save_path": self.save_path,
            "exe_path": self.exe_path,
            "port": self.port,
            "discovery_port": self.discovery_port,
            "bans": self.bans,
        }

    def save(self) -> None:
        path = config_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.to_dict(), indent=2), encoding="utf-8")
        tmp.replace(path)

    @classmethod
    def load(cls) -> "Config":
        path = config_path()
        if path.is_file():
            try:
                return cls(json.loads(path.read_text(encoding="utf-8")))
            except (OSError, ValueError, TypeError):
                pass
        return cls()

    def identity_ok(self) -> tuple[bool, str]:
        name = self.username.strip()
        if not name:
            # Username is optional: no "required" message, no blocking.
            return True, ""
        if len(name) > 24:
            return False, "Username too long (max 24 characters)"
        return True, "Username OK"

    def save_ok(self) -> tuple[bool, str]:
        return validate_save_path(self.save_path)

    def exe_ok(self) -> tuple[bool, str]:
        return validate_exe_path(self.exe_path)

    def settings_ok(self) -> tuple[bool, str]:
        for check in (self.identity_ok, self.save_ok, self.exe_ok):
            ok, msg = check()
            if not ok:
                return False, msg
        return True, "Settings valid"

    def is_banned(self, key: str) -> bool:
        return key in self.bans

    def add_ban(self, key: str) -> None:
        if key not in self.bans:
            self.bans.append(key)
            self.save()

    def remove_ban(self, key: str) -> None:
        if key in self.bans:
            self.bans.remove(key)
            self.save()
