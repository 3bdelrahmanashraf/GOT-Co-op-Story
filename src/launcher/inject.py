"""Game launch + launcher-managed hook injection.

Reuses the verified prototype loader (tools/dev_launcher/prototype_launcher.py)
so the EOSAuthLauncher.exe -> GhostOfTsushima.exe chain and its arguments are preserved.
"""
from __future__ import annotations

import importlib.util
import os
import sys
import threading
from pathlib import Path
from typing import Callable, Dict, Optional

from config import AUTH_LAUNCHER_NAME, GAME_EXE_NAME

REPO_ROOT = Path(__file__).resolve().parents[2]
LOADER_PATH = REPO_ROOT / "tools" / "dev_launcher" / "prototype_launcher.py"
HOOK_DLL = REPO_ROOT / "dist" / "got_coop_hook.dll"


def _load_loader():
    spec = importlib.util.spec_from_file_location("got_coop_dev_loader", LOADER_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Cannot load dev loader: {LOADER_PATH}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def launch_game(exe_path: str, role: str, status: Callable[[str], None],
                timeout: float = 150) -> int:
    """Start the game and inject the co-op hook into GhostOfTsushima.exe.

    role: "host" or "guest" (passed to the hook via GOT_COOP_ROLE).
    Returns the injected game PID. Runs in a background thread; status() reports progress.
    """
    exe = Path(exe_path)
    if not exe.is_file():
        raise FileNotFoundError(exe)
    game_dir = exe.parent
    auth = game_dir / AUTH_LAUNCHER_NAME
    loader = _load_loader()

    env: Dict[str, str] = {"GOT_COOP_ROLE": role}
    # Optional sandbox profile isolation for testing (never touches the real save).
    sandbox = os.environ.get("GOT_COOP_SANDBOX_PROFILE")
    if sandbox:
        sb = Path(sandbox)
        env["USERPROFILE"] = str(sb)
        env["APPDATA"] = str(sb / "AppData" / "Roaming")
        env["LOCALAPPDATA"] = str(sb / "AppData" / "Local")

    def worker():
        status(f"Launching {auth.name if auth.is_file() else exe.name}...")
        if auth.is_file():
            args, _ = loader.read_launcher_args(game_dir)
            pi = loader.start_process(str(auth), args, str(game_dir),
                                      env_block=loader.make_env(env))
            parent_pid = pi.dwProcessId
            status(f"Waiting for {GAME_EXE_NAME} (up to {int(timeout)}s)...")
            import time
            deadline = time.time() + timeout
            target_pid = None
            while time.time() < deadline:
                children = loader.find_children(parent_pid, GAME_EXE_NAME)
                if children:
                    target_pid = children[0]
                    break
                time.sleep(1.0)
            if not target_pid:
                status("Timed out waiting for game process")
                return
        else:
            pi = loader.start_process(str(exe), "", str(game_dir),
                                      env_block=loader.make_env(env))
            target_pid = pi.dwProcessId
            time.sleep(6)

        dll = HOOK_DLL
        if not dll.is_file():
            status(f"Hook DLL missing: {dll}")
            return
        status(f"Injecting {dll.name} into PID {target_pid}...")
        loader.inject_dll(target_pid, dll, verbose=False)
        status(f"Co-op hook active in PID {target_pid}")

    t = threading.Thread(target=worker, daemon=True)
    t.start()
    return t
