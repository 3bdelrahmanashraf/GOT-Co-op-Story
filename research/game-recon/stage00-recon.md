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

## Next research actions (Stage 00 continuation)
1. Identify Steam app ID / legit launch flow differences and confirm same exe/version family.
2. Inspect Nexus modding tools more deeply (GoT Mod Launcher/ModMenu source or binaries behavior) for safe injection pattern.
3. Check for existing multiplayer/networking remnants (Legends mode traces?) in binaries/strings (read-only).
4. Map save file structure (high-level) and identify profile/build fields vs story fields.
5. Evaluate Coop Anything/Universal Modder applicability: can they host transport/state sync while game-specific hooks remain custom?
6. Produce Stage 00 exit artifact: architecture decision draft + risk-ranked route.
