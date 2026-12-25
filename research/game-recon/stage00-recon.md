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
**Runtime correction (2026-12-25):** `0x1418D8D20`/`0x1418D8D28` (seen in `0x14031AACA` initialization as a string pointer + 0) are **init-time stack/descriptor copies, not persistent globals** — both read 0 in a live single-player process. The live blackboard/condition table still needs to be located (likely keyed by hashed names rather than string pointers: live heap scan found no pointers to `LOCAL_HERO`/`IS_NETWORK_HOST` string VAs).
**Implication:** story/mission scripts appear to read named facts/conditions; still a plausible sync surface, but not yet a confirmed hook point.

### 2. Network packet registration (`0x140863D60`)
Small function writes a **64-byte entry** into a table at `[rcx+0x08]`, indexed by `r9w` (packet ID): `{ name_ptr (rdx), handler_table_ptr (r8), flags (dword from stack) }`.
Called from ~`0x1406F60xx` with registry object `0x143481850` to register packet types: `SoakMigrate`, `RequestMigration`, `MigrateQuery`, `MigrateQueryResponse`, `MigrateSequester`, `MigrateSequesterResponse`, `RejectPackAuth`, `RemoteSpawnRequest`, `RemoteSpawnResponse`.
Separate globals around `0x1434B6B48` reference `LegendsSessionInfo`, `LegendsConnectResponse`, `LegendsClientDisconnect`, `LegendsMatchmakeJwtError`.
**Runtime check (2026-12-25):** in live single-player, `[0x143481850]` is NULL (so `[reg+0x08]` is NULL) — no packet registry is allocated outside a network session. This is consistent with Legends-only networking; the table is populated only when the game's network stack starts.
**Implication:** the binary has a structured RPC/packet dispatch table, but it is not active in Story single-player. Wiring custom packets through it would require starting/emulating that network stack, so a lightweight custom LAN transport remains the safer first slice (Decision #5 still open).

### 3. Nixxes save subsystem ("NxSave")
- `Failed to create root directory for savegames: %ls` (VA `0x141104EF0`) xref `0x140478701`, next to log channel `"NxSave"`.
- `Trying to write save data but save system is not active (check NxSave initialization in log)` (VA `0x141104F30`) xref `0x140479661`.
- `manual_%04i` (VA `0x14111B560`) xrefs `0x140513F2B`, `0x14052BED5`, `0x14052CADA`.
**Implication:** save I/O goes through identifiable NxSave functions — good hook candidates for host-only write gating and backup/validation.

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

## Next research actions (Stage 00/01 continuation)
1. [BLOCKED - no Steam files] Confirm Steam/Epic legit launch differences and same exe/version family.
2. Locate the *live* blackboard/condition table (hashed keys) and NxSave write entry via targeted RE + runtime probe; verify save-write gating on a guest-like session.
3. Locate player/enemy actors, health/damage functions, and cutscene/camera state via targeted runtime RE.
4. Draft Stage 00 exit artifact: architecture decision draft + risk-ranked route (Decision #5 still open).
