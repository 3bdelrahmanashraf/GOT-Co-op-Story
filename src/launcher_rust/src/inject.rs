//! Game launch + launcher-managed hook injection.
//! Port of tools/dev_launcher/prototype_launcher.py (stdlib Win32 FFI only).
//! Preserves the EOSAuthLauncher.exe -> GhostOfTsushima.exe chain and its arguments.

use crate::config::{project_root, AUTH_LAUNCHER_NAME, GAME_EXE_NAME};
use std::collections::HashMap;
use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

const CREATE_SUSPENDED: u32 = 0x00000004;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x00000400;
const TH32CS_SNAPPROCESS: u32 = 0x00000002;
const PROCESS_CREATE_THREAD: u32 = 0x0002;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const PROCESS_VM_OPERATION: u32 = 0x0008;
const PROCESS_VM_WRITE: u32 = 0x0020;
const PROCESS_VM_READ: u32 = 0x0010;
const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_READWRITE: u32 = 0x04;

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: u32,
    dw_y: u32,
    dw_x_size: u32,
    dw_y_size: u32,
    dw_x_count_chars: u32,
    dw_y_count_chars: u32,
    dw_fill_attribute: u32,
    dw_flags: u32,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: *mut c_void,
    h_std_output: *mut c_void,
    h_std_error: *mut c_void,
}

