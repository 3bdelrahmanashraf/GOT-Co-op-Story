// Stage 02 in-game hook skeleton (read-only, build 1053.3.0612.1334).
// Ticks verified global state + hero/root state object trees every 3s for 4 min.
// No hooks/patches/save I/O. Output: %GOT_COOP_LOG_DIR%stage02-hook.log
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

static void DumpObj(const char* label, uintptr_t p, int nq) {
    if (p <= 0x10000) { LogF("  %s=0x%016llX (<invalid)", label, (unsigned long long)p); return; }
    LogF("  %s=0x%016llX", label, (unsigned long long)p);
    for (int i = 0; i < nq; ++i) {
        uint64_t q = ReadQ(p + i * 8);
        LogF("    +%02X: 0x%016llX f32=%.4g", i * 8, (unsigned long long)q, (double)*(float*)&q);
    }
}

static void Tick(void) {
    Log("--- tick ---");
    uint32_t cw, lm, ca, sp;
    SafeRead(RVA(0x141802448), &cw, 4); SafeRead(RVA(0x14180244C), &lm, 4);
    SafeRead(RVA(0x141802450), &ca, 4); SafeRead(RVA(0x141802454), &sp, 4);
    LogF("  CURRENT_WORLD=%u legends_mode=%u COMBAT_ALLOWED=%u DIFFICULTY=%u", cw, lm, ca, sp);
    uint8_t night, host, client;
    SafeRead(RVA(0x1434D9200), &night, 1); SafeRead(RVA(0x1434D9201), &host, 1);
    SafeRead(RVA(0x1434D9203), &client, 1);
    LogF("  IS_NIGHT=%u IS_NETWORK_HOST=%u IS_NETWORK_CLIENT=%u", night, host, client);
    uint64_t hp = ReadQ(RVA(0x141EDC048));
    DumpObj("LOCAL_HERO_POS", hp, 16);
    if (hp > 0x10000) {
        // Try common transform offsets
        int hoffs[] = {0x10, 0x20, 0x30, 0x40, 0x60, 0x80};
        for (int hi = 0; hi < 6; ++hi) { int off = hoffs[hi];
            uint64_t child = ReadQ(hp + off);
            if (child > 0x10000 && child < 0x7FFF00000000ULL) {
                char lbl[64]; snprintf(lbl, sizeof(lbl), "hero child @+%d", off);
                DumpObj(lbl, child, 8);
            }
        }
    }
    uint64_t root = ReadQ(RVA(0x1434D67A0));
    DumpObj("ROOT_STATE", root, 16);
    if (root > 0x10000) {
        int roffs[] = {0x08, 0x10, 0x18, 0x20};
        for (int ri = 0; ri < 4; ++ri) { int off = roffs[ri];
            uint64_t child = ReadQ(root + off);
            if (child > 0x10000 && child < 0x7FFF00000000ULL) {
                char lbl[64]; snprintf(lbl, sizeof(lbl), "root child @+%d", off);
                DumpObj(lbl, child, 8);
            }
        }
    }
    uint64_t peers = ReadQ(RVA(0x143481840));
    DumpObj("NET_PEER_LIST", peers, 8);
    uint64_t script = ReadQ(RVA(0x141CE0090));
    LogF("  SCRIPT_WORLD_STATE=0x%016llX", (unsigned long long)script);
    uint64_t heroTpl = ReadQ(RVA(0x141486F10));
    LogF("  HERO_TEMPLATE_PTR=0x%016llX", (unsigned long long)heroTpl);
}

static DWORD WINAPI Worker(LPVOID) {
    char dir[MAX_PATH];
    if (!GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH)) return 0;
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sstage02-hook.log", dir);
    g_h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                      CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (g_h == INVALID_HANDLE_VALUE) return 0;
    g_base = (uintptr_t)GetModuleHandleA(NULL);
    LogF("=== stage02 hook base=0x%llX ===", (unsigned long long)g_base);
    for (int c = 0; c < 80; ++c) {
        SetFilePointer(g_h, 0, NULL, FILE_BEGIN);
        SetEndOfFile(g_h);
        LogF("=== cycle %d ===", c);
        Tick();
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