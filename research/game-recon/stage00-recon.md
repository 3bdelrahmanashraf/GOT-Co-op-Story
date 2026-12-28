# Stage 00 — Game Recon (Ghost of Tsushima Director's Cut PC)

Date: 2026-12-25
Status: initial identification (read-only, no game files modified)

## Scope

Local install inspected (cracked/Online-Fix build supplied by user). No tools installed to C drive; reference repos cloned into `tools/`.

## Verified facts

### Executables / build
- Main game exe: `GhostOfTsushima.exe`
  - Size: 29,321,336 bytes
  - FileVersion: `1053.3.0612.1334`
  - ProductVersion: `1.0`
  - ProductName / Description: `Ghost of Tsushima DIRECTOR'S CUT`
  - PE: x64 (`Machine=0x8664`)
- Launcher present in this build: `EOSAuthLauncher.exe`
  - FileVersion/ProductVersion: `1.1.0.0`
  - Company: `Online-Fix.Me`
  - Description: `Online-Fix EOS Auth Launcher`
- This cracked build starts via EOSAuthLauncher, which launches GhostOfTsushima.exe with Epic/EOS args (see `OnlineFixEOSAuthLauncher.ini`).

### Launch chain (cracked build observed)
`EOSAuthLauncher.exe` -> launches `GhostOfTsushima.exe` with args:
`-AUTH_LOGIN=unused -AUTH_PASSWORD=... -AUTH_TYPE=exchangecode -epicapp=cd231060e6744ffb97684767b07d2b77 -epicenv=Prod -EpicPortal -epicusername="%displayname%" -epicuserid=%userid% -epiclocale=en -epicsandboxid=6e6aa039c73347b885803de65ac5d3db`

OnlineFix config (`OnlineFix.ini`) also contains EOS IDs (Sandbox/Product/Deployment/Client IDs) and DLC unlock flags. Treat as local crack config; do not commit secrets/IDs beyond what's needed for debugging.

### DLLs / injection surface (observed)
- `winmm.dll` (524,288 bytes) — Product: DllLoader, Company: Online-Fix.Me, Version 1.0.1.0. `dlllist.txt` contains `OnlineFix64.dll`.
- `OnlineFix64.dll` present (10,573,824 bytes).
- `version.dll` (29,160,448 bytes) — DLSS Enabler 4.7.11.0 (`dlss-enabler.dll`), not an ASI loader.
- Other notable DLLs: `EOSSDK-Win64-Shipping.dll`, `steamnetworkingsockets.dll`, AMD AGS, FFx FSR3, NVNGX DLSS/Streamline DLLs, PsPcSdk runtime MSI installers.
- Implication: proxy-DLL injection is already in use by this setup; DLL slot conflicts are a real risk (`winmm.dll` occupied by Online-Fix loader, `version.dll` occupied by DLSS Enabler). Any mod loader/hook must coexist.

### Engine / platform signals
- `um scan` result: `engine: Unknown native engine [10%] evidence: no known engine signature` (expected for proprietary Sucker Punch/Nixxes PC port). Native x64.
- No obvious anti-cheat DLLs detected (no EAC/BattlEye/Vanguard). Single-player title.
- PC port uses Epic Online Services / PsPcSdk components.

### Save/profile data (confirmed local)
Default save root (this machine): `%USERPROFILE%\Documents\Ghost of Tsushima DIRECTOR'S CUT\`

Observed structure:
- `<profile-id-hex>\auto.sav`
- `<profile-id-hex>\manual_XXXX.sav`
- `<profile-id-hex>\backup_XX.sav`
- `<profile-id-hex>\user.sav`
- `mapping.yaml`, `registry.reg`, game log/mdmp files
- `drive-C\...` mirror exists (OnlineFix/emulator-style mapping)

Also relevant AppData path tracked by mapping:
- `%APPDATA%\Sucker Punch Productions\Ghost of Tsushima DIRECTOR'S CUT\user.pso`
- `%APPDATA%\Sucker Punch Productions\Ghost of Tsushima DIRECTOR'S CUT\crs\...`

Save sample (`auto.sav`, 384,039 bytes) is binary/custom format (not JSON/text). First bytes: `4e 01 00 00 27 dc 05 00 ...`

## Nexus / community modding ecosystem (initial)

