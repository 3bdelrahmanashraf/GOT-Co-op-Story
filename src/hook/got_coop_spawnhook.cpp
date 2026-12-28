// RemoteSpawnRequest handler hook (trampoline, build 1053.3.0612.1334).
// Patches 0x1406F96D0 (handler) with a 5-byte E9 jump to a nearby trampoline
// that atomically increments a counter, runs the saved 11-byte prologue, and
// jumps back to handler+11. A monitor thread logs the counter + peer list.
// Output: %GOT_COOP_LOG_DIR%spawn-hook.log
#include <windows.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>

static const uintptr_t PREFERRED_BASE = 0x140000000ULL;
static const uintptr_t HANDLER_PREFERRED = 0x1406F96D0ULL;
static uintptr_t g_base = 0;
static HANDLE g_h = INVALID_HANDLE_VALUE;
static volatile LONG g_call_count = 0;
static volatile uint64_t g_last_rcx = 0;
static volatile uint64_t g_last_rdx = 0;
static void* g_trampoline = NULL;
static unsigned char g_original[11];

static void Log(const char* s) { DWORD w; if (g_h != INVALID_HANDLE_VALUE) WriteFile(g_h, s, (DWORD)strlen(s), &w, NULL); }
static void LogF(const char* f, ...) { char b[1200]; va_list a; va_start(a, f); vsnprintf(b, sizeof(b), f, a); va_end(a); Log(b); Log("\r\n"); }
static int SafeRead(uintptr_t addr, void* out, size_t n) { SIZE_T got = 0; return ReadProcessMemory(GetCurrentProcess(), (const void*)addr, out, n, &got) && got == n; }
static uint64_t ReadQ(uintptr_t addr) { uint64_t v = 0; return SafeRead(addr, &v, 8) ? v : 0; }
static uintptr_t RVA(uintptr_t va) { return g_base + (va - PREFERRED_BASE); }

static void* AllocNear(uintptr_t target, size_t size) {
    // Try addresses within +/- 2GB of target
    for (uintptr_t base = (target & ~0xFFFFULL); ; ) {
        // search downward then upward
        for (int i = 0; i < 256; ++i) {
            uintptr_t tryAddr = base - (uintptr_t)i * 0x10000;
            if (tryAddr < 0x100000000ULL) break;
            void* p = VirtualAlloc((void*)tryAddr, size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
            if (p) return p;
        }
        for (int i = 1; i < 256; ++i) {
            uintptr_t tryAddr = base + (uintptr_t)i * 0x10000;
            void* p = VirtualAlloc((void*)tryAddr, size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
            if (p) return p;
        }
        break;
    }
    return NULL;
}

static DWORD WINAPI Worker(LPVOID) {
    char dir[MAX_PATH];
    if (!GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH)) return 0;
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sspawn-hook.log", dir);
    g_h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                      CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (g_h == INVALID_HANDLE_VALUE) return 0;
    g_base = (uintptr_t)GetModuleHandleA(NULL);
    LogF("=== spawn hook base=0x%llX ===", (unsigned long long)g_base);

    uintptr_t target = RVA(HANDLER_PREFERRED);
    LogF("handler target = 0x%llX", (unsigned long long)target);

    // Save original 11 bytes
    if (!SafeRead(target, g_original, 11)) {
        LogF("ERROR: cannot read handler prologue");
        CloseHandle(g_h); g_h = INVALID_HANDLE_VALUE; return 0;
    }
    LogF("original prologue: %02X %02X %02X %02X %02X %02X %02X %02X %02X %02X %02X",
         g_original[0],g_original[1],g_original[2],g_original[3],g_original[4],
         g_original[5],g_original[6],g_original[7],g_original[8],g_original[9],g_original[10]);

    // Allocate trampoline near target
    g_trampoline = AllocNear(target, 64);
    if (!g_trampoline) {
        LogF("ERROR: cannot allocate trampoline");
        CloseHandle(g_h); g_h = INVALID_HANDLE_VALUE; return 0;
    }
    LogF("trampoline = 0x%llX", (unsigned long long)g_trampoline);

    // Build trampoline:
    // 48 B8 <rcx_buf>        mov rax, rcx_buf
    // 48 89 08               mov [rax], rcx
    // 48 B8 <rdx_buf>        mov rax, rdx_buf
    // 48 89 10               mov [rax], rdx
    // 48 B8 <counter_addr>   mov rax, counter_addr
    // F0 FF 00               lock inc dword ptr [rax]
    // <11 bytes original prologue>
    // 48 B8 <target+11>      mov rax, target+11
    // FF E0                  jmp rax
    unsigned char* t = (unsigned char*)g_trampoline;
    int i = 0;
    // save rcx
    t[i++] = 0x48; t[i++] = 0xB8;
    uintptr_t rcx_buf = (uintptr_t)&g_last_rcx;
    memcpy(t + i, &rcx_buf, 8); i += 8;
    t[i++] = 0x48; t[i++] = 0x89; t[i++] = 0x08;
    // save rdx
    t[i++] = 0x48; t[i++] = 0xB8;
    uintptr_t rdx_buf = (uintptr_t)&g_last_rdx;
    memcpy(t + i, &rdx_buf, 8); i += 8;
    t[i++] = 0x48; t[i++] = 0x89; t[i++] = 0x10;
    // increment counter
    t[i++] = 0x48; t[i++] = 0xB8;
    uintptr_t counter_addr = (uintptr_t)&g_call_count;
    memcpy(t + i, &counter_addr, 8); i += 8;
    t[i++] = 0xF0; t[i++] = 0xFF; t[i++] = 0x00;
    // execute saved prologue
    memcpy(t + i, g_original, 11); i += 11;
    // jump to target+11
    t[i++] = 0x48; t[i++] = 0xB8;
    uintptr_t ret_addr = target + 11;
    memcpy(t + i, &ret_addr, 8); i += 8;
    t[i++] = 0xFF; t[i++] = 0xE0;

    // Flush instruction cache
    FlushInstructionCache(GetCurrentProcess(), g_trampoline, i);

    // Patch target: E9 <rel32> + 6 NOPs
    DWORD oldProt;
    VirtualProtect((void*)target, 11, PAGE_EXECUTE_READWRITE, &oldProt);
    int32_t rel = (int32_t)((uintptr_t)g_trampoline - (target + 5));
    unsigned char patch[11];
    patch[0] = 0xE9;
    memcpy(patch + 1, &rel, 4);
    for (int j = 5; j < 11; ++j) patch[j] = 0x90;
    memcpy((void*)target, patch, 11);
    VirtualProtect((void*)target, 11, oldProt, &oldProt);
    FlushInstructionCache(GetCurrentProcess(), (void*)target, 11);

    LogF("patched handler at 0x%llX with jump to trampoline", (unsigned long long)target);

    Sleep(20000);
    for (int c = 0; c < 80; ++c) {
        SetFilePointer(g_h, 0, NULL, FILE_BEGIN);
        SetEndOfFile(g_h);
        LogF("=== cycle %d calls=%ld ===", c, g_call_count);
        if (g_call_count > 0) {
            LogF("  last_rcx=0x%016llX last_rdx=0x%016llX", (unsigned long long)g_last_rcx, (unsigned long long)g_last_rdx);
        }
        // peer list
        uint64_t peers = ReadQ(RVA(0x143481840));
        LogF("  NET_PEER_LIST=0x%016llX", (unsigned long long)peers);
        if (peers > 0x10000) {
            for (int i = 0; i < 3; ++i)
                LogF("    peer+%d: 0x%016llX", i, (unsigned long long)ReadQ(peers + i * 8));
        }
        Sleep(3000);
    }

    // Restore
    VirtualProtect((void*)target, 11, PAGE_EXECUTE_READWRITE, &oldProt);
    memcpy((void*)target, g_original, 11);
    VirtualProtect((void*)target, 11, oldProt, &oldProt);
    FlushInstructionCache(GetCurrentProcess(), (void*)target, 11);
    LogF("restored handler. total calls=%ld", g_call_count);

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