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

// Known RVAs for build 1053.3.0612.1334, preferred image base 0x140000000.
static const uintptr_t PREFERRED_BASE            = 0x140000000ULL;
static const uintptr_t VA_PACKET_REGISTRY_GLOBAL = 0x143481850; // passed as rcx to 0x140863D60
static const uintptr_t VA_FACT_STRING_HOST       = 0x1418D8D20; // holds ptr to "IS_NETWORK_HOST" during init
static const uintptr_t VA_FACT_STRING_CLIENT     = 0x1418D8D28;
static const uintptr_t VA_NXSAVE_WRITE_GUARD_MSG = 0x141104F30; // "Trying to write save data..." xref 0x140479661

static uintptr_t g_base = 0;
static uintptr_t RVA(uintptr_t preferred_va) { return g_base + (preferred_va - PREFERRED_BASE); }

static void InspectRuntimeTables(HANDLE h) {
    char val[MAX_PATH];
    DWORD n = GetEnvironmentVariableA("USERPROFILE", val, MAX_PATH);
    LogF(h, "  env USERPROFILE=%s", n ? val : "<unset>");
    n = GetEnvironmentVariableA("APPDATA", val, MAX_PATH);
    LogF(h, "  env APPDATA=%s", n ? val : "<unset>");
    LogF(h, "  base=0x%llX (preferred 0x%llX, aslr_delta=0x%llX)",
         (unsigned long long)g_base, (unsigned long long)PREFERRED_BASE,
         (unsigned long long)(g_base - PREFERRED_BASE));

    Log(h, "--- packet registry (0x140863D60 registration object) ---");
    // Caller passes LEA rcx,[0x143481850] (RVA 0x3481850). 0x140863D60 writes:
    //   [rcx+0x08 + r9w*64 + 0x00] = name, +0x08 = handler table, +0x10 = flags
    // In single-player this object is non-null but the dispatch table may be inactive.
    uintptr_t regObj = RVA(VA_PACKET_REGISTRY_GLOBAL);
    uintptr_t reg0 = ReadPtr(regObj);
    uintptr_t reg8 = ReadPtr(regObj + 0x08);
    LogF(h, "  reg_obj 0x%llX: [+0x00]=0x%llX [+0x08]=0x%llX",
         (unsigned long long)regObj, (unsigned long long)reg0, (unsigned long long)reg8);
    // Heuristic: only dump slots if table pointer looks like a mapped heap/image address.
    if (reg8 > 0x10000) {
        for (int i = 0; i < 96; ++i) {
            uintptr_t e = reg8 + (uintptr_t)i * 64;
            uint8_t probe[24];
            if (!SafeRead(e, probe, sizeof(probe))) break;
            uintptr_t name = ReadPtr(e);
            uintptr_t handlers = ReadPtr(e + 0x08);
            uint32_t flags = ReadU32(e + 0x10);
            if (!name && !handlers && !flags) continue;
            if (name >= g_base && name < g_base + 0x40000000) {
                LogF(h, "  slot[%02d] handler_table=0x%llX flags=0x%X",
                     i, (unsigned long long)handlers, flags);
                LogAscii(h, "          name", name);
            }
        }
    }

    Log(h, "--- condition/fact registration globals ---");
    uintptr_t hostSlot = RVA(VA_FACT_STRING_HOST);
    uintptr_t clientSlot = RVA(VA_FACT_STRING_CLIENT);
    LogAscii(h, "  HOST_SLOT", ReadPtr(hostSlot));
    LogF(h, "  CLIENT_SLOT 0x%llX = 0x%llX", (unsigned long long)clientSlot,
         (unsigned long long)ReadPtr(clientSlot));

    Log(h, "--- NxSave write-guard string check ---");
    LogAscii(h, "  NXSAVE_MSG", RVA(VA_NXSAVE_WRITE_GUARD_MSG));
}

// Read-only live memory scan for pointers to known .rdata strings and for the
// runtime save-directory path. Bounded to avoid disturbing the game.
static void ScanLiveState(HANDLE h) {
    struct { uintptr_t va; const char* name; } kTargets[] = {
        {RVA(0x14127F700), "LOCAL_HERO"},
        {RVA(0x14127F710), "LOCAL_HERO_POS"},
        {RVA(0x14127F720), "CURRENT_WORLD"},
        {RVA(0x14127F758), "IS_NETWORK_HOST"},
        {RVA(0x14127F768), "IS_NETWORK_CLIENT"},
        {RVA(0x141104F24), "NxSave"},
        {RVA(0x14111B560), "manual_%04i"},
    };
    const int nTargets = (int)(sizeof(kTargets) / sizeof(kTargets[0]));
    int hits[16] = {0};
    int pathHits = 0;

    static const uint16_t kPathNeedle[] = { 's','a','n','d','b','o','x','-','p','r','o','f','i','l','e' };
    const size_t needleLen = sizeof(kPathNeedle) / sizeof(kPathNeedle[0]);

    const size_t kChunk = 1u << 20; // 1 MB chunks
    uint8_t* buf = (uint8_t*)VirtualAlloc(NULL, kChunk, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!buf) { Log(h, "  scan buffer allocation failed"); return; }

    ULONG_PTR stackLow = 0, stackHigh = 0;
    GetCurrentThreadStackLimits(&stackLow, &stackHigh);
    uintptr_t selfLow = (uintptr_t)buf;
    uintptr_t selfHigh = selfLow + kChunk;

    uintptr_t addr = 0x10000;
    MEMORY_BASIC_INFORMATION mbi;
    while (VirtualQuery((const void*)addr, &mbi, sizeof(mbi)) == sizeof(mbi)) {
        uintptr_t base = (uintptr_t)mbi.BaseAddress;
        uintptr_t end = base + mbi.RegionSize;
        if (end > (uintptr_t)stackLow && base < (uintptr_t)stackHigh) { addr = end; continue; }
        if (end > selfLow && base < selfHigh) { addr = end; continue; }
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
    char scanFlag[8] = {0};
    DWORD scan = GetEnvironmentVariableA("GOT_COOP_SCAN", scanFlag, sizeof(scanFlag));
    if (scan > 0 && scanFlag[0] == '1') {
        Log(h, "--- GOT_COOP_SCAN=1: scanning live heap (read-only) ---");
        ScanLiveState(h);
    } else {
        Log(h, "--- heap scan skipped (set GOT_COOP_SCAN=1 to enable) ---");
    }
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
        g_base = (uintptr_t)GetModuleHandleA(NULL);
        HANDLE h = OpenProbeLog();
        char exe[MAX_PATH], self[MAX_PATH];
        GetModuleFileNameA(NULL, exe, MAX_PATH);
        GetModuleFileNameA(hModule, self, MAX_PATH);
        LogF(h, "=== DLL_PROCESS_ATTACH pid=%lu exe=%s dll=%s base=0x%llX ===",
             (unsigned long)GetCurrentProcessId(), exe, self,
             (unsigned long long)g_base);
        CloseHandle(h);
        HANDLE t = CreateThread(NULL, 0, ProbeWorker, NULL, 0, NULL);
        if (t) CloseHandle(t);
    }
    return TRUE;
}