Active GoT Director's Cut PC mod scene on Nexus Mods:
- **GoT Mod Launcher** (Nexus mod 860) — portable launcher, uses `d3d12` proxy DLL; loads mods without editing game files. Manages meshes/textures/scripts/PSARC overrides.
- **MeshHooker** (Nexus mod 861) — runtime hook DLL loaded from `plugins/`; patches mesh-loading path to inject custom `.xmesh` at runtime.
- **TextureHooker/TextureInjector** (Nexus mod 862, referenced) — texture injection companion.
- **GoT Toolkit for Blender** (Nexus mod 819) — imports/edits/exports `.xmesh/.xpps` and texture formats.
- **GoTExtractor** (Nexus mod 65) — extracts game assets.
- **Vortex extension** (Nexus site mod 879) — installs PSARC mods to `cache_pc\psarc`, save mods to save folder.
- **Simple Ghost of Tsushima Mod Menu** (Nexus mod 355) — drops `version.dll` + `GoT_ModMenu.dll` next to exe; hooks DXGI swapchain for overlay; INSERT menu, END eject. (Conflicts with current DLSS Enabler `version.dll`.)
- **Master Thyself - Way of the Ghost** (Nexus mod 735) — mod menu / gameplay tool (Cheat Engine origins, now standalone injector-style tool).
- **TSUSHIMA - Advanced Configurator** (Nexus mod 880) — in-game config menu, free cam/cinema/cheats.

Observed mod types: `.psarc` archive mods (`cache_pc\psarc`), `.xmesh/.sps` model/texture mods, `.lua` scripts, DLL-based menus/hooks.

## Implications for Co-op mod (Stage 00)

### What is promising
- Single-player, no anti-cheat detected -> local co-op modding is technically plausible.
- Active modding ecosystem already proves runtime DLL hooking/injection and asset patching work on PC build.
- Existing hook points (DXGI/d3d12, mesh/texture loaders, mod menus) show there is community knowledge and possible injection surfaces.
- Save files are local/profile-based and clearly separable (host save vs guest profile concept fits).

### Risks / constraints
- **Cracked vs Steam/Epic differences:** this install uses Online-Fix EOS launcher + winmm.dll loader. Steam build may have different bootstrap/DRM/EOS behavior. We must support/verify against legit Steam version behavior later.
- **DLL slot conflicts:** winmm.dll and version.dll already used. Need a safe loader strategy (GoT Mod Launcher d3d12 proxy style, or custom launcher-managed injection).
- **No public co-op framework for this title found yet.** Coop Anything / Universal Modder are reference frameworks, not GoT-specific solutions.
- **Proprietary engine:** no source, no official mod SDK. Requires reverse engineering (REA/Ghidra/IDA/Cheat Engine) for entity list, player pawn, damage, mission state, cutscene state, etc.
- **Save format unknown/custom binary:** guest profile persistence format (Decision 1b) needs RE.
- **Two-player character spawning/animation/camera:** hardest unknown; may require deep engine hooks.

## PE/import findings (verified 2026-12-25)

From `GhostOfTsushima.exe` (x64, image base 0x140000000), scanned with a local no-dependency PE tool (`tools/pe_scan.py`):
- Imports include `WINMM.dll` (`timeBeginPeriod/timeGetDevCaps/timeGetTime/timeEndPeriod`) and `VERSION.dll` (`GetFileVersionInfoA/GetFileVersionInfoSizeA/VerQueryValueA`). These are the exact slots currently occupied by Online-Fix (`winmm.dll`) and DLSS Enabler (`version.dll`) in this install.
- No static import of `d3d12.dll` or `dxgi.dll`; strings show dynamic loading (`Failed to load d3d12.dll`, `D3D12CreateDevice`, `Failed to load dxgi.dll.`, `CreateDXGIFactory2/1`). This supports a **d3d12.dll proxy** pattern (used by GoT Mod Launcher) but proxying must be done carefully.
- Imports include `EOSSDK-Win64-Shipping.dll` and `sl.interposer.dll` (Streamline). Wwise/AK symbols are exported (`ship_epic.exe` export name, AkSoundEngine methods; 359 named exports total).
- Notable imports also include `WS2_32.dll` and `WINHTTP.dll` (network-capable binary).

## Legends / network strings finding (major)

Read-only string scan found built-in multiplayer/Legends-related symbols, including:
- Network/host/client: `IS_NETWORK_HOST`, `IS_NETWORK_CLIENT`, `NetworkManager`, `SteamNetworkingSockets_LibV12`.
- Session/lobby/party/matchmaking: `LegendsSessionInfo`, `LegendsLobbyStateChanged`, `MatchmakeParty`, `EOS_Platform_GetLobbyInterface`, invite/session handlers.
- Spawn/sync primitives: `RemoteSpawnRequest`, `RemoteSpawnResponse`, `SpawnProxy`, `UnspawnProxy`, `SpawnAttach`.
- Campaign/singleplayer markers: `GHOSTSINGLEPLAYR`, `SinglePlayer`, `CampaignMode`, `REQUEST_ENTER_CAMPAIGN_MODE`.
- Teleport/warp primitives: `ActionTeleport`, `CWarpToDestinationComponent`, `WarpedToCheckpoint`.

