"""Stage 01 loader prototype (dev only).

Launches a process and injects the harmless probe DLL (src/hook/got_coop_hook.cpp)
to validate launcher-managed injection and DLL coexistence. No game files modified.

Usage:
  python tools/dev_launcher/prototype_launcher.py --dry-run --game-dir "<install dir>"
  python tools/dev_launcher/prototype_launcher.py --test-target notepad.exe --dll dist/got_coop_hook.dll
  python tools/dev_launcher/prototype_launcher.py --game-dir "<install dir>" --dll dist/got_coop_hook.dll
"""

import argparse
import ctypes
import os
import sys
import time
from ctypes import wintypes
from pathlib import Path

k32 = ctypes.WinDLL("kernel32", use_last_error=True)

# Win32 constants
CREATE_SUSPENDED = 0x00000004
CREATE_UNICODE_ENVIRONMENT = 0x00000400
TH32CS_SNAPPROCESS = 0x00000002
PROCESS_CREATE_THREAD = 0x0002
PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_OPERATION = 0x0008
PROCESS_VM_WRITE = 0x0020
PROCESS_VM_READ = 0x0010
MEM_COMMIT = 0x1000
MEM_RESERVE = 0x2000
PAGE_READWRITE = 0x04
WAIT_OBJECT_0 = 0
INFINITE = 0xFFFFFFFF


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("hProcess", wintypes.HANDLE),
        ("hThread", wintypes.HANDLE),
        ("dwProcessId", wintypes.DWORD),
        ("dwThreadId", wintypes.DWORD),
    ]


class STARTUPINFOW(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD),
        ("lpReserved", wintypes.LPWSTR),
        ("lpDesktop", wintypes.LPWSTR),
        ("lpTitle", wintypes.LPWSTR),
        ("dwX", wintypes.DWORD),
        ("dwY", wintypes.DWORD),
        ("dwXSize", wintypes.DWORD),
        ("dwYSize", wintypes.DWORD),
        ("dwXCountChars", wintypes.DWORD),
        ("dwYCountChars", wintypes.DWORD),
        ("dwFillAttribute", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("wShowWindow", wintypes.WORD),
        ("cbReserved2", wintypes.WORD),
        ("lpReserved2", ctypes.POINTER(ctypes.c_byte)),
        ("hStdInput", wintypes.HANDLE),
        ("hStdOutput", wintypes.HANDLE),
        ("hStdError", wintypes.HANDLE),
    ]


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.POINTER(ctypes.c_ulong)),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", ctypes.c_long),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", wintypes.WCHAR * 260),
    ]


def set_sig(fn, restype, argtypes):
    fn.restype = restype
    fn.argtypes = argtypes


set_sig(k32.CreateProcessW, wintypes.BOOL,
        [wintypes.LPCWSTR, wintypes.LPWSTR, ctypes.c_void_p, ctypes.c_void_p,
         wintypes.BOOL, wintypes.DWORD, ctypes.c_void_p, wintypes.LPCWSTR,
         ctypes.POINTER(STARTUPINFOW), ctypes.POINTER(PROCESS_INFORMATION)])
set_sig(k32.OpenProcess, wintypes.HANDLE,
        [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD])
set_sig(k32.CloseHandle, wintypes.BOOL, [wintypes.HANDLE])
set_sig(k32.VirtualAllocEx, ctypes.c_void_p,
        [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD, wintypes.DWORD])
set_sig(k32.VirtualFreeEx, wintypes.BOOL,
        [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD])
set_sig(k32.WriteProcessMemory, wintypes.BOOL,
        [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
         ctypes.POINTER(ctypes.c_size_t)])
set_sig(k32.CreateRemoteThread, wintypes.HANDLE,
        [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p,
         ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)])
set_sig(k32.WaitForSingleObject, wintypes.DWORD, [wintypes.HANDLE, wintypes.DWORD])
set_sig(k32.GetExitCodeThread, wintypes.BOOL,
        [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)])
set_sig(k32.CreateToolhelp32Snapshot, wintypes.HANDLE, [wintypes.DWORD, wintypes.DWORD])
set_sig(k32.Process32FirstW, wintypes.BOOL,
        [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)])
set_sig(k32.Process32NextW, wintypes.BOOL,
        [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)])
