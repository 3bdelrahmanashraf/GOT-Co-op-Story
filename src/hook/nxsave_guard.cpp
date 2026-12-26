// NxSave host-save authority guard (build 1053.3.0612.1334).
// GOT_COOP_ROLE=guest : block WRITE/REMOVE/BACKUP (return 0 = success, no disk write),
//                       allow READ/INFO/FIND to pass through.
// GOT_COOP_ROLE=host  : pass through everything (log only).
// All NxSave vtable entries take 6 MS-x64-ABI args (4 regs + 2 stack); all 6 are forwarded.
#include <windows.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>

static const uintptr_t PREFERRED_BASE   = 0x140000000ULL;
static const uintptr_t VA_NXSAVE_VTABLE = 0x141105A00ULL;
static uintptr_t g_base = 0;
static bool g_guest = false;
static uintptr_t g_blocked = 0;
static uintptr_t g_allowed = 0;

static CRITICAL_SECTION g_logLock;
static volatile LONG g_logLockInit = 0;
static void EnsureLogLock(){ if(InterlockedCompareExchange(&g_logLockInit,1,0)==0) InitializeCriticalSection(&g_logLock); }

static HANDLE OpenLog(void){
    char dir[MAX_PATH]; DWORD len=GetEnvironmentVariableA("GOT_COOP_LOG_DIR",dir,MAX_PATH);
    if(len==0||len>=MAX_PATH){ len=GetTempPathA(MAX_PATH,dir); if(len==0||len>=MAX_PATH) return INVALID_HANDLE_VALUE; }
    char path[MAX_PATH+64]; snprintf(path,sizeof(path),"%sgot-nxsave-guard.log",dir);
    return CreateFileA(path, FILE_APPEND_DATA, FILE_SHARE_READ|FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
}
static void Log(const char* s){
    EnsureLogLock(); EnterCriticalSection(&g_logLock);
    HANDLE h=OpenLog(); if(h!=INVALID_HANDLE_VALUE){ DWORD w; WriteFile(h,s,(DWORD)strlen(s),&w,NULL); WriteFile(h,"\r\n",2,&w,NULL); CloseHandle(h); }
    LeaveCriticalSection(&g_logLock);
}
static void LogF(const char* f,...){ char b[1024]; va_list a; va_start(a,f); vsnprintf(b,sizeof(b),f,a); va_end(a); Log(b); }

static int SafeRead(uintptr_t addr, void* out, size_t n){ SIZE_T got=0; return ReadProcessMemory(GetCurrentProcess(),(const void*)addr,out,n,&got)&&got==n; }

static void ReadCString(uintptr_t p, char* out, size_t outsz){
    out[0]=0; if(!p||outsz<2) return;
    size_t i=0; for(;i<outsz-1;i++){ char c=0; if(!SafeRead(p+i,&c,1)) break; if(c==0) break; out[i]=(c>=0x20&&(unsigned char)c<0x7f)?c:'?'; out[i+1]=0; }
}

typedef int64_t (__fastcall *Fn6)(void*,void*,void*,void*,void*,void*);
static Fn6 orig_write=0, orig_read=0, orig_remove=0, orig_info=0, orig_find=0, orig_backup=0;

static int64_t Dispatch(Fn6 orig, const char* op, bool blocking,
                        void* a1, void* a2, void* a3, void* a4, void* a5, void* a6){
    char name[256]; ReadCString((uintptr_t)a2, name, sizeof(name));
    if(blocking && g_guest){
        // Return 0 (NxSave success) without touching the save filesystem.
        unsigned long long n = (unsigned long long)(ULONG)InterlockedIncrement(&g_blocked);
        LogF("[GUEST][BLOCK] %-6s name=\"%s\" size=%llu (total blocked=%llu)",
             op, name, (unsigned long long)(uintptr_t)a4, n);
        return 0;
    }
    InterlockedIncrement(&g_allowed);
    LogF("[%s] %-6s name=\"%s\" size=%llu", g_guest?"GUEST":"HOST ", op, name,
         (unsigned long long)(uintptr_t)a4);
    int64_t r = orig ? orig(a1,a2,a3,a4,a5,a6) : 1;
    LogF("[%s] %-6s -> %lld", g_guest?"GUEST":"HOST ", op, (long long)r);
    return r;
}

#define HOOK(FN, ORIG, NAME, BLOCK) \
static int64_t __fastcall FN(void* a1, void* a2, void* a3, void* a4, void* a5, void* a6){ \
    return Dispatch(ORIG, NAME, BLOCK, a1, a2, a3, a4, a5, a6); \
}
HOOK(HWrite, orig_write, "WRITE", true)
HOOK(HRead, orig_read, "READ", false)
HOOK(HRemove, orig_remove, "REMOVE", true)
HOOK(HInfo, orig_info, "INFO", false)
HOOK(HFind, orig_find, "FIND", false)
HOOK(HBackup, orig_backup, "BACKUP", true)
#undef HOOK

static void Install(void){
    char role[32]={0};
    GetEnvironmentVariableA("GOT_COOP_ROLE", role, sizeof(role));
    g_guest = (_stricmp(role,"guest")==0);
    g_base = (uintptr_t)GetModuleHandleA(NULL);
    uintptr_t vt = g_base + (VA_NXSAVE_VTABLE - PREFERRED_BASE);
    LogF("=== NxSave guard install role=%s base=0x%llX vt=0x%llX ===",
         g_guest?"guest":"host",(unsigned long long)g_base,(unsigned long long)vt);
    struct Item { size_t slot; Fn6 hook; Fn6* orig; const char* name; };
    struct Item items[] = {
        {0x38,(Fn6)HWrite,&orig_write,"WRITE"},
        {0x40,(Fn6)HRead,&orig_read,"READ"},
        {0x48,(Fn6)HRemove,&orig_remove,"REMOVE"},
        {0x50,(Fn6)HInfo,&orig_info,"INFO"},
        {0x58,(Fn6)HFind,&orig_find,"FIND"},
        {0x60,(Fn6)HBackup,&orig_backup,"BACKUP"},
    };
    for(int i=0;i<6;i++){
        uintptr_t slot = vt + items[i].slot;
        uintptr_t orig = 0;
        if(!SafeRead(slot,&orig,8)){ LogF("  %s: failed to read slot 0x%llX", items[i].name,(unsigned long long)slot); continue; }
        *items[i].orig = (Fn6)orig;
        DWORD old=0;
        if(!VirtualProtect((void*)slot,8,PAGE_EXECUTE_READWRITE,&old)){ LogF("  %s: VirtualProtect failed err=%lu", items[i].name, GetLastError()); continue; }
        uintptr_t hook = (uintptr_t)items[i].hook;
        memcpy((void*)slot,&hook,8);
        DWORD tmp=0; VirtualProtect((void*)slot,8,old,&tmp);
        LogF("  %s slot=0x%llX orig=0x%llX", items[i].name,(unsigned long long)slot,(unsigned long long)orig);
    }
    Log("=== NxSave guard installed ===");
}

static DWORD WINAPI Worker(LPVOID){ Sleep(3000); Install(); return 0; }
BOOL APIENTRY DllMain(HMODULE m,DWORD r,LPVOID){ if(r==DLL_PROCESS_ATTACH){ DisableThreadLibraryCalls(m); CreateThread(NULL,0,Worker,NULL,0,NULL);} return TRUE; }
