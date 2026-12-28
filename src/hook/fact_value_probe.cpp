// Read-only repeating live-snapshot probe (sandbox only, build 1053.3.0612.1334).
// Dumps the 183 fact descriptors and verified global state variables every 3s for
// 4 minutes so a running game can be inspected at any point (title, in-world, etc.).
// No hooks, no patches, no save I/O. All memory reads use ReadProcessMemory on self
// (PAGE_GUARD safe). Output: %GOT_COOP_LOG_DIR%fact-value-probe.log (latest snapshot).
#include <windows.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>

static const uintptr_t PREFERRED_BASE = 0x140000000ULL;
static uintptr_t g_base = 0;
static HANDLE g_h = INVALID_HANDLE_VALUE;

static void Log(const char* s) { DWORD w; if (g_h != INVALID_HANDLE_VALUE) WriteFile(g_h, s, (DWORD)strlen(s), &w, NULL); }
static void LogF(const char* f, ...) { char b[1200]; va_list a; va_start(a, f); vsnprintf(b, sizeof(b), f, a); va_end(a); Log(b); Log("\r\n"); }
static int SafeRead(uintptr_t addr, void* out, size_t n) { SIZE_T got = 0; return ReadProcessMemory(GetCurrentProcess(), (const void*)addr, out, n, &got) && got == n; }
static uint64_t ReadQ(uintptr_t addr) { uint64_t v = 0; return SafeRead(addr, &v, 8) ? v : 0; }
static uintptr_t RVA(uintptr_t va) { return g_base + (va - PREFERRED_BASE); }

static void Describe(uintptr_t q) {
    if (!q || q < 0x10000) return;
    char c[96]; size_t i = 0;
    for (; i < sizeof(c) - 1; ++i) {
        char ch = 0; if (!SafeRead(q + i, &ch, 1)) break; if (!ch) break;
        c[i] = (ch >= 0x20 && (unsigned char)ch < 0x7f) ? ch : '?'; c[i + 1] = 0;
    }
    if (i >= 3) {
        size_t printable = 0;
        for (size_t k = 0; k < i; ++k) if (c[k] != '?') printable++;
        if (printable * 2 >= i) LogF("      -> str \"%s\"", c);
    }
}

static void DumpDescriptorTable(void) {
    Log("--- all 183 live descriptors ---");
    for (int i = 0; i < 183; ++i) {
        uintptr_t d = RVA(0x1418D89F0ULL + (uintptr_t)i * 0x88);
        uint64_t q0 = ReadQ(d), q10 = ReadQ(d + 0x10), q20 = ReadQ(d + 0x20);
        uint64_t q28 = ReadQ(d + 0x28), q58 = ReadQ(d + 0x58);
        if (!q0) continue;
        char nm[96] = {0};
        if (q0 >= g_base && q0 < g_base + 0x40000000) {
            size_t k = 0;
            for (; k + 1 < sizeof(nm); ++k) {
                char ch = 0; if (!SafeRead((uintptr_t)q0 + k, &ch, 1) || !ch) break;
                nm[k] = (ch >= 0x20 && (unsigned char)ch < 0x7f) ? ch : '?';
            }
            nm[k] = 0;
        }
        LogF("[%03d] 0x%llX \"%s\" hash=0x%016llX type=0x%llX policy=0x%llX getter=0x%llX (preferred=0x%llX)",
             i, (unsigned long long)d, nm, (unsigned long long)q10,
             (unsigned long long)q20, (unsigned long long)q28, (unsigned long long)q58,
             (unsigned long long)(q58 ? PREFERRED_BASE + (q58 - g_base) : 0));
    }
}

