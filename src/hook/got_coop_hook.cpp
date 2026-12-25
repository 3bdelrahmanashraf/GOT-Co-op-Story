// Stage 01 loader prototype: harmless probe DLL.
// Logs process/module facts only. Does not hook, patch, or alter game behavior.
// Build (project-local toolchain):
//   tools\w64devkit\bin\gcc.exe -shared -O2 -s -o dist\got_coop_hook.dll src\hook\got_coop_hook.cpp

#include <windows.h>
#include <tlhelp32.h>
#include <stdio.h>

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
            char line[MAX_PATH * 2 + 128];
            snprintf(line, sizeof(line), "  module: %s (%s)", me.szModule, me.szExePath);
            Log(h, line);
        } while (Module32Next(snap, &me));
    }
    CloseHandle(snap);
}

static DWORD WINAPI ProbeWorker(LPVOID) {
    // Give the process time to load its normal DLLs so we can record coexistence.
    Sleep(1500);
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
        char line[MAX_PATH * 2 + 128];
        snprintf(line, sizeof(line),
                 "=== DLL_PROCESS_ATTACH pid=%lu exe=%s dll=%s ===",
                 (unsigned long)GetCurrentProcessId(), exe, self);
        Log(h, line);
        CloseHandle(h);
        HANDLE t = CreateThread(NULL, 0, ProbeWorker, NULL, 0, NULL);
        if (t) CloseHandle(t);
    }
    return TRUE;
}
