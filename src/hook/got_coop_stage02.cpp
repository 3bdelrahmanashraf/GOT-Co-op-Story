// Stage 02 in-game monitor (read-only, build 1053.3.0612.1334).
// Ticks globals, peer list, packet registry, root state each 3s for 4 min.
// No hooks/patches/save I/O. Output: %GOT_COOP_LOG_DIR%stage02-monitor.log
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

static void Tick(void) {
    Log("--- tick ---");
    uint32_t cw, lm, ca, sp;
    SafeRead(RVA(0x141802448), &cw, 4); SafeRead(RVA(0x14180244C), &lm, 4);
    SafeRead(RVA(0x141802450), &ca, 4); SafeRead(RVA(0x141802454), &sp, 4);
    LogF("  CURRENT_WORLD=%u legends=%u combat=%u diff=%u", cw, lm, ca, sp);
    uint8_t night, host, client;
    SafeRead(RVA(0x1434D9200), &night, 1); SafeRead(RVA(0x1434D9201), &host, 1);
    SafeRead(RVA(0x1434D9203), &client, 1);
    LogF("  IS_NIGHT=%u IS_HOST=%u IS_CLIENT=%u", night, host, client);
    uint64_t hp = ReadQ(RVA(0x141EDC048));
    LogF("  LOCAL_HERO_POS=0x%016llX", (unsigned long long)hp);

    // Peer list
    uint64_t peers = ReadQ(RVA(0x143481840));
    LogF("  NET_PEER_LIST=0x%016llX", (unsigned long long)peers);
    if (peers > 0x10000) {
        for (int i = 0; i < 4; ++i)
            LogF("    peer+%d: 0x%016llX", i, (unsigned long long)ReadQ(peers + i * 8));
    }

    // Packet registry (first 8 slots, each 0x40 stride? log first 4 qwords of base)
    uint64_t reg = ReadQ(RVA(0x143481850));
    LogF("  PKT_REG_BASE=0x%016llX", (unsigned long long)reg);
    if (reg > 0x10000) {
        for (int i = 0; i < 4; ++i)
            LogF("    reg+%d: 0x%016llX", i, (unsigned long long)ReadQ(reg + i * 8));
    }

    // ROOT_STATE
    uint64_t root = ReadQ(RVA(0x1434D67A0));
    LogF("  ROOT_STATE=0x%016llX", (unsigned long long)root);
    if (root > 0x10000) {
        for (int i = 0; i < 6; ++i)
            LogF("    root+%02X: 0x%016llX", i * 8, (unsigned long long)ReadQ(root + i * 8));
    }
}

static DWORD WINAPI Worker(LPVOID) {
    char dir[MAX_PATH];
    if (!GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH)) return 0;
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sstage02-monitor.log", dir);
    g_h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                      CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (g_h == INVALID_HANDLE_VALUE) return 0;
    g_base = (uintptr_t)GetModuleHandleA(NULL);
    LogF("=== stage02 monitor base=0x%llX ===", (unsigned long long)g_base);
    Sleep(20000);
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