// Read-only runtime probe for the live fact table (sandbox only, build 1053.3.0612.1334).
// Locates the 0x10-stride heap array of fact-name pointers found by got_coop_hook.cpp,
// then dumps surrounding slots and the static descriptor array. No hooks, no patches,
// no save I/O. All memory reads use ReadProcessMemory on self (PAGE_GUARD safe).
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

static const char* NameOf(uintptr_t q) {
    static const struct { uintptr_t va; const char* name; } kNames[] = {
        {RVA(0x14127F700), "LOCAL_HERO"},
        {RVA(0x14127F710), "LOCAL_HERO_POS"},
        {RVA(0x14127F720), "CURRENT_WORLD"},
        {RVA(0x14127F730), "TIME_OF_DAY"},
        {RVA(0x14127F73C), "IS_DAY"},
        {RVA(0x14127F748), "IS_NIGHT"},
        {RVA(0x14127F758), "IS_NETWORK_HOST"},
        {RVA(0x14127F768), "IS_NETWORK_CLIENT"},
        {RVA(0x141104F24), "NxSave"},
        {RVA(0x14111B560), "manual_%04i"},
    };
    (void)q;
    (void)kNames;
    return NULL;
}

static void Describe(uintptr_t q) {
    if (!q || q < 0x10000) return;
    char c[96]; size_t i = 0;
    for (; i < sizeof(c) - 1; ++i) {
        char ch = 0; if (!SafeRead(q + i, &ch, 1)) break; if (!ch) break;
        c[i] = (ch >= 0x20 && (unsigned char)ch < 0x7f) ? ch : '?'; c[i + 1] = 0;
    }
    if (i >= 3) {
        // reject mostly-garbage strings
        size_t printable = 0;
        for (size_t k = 0; k < i; ++k) if (c[k] != '?') printable++;
        if (printable * 2 >= i) LogF("      -> str \"%s\"", c);
    }
}

static void DumpSlots(uintptr_t addr, size_t count) {
    const uintptr_t known[] = {
        RVA(0x14127F700), RVA(0x14127F710), RVA(0x14127F720), RVA(0x14127F730),
        RVA(0x14127F73C), RVA(0x14127F748), RVA(0x14127F758), RVA(0x14127F768),
        RVA(0x141104F24), RVA(0x14111B560),
    };
    const char* knownNames[] = {
        "LOCAL_HERO", "LOCAL_HERO_POS", "CURRENT_WORLD", "TIME_OF_DAY",
        "IS_DAY", "IS_NIGHT", "IS_NETWORK_HOST", "IS_NETWORK_CLIENT",
        "NxSave", "manual_%04i",
    };
    for (size_t i = 0; i < count; ++i) {
        uintptr_t a = addr + i * 0x10;
        uint64_t k = ReadQ(a), v = ReadQ(a + 8);
        const char* hit = NULL;
        for (size_t t = 0; t < sizeof(known) / sizeof(known[0]); ++t)
            if ((uintptr_t)k == known[t]) hit = knownNames[t];
        LogF("  [%03llX] 0x%016llX  0x%016llX  f32=%.4g%s",
             (unsigned long long)(i * 0x10), (unsigned long long)k, (unsigned long long)v,
             (double)*(float*)&v, hit ? hit : "");
        if (!hit) Describe((uintptr_t)k);
        Describe((uintptr_t)v);
    }
}

static DWORD WINAPI Worker(LPVOID) {
    Sleep(2000);
    char dir[MAX_PATH];
    if (!GetEnvironmentVariableA("GOT_COOP_LOG_DIR", dir, MAX_PATH)) return 0;
    char path[MAX_PATH + 64];
    snprintf(path, sizeof(path), "%sfact-value-probe.log", dir);
    g_h = CreateFileA(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL,
                      CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (g_h == INVALID_HANDLE_VALUE) return 0;
    g_base = (uintptr_t)GetModuleHandleA(NULL);
    LogF("=== fact value probe v2 base=0x%llX ===", (unsigned long long)g_base);

    // 0. Dump all 183 live fact descriptors (+0x00 name, +0x10 hash, +0x58 getter).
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

    // 1. Direct check of the previously observed deterministic heap address.
    Log("--- direct check 0x640AAFF680 ---");
    uint8_t probe[8];
    if (SafeRead(0x640AAFF680ULL, probe, 8)) {
        Log("  0x640AAFF680 is readable");
        DumpSlots(0x640AAFF640ULL, 0x40);
    } else Log("  0x640AAFF680 not readable");

    // 2. Heap scan for partial 0x10-stride name arrays (>= 2 hits in 5 windows).
    const uintptr_t names[] = {
        RVA(0x14127F700), RVA(0x14127F710), RVA(0x14127F720), RVA(0x14127F730),
        RVA(0x14127F73C), RVA(0x14127F748), RVA(0x14127F758), RVA(0x14127F768),
        RVA(0x141104F24), RVA(0x14111B560),
    };
    const char* nameStrs[] = {
        "LOCAL_HERO", "LOCAL_HERO_POS", "CURRENT_WORLD", "TIME_OF_DAY",
        "IS_DAY", "IS_NIGHT", "IS_NETWORK_HOST", "IS_NETWORK_CLIENT",
        "NxSave", "manual_%04i",
    };
    const int n = (int)(sizeof(names) / sizeof(names[0]));
    char fullScan[8] = {0};
    if (!GetEnvironmentVariableA("GOT_COOP_FULL_SCAN", fullScan, sizeof(fullScan)) || fullScan[0] != '1') {
        Log("--- heap scan skipped (set GOT_COOP_FULL_SCAN=1) ---");
        CloseHandle(g_h); g_h = INVALID_HANDLE_VALUE;
        return 0;
    }
    Log("--- heap scan for 0x10-stride name arrays ---");
    const size_t kChunk = 1u << 20;
    uint8_t* buf = (uint8_t*)VirtualAlloc(NULL, kChunk, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    int reports = 0;
    if (buf) {
        ULONG_PTR slo = 0, shi = 0; GetCurrentThreadStackLimits(&slo, &shi);
        uintptr_t ptr = 0x10000;
        MEMORY_BASIC_INFORMATION mbi;
        while (VirtualQuery((const void*)ptr, &mbi, sizeof(mbi)) == sizeof(mbi)) {
            uintptr_t base = (uintptr_t)mbi.BaseAddress, end = base + mbi.RegionSize;
            if (end > (uintptr_t)slo && base < (uintptr_t)shi) { ptr = end; continue; }
            if (end > (uintptr_t)buf && base < (uintptr_t)(buf + kChunk)) { ptr = end; continue; }
            if (mbi.State == MEM_COMMIT && mbi.Type != MEM_IMAGE &&
                !(mbi.Protect & PAGE_GUARD) && !(mbi.Protect & PAGE_NOACCESS)) {
                for (uintptr_t a = base; a + 8 <= end;) {
                    size_t take = kChunk; if (end - a < take) take = end - a; take &= ~(size_t)7;
                    if (take < 8) { a = end; break; }
                    if (!SafeRead(a, buf, take)) { a += take; continue; }
                    for (size_t j = 0; j + 8 <= take; ++j) {
                        uint64_t q; memcpy(&q, buf + j, 8);
                        int ti = -1;
                        for (int t = 0; t < n; ++t) if ((uintptr_t)q == names[t]) { ti = t; break; }
                        if (ti < 0) continue;
                        // Count how many of the next/previous 0x10 slots are also known names.
                        int score = 1;
                        char desc[256] = {0};
                        snprintf(desc, sizeof(desc), "[%d]=%s", ti, nameStrs[ti]);
                        for (int step = -4; step <= 4; ++step) {
                            if (step == 0) continue;
                            long long off = (long long)j + (long long)step * 0x10;
                            if (off < 0 || (size_t)off + 8 > take) continue;
                            uint64_t q2; memcpy(&q2, buf + (size_t)off, 8);
                            for (int t = 0; t < n; ++t) {
                                if ((uintptr_t)q2 == names[t]) {
                                    score++;
                                    char tmp[64]; snprintf(tmp, sizeof(tmp), " [%d]=%s", t, nameStrs[t]);
                                    strncat(desc, tmp, sizeof(desc) - strlen(desc) - 1);
                                    break;
                                }
                            }
                        }
                        if (score >= 2 && reports < 40) {
                            reports++;
                            LogF("HIT 0x%llX score=%d%s", (unsigned long long)(a + j), score, desc);
                        }
                    }
                    a += take;
                }
            }
            if (end <= ptr) break;
            ptr = end;
        }
        VirtualFree(buf, 0, MEM_RELEASE);
    }
    LogF("--- scan complete reports=%d ---", reports);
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
