// Stage 01 runtime probe DLL for Ghost of Tsushima DIRECTOR'S CUT (build 1053.3.0612.1334).
// Read-only: logs process/module facts and inspects known static runtime tables.
// Does NOT hook, patch, or alter game behavior, and does NOT touch save files.
// Build (project-local toolchain):
//   tools\w64devkit\bin\gcc.exe -shared -O2 -s -o dist\got_coop_hook.dll src\hook\got_coop_hook.cpp

#include <windows.h>
#include <tlhelp32.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>

static HANDLE OpenProbeLog(void) {
    char dir[MAX_PATH];
    DWORD len = GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) {
        len = GetTempPathA(MAX_PATH, dir);
        if (len == 0 || len >= MAX_PATH) return INVALID_HANDLE_VALUE;
    }
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sgot-coop-hook.log", dir);
    return CreateFileA(path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE,
                       NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
}

static void Log(HANDLE h, const char* text) {
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD written = 0;
    WriteFile(h, text, (DWORD)strlen(text), &written, NULL);
    WriteFile(h, "\r\n", 2, &written, NULL);
}

static void LogF(HANDLE h, const char* fmt, ...) {
    char line[1024];
    va_list args;
    va_start(args, fmt);
    vsnprintf(line, sizeof(line), fmt, args);
    va_end(args);
    Log(h, line);
}

// Safe read: ReadProcessMemory on self fails cleanly on guard/uncommitted pages
// instead of raising STATUS_GUARD_PAGE_VIOLATION.
static int SafeRead(uintptr_t addr, void* out, size_t n) {
    if (!addr) return 0;
    SIZE_T got = 0;
    return ReadProcessMemory(GetCurrentProcess(), (const void*)addr, out, n, &got) && got == n;
}

static uintptr_t ReadPtr(uintptr_t addr) {
    uintptr_t v = 0;
    return SafeRead(addr, &v, sizeof(v)) ? v : 0;
}

static uint32_t ReadU32(uintptr_t addr) {
    uint32_t v = 0;
    return SafeRead(addr, &v, sizeof(v)) ? v : 0;
}

static void LogAscii(HANDLE h, const char* tag, uintptr_t ptr) {
    char buf[128];
    size_t i = 0;
    for (; i < sizeof(buf) - 1; ++i) {
        char c = 0;
        if (!SafeRead(ptr + i, &c, 1)) break;
        if (!c) break;
        buf[i] = (c >= 0x20 && c <= 0x7E) ? c : '.';
    }
    buf[i] = 0;
    if (i == 0) {
        LogF(h, "  %s: 0x%llX (unreadable)", tag, (unsigned long long)ptr);
        return;
    }
    LogF(h, "  %s: 0x%llX \"%s\"", tag, (unsigned long long)ptr, buf);
}

static void LogModules(HANDLE h) {
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, GetCurrentProcessId());
    if (snap == INVALID_HANDLE_VALUE) {
        Log(h, "  module snapshot failed");
        return;
    }
    MODULEENTRY32 me;
    me.dwSize = sizeof(me);
    if (Module32First(snap, &me)) {
        do {
            LogF(h, "  module: %s (%s)", me.szModule, me.szExePath);
        } while (Module32Next(snap, &me));
    }
    CloseHandle(snap);
}

// Known VAs for build 1053.3.0612.1334, image base 0x140000000.
static const uintptr_t VA_PACKET_REGISTRY_GLOBAL = 0x143481850; // passed as rcx to 0x140863D60
static const uintptr_t VA_FACT_STRING_HOST       = 0x1418D8D20; // holds ptr to "IS_NETWORK_HOST"
static const uintptr_t VA_FACT_STRING_CLIENT     = 0x1418D8D28; // holds 0 during init

static void InspectRuntimeTables(HANDLE h) {
    char val[MAX_PATH];
    DWORD n = GetEnvironmentVariableA("USERPROFILE", val, MAX_PATH);
    LogF(h, "  env USERPROFILE=%s", n ? val : "<unset>");
    n = GetEnvironmentVariableA("APPDATA", val, MAX_PATH);
    LogF(h, "  env APPDATA=%s", n ? val : "<unset>");

    Log(h, "--- packet registry (0x140863D60 layout, 64-byte entries) ---");
    uintptr_t reg = ReadPtr(VA_PACKET_REGISTRY_GLOBAL);
    LogF(h, "  [0x%llX] = 0x%llX", (unsigned long long)VA_PACKET_REGISTRY_GLOBAL,
         (unsigned long long)reg);
    uintptr_t table = reg ? ReadPtr(reg + 0x08) : 0;
    LogF(h, "  [reg+0x08] = 0x%llX", (unsigned long long)table);
    if (table) {
        for (int i = 0; i < 64; ++i) {
            uintptr_t e = table + (uintptr_t)i * 64;
            uint8_t probe[24];
            if (!SafeRead(e, probe, sizeof(probe))) break;
            uintptr_t name = ReadPtr(e);
            uintptr_t handlers = ReadPtr(e + 0x08);
            uint32_t flags = ReadU32(e + 0x10);
            if (!name && !handlers && !flags) continue;
            LogF(h, "  slot[%02d] handler_table=0x%llX flags=0x%X",
                 i, (unsigned long long)handlers, flags);
            LogAscii(h, "          name", name);
        }
    }

    Log(h, "--- condition/fact registration globals ---");
    LogAscii(h, "  [0x1418D8D20]", ReadPtr(VA_FACT_STRING_HOST));
    LogF(h, "  [0x1418D8D28] = 0x%llX", (unsigned long long)ReadPtr(VA_FACT_STRING_CLIENT));
}

// Read-only live memory scan for pointers to known .rdata strings and for the
// runtime save-directory path. Bounded to avoid disturbing the game.
static void ScanLiveState(HANDLE h) {
    static const struct { uintptr_t va; const char* name; } kTargets[] = {
        {0x14127F700, "LOCAL_HERO"},
        {0x14127F710, "LOCAL_HERO_POS"},
        {0x14127F720, "CURRENT_WORLD"},
        {0x14127F758, "IS_NETWORK_HOST"},
        {0x14127F768, "IS_NETWORK_CLIENT"},
        {0x141104F24, "NxSave"},
        {0x14111B560, "manual_%04i"},
    };
    const int nTargets = (int)(sizeof(kTargets) / sizeof(kTargets[0]));
    int hits[16] = {0};
    int pathHits = 0;

    static const uint16_t kPathNeedle[] = { 's','a','n','d','b','o','x','-','p','r','o','f','i','l','e' };
    const size_t needleLen = sizeof(kPathNeedle) / sizeof(kPathNeedle[0]);

    const size_t kChunk = 1u << 20; // 1 MB chunks
    uint8_t* buf = (uint8_t*)VirtualAlloc(NULL, kChunk, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!buf) { Log(h, "  scan buffer allocation failed"); return; }

    uintptr_t addr = 0x10000;
    MEMORY_BASIC_INFORMATION mbi;
    while (VirtualQuery((const void*)addr, &mbi, sizeof(mbi)) == sizeof(mbi)) {
        uintptr_t base = (uintptr_t)mbi.BaseAddress;
        uintptr_t end = base + mbi.RegionSize;
        if (mbi.State == MEM_COMMIT && mbi.Type != MEM_IMAGE &&
            (mbi.Protect & (PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY)) &&
            !(mbi.Protect & PAGE_GUARD)) {
            for (uintptr_t p = base; p < end; p += kChunk) {
                size_t n = (size_t)((end - p) < kChunk ? (end - p) : kChunk);
                n &= ~7ULL;
                if (!n || !SafeRead(p, buf, n)) continue;
                for (size_t i = 0; i + sizeof(uintptr_t) <= n; i += 8) {
                    uintptr_t v;
                    memcpy(&v, buf + i, sizeof(v));
                    for (int t = 0; t < nTargets; ++t) {
                        if (v == kTargets[t].va && hits[t] < 4) {
                            LogF(h, "  PTR_HIT %s at 0x%llX", kTargets[t].name,
                                 (unsigned long long)(p + i));
                            hits[t]++;
                        }
                    }
                }
                const uint16_t* w = (const uint16_t*)buf;
                size_t count = n / 2;
                for (size_t i = 0; i + needleLen < count; ++i) {
                    bool match = true;
                    for (size_t j = 0; j < needleLen; ++j) {
                        if (w[i + j] != kPathNeedle[j]) { match = false; break; }
                    }
                    if (match && pathHits < 8) {
                        LogF(h, "  SAVE_PATH_STR at 0x%llX",
                             (unsigned long long)(p + i * 2));
                        pathHits++;
                        i += needleLen;
                    }
                }
            }
        }
        if (end <= addr) break;
        addr = end;
    }
    VirtualFree(buf, 0, MEM_RELEASE);
    Log(h, "--- live state scan complete ---");
}

static DWORD WINAPI ProbeWorker(LPVOID) {
    // Let the game finish startup and register its runtime tables.
    Sleep(12000);
    HANDLE h = OpenProbeLog();
    char line[512];
    SYSTEMTIME st;
    GetSystemTime(&st);
    snprintf(line, sizeof(line),
             "=== module check %04d-%02d-%02d %02d:%02d:%02dZ pid=%lu ===",
             st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond,
             (unsigned long)GetCurrentProcessId());
    Log(h, line);
    LogModules(h);
    InspectRuntimeTables(h);
    ScanLiveState(h);
    CloseHandle(h);
    return 0;
}

extern "C" __declspec(dllexport) void GotCoopProbe(void) {
    HANDLE h = OpenProbeLog();
    Log(h, "GotCoopProbe export called");
    CloseHandle(h);
}

BOOL APIENTRY DllMain(HMODULE hModule, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hModule);
        HANDLE h = OpenProbeLog();
        char exe[MAX_PATH], self[MAX_PATH];
        GetModuleFileNameA(NULL, exe, MAX_PATH);
        GetModuleFileNameA(hModule, self, MAX_PATH);
        LogF(h, "=== DLL_PROCESS_ATTACH pid=%lu exe=%s dll=%s ===",
             (unsigned long)GetCurrentProcessId(), exe, self);
        CloseHandle(h);
        HANDLE t = CreateThread(NULL, 0, ProbeWorker, NULL, 0, NULL);
        if (t) CloseHandle(t);
    }
    return TRUE;
}