set_sig(k32.GetModuleHandleW, wintypes.HMODULE, [wintypes.LPCWSTR])
set_sig(k32.GetProcAddress, ctypes.c_void_p, [wintypes.HMODULE, ctypes.c_char_p])


def last_err():
    return ctypes.get_last_error()


def make_env(overrides: dict = None):
    """Build a UTF-16LE CreateProcessW environment block with optional overrides."""
    env = dict(os.environ)
    if overrides:
        env.update(overrides)
    # Windows env var names are case-insensitive; keep one entry per lowercase name.
    merged = {}
    for k, v in env.items():
        merged[k.lower()] = (k, v)
    block = "".join(f"{k}={v}\0" for k, v in merged.values()) + "\0"
    return ctypes.create_unicode_buffer(block)


def start_process(exe: str, args: str, cwd: str, suspended: bool = False, env_block=None):
    si = STARTUPINFOW()
    si.cb = ctypes.sizeof(si)
    pi = PROCESS_INFORMATION()
    cmd = f'"{exe}" {args}'.rstrip()
    app = exe if (("\\" in exe) or ("/" in exe)) else None
    flags = CREATE_SUSPENDED if suspended else 0
    if env_block is not None:
        flags |= CREATE_UNICODE_ENVIRONMENT
    ok = k32.CreateProcessW(app, cmd, None, None, False, flags,
                            env_block, cwd, ctypes.byref(si), ctypes.byref(pi))
    if not ok:
        raise OSError(f"CreateProcessW failed ({last_err()}): {cmd}")
    return pi


def find_children(parent_pid: int, name_filter: str = None):
    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if snap == wintypes.HANDLE(-1).value:
        raise OSError(f"CreateToolhelp32Snapshot failed ({last_err()})")
    out = []
    try:
        pe = PROCESSENTRY32W()
        pe.dwSize = ctypes.sizeof(pe)
        if k32.Process32FirstW(snap, ctypes.byref(pe)):
            while True:
                if pe.th32ParentProcessID == parent_pid:
                    name = pe.szExeFile
                    if not name_filter or name.lower() == name_filter.lower():
                        out.append((pe.th32ProcessID, name))
                if not k32.Process32NextW(snap, ctypes.byref(pe)):
                    break
    finally:
        k32.CloseHandle(snap)
    return out


def inject_dll(pid: int, dll_path: Path, verbose: bool = False):
    dll_path = dll_path.resolve()
    if not dll_path.is_file():
        raise FileNotFoundError(dll_path)
    proc = k32.OpenProcess(
        PROCESS_CREATE_THREAD | PROCESS_QUERY_INFORMATION |
        PROCESS_VM_OPERATION | PROCESS_VM_WRITE | PROCESS_VM_READ,
        False, pid)
    if not proc:
        raise OSError(f"OpenProcess failed ({last_err()}) for pid {pid}")
    remote = None
    thread = None
    try:
        data = (str(dll_path) + "\0").encode("utf-16-le")
        remote = k32.VirtualAllocEx(proc, None, len(data), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)
        if not remote:
            raise OSError(f"VirtualAllocEx failed ({last_err()})")
        written = ctypes.c_size_t(0)
        if not k32.WriteProcessMemory(proc, remote, data, len(data), ctypes.byref(written)):
            raise OSError(f"WriteProcessMemory failed ({last_err()})")
        kernel32 = k32.GetModuleHandleW("kernel32.dll")
        load_lib = k32.GetProcAddress(kernel32, b"LoadLibraryW")
        if not load_lib:
            raise OSError("GetProcAddress(LoadLibraryW) failed")
        tid = wintypes.DWORD(0)
        thread = k32.CreateRemoteThread(proc, None, 0, load_lib, remote, 0, ctypes.byref(tid))
        if not thread:
            raise OSError(f"CreateRemoteThread failed ({last_err()})")
        k32.WaitForSingleObject(thread, 10000)
        code = wintypes.DWORD(0)
        if not k32.GetExitCodeThread(thread, ctypes.byref(code)):
            raise OSError(f"GetExitCodeThread failed ({last_err()})")
        if code.value == 0:
            raise OSError("LoadLibraryW returned NULL in target process (check DLL arch/deps)")
        if verbose:
            print(f"  injected pid={pid} dll={dll_path} HMODULE=0x{code.value:X}")
        return code.value
    finally:
        if thread:
            k32.CloseHandle(thread)
        if remote:
            k32.VirtualFreeEx(proc, remote, 0, 0x8000)  # MEM_RELEASE
        k32.CloseHandle(proc)