impl Default for StartupInfoW {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
struct ProcessInformation {
    h_process: *mut c_void,
    h_thread: *mut c_void,
    dw_process_id: u32,
    dw_thread_id: u32,
}

impl Default for ProcessInformation {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

impl Default for ProcessEntry32W {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

extern "system" {
    fn CreateProcessW(
        lp_application_name: *const u16,
        lp_command_line: *mut u16,
        lp_process_attributes: *const c_void,
        lp_thread_attributes: *const c_void,
        b_inherit_handles: i32,
        dw_creation_flags: u32,
        lp_environment: *const c_void,
        lp_current_directory: *const u16,
        lp_startup_info: *const StartupInfoW,
        lp_process_information: *mut ProcessInformation,
    ) -> i32;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn VirtualAllocEx(
        h_process: *mut c_void,
        lp_address: *const c_void,
        dw_size: usize,
        fl_allocation_type: u32,
        fl_protect: u32,
    ) -> *mut c_void;
    fn VirtualFreeEx(
        h_process: *mut c_void,
        lp_address: *const c_void,
        dw_size: usize,
        dw_free_type: u32,
    ) -> i32;
    fn WriteProcessMemory(
        h_process: *mut c_void,
        lp_base_address: *const c_void,
        lp_buffer: *const c_void,
        n_size: usize,
        lp_number_of_bytes_written: *mut usize,
    ) -> i32;
    fn CreateRemoteThread(
        h_process: *mut c_void,
        lp_thread_attributes: *const c_void,
        dw_stack_size: usize,
        lp_start_address: *const c_void,
        lp_parameter: *const c_void,
        dw_creation_flags: u32,
        lp_thread_id: *mut u32,
    ) -> *mut c_void;
    fn WaitForSingleObject(h_handle: *mut c_void, dw_milliseconds: u32) -> u32;
    fn GetExitCodeThread(h_thread: *mut c_void, lp_exit_code: *mut u32) -> i32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
    fn Process32FirstW(h_snapshot: *mut c_void, lp_entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: *mut c_void, lp_entry: *mut ProcessEntry32W) -> i32;
    fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const i8) -> *const c_void;
    fn GetEnvironmentStringsW() -> *const u16;
    fn FreeEnvironmentStringsW(lpsz_environment: *const u16) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn to_wide_lossy(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

fn last_err() -> u32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
}

/// Build a UTF-16LE CreateProcessW environment block with optional overrides.
pub fn make_env(overrides: &HashMap<String, String>) -> Vec<u16> {
    let mut merged: HashMap<String, (String, String)> = HashMap::new();
    unsafe {
        let raw = GetEnvironmentStringsW();
        if !raw.is_null() {
            let mut pos = 0usize;
            loop {
                let start = pos;
                while *raw.add(pos) != 0 {
                    pos += 1;
                }
                if pos == start {
                    break;
                }
                let entry = to_wide_lossy(std::slice::from_raw_parts(raw.add(start), pos - start));
                pos += 1;
                if let Some((k, v)) = entry.split_once('=') {
                    merged.insert(k.to_ascii_lowercase(), (k.to_owned(), v.to_owned()));
                }
            }
            FreeEnvironmentStringsW(raw);
        }
    }
    for (k, v) in overrides {
        merged.insert(k.to_ascii_lowercase(), (k.clone(), v.clone()));
    }
    let mut block = Vec::<u16>::new();
    for (k, v) in merged.values() {
        block.extend(to_wide(&format!("{k}={v}")));
        block.pop(); // drop the per-entry NUL; we append one explicitly
        block.push(0);
    }
    block.push(0);
    block
}

fn start_process(
    exe: &str,
    args: &str,
    cwd: &str,
    env_block: Option<&[u16]>,
) -> std::io::Result<ProcessInformation> {
    let mut si = StartupInfoW::default();
    si.cb = std::mem::size_of::<StartupInfoW>() as u32;
    let mut pi = ProcessInformation::default();
    let cmd = format!("\"{exe}\" {args}");
    let cmd_wide = to_wide(cmd.trim_end());
    let exe_wide = to_wide(exe);
    let cwd_wide = to_wide(cwd);
    let flags = if env_block.is_some() { CREATE_UNICODE_ENVIRONMENT } else { 0 };
    let ok = unsafe {
        CreateProcessW(
            exe_wide.as_ptr(),
            cmd_wide.as_ptr() as *mut u16,
            std::ptr::null(),
            std::ptr::null(),
            0,
            flags,
            env_block.map_or(std::ptr::null(), |b| b.as_ptr() as *const c_void),
            cwd_wide.as_ptr(),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::from_raw_os_error(last_err() as i32));
    }
    Ok(pi)
}

fn find_children(parent_pid: u32, name_filter: &str) -> std::io::Result<Vec<(u32, String)>> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap as isize == -1 {
        return Err(std::io::Error::from_raw_os_error(last_err() as i32));
    }
    let mut out = Vec::new();
    unsafe {
        let mut pe = ProcessEntry32W::default();
        pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                if pe.th32_parent_process_id == parent_pid {
                    let name = to_wide_lossy(&pe.sz_exe_file);
                    if name_filter.is_empty() || name.eq_ignore_ascii_case(name_filter) {
                        out.push((pe.th32_process_id, name));
                    }
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    Ok(out)
}

fn inject_dll(pid: u32, dll_path: &Path) -> std::io::Result<usize> {
    let dll_abs = if dll_path.is_absolute() {
        dll_path.to_path_buf()
    } else {
        project_root().join(dll_path)
    };
    let dll_str = dll_abs.to_string_lossy();
    let access = PROCESS_CREATE_THREAD
        | PROCESS_QUERY_INFORMATION
        | PROCESS_VM_OPERATION
        | PROCESS_VM_WRITE
        | PROCESS_VM_READ;
    let proc = unsafe { OpenProcess(access, 0, pid) };
    if proc.is_null() {
        return Err(std::io::Error::from_raw_os_error(last_err() as i32));
    }
    let mut remote = std::ptr::null_mut::<c_void>();
    let mut thread = std::ptr::null_mut::<c_void>();
    let result = (|| -> std::io::Result<usize> {
        let data = to_wide(&dll_str);
        let bytes = data.len() * 2;
        remote = unsafe {
            VirtualAllocEx(proc, std::ptr::null(), bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)
        };
        if remote.is_null() {
            return Err(std::io::Error::from_raw_os_error(last_err() as i32));
        }
        let mut written = 0usize;
        let ok = unsafe {
            WriteProcessMemory(
                proc,
                remote,
                data.as_ptr() as *const c_void,
                bytes,
                &mut written,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::from_raw_os_error(last_err() as i32));
        }
        let kernel32 = unsafe { GetModuleHandleW(to_wide("kernel32.dll").as_ptr()) };
        if kernel32.is_null() {
            return Err(std::io::Error::other("GetModuleHandleW(kernel32.dll) failed"));
        }
        let load_lib = unsafe { GetProcAddress(kernel32, c"LoadLibraryW".as_ptr()) };
        if load_lib.is_null() {
            return Err(std::io::Error::other("GetProcAddress(LoadLibraryW) failed"));
        }
        let mut tid = 0u32;
        thread = unsafe {
            CreateRemoteThread(proc, std::ptr::null(), 0, load_lib, remote, 0, &mut tid)
        };
        if thread.is_null() {
            return Err(std::io::Error::from_raw_os_error(last_err() as i32));
        }
        unsafe { WaitForSingleObject(thread, 10000) };
        let mut code = 0u32;
        if unsafe { GetExitCodeThread(thread, &mut code) } == 0 {
            return Err(std::io::Error::from_raw_os_error(last_err() as i32));
        }
        if code == 0 {
            return Err(std::io::Error::other(
                "LoadLibraryW returned NULL in target process (check DLL arch/deps)",
            ));
        }
        Ok(code as usize)
    })();
    unsafe {
        if !thread.is_null() {
            CloseHandle(thread);
        }
        if !remote.is_null() {
            VirtualFreeEx(proc, remote, 0, MEM_RELEASE);
        }
        CloseHandle(proc);
    }
    result
}

pub fn hook_dll_path() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    if let Some(dir) = exe_dir {
        let candidate = dir.join("got_coop_hook.dll");
        if candidate.is_file() {
            return candidate;
        }
    }
    project_root().join("dist").join("got_coop_hook.dll")
}

fn make_overrides(role: &str) -> HashMap<String, String> {
    let mut overrides = HashMap::new();
    overrides.insert("GOT_COOP_ROLE".into(), role.into());
    if let Ok(sandbox) = std::env::var("GOT_COOP_SANDBOX_PROFILE") {
        let sb = PathBuf::from(&sandbox);
        overrides.insert("USERPROFILE".into(), sb.to_string_lossy().into_owned());
        overrides.insert(
            "APPDATA".into(),
            sb.join("AppData").join("Roaming").to_string_lossy().into_owned(),
        );
        overrides.insert(
            "LOCALAPPDATA".into(),
            sb.join("AppData").join("Local").to_string_lossy().into_owned(),
        );
    }
    overrides
}

/// Launch the game and inject the co-op hook. Runs on a background thread;
/// status() reports progress (same behavior as src/launcher/inject.py).
pub fn launch_game(
    exe_path: &str,
    role: &str,
    status: impl Fn(String) + Send + 'static,
    timeout: f64,
) {
    let exe = PathBuf::from(exe_path);
    let game_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let auth = game_dir.join(AUTH_LAUNCHER_NAME);
    let overrides = make_overrides(role);
    let env_block = make_env(&overrides);
    let launch_exe = if auth.is_file() {
        auth.clone()
    } else {
        exe.clone()
    };
    let launch_name = launch_exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    status(format!("Launching {launch_name}..."));

    let _ = thread::spawn(move || {
        let pi = match start_process(
            &launch_exe.to_string_lossy(),
            "",
            &game_dir.to_string_lossy(),
            Some(&env_block),
        ) {
            Ok(pi) => pi,
            Err(e) => {
                status(format!("Failed to launch {launch_name}: {e}"));
                return;
            }
        };
        let parent_pid = pi.dw_process_id;
        let target_pid = if auth.is_file() {
            status(format!("Waiting for {GAME_EXE_NAME} (up to {}s)...", timeout as u64));
            let deadline = Instant::now() + Duration::from_secs_f64(timeout);
            let mut found = None;
            while Instant::now() < deadline {
                if let Ok(children) = find_children(parent_pid, GAME_EXE_NAME) {
                    if let Some((pid, _)) = children.first() {
                        found = Some(*pid);
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(250));
            }
            match found {
                Some(pid) => pid,
                None => {
                    status("Timed out waiting for game process".into());
                    unsafe {
                        CloseHandle(pi.h_thread);
                        CloseHandle(pi.h_process);
                    }
                    return;
                }
            }
        } else {
            thread::sleep(Duration::from_secs(6));
            parent_pid
        };
        unsafe {
            CloseHandle(pi.h_thread);
            CloseHandle(pi.h_process);
        }
        let dll = hook_dll_path();
        if !dll.is_file() {
            status(format!("Hook DLL missing: {}", dll.display()));
            return;
        }
        status(format!("Injecting {} into PID {target_pid}...", dll.file_name().unwrap_or_default().to_string_lossy()));
        match inject_dll(target_pid, &dll) {
            Ok(_) => status(format!("Co-op hook active in PID {target_pid}")),
            Err(e) => status(format!("Injection failed: {e}")),
        }
    });
}