static void DumpGlobals(void) {
    Log("--- live global state ---");
    struct { uintptr_t va; const char* name; int bytes; } kGlobals[] = {
        {0x141802448, "CURRENT_WORLD", 4},
        {0x14180244C, "legends_mode", 4},
        {0x141802450, "COMBAT_ALLOWED", 4},
        {0x141802454, "SINGLE_PLAYER_DIFFICULTY", 4},
        {0x141EDC048, "LOCAL_HERO_POS", 8},
        {0x1434D9200, "IS_NIGHT", 1},
        {0x1434D9201, "IS_NETWORK_HOST", 1},
        {0x1434D9202, "JAPANESE_LIPSYNC", 1},
        {0x1434D9203, "IS_NETWORK_CLIENT", 1},
        {0x1434D9204, "LEGENDS_AVAILABILITY_STATE", 1},
        {0x1434D9205, "LEGENDS_ARENA_LOCAL", 1},
        {0x1434D92C0, "LOCAL_HERO_default128", 16},
        {0x1434D67A0, "ROOT_STATE", 8},
        {0x143481840, "NET_PEER_LIST", 8},
        {0x141CE0090, "SCRIPT_WORLD_STATE", 8},
        {0x141486F10, "HERO_TEMPLATE_PTR", 8},
    };
    for (size_t i = 0; i < sizeof(kGlobals) / sizeof(kGlobals[0]); ++i) {
        uintptr_t a = RVA(kGlobals[i].va);
        uint8_t raw[16] = {0};
        if (!SafeRead(a, raw, kGlobals[i].bytes)) {
            LogF("  %-26s (0x%llX) = <unreadable>", kGlobals[i].name, (unsigned long long)a);
            continue;
        }
        if (kGlobals[i].bytes == 1) {
            LogF("  %-26s (0x%llX) = u8 %u", kGlobals[i].name, (unsigned long long)a, raw[0]);
        } else if (kGlobals[i].bytes == 4) {
            uint32_t v; memcpy(&v, raw, 4);
            LogF("  %-26s (0x%llX) = u32 %u (0x%X)", kGlobals[i].name,
                 (unsigned long long)a, v, v);
        } else if (kGlobals[i].bytes == 16) {
            LogF("  %-26s (0x%llX) = %016llX %016llX", kGlobals[i].name,
                 (unsigned long long)a,
                 (unsigned long long)(ReadQ(a)), (unsigned long long)(ReadQ(a + 8)));
        } else {
            uint64_t v = 0; memcpy(&v, raw, 8);
            LogF("  %-26s (0x%llX) = 0x%016llX", kGlobals[i].name,
                 (unsigned long long)a, (unsigned long long)v);
            if (v > 0x10000) Describe((uintptr_t)v);
        }
    }
    // First qwords of LOCAL_HERO_POS / ROOT_STATE objects.
    uintptr_t hp = ReadQ(RVA(0x141EDC048));
    if (hp > 0x10000) {
        LogF("--- LOCAL_HERO_POS object 0x%llX ---", (unsigned long long)hp);
        for (int i = 0; i < 8; ++i) {
            uint64_t q = ReadQ(hp + i * 8);
            LogF("  +%03X: 0x%016llX f32=%.6g", i * 8,
                 (unsigned long long)q, (double)*(float*)&q);
        }
    }
    uintptr_t root = ReadQ(RVA(0x1434D67A0));
    if (root > 0x10000) {
        LogF("--- ROOT_STATE object 0x%llX ---", (unsigned long long)root);
        for (int i = 0; i < 8; ++i) LogF("  +%03X: 0x%016llX", i * 8,
            (unsigned long long)ReadQ(root + i * 8));
    }
}

static DWORD WINAPI Worker(LPVOID) {
    char dir[MAX_PATH];
    if (!GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH)) return 0;
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sfact-value-probe.log", dir);
    g_h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                      CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (g_h == INVALID_HANDLE_VALUE) return 0;
    g_base = (uintptr_t)GetModuleHandleA(NULL);

    for (int cycle = 0; cycle < 80; ++cycle) {
        SetFilePointer(g_h, 0, NULL, FILE_BEGIN);
        SetEndOfFile(g_h);
        LogF("=== fact value probe live snapshot cycle=%d base=0x%llX ===",
             cycle, (unsigned long long)g_base);
        DumpGlobals();
        if (cycle == 0 || cycle == 30) DumpDescriptorTable();
        Sleep(3000);
    }
    CloseHandle(g_h); g_h = INVALID_HANDLE_VALUE;
    return 0;
}

BOOL APIENTRY DllMain(HMODULE m, DWORD r, LPVOID) {
    if (r == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(m);
        CreateThread(NULL, 0, Worker, NULL, 0, NULL);
    }
    return TRUE;
}