Interpretation: the PC binary includes Legends co-op infrastructure. This is promising for reuse/reference, but story-campaign co-op is still a different problem (campaign mode/state is separate). No assumption that Legends systems are directly reusable for full story sync yet.

## Loader / injection strategy (initial recommendation)

Given current build constraints (winmm/version occupied) and our planned launcher:
- **Preferred for our mod:** launcher-managed injection/process launch. The launcher starts the game and injects our DLL, so we do not depend on fragile proxy slots and can preserve the cracked build launch chain (`EOSAuthLauncher.exe -> GhostOfTsushima.exe` with required args). This also gives us a place to validate settings/save/exe before attach.
- **Alternative:** `d3d12.dll` proxy (slot appears free right now; game loads d3d12 dynamically) — compatible with known GoT mod tooling pattern, but risks conflict with future wrappers and requires careful coexistence with existing hook chains.
- **Avoid for this build:** `winmm.dll` and `version.dll` proxies (already occupied by Online-Fix loader and DLSS Enabler).

Steam/legit launch parity is unverified (no Steam files available). Keep launch/injection abstraction so Steam/Epic launcher flow can be added later.

## Coop Anything / Universal Modder fit (initial)

- **Coop Anything** is an agent workflow/playbook for researching and building co-op mods per game; it is not a drop-in runtime for GoT. Useful as a process/reference (recon, state mapping, testing discipline), but GoT-specific hooks/sync remain custom.
- **Universal Modder** is a general modding toolkit/agent workflow; also not a GoT co-op runtime. Useful for recon/tooling patterns, not as the sync transport itself.
- **Decision implication:** we will likely own a small GoT-specific hook + host-authoritative sync layer; transport can be a plain LAN protocol (custom) or a small library evaluated later (Decision #5).

## RE pass notes (initial, read-only)

- Plaintext string mining yielded useful system/Legends markers, but few clear gameplay class/method names (expected for proprietary/native engine; symbols likely stripped/hashed internally).
- Confirmed strings relevant to future hooks/sync: `LocalPlayer`, `Failed to create root directory for savegames: %ls`, `CWarpToDestinationComponent` / warp events, `ExplodeOnDeath*`, Legends spawn/session symbols listed above.
- Practical next RE step (project-local): use a disassembler/debugger to locate functions by string xrefs (save path, `IS_NETWORK_HOST`, `RemoteSpawnRequest`, `CWarpToDestinationComponent`, cutscene/mission markers). Candidate project-local tools to evaluate: Ghidra/IDA Free/radare2/x64dbg portable placed under `tools/` (no C-drive installs). This is required before Stage 01 "hello world" hook can target real game systems.

## Loader prototype VERIFIED (2026-12-25, Stage 01 exit criterion part 1)

Project-local tooling used (no C-drive installs):
- Portable compiler: `w64devkit` 2.12.1 (GCC 16.2.0, x64) extracted under `tools/w64devkit/`.
- Source: `src/hook/got_coop_hook.cpp` (harmless probe DLL; Win32 file logging only, no hooks/patches).
- Dev launcher/injector: `tools/dev_launcher/prototype_launcher.py` (Python stdlib + ctypes; CreateProcessW + child-process detection + VirtualAllocEx/WriteProcessMemory/CreateRemoteThread LoadLibraryW).
- Benign test target: `tools/dev_launcher/test_target.c`.

Verified steps:
1. Built x64 `got_coop_hook.dll` with local GCC.
2. Injected into a benign local test process -> `DLL_PROCESS_ATTACH` and module-check log confirmed.
3. Full chain test: launcher started `EOSAuthLauncher.exe` with cwd = `<game-install>` and **no forwarded args** (the launcher reads `OnlineFixEOSAuthLauncher.ini` itself), detected child `GhostOfTsushima.exe`, injected probe DLL -> `LoadLibraryW` returned non-NULL HMODULE; game remained running and responsive.
4. **Timing finding:** `EOSAuthLauncher.exe` takes ~55–60 seconds to spawn `GhostOfTsushima.exe` on this machine. Child-detection timeout must be >= 90s (prototype uses 120s for the real chain).
5. **Coexistence confirmed** (module snapshot inside `GhostOfTsushima.exe`): probe DLL loaded alongside `WINMM.dll` (Online-Fix loader), `OnlineFix64.dll`, `VERSION.dll` (DLSS Enabler), `EOSSDK-Win64-Shipping.dll`, `crs-client.dll`, System32 `d3d12.dll`/`dxgi.dll`, and NVIDIA NGX/DLSS modules — no crash, no integrity rejection observed.

Conclusion: **launcher-managed injection is viable on this build** and satisfies the Stage 01 "mod attaches and is observable in logs" gate. Keep abstraction so Steam/Epic launch flow can be added later.

## RE pass — concrete xrefs (verified 2026-12-25, build 1053.3.0612.1334)

All VAs assume image base `0x140000000`. Tools: `tools/xref_scan.py` (local Python) and portable `rizin` 0.9.1 under `tools/rizin/` (no C-drive installs).

### 1. Condition / fact registration (~0x14031A000–0x14031C28A)
Initialization code registers named blackboard/condition variables including:
`LOCAL_HERO`, `LOCAL_HERO_POS`, `CURRENT_WORLD`, `TIME_OF_DAY`, `IS_DAY`, `IS_NIGHT`, `IS_NETWORK_HOST`, `IS_NETWORK_CLIENT`, `legends_mode`, `LEGENDS_AVAILABILITY_STATE`, `COMBAT_ALLOWED`, `SINGLE_PLAYER_DIFFICULTY`, `LEGENDS_MODE_DIFFICULTY`, `NEW_GAME_PLUS_ACTIVE`, `HERO_HORSE_IS_LOANER`, `HERO_HORSE_NAME`, `HERO_HORSE_TYPE`, `DEC_FACT_PATH`.
Related string/action table around `0x1417A65xx` contains `SetFact`, `IncFact`, `DecFact`, `Affect`, `CBlackboard`, `HERO_SCRIPT_COMPONENT`, `CWarpToDestinationComponent`.
**Runtime (2026-12-26, ASLR-corrected probe):** exe is `DYNAMIC_BASE|HIGH_ENTROPY_VA`; runtime base observed at `0x7FF7E8FC0000` (ASLR delta `0x7FF6A8FC0000`). After rebasing, `RVA(0x1418D8D20)` contains the `IS_NETWORK_HOST` string pointer live; `RVA(0x1418D8D28)` was 0. A heap scan found contiguous 0x10-spaced pointers to `LOCAL_HERO`, `LOCAL_HERO_POS`, `CURRENT_WORLD`, `IS_NETWORK_HOST`, `IS_NETWORK_CLIENT`, `NxSave`, `manual_%04i` string VAs (live condition/name table). The table structure still needs full decode, but the live locations are now observable.
**Implication:** story/mission scripts read named facts/conditions; this is a plausible host-authoritative sync surface once the value slots behind the name table are mapped.

### 2. Network packet registration (`0x140863D60`)
Small function writes a **64-byte entry** into a table at `[rcx+0x08]`, indexed by `r9w` (packet ID): `{ name_ptr (rdx), handler_table_ptr (r8), flags (dword from stack) }`.
Called from ~`0x1406F60xx` with registry object `0x143481850` to register packet types: `MigrateSequester*`, `RequestMigration`, `MigrateQuery*`, `SoakMigrate`, `RequestSwitchSession`, `RejectPackAuth`, `RemoteSpawnRequest/Response`.
Separate globals around `0x1434B6B48` reference `LegendsSessionInfo`, `LegendsConnectResponse`, `LegendsClientDisconnect`, `LegendsMatchmakeJwtError`.
**Runtime check (2026-12-26, ASLR-corrected):** `RVA(0x143481850)` is non-null (`[+0x00]=self/vptr-like inside image, [+0x08]=heap table pointer`) but slot contents were not valid name pointers in single-player; the table appears uninitialized/inactive until a Legends/network session starts. Needs a Legends/network-session capture to confirm real slot layout.
**Implication:** native RPC/packet dispatch exists, but is not active in Story single-player. Custom LAN transport remains the safer first slice (Decision #5 still open).

### 3. Nixxes save subsystem ("NxSave")
- `Failed to create root directory for savegames: %ls` (VA `0x141104EF0`) xref `0x140478701`, log channel `"NxSave"`.
- `manual_%04i` (VA `0x14111B560`) xrefs `0x140513F2B`, `0x14052BED5`, `0x14052CADA`.

**NxSave vtable/interface (VA `0x141105A00`, .rdata):**
- `+0x38` `0x140479620` — **WRITE** save data (`Trying to write save data...` at `0x140479661`). Entry checks `byte [rcx+0x08]` (save system active); returns 2 inactive, 1 bad args/too large, else performs write. Prime choke point for host-only save authority.
- `+0x40` `0x140478870` — READ (`Trying to read save data...` at `0x1404788B0`).
- `+0x48` `0x140478B30` — REMOVE/DELETE (`Trying to remove file...` at `0x140478B6E`).
- `+0x50` `0x140477AD0` — GET INFO (`Trying to obtain save data information...` at `0x140477B0B`).
- `+0x58` `0x140477D00` — FIND (`Trying to find save data...` at `0x140477D6C`).
- `+0x60` `0x140477460` — CREATE BACKUPS (`Trying to create save backups...` at `0x1404774A9`).
- `+0x00..+0x30` also present (`0x14042E9F0`, `0x140478F90`, `0x140478850`, `0x1404782A0`, `0x1404793A0`, `0x140478E10`, `0x140478860`) — roles TBD.

**Implication:** save I/O has a clean vtable-level choke point. For co-op, guest mode should block WRITE/REMOVE/CREATE BACKUPS and allow READ/INFO/FIND (subject to validation). Needs runtime confirmation of call args and which ops fire during normal play.

### Architecture implication (draft; not yet locked)
- Keep our own lightweight LAN protocol for the first vertical slice; do not depend on EOS/Legends session services (cracked build + separate campaign mode).
- Investigate registering custom packets through the in-engine dispatcher (`0x140863D60` family) before committing Decision #5.
- Prioritize blackboard/fact + NxSave hook research over raw actor offsets for version tolerance.

## Save isolation & first runtime probe (VERIFIED 2026-12-25, Stage 01 exit gate)

- Real save root `%USERPROFILE%\Documents\Ghost of Tsushima DIRECTOR'S CUT\` was backed up to gitignored `research/_local/backup-save-real/`.
- Sandbox profile created at gitignored `research/_local/sandbox-profile/` with a copy of the profile folder (`29d0d530759b4424bb808de31ea8a8a0\`) and `registry.reg`.
- `tools/dev_launcher/prototype_launcher.py` now supports repeatable `--env KEY=VALUE` and builds a `CREATE_UNICODE_ENVIRONMENT` block. Launching with `USERPROFILE`, `APPDATA`, `LOCALAPPDATA` pointed at the sandbox made the game resolve its save/log root to `F:\GOT Coop\research\_local\sandbox-profile\Documents\Ghost of Tsushima DIRECTOR'S CUT\` (confirmed in the in-game `[Startup] Game directory:` log line). Real save mtimes unchanged.
- `src/hook/got_coop_hook.cpp` evolved from log-only probe to a **read-only runtime probe**: env/module report, packet registry & condition-global inspection, and heap scan for runtime string pointers / sandbox save path. Safe memory access via `ReadProcessMemory(GetCurrentProcess(), ...)`; found 8 heap occurrences of the sandbox save path, no crashes, game stayed responsive.
- **Gotcha discovered:** direct pointer dereference during memory scanning hit a `PAGE_GUARD` region and crashed one sandbox instance (`STATUS_GUARD_PAGE_VIOLATION`, `0x80000001`); minidump is inside gitignored sandbox dir. All runtime reads must use `ReadProcessMemory` and skip `PAGE_GUARD`.

## NxSave runtime trace & guest guard (VERIFIED 2026-12-27)

**ABI (MS x64; all 6 vtable slots take 6 args: 4 register + 2 stack):**
- `WRITE(this, const char* name, const void* data, uint64_t size, arg5, arg6)` (`0x140479620`); returns `0` on success, `1` bad args/too large, `2` inactive.
- `READ(this, const char* name, void* buf, uint64_t bufSize, uint64_t* bytesReadOut, arg6)` (`0x140478870`); `0x14047889E` loads **5th stack arg** `[rbp+0x7F]`, forwarded to `0x1404791A0` as `rdi` and written via `mov [rdi], rax` at `0x140479347`. A 4-arg hook crashes here; all 6 args must be forwarded.
- `name` is an ANSI/UTF-8 C string (e.g. `"user.sav"`, `"auto.sav"`, `"manual_0003.sav"`), converted to wide + joined with the save root by `0x140476960` / `0x140413160`.
- `INFO(name)` returns `1` when file exists, `0` when missing; `FIND("")` returns an enumeration/listing object pointer.

**Verified call sequence (Continue -> load -> manual save / delete):**
- `READ "user.sav"` (bufSize `0x40000`), `READ "auto.sav"` (bufSize `0x87800`) -> both `0`.
- 7x `WRITE "auto.sav"` (`size=0x5DC27` = 384,039 bytes) -> `0`.
- `FIND ""` + `INFO "manual_0000..0004.sav"` (existence probe) -> `WRITE "manual_0004.sav"` once -> `0`.
- Delete -> `REMOVE "manual_0001.sav"` -> `0`. No `BACKUP` vtable calls seen in these flows.

**Guest guard (`src/hook/nxsave_guard.cpp`, `dist/got_nxsave_guard.dll`):**
- `GOT_COOP_ROLE=guest`: intercepts vtable slots `+0x38 WRITE`, `+0x48 REMOVE`, `+0x60 BACKUP` and returns `0` (NxSave success) without disk I/O; `READ/INFO/FIND` pass through (all 6 args forwarded).
- Sandbox test: 31 `WRITE`s blocked (`auto.sav` + `manual_0004.sav`), no `manual_0004.sav` created, game responsive, `READ "user.sav"`/`"auto.sav"` succeeded.
- `GOT_COOP_ROLE=host`: all ops pass through; `WRITE "manual_0004.sav"` and `REMOVE "manual_0001.sav"` succeeded on disk.
- Note: in-game "Load" from the save menu produced no NxSave `READ` even when blocked, so the no-op Load is not caused by the guard; host/guest both should rely on title-screen Continue for story load while co-op session load is host-controlled.
- `src/hook/nxsave_trace.cpp` is the read-only v3 trace tool used to capture the above (log-only, 6-arg forwarding; no blocking).

**Implication:** host save authority is now enforceable at a single stable vtable boundary. Guest can read/validate the host save but cannot write/delete/backup it; guest progression belongs in the launcher-managed local profile.

## Named fact-descriptor table (VERIFIED 2026-12-28, static + runtime)

Tool: `tools/fact_init_scan.py` (read-only static reconstruction of .text absolute stores).
Runtime confirmation: `src/hook/blackboard_probe.cpp` -> `research/_local/loader-logs/blackboard-probe.log`.

The game initializes **183 named fact descriptors** at `VA 0x1418D89F0`, **0x88-byte stride**
(table ends `0x1418DEB28`), populated by init code around `0x14031A000-0x14031C28A`.
Runtime dump at `base=0x7FF77EAE0000` confirms the first five descriptor slots match
the static reconstruction exactly (`LOCAL_HERO`, `LOCAL_HERO_POS`, `CURRENT_WORLD`,
`TIME_OF_DAY`, `IS_DAY`) with identical name pointers, 64-bit hashes, flags and helper pointers.

Descriptor layout (relative to descriptor start):

| Offset | Size | Meaning (verified) |
| --- | --- | --- |
| `+0x00` | 8 | `const char* name` (image string, e.g. `0x14127F700` `"LOCAL_HERO"`) |
| `+0x08` | 8 | 0 |
| `+0x10` | 8 | 64-bit name hash (e.g. `0xF8BC0F25ABC454E5` for `LOCAL_HERO`) |
| `+0x18` | 8 | `-1` |
| `+0x20` | 8 | packed type/flags qword (e.g. `0x0000004000000004`) |
| `+0x28` | 8 | computed type/policy pointer (init calls `0x140BF5160`/`0x140BF5150`) |
| `+0x50` | 4 | `0xFFFFFFFF` |
| `+0x58` | 8 | image code/data pointer |
| `+0x80` | 4 | `0xFFFFFFFF` |

Notable registered facts for co-op (full list in `research/_local/fact-descriptors.txt`, regenerable
with `tools/fact_init_scan.py <exe>`):
`LOCAL_HERO`, `LOCAL_HERO_POS`, `CURRENT_WORLD`, `IS_NETWORK_HOST`, `IS_NETWORK_CLIENT`,
`HERO_HORSE_NAME`, `HERO_HORSE_TYPE`, `HERO_IS_MOUNTED`, `HERO_HAS_CLAIMED_HORSE`,
`COMBAT_THREAT_FACTIONS`, `FOCUS_IS_ENEMY`, `TARGET_HERO`, `LAST_HOSTILE_DAMAGE_HP`,
`LAST_HOSTILE_DAMAGE_TIME`, `WAS_EVER_DAMAGED_BY_HERO`, `HEALTH_STATE`,
`LOCAL_HERO_DISTANCE`, `IS_LOCAL_HERO`, `IS_REMOTE_HERO`,
`SHOULD_BE_HOSTILE_TO_HERO`, `CLOSEST_REMOTE_HERO_DISTANCE`, `CLAIMED_HORSE`, `MOUNTED_HORSE`.

Related script/condition token table at `0x1417A08xx-0x1417A5xxx` includes
`RemoteHero`, `AuthorityHero`, `PackAttach`, `SpawnAttach`, `TooManyPlayers`,
`NotHost`, `HeroHealth`, `DAMAGE_ARBITER`, `LevelUp`, `XpChanged`, `MissionStateChanged`,
`LootDropped`, `HeroAbilitiesChangedRemote`, `RemoteHeroGadgetsUpdated`, `NetworkSnapshots`,
`NetworkDynDirty`, `NetworkConnectionChanged`. Built-in net replication primitives exist,
but are tied to Legends sessions (packet registry inactive in Story single-player).

**Runtime value side (partially mapped):** `got_coop_hook.cpp` (`GOT_COOP_SCAN=1`, 12s delay)
found 7 consecutive 0x10-spaced heap slots holding pointers to `LOCAL_HERO`,
`LOCAL_HERO_POS`, `CURRENT_WORLD`, `IS_NETWORK_HOST`, `IS_NETWORK_CLIENT`, `NxSave`,
`manual_%04i` (e.g. `0x640AAFF680..0x640AAFF6E0`). `blackboard_probe.cpp` ran at +1.5s
and found 0 heap hits, so that runtime array materializes after startup. Decoding the
fact *value* slots behind this array is the next concrete RE step for Stage 02.

## Save file format boundary (VERIFIED 2026-12-28, sandbox copies)

All `.sav` files in the sandbox profile (`auto.sav`, `backup_XX.sav`, `manual_XXXX.sav`,
`user.sav`) begin with `4e 01 00 00` (`0x14E` magic/version). World saves carry the
file length at `+0x04` (`auto.sav`: 384,047 = `0x5DC2F`), followed by a 4-byte varying
checksum then the common marker `31 00 00 00 1b 26 42 fa cf 43 79 59 04 71 d9 d4 ca 8f ac b6 f5`.
`user.sav` has that same marker starting at `+0x04`. Payloads are encrypted/authenticated
(`mbedtls_cipher_auth_encrypt/decrypt`, `BCrypt*`, `"encrypt then mac"` strings in the exe).

**Implication:** parsing/editing raw `.sav` contents is not a viable first route and is
unnecessary for co-op. Keep the engine's own NxSave vtable (`0x141105A00`) as the single
save I/O boundary (guest guard already verified), and store the guest's own progression
in a launcher-managed JSON profile (Decision 1b).

## Architecture decision (Stage 00 exit artifact, 2026-12-28)

Based on the verified evidence above, the following decisions are locked (see `README.md` §08):

- **Decision 5 — Network transport & protocol:** Own lightweight LAN TCP/JSON protocol
  between the two launcher/hook processes; host is authoritative. Do not depend on
  EOS/Legends session services (inactive in Story single-player, cracked-build specific).
  Sync targets are named game facts (0x88-stride descriptor table + decoded runtime value
  slots) and engine hooks for entity/damage state, with NxSave vtable as the save boundary.
- **Decision 1b — Guest profile format:** Launcher-managed JSON profile keyed by username/ID;
  no parsing of encrypted game `.sav` files.
- **Decision 7 — Injection/load route:** Launcher-managed injection preserving the
  `EOSAuthLauncher.exe -> GhostOfTsushima.exe` chain, with `GOT_COOP_ROLE=host|guest`;
  no `winmm.dll`/`version.dll` proxy (both occupied), no `d3d12.dll` proxy needed.
  Guest NxSave WRITE/REMOVE/BACKUP guard verified in sandbox.

Still open: Steam/Epic legit parity (blocked, no Steam files), distinct non-Jin guest
model (Decision 2b), full decode of runtime fact value slots, player/enemy/damage/cutscene
hook targets.

## Live fact getters & global state (VERIFIED 2026-12-28, in-world runtime probe)

`src/hook/fact_value_probe.cpp` (read-only, injected into the isolated sandbox while
the player was in the world) dumped all 183 live descriptors. Each descriptor's
`+0x58` is a **per-fact getter thunk** in `.text`; 45 of 183 descriptors have a
direct getter (the rest are context/script-evaluated). Batch disassembly via
`tools/fact_getter_scan.py` produced the full table in
`research/game-recon/fact-getters.md`.

Verified global state variables (preferred VAs, image base `0x140000000`):

| Global VA | Type | Fact / meaning |
| --- | --- | --- |
| `0x141802448` | `u32` | `CURRENT_WORLD` (`TIME_OF_DAY`, `IS_DAY` derive from it) |
| `0x14180244C` | `u32` | `legends_mode` |
| `0x141802450` | `u32` | `COMBAT_ALLOWED` |
| `0x141802454` | `u32` | `SINGLE_PLAYER_DIFFICULTY` |
| `0x141EDC048` | `ptr` | `LOCAL_HERO_POS` (pointer to local hero position struct) |
| `0x1434D9200` | `u8` | `IS_NIGHT` |
| `0x1434D9201` | `u8` | `IS_NETWORK_HOST` |
| `0x1434D9202` | `u8` | `JAPANESE_LIPSYNC` |
| `0x1434D9203` | `u8` | `IS_NETWORK_CLIENT` |
| `0x1434D9204` | `u8` | `LEGENDS_AVAILABILITY_STATE` |
| `0x1434D9205` | `u8` | `LEGENDS_ARENA_LOCAL` |
| `0x1434D92C0` | `u128` | `LOCAL_HERO` default (-1 = invalid hero ID); getter copies 16 bytes into `rdx` |
| `0x1434D67A0` | `ptr` | root game state used by horse/hero getters (`+0x1668` = horse object) |
| `0x14148660C` | `u32` | `UNSTABLE_MODE` (`== 0` -> true) |

Context-relative getters (rcx = fact evaluation context) expose health/ability fields
at `rcx+0x68/+0x70`, `+0x80/+0x88`, `+0x98/+0xa0`, `+0xb0/+0xb8`, `+0xc8/+0xd0`,
`+0xe0/+0xe8`, `+0xf8/+0x100`, and `rcx+0x28` -> `+0xb0/+0xb4/+0x120/+0x124`.
These are the exact state fields a co-op hook can read/sync once the context object
is located in the running process.

**Correction to earlier note:** the 0x10-spaced `PTR_HIT` cluster at `0x640AAFF680`
seen in the 2025-12-25 `got_coop_hook.dll` run did not reproduce in the 2026-12-28
in-world runs (two full heap scans, 0 hits). It is treated as a transient/earlier
launch artifact and is no longer used as an architecture assumption. The static
0x88-stride descriptor table and its runtime-populated `+0x58` getters are stable
and reproduced across runs.


## Damage / spawn hook candidates (static RE, build 1053.3.0612.1334)

Script-token table at 0x1417A5558..0x1417A5588 registers the damage pipeline callbacks:
OnAdjustDamageResult, OnFinalizeDamageResult, OnDelegateAdjustDamageResult,
OnDelegateFinalizeDamageResult, OnInflictDamage (all pointers to ASCII strings in .rdata).

Related engine strings: DamageResult (0x141150B10, ptr at 0x1417A4730),
SharedHealthPool (0x14114E460, LEA at 0x14082C3A5), hero|default (0x14111B438,
ptr at 0x141486F10).

Remote spawn packet path (already mapped):
- RemoteSpawnRequest (0x1411322D0) registered at 0x1406F61F0 via 0x140863D60
  into packet registry 0x143481850; handler 0x1406F96D0 reads packet fields via
  0x140AD1960, walks peer list 0x143481840, calls 0x14087C410 (transform
  helper, 1320 xrefs) or 0x14051FED0 (script-world helper, 3 xrefs).
- HERO_%s LEA at 0x140564D36; hero|default pointer load at 0x14050F05C.

Stage 02 next: hook into the damage-result finalization path and the remote-spawn
handler to relay entity state over the own LAN TCP/JSON transport (Decision 5).


## LOCAL_HERO_POS is a handle, not a pointer (2026-12-28)

The global at 0x141EDC048 holds a small integer (0x123C28 in-world) which is an
entity handle/ID, not a heap pointer. Its getter (0x14095F3D0) has exactly one
direct caller (0x140D0B910) which is a fact-evaluation wrapper writing into a
context slot. Resolving the handle to a transform requires finding the entity
registry that owns handle 0x123C28; deferred. ROOT_STATE (0x1434D67A0) is a real
object with child pointers at +0x10/+0x18/+0x20/+0x40 etc. and is the better
anchor for world/entity state sync until the handle registry is mapped.


## Hero handle lives on a stack frame, not a registry (2026-12-28)

Memory scan for the in-world handle 0x123C28 found it only in a small committed
page (0x31E2EFE000..0x31E2F00000, ~8KB) at two locations: 0x31E2EFFAD0 and
0x31E2EFFB38. Each has the handle at offset 0 followed by a code pointer
(0x7FFD0128172B / 0x7FFD23520E50, system-DLL range). This is a stack frame
or small transient context, not a persistent entity registry. Resolving the handle
to a transform requires hooking the function whose stack holds it (dynamic RE at
runtime) or using the game's own replication path (RemoteSpawnRequest handler
0x1406F96D0). ROOT_STATE (0x1434D67A0) remains the better persistent anchor.

## Next research actions (Stage 00/01 continuation)
1. [BLOCKED - no Steam files] Confirm Steam/Epic legit launch differences and same exe/version family.
2. Decode the runtime fact value slots behind the 0x10-spaced heap array; map `LOCAL_HERO_POS` / `CURRENT_WORLD` / `IS_NETWORK_HOST` to readable values.
3. Locate player/enemy actors, health/damage functions, and cutscene/camera state via targeted runtime RE.
4. Build the Stage 02 vertical slice: two player presence + one host-authoritative shared enemy on LAN.
