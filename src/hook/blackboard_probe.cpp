// Read-only runtime probe for condition/blackboard descriptor + string table (sandbox only).
#include <windows.h>
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>

static const uintptr_t PREFERRED_BASE = 0x140000000ULL;
static uintptr_t g_base = 0;
static HANDLE g_h = INVALID_HANDLE_VALUE;

static void Log(const char* s){ DWORD w; if(g_h!=INVALID_HANDLE_VALUE) WriteFile(g_h,s,(DWORD)strlen(s),&w,NULL); }
static void LogF(const char* f,...){ char b[1024]; va_list a; va_start(a,f); vsnprintf(b,sizeof(b),f,a); va_end(a); Log(b); Log("\r\n"); }
static int SafeRead(uintptr_t addr, void* out, size_t n){ SIZE_T got=0; return ReadProcessMemory(GetCurrentProcess(),(const void*)addr,out,n,&got)&&got==n; }

static void DescribeQword(uintptr_t q){
    if(!q) return;
    if(q>=g_base && q<g_base+0x40000000){
        char c[96]; size_t i=0; for(;i<sizeof(c)-1;i++){ char ch=0; if(!SafeRead(q+i,&ch,1)) break; if(!ch) break; c[i]=(ch>=0x20&&(unsigned char)ch<0x7f)?ch:'?'; c[i+1]=0; }
        if(i>2){ LogF("      -> image str \"%s\"", c); return; }
    }
    // try ascii/wstr on heap
    char c[64]; size_t i=0; for(;i<sizeof(c)-1;i++){ char ch=0; if(!SafeRead(q+i,&ch,1)) break; if(!ch) break; if((unsigned char)ch<0x20||(unsigned char)ch>0x7e) break; c[i]=ch; c[i+1]=0; }
    if(i>=3){ LogF("      -> heap str \"%s\"", c); return; }
    (void)0;
}

static void DumpBlock(uintptr_t addr, size_t len){
    for(size_t off=0; off<len; off+=8){
        uint64_t q=0; if(!SafeRead(addr+off,&q,8)){ LogF("  +%03llX: <unreadable>",(unsigned long long)off); continue; }
        float f; float fl=0; double d=0; memcpy(&fl,&q,4); memcpy(&d,&q,8);
        LogF("  +%03llX: 0x%016llX  i64=%lld  f32=%.3g  f64=%.3g",
             (unsigned long long)off,(unsigned long long)q,(long long)q,(double)fl,d);
        DescribeQword((uintptr_t)q);
    }
}

static DWORD WINAPI Worker(LPVOID){
    Sleep(1500);
    char dir[MAX_PATH]; DWORD len=GetEnvironmentVariableA("GOT_COOP_LOG_DIR",dir,MAX_PATH);
    if(len==0||len>=MAX_PATH) return 0;
    char path[MAX_PATH+64]; snprintf(path,sizeof(path),"%sblackboard-probe.log",dir);
    g_h=CreateFileA(path,GENERIC_WRITE,FILE_SHARE_READ|FILE_SHARE_WRITE,NULL,CREATE_ALWAYS,FILE_ATTRIBUTE_NORMAL,NULL);
    if(g_h==INVALID_HANDLE_VALUE) return 0;
    g_base=(uintptr_t)GetModuleHandleA(NULL);
    LogF("=== blackboard probe base=0x%llX ===",(unsigned long long)g_base);

    struct Target { uintptr_t rva; const char* name; };
    Target kTargets[] = {
        {0x14127F700,"LOCAL_HERO"},
        {0x14127F710,"LOCAL_HERO_POS"},
        {0x14127F720,"CURRENT_WORLD"},
        {0x14127F758,"IS_NETWORK_HOST"},
        {0x14127F768,"IS_NETWORK_CLIENT"},
    };
    uintptr_t strVAs[5];
    for(int i=0;i<5;i++) strVAs[i]=g_base+(kTargets[i].rva-PREFERRED_BASE);

    Log("--- global fact descriptors (0x88 stride) ---");
    uintptr_t desc = g_base + (0x1418D89F0ULL - PREFERRED_BASE);
    DumpBlock(desc, 0x88*5);

    Log("--- heap scan for pointers to fact name strings ---");
    const size_t kChunk = 1u<<20;
    uint8_t* buf=(uint8_t*)VirtualAlloc(NULL,kChunk,MEM_COMMIT|MEM_RESERVE,PAGE_READWRITE);
    if(buf){
        ULONG_PTR slo=0,shi=0; GetCurrentThreadStackLimits(&slo,&shi);
        uintptr_t ptr=0x10000;
        MEMORY_BASIC_INFORMATION mbi;
        int hits=0;
        while(VirtualQuery((const void*)ptr,&mbi,sizeof(mbi))==sizeof(mbi)){
            uintptr_t base=(uintptr_t)mbi.BaseAddress, end=base+mbi.RegionSize;
            if(end>(uintptr_t)slo && base<(uintptr_t)shi){ ptr=end; continue; }
            if(end>(uintptr_t)buf && base<(uintptr_t)(buf+kChunk)){ ptr=end; continue; }
            if(mbi.State==MEM_COMMIT && mbi.Type!=MEM_IMAGE && !(mbi.Protect&PAGE_GUARD) && !(mbi.Protect&PAGE_NOACCESS)){
                for(uintptr_t a=base; a+8<=end; ){
                    size_t take = kChunk; if(end-a<take) take=end-a; take &= ~(size_t)7;
                    if(take<8){ a=end; break; }
                    if(!SafeRead(a,buf,take)){ a+=take; continue; }
                    for(size_t j=0;j+8<=take;j+=8){
                        uint64_t q; memcpy(&q,buf+j,8);
                        int idx=-1;
                        for(int i=0;i<5;i++) if((uintptr_t)q==strVAs[i]){ idx=i; break; }
                        if(idx>=0 && hits<12){
                            uintptr_t hit=a+j;
                            LogF("HIT %s at 0x%llX (region base 0x%llX)",kTargets[idx].name,(unsigned long long)hit,(unsigned long long)base);
                            DumpBlock(hit-0x40,0xC0);
                            hits++;
                        }
                    }
                    a+=take;
                }
            }
            ptr=end;
        }
        LogF("total hits logged=%d",hits);
        VirtualFree(buf,0,MEM_RELEASE);
    } else Log("alloc failed");
    CloseHandle(g_h); g_h=INVALID_HANDLE_VALUE;
    return 0;
}
BOOL APIENTRY DllMain(HMODULE m,DWORD r,LPVOID){ if(r==DLL_PROCESS_ATTACH){ DisableThreadLibraryCalls(m); CreateThread(NULL,0,Worker,NULL,0,NULL);} return TRUE; }