def read_launcher_args(game_dir: Path):
    """Read the Exe= line from OnlineFixEOSAuthLauncher.ini (args for GhostOfTsushima.exe)."""
    ini = game_dir / "OnlineFixEOSAuthLauncher.ini"
    if not ini.is_file():
        return None
    for line in ini.read_text(encoding="utf-8", errors="ignore").splitlines():
        if line.strip().lower().startswith("exe="):
            return line.split("=", 1)[1].strip()
    return None


def redact(text: str) -> str:
    import re
    return re.sub(r"(-AUTH_PASSWORD=)\S+", r"\1<redacted>", text)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--game-dir", help="Game install directory")
    ap.add_argument("--dll", default="dist/got_coop_hook.dll", help="Probe DLL path")
    ap.add_argument("--launcher", default="EOSAuthLauncher.exe", help="Initial exe to start")
    ap.add_argument("--args", help="Override args for initial exe")
    ap.add_argument("--target", help="Process name to inject into (default: GhostOfTsushima.exe)")
    ap.add_argument("--test-target", help="Benign exe to launch+inject directly (e.g. notepad.exe)")
    ap.add_argument("--attach-pid", type=int, help="Inject into an already-running process instead of launching")
    ap.add_argument("--env", action="append", default=[], metavar="KEY=VALUE",
                    help="Override an environment variable for the launched process (repeatable)")
    ap.add_argument("--timeout", type=float, default=90.0)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    a = ap.parse_args()

    dll = Path(a.dll)
    if not a.dry_run and not dll.is_file():
        raise SystemExit(f"DLL not found: {dll}")

    if a.attach_pid:
        log_dir = Path.cwd() / "research" / "_local" / "loader-logs"
        log_dir.mkdir(parents=True, exist_ok=True)
        os.environ["GOT_COOP_LOG_DIR"] = str(log_dir) + os.sep
        inject_dll(a.attach_pid, dll, verbose=a.verbose)
        print(f"OK: injected into existing pid={a.attach_pid}; log dir={log_dir}")
        return 0

    if a.test_target:
        exe = a.test_target
        args = ""
        cwd = str(Path.cwd())
        target_name = Path(exe).name
    else:
        if not a.game_dir:
            raise SystemExit("--game-dir is required unless --test-target is used")
        gd = Path(a.game_dir).resolve()
        exe = str(gd / a.launcher)
        # EOSAuthLauncher.exe reads OnlineFixEOSAuthLauncher.ini itself; do not forward INI args to it.
        # Explicit --args is only for launching the game exe directly (e.g. --launcher GhostOfTsushima.exe).
        args = a.args or ""
        cwd = str(gd)
        target_name = a.target or "GhostOfTsushima.exe"

    print(f"plan: start {redact(exe)} {redact(args)!r} (cwd={cwd})")
    print(f"      inject {dll} into {target_name}")
    if a.dry_run:
        print("dry-run: nothing launched")
        return 0

    log_dir = Path.cwd() / "research" / "_local" / "loader-logs"
    log_dir.mkdir(parents=True, exist_ok=True)
    os.environ["GOT_COOP_LOG_DIR"] = str(log_dir) + os.sep

    overrides = {}
    for item in a.env:
        if "=" not in item:
            raise SystemExit(f"--env expects KEY=VALUE, got: {item}")
        k, v = item.split("=", 1)
        overrides[k] = v
    env_block = make_env(overrides) if overrides else None
    pi = start_process(exe, args, cwd, suspended=False, env_block=env_block)
    print(f"started pid={pi.dwProcessId}")
    try:
        if a.test_target:
            pid = pi.dwProcessId
        else:
            deadline = time.time() + a.timeout
            pid = None
            while time.time() < deadline:
                children = find_children(pi.dwProcessId, target_name)
                if children:
                    pid = children[0][0]
                    break
                time.sleep(0.25)
            if pid is None:
                raise TimeoutError(f"did not see child {target_name} within {a.timeout}s")
        inject_dll(pid, dll, verbose=a.verbose)
        print(f"OK: injected into pid={pid}; log dir={log_dir}")
    finally:
        k32.CloseHandle(pi.hThread)
        k32.CloseHandle(pi.hProcess)
    return 0


if __name__ == "__main__":
    sys.exit(main())
