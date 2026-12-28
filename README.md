# GOT Co-op Story

> **Two swords, one Tsushima.** A full-story co-op mod for *Ghost of Tsushima* — main campaign, every optional tale, and every side mission — played together without giving up your own character.

[![Status: Blueprint](https://img.shields.io/badge/status-blueprint-2f6f8f?style=flat-square)](https://github.com/3bdelrahmanashraf/GOT-Co-op-Story) [![Players: 2 (LAN)](https://img.shields.io/badge/players-2%20%28LAN%20first%29-8f5a2f?style=flat-square)](https://github.com/3bdelrahmanashraf/GOT-Co-op-Story) [![Scope: Full Story](https://img.shields.io/badge/scope-full%20story%20%2B%20side%20content-4f6f3f?style=flat-square)](https://github.com/3bdelrahmanashraf/GOT-Co-op-Story) [![License: TBD](https://img.shields.io/badge/license-TBD-666666?style=flat-square)](https://github.com/3bdelrahmanashraf/GOT-Co-op-Story)

---

## 00 · The Mission

Play the entire *Ghost of Tsushima* story — main acts, optional tales, side missions, and exploration — with a friend, on one shared world, while each of you remains **your own Jin** with your own build, cosmetics, and progression.

The host is the storyteller: the campaign clock, missions, cutscenes, and world state live on the **host's save**. The guest is a full partner: they fight, level, loot, and ride their own horse, and their character progression is theirs to keep. Nobody is a spectator and nobody is a disposable AI companion.

**Current state: entering Stage 02 (Vertical Slice).** Stage 01 toolchain and save-authority hook are complete, and the Stage 00 architecture decisions (transport, injection route, guest profile format) are locked on evidence. The Rust launcher implements identity, save/exe validation, LAN rooms, moderation, ready checks, lobby chat, and role-aware DLL injection; in-game player/enemy synchronization hooks are the next build target. Everything below is the target specification and the plan to reach it.

## Table of Contents

- [00 · The Mission](#00--the-mission)
- [01 · Doctrine](#01--doctrine)
- [02 · Party & Save Model](#02--party--save-model)
- [03 · Launcher Blueprint](#03--launcher-blueprint)
  - [3.1 First-Run Identity & Save Discovery](#31-first-run-identity--save-discovery)
  - [3.2 Tab 1 — Host](#32-tab-1--host)
  - [3.3 Tab 2 — Join](#33-tab-2--join)
  - [3.4 Tab 3 — Settings](#34-tab-3--settings)
  - [3.5 Bottom-Right Action State Logic](#35-bottom-right-action-state-logic)
  - [3.6 Session Flow](#36-session-flow)
- [04 · In-Game Systems Specification](#04--in-game-systems-specification)
  - [4.1 World & Story Progression](#41-world--story-progression-host-save)
  - [4.2 Enemy Synchronization](#42-enemy-synchronization)
  - [4.3 Character Builds & Personal Progression](#43-character-builds--personal-progression)
  - [4.4 Leveling & Loot](#44-leveling--loot-shared-awards)
  - [4.5 Horses](#45-horses)
  - [4.6 Cutscenes](#46-cutscenes)
  - [4.7 In-Game Chat](#47-in-game-chat)
  - [4.8 Session Lifecycle & Moderation](#48-session-lifecycle--moderation)
  - [4.9 Host Teleport Menu](#49-host-teleport-menu)
  - [4.10 Player Presence & HUD](#410-player-presence--hud)
- [05 · Campaign Stages](#05--campaign-stages)
- [06 · Research Queue](#06--research-queue)
- [07 · Scope Ladder](#07--scope-ladder)
- [08 · Risk Register & Decisions](#08--risk-register--decisions)
- [09 · Repository Conventions](#09--repository-conventions)
- [10 · Credits & References](#10--credits--references)

---

## 01 · Doctrine

Seven rules that every technical decision must satisfy. If an approach breaks one of these, the approach changes — not the rule.

| # | Rule | Authority | Why it matters |
| --- | --- | --- | --- |
| **D1** | **One story clock.** Story, mission, and world progression advance on the host's save only. | Host | Guests must never corrupt or fork the campaign; the host keeps playing their save after the session ends. |
| **D2** | **Two independent builds.** Each player keeps their own character build, gear, abilities, and personal progression. | Per player | "Playing with my own progress" — a guest is not piloting the host's Jin. |
| **D3** | **One enemy pool.** Every enemy is a single shared entity: both players see the same enemy and damage the same health pool. | Host (authoritative) | No duplicate spawns, no desynced kills, no "I killed it on my screen" arguments. |
| **D4** | **Loot is a broadcast, not a drop.** When any player loots something, it is awarded to every player. | Shared / replicated | No loot competition, no racing to chests, no rollback on the guest. |
| **D5** | **Leveling is for everyone.** XP and level gains apply to all players, on top of their separate builds. | Shared / replicated | Both players grow together without merging characters. |
| **D6** | **One camera for cutscenes.** During cutscenes, all players share the host's view. | Host | Preserves cinematic framing, subtitles, and story beats; avoids two conflicting cameras. |
| **D7** | **Two Jin, two horses.** Each player controls their own character and their own horse. | Per player | Co-op must feel like two samurai riding into Tsushima together, not one body with a shadow. |
| **D8** | **Talk with Enter.** Press `Enter` in-game to open chat; messages reach everyone in the session. | Session | Coordination for missions, stealth, and cutscene waits. |

---

## 02 · Party & Save Model

The asymmetry is deliberate. The host owns the **world**; each player owns their **character**.

```
                       ┌──────────────────────────────┐
                       │     HOST  (Authority)        │
                       │  ┌────────────────────────┐  │
                       │  │ Host Save              │  │
                       │  │  • Story / acts        │  │
                       │  │  • Missions & tangles  │  │
                       │  │  • World state         │  │
                       │  │  • Enemy spawning      │  │
                       │  │  • Cutscene playback   │  │
                       │  └────────────────────────┘  │
                       │  + Host's own build & horse  │
                       └──────────────┬───────────────┘
                                      │  authoritative world state
                    ┌─────────────────┴─────────────────┐
                    ▼                                   ▼
        ┌───────────────────────┐         ┌───────────────────────┐
        │ GUEST (Player 2)      │         │ FUTURE: Guest 3, 4... │
        │  • Own build & gear   │         │  • Same contract      │
        │  • Own horse          │         │  • Same rules         │
        │  • Own local save     │         └───────────────────────┘
        │    (not the story     │
        │     authority)        │
        │  • Sees host's world  │
        │  • Damages host's     │
        │    enemy entities     │
        └───────────────────────┘
```

### What persists where

| Data | Host | Guest | Notes |
| --- | --- | --- | --- |
| Story / mission progress | ✅ Host save | ❌ Read-only mirror | Only the host's save advances. |
| World state (opened gates, cleared camps, collectibles spawned in world) | ✅ Host | Mirror | Driven by host save. |
| Enemy health, AI state, death | ✅ Authority | Replicated | Guest hits are validated against the host's entities. |
| Character build, armor, skills, cosmetics | ✅ Host's | ✅ Guest's own | Never merged. |
| XP / level-up events | ✅ Applied | ✅ Applied | Broadcast to all players. |
| Loot events | ✅ Applied | ✅ Applied | One pickup → all inventories. |
| Horse | ✅ Own | ✅ Own | Independently spawned and controlled. |
| Cutscene camera | ✅ Drives | 👁 Views host's | Guest input suppressed or locked to host timeline. |

> **Locked (Decision 1):** Guest character state persists as a **launcher-managed local profile** (separate from the host's save), keyed by username/ID. The exact file format/location is research-gated (see [Decisions](#08--risk-register--decisions), 1b).

---

## 03 · Launcher Blueprint

The launcher is the front door. It handles identity, save discovery, room creation/discovery, moderation, ready checks, and launching the game with the mod active.

### 3.1 First-Run Identity & Save Discovery

1. User enters a **username** — the name shown in rooms, chat, and the party list.
2. Launcher **automatically searches for the game's save** at the default save location.
3. User may **override the save location** manually (browse / paste path) at any time.
4. Save path is **validated** (exists, readable, recognizable save structure) and the UI shows valid / invalid with a clear reason.
5. User **browses for the game's `.exe`** in Settings so the launcher knows what to start.
6. All values are stored locally so subsequent launches skip setup.

### 3.2 Tab 1 — Host

| Element | Behavior |
| --- | --- |
| Create room | Opens a room on the local network that other players can discover and join. |
| Room password | Optional password required to join; enforced before the guest enters the room. |
| Player list | Shows everyone in the room with their username and ready state. |
| Per-player controls | **Kick**, **Mute**, **Ban** on each participant (host-only). |
| Room chat | Text chat in the lobby, shared by host and joined players. |
| Ready checks | Every player must mark themselves **Ready** before the host can start. |
| Host action | **Play** button in the bottom-right corner starts the co-op session. |

### 3.3 Tab 2 — Join

| Element | Behavior |
| --- | --- |
| Room browser | Lists rooms advertised on the **local network**. |
| Manual address | Field to type an IP/host + port directly (required for future remote play). |
| Password prompt | Enter the host's password when joining a protected room. |
| Room chat | Text chat with the host and other players in the room. |
| Ready state | Guest clicks **Ready**; the host sees the state update live. |
| Guest action | **Ready** button in the bottom-right corner (becomes **Not Ready** / toggleable). |

### 3.4 Tab 3 — Settings

| Field | Behavior |
| --- | --- |
| **Username** | Editable display name; required before hosting or joining. |
| **Save file location** | Auto-detected by default; user can point to a different folder/file; **live validity check** with status indicator. |
| **Game executable** | Browse button to select the game's `.exe`; path validated on selection. |
| *(Reserved)* | Connection port, network interface, language, launch options, log level. |

### 3.5 Bottom-Right Action State Logic

| Context | Button | Enabled when | Grayed out when |
| --- | --- | --- | --- |
| Host tab | **Play** | A room exists **and** all players in the room are Ready **and** local settings (username, save, exe) are valid | No room, any player not Ready, or invalid settings |
| Join tab | **Ready** | Connected to a room with a valid username and save | No room selected / not connected |
| Settings tab | *(none)* | — | — |

> **Locked (Decision 3):** Solo Play is allowed. The host may start a room alone (all players in room = host only, host Ready) for testing or to keep the session open. Play remains grayed when settings are invalid or any present player is not Ready.

### 3.6 Session Flow

```mermaid
flowchart TD
    A[Launcher start] --> B[Username + auto-detect default save]
    B --> C{Settings valid?<br/>save + exe}
    C -->|No| S[Settings tab: fix save path / browse exe]
    S --> C
    C -->|Yes| D{Choose role}
    D -->|Host| H[Create room + optional password]
    D -->|Join| J[LAN room list or manual address]
    H --> L[Lobby: player list, kick/mute/ban, room chat]
    J -->|Authenticated| L
    L --> R[All players toggle Ready]
    R -->|Host presses Play| G[Launcher starts game + mod attachment]
    G --> W[Shared session: host world authority, per-player builds]
    W --> C2[In-game chat via Enter]
    W --> X[Leave / disconnect -> return to lobby or exit]
```

---

## 04 · In-Game Systems Specification

Each system states its authority, what is replicated, and what "done" looks like. Acceptance criteria double as the test checklist for that feature.

### 4.1 World & Story Progression (Host Save)

- **Authority:** Host only. Main story, optional tales, side missions, world events, and collectible spawns follow the host's save.
- **Replication:** Mission state, objectives, checkpoints, and world changes stream to all players.
- **Done when:** Both players can complete a main mission, an optional tale, and a side mission together; quitting restores the host's save with correct progress and produces no writes to the guest's story state.

### 4.2 Enemy Synchronization

- **Authority:** Host owns enemy spawn, AI, health, and death.
- **Replication:** Spawn/despawn, transform, health/damage, stagger, alert/stealth state, and death.
- **Rules:** Guest attacks are sent as damage intents to the host; the host applies them to the single shared entity and broadcasts the resulting state. No player gets a private copy of an enemy.
- **Done when:** Both players see the same enemy at the same health; damage from either player is reflected on both screens; killing an enemy resolves once for everyone.

### 4.3 Character Builds & Personal Progression

- **Authority:** Per player. Each player has their own build, equipment, skills, stances, and cosmetics.
- **Replication:** Character presence, appearance, animation/pose, and action state so both players see each other in the world.
- **Done when:** Two visually distinct characters with different builds coexist; one player changing gear or skills does not alter the other's build.

### 4.4 Leveling & Loot (Shared Awards)

- **Authority:** Shared event stream; applied locally to each player's own character.
- **Rules:**
  - XP / level-up events fire for **all** players.
  - Any player looting a container, corpse, or pickup awards the loot to **all** players.
  - No duplicate pickup races and no "already looted by host" lockouts for the guest.
- **Done when:** Guest loots an item → host receives it; host loots an item → guest receives it; both level up from the same encounter without merging characters.

### 4.5 Horses

- **Authority:** Per player. Each player has their own horse entity, mounting state, and position.
- **Replication:** Horse presence, transform, mount/dismount, and gait.
- **Done when:** Both players can summon, ride, and dismount their own horses independently and see each other riding.

### 4.6 Cutscenes

- **Authority:** Host. Cutscene start/stop, timeline, and camera are host-driven.
- **Replication:** Cutscene trigger and playback position to all players; all players share **the host's view**.
- **Done when:** A cutscene triggered in the host's session plays the same shot on both screens and returns both players to gameplay in sync.

### 4.7 In-Game Chat

- **Trigger:** `Enter` opens chat; typing and sending broadcasts to the session.
- **Display:** In-game overlay with sender username, plus mute state from the launcher.
- **Done when:** Either player can press `Enter`, send a message, and see it on the other player's screen without pausing or breaking controller input.

### 4.8 Session Lifecycle & Moderation

- **Launcher room controls:** Kick, Mute, Ban (host only), password gate, ready state, lobby chat.
- **Ban/mute scope:** Ban list is **persistent per host profile** (local launcher config) with unban support; Mute is session-scoped.
- **In-session:** Player join/leave notifications, host migration policy (TBD), reconnect behavior (TBD), clean shutdown with no save corruption.
- **Done when:** A host can remove or mute a player, banned players stay banned across rooms until unbanned, both players can leave cleanly, and the host's save remains playable solo afterward.

### 4.9 Host Teleport Menu

- **Authority:** Host only (menu visible and actionable by the host; server/host validates every teleport request).
- **Menu actions:**
  - **Teleport player to me** — moves a selected player to the host's position.
  - **Teleport to player** — moves the host to a selected player's position.
- **Replication:** Teleport result is applied to the authoritative player position and replicated to all clients; both views settle at the same location.
- **Safety:** Disabled or gated during cutscenes, forced mission states, or transitions where a teleport would break scripting (TBD after research).
- **Done when:** Host can pull a stuck guest to themselves and can jump to a guest's location; both players see the moved character at the correct position with no desync.

### 4.10 Player Presence & HUD

- **Authority:** Per player for health/name state; UI is rendered locally from replicated player state.
- **Overhead (world space):** Each player has their **name** and **health bar** displayed above their character.
  - Fades out / reduces visibility as distance increases (readability up close, no clutter at range).
- **Screen-side HUD:** Other players' **name and health** are also shown on the side of the screen for quick awareness regardless of camera direction.
- **Replication:** Name, current health, max health, alive/downed state, and distance-relevant visibility.
- **Done when:** You can identify who a distant ally is, see their health above them up close, watch the overhead fade as they move away, and still track their health/name from the side HUD during combat.

---

## 05 · Campaign Stages

Status legend: `⬜ Not started` · `🔄 In progress` · `✅ Complete` · `⛔ Blocked`

This is a **gate-based** roadmap: each stage ends with a verifiable exit condition before the next begins.

### Stage 00 — Charter & Research 🔄 *(exit gate ✅ met 2026-12-28)*

- [x] Lock down the public blueprint (this README).
- [x] Initial local game recon (read-only) — verified on 2026-12-25:
  - Install (user-provided cracked build): `Ghost of Tsushima DIRECTOR'S CUT` build folder, main exe `GhostOfTsushima.exe` (x64, FileVersion `1053.3.0612.1334`, 29,321,336 bytes).
  - Launch chain observed: `EOSAuthLauncher.exe` (Online-Fix.Me v1.1.0.0) launches `GhostOfTsushima.exe` with Epic/EOS args (`-epicapp`, `-epicsandboxid`, `-AUTH_TYPE=exchangecode`, etc.).
  - DLL surface: `winmm.dll` = Online-Fix DllLoader (loads `OnlineFix64.dll` via `dlllist.txt`); `version.dll` = DLSS Enabler 4.7.11.0; EOS/PSPC SDK DLLs present. **Proxy-DLL slot conflicts are a risk.**
  - Engine/AC: `um scan` reports unknown native engine (proprietary Sucker Punch/Nixxes PC port), no anti-cheat detected.
  - Saves confirmed: `%USERPROFILE%\Documents\Ghost of Tsushima DIRECTOR'S CUT\<profile-id>\` (`auto.sav`, `manual_XXXX.sav`, `backup_XX.sav`, `user.sav`, binary format). AppData also has `Sucker Punch Productions\Ghost of Tsushima DIRECTOR'S CUT\user.pso` and CRS data.
- [x] Initial Nexus ecosystem recon: active mod scene (GoT Mod Launcher d3d12 proxy, MeshHooker/TextureHooker, GoT Extractor/Blender toolkit, Vortex PSARC/save mods, runtime mod menus like Simple Mod Menu / Master Thyself / Tsushima Advanced Configurator). Confirms runtime hooking/injection is feasible on PC build.
- [x] PE/import + string recon (read-only, 2026-12-25):
  - `GhostOfTsushima.exe` imports `WINMM.dll` and `VERSION.dll` (both occupied in this build); no static `d3d12.dll`/`dxgi.dll` import, but strings show dynamic d3d12/dxgi loading (possible `d3d12.dll` proxy slot). Exports 359 Wwise/AK symbols (`ship_epic.exe`).
  - Major signal: Legends/network strings present (`IS_NETWORK_HOST/CLIENT`, `LegendsSessionInfo`, lobby/party/matchmaking, `RemoteSpawnRequest/Response`, `SpawnProxy/UnspawnProxy/SpawnAttach`, `SteamNetworkingSockets_LibV12`) alongside campaign markers (`GHOSTSINGLEPLAYR`, `CampaignMode`). Reuse for story co-op is unproven.
- [x] Initial loader strategy (build-specific): prefer **launcher-managed injection** that preserves the `EOSAuthLauncher.exe -> GhostOfTsushima.exe` arg chain; `d3d12.dll` proxy is the main alternative; avoid occupied `winmm.dll`/`version.dll` slots.
- [x] Initial Coop Anything / Universal Modder fit check: both are reference workflows/toolkits, not GoT drop-in co-op runtimes. Use as process/reference; GoT-specific hooks + host-authoritative sync remain custom (transport decision still open).
- [x] Prototype safe loader path for this build (2026-12-25): launcher-managed injection verified end-to-end via `EOSAuthLauncher.exe` -> `GhostOfTsushima.exe` using a harmless probe DLL; coexistence confirmed with Online-Fix `WINMM.dll`/`OnlineFix64.dll`, DLSS Enabler `VERSION.dll`, EOS SDK, and System32 `d3d12.dll`/`dxgi.dll`. Launcher-to-child delay ~55–60s measured.
- [x] Initial RE pass with project-local `rizin` 0.9.1 + `tools/xref_scan.py` (2026-12-25): located condition/fact registration code (`LOCAL_HERO`, `LOCAL_HERO_POS`, `CURRENT_WORLD`, `IS_NETWORK_HOST/CLIENT`, horse facts), in-engine network packet registration function (`0x140863D60`, 64-byte entries; `RemoteSpawnRequest/Response` etc.), and NxSave I/O functions (`0x140478701`, `0x140479661`, `manual_%04i` xrefs). Runtime probe (2026-12-25) confirmed the packet registry global `0x143481850` is NULL in single-player (Legends-only until a session exists) and the `0x1418D8D20` condition string slot is an init-time temporary, not a persistent blackboard pointer — both leads still need deeper RE.
- [ ] [BLOCKED - no Steam files] Confirm Steam/Epic legit launch differences (same exe/version family?).
- [ ] Reverse-engineer basics: player entity, NPC/enemy list, damage application, mission/story state, cutscene state (2026-12-28: 183 named fact descriptors mapped at `0x1418D89F0` + 0x88 stride with `tools/fact_init_scan.py`; save structure boundaries and value-slot decode follow in Stage 01/02).
- [x] Map save/profile format boundaries for guest profile (Decision 1b, 2026-12-28): `.sav` payloads are encrypted/authenticated (`mbedtls`/`BCrypt`); guest progression uses a launcher-managed JSON profile, no `.sav` parsing.
- [x] Decide architecture route (Decisions 1b, 5, 7 locked 2026-12-28 in §08; evidence in `research/game-recon/stage00-recon.md`).
- **Exit gate:** A written, evidence-backed architecture decision; no assumption left unverified. ✅ Met 2026-12-28 (Steam/Epic parity remains a tracked blocked follow-up; gameplay hook targets continue in Stage 01/02).
- **Evidence:** `research/game-recon/stage00-recon.md`, `research/game-recon/um-scan.txt`, `research/game-recon/ghostoftsushima-imports.json`, `tools/pe_scan.py`, `tools/xref_scan.py`, `tools/fact_init_scan.py`, `src/hook/blackboard_probe.cpp`, `src/hook/got_coop_hook.cpp`, `tools/dev_launcher/prototype_launcher.py`.

### Stage 01 — Game Recon & Toolchain ✅

- [x] Identify game version, executable, loader/injection route, and anti-cheat status (see Stage 00 evidence).
- [x] Build a minimal "hello world" probe DLL and verify it loads in the real game via launcher-managed injection (2026-12-25; harmless log-only DLL, no hooks/patches).
- [x] Establish a safe, isolated test environment (2026-12-25): real save backed up to gitignored `research/_local/backup-save-real/`; sandbox profile at `research/_local/sandbox-profile/` launched via `--env USERPROFILE=... APPDATA=... LOCALAPPDATA=...`. Game log confirmed `Game directory: <sandbox>\Documents\Ghost of Tsushima DIRECTOR'S CUT\`; real save untouched across all test launches.
- [x] First real runtime probe (read-only, `src/hook/got_coop_hook.cpp`): ASLR-aware (`DYNAMIC_BASE|HIGH_ENTROPY_VA`) base/RVA logging, packet-registry/condition-globals inspection, and optional heap scan (`GOT_COOP_SCAN=1`) via `ReadProcessMemory`. Confirmed live `IS_NETWORK_HOST` fact slot and NxSave strings at runtime; packet registry exists but is inactive in Story single-player.
- [x] Static RE map (2026-12-26): NxSave vtable identified (`0x141105A00`) with WRITE/READ/REMOVE/INFO/FIND/BACKUP entry points; WRITE gate at `0x140479620` is the prime host-only save-authority choke point.
- [x] NxSave runtime ABI + first functional guest save guard (2026-12-27): 6-arg MS-x64 signature confirmed via `src/hook/nxsave_trace.cpp` (READ has a 5th stack arg `uint64_t* bytesReadOut`; `name` is a C string). `src/hook/nxsave_guard.cpp` with `GOT_COOP_ROLE=guest` blocks WRITE/REMOVE/BACKUP (returns NxSave success `0` with no disk I/O) while allowing READ/INFO/FIND; sandbox verified 31 writes blocked, `manual_0004.sav` never created, game responsive, and host role still saves/deletes normally.
- [x] Identify save format and hook targets via RE pass (2026-12-28): NxSave vtable `0x141105A00` + 6-arg ABI + encrypted `.sav` header boundary; 183 named fact descriptors at `0x1418D89F0` (0x88 stride) reconstructed statically and confirmed at runtime.
- **Exit gate:** Launcher can start the game with the mod attached; a harmless hook is observable in logs. ✅ Met (loader + isolated save + read-only runtime probe + guest NxSave guard verified).

### Stage 02 — Vertical Slice: Two Players, One Enemy 🔄

- [x] Launcher identity (optional username, shown in top bar), save detection/validation, exe browse — `src/launcher_rust/src/config.rs`, `pages.rs`.
- [x] LAN room create/join, password, ready state, lobby chat, kick/mute/ban — `src/launcher_rust/src/lan.rs`, `ui.rs`, `pages.rs`.
- [x] Role-aware game launch + mod attachment (`GOT_COOP_ROLE=host|guest`) — `src/launcher_rust/src/inject.rs`.
- [ ] Two player characters visible to each other + one shared enemy with host-authoritative damage. (2026-12-28: 45 live fact-getter thunks decoded to global state variables — `CURRENT_WORLD` `0x141802448`, `LOCAL_HERO_POS` `0x141EDC048`, `IS_NETWORK_HOST` `0x1434D9201`, `IS_NETWORK_CLIENT` `0x1434D9203`, health/context field offsets — `research/game-recon/fact-getters.md`.)
- **Exit gate:** Two machines on LAN enter a session, both hit and kill the same enemy.

### Stage 03 — Save Authority & Story Sync ⬜

- Host save as the single story clock; guest receives mission/world state.
- Verify no story writes occur on the guest.
- **Exit gate:** A story checkpoint and a mission objective complete together and persist only in the host's save.

### Stage 04 — Shared Progression & Loot ⬜

- Per-player build isolation + shared XP/leveling.
- Loot broadcast to all players on any single pickup.
- **Exit gate:** Guest loots → host receives; both level up; builds stay separate.

### Stage 05 — Presentation Parity ⬜

- Two independently controlled horses replicated between players.
- Host-view cutscene synchronization.
- In-game `Enter` chat overlay.
- Player presence HUD: name + health bar above each player (fades with distance) and other players' name/health on the side of the screen.
- Host teleport menu: teleport a player to host, or teleport host to a player.
- **Exit gate:** Both ride separate horses, watch the same cutscene camera, chat in-game, read each other's health/name overhead and on the side HUD, and use host teleports without desync.

### Stage 06 — Full Content Pass ⬜

- Main campaign, every optional tale, every side mission, and world activities tested in co-op.
- Mission-specific edge cases (stealth, companions, towers, duels, radial menus, fast travel, checkpoints, reloads).
- **Exit gate:** Full playthrough from start to credits with two players, plus a side/optional content sweep.

### Stage 07 — Launcher Polish & Session Hardening ⬜

- LAN discovery reliability, manual address UX, validation messages, error recovery.
- Disconnect/reconnect, host leave behavior, ban persistence, mute enforcement in-game.
- **Exit gate:** Clean recovery from guest disconnect, launcher restart, and bad network conditions without save damage.

### Stage 08 — Release Preparation ⬜

- Packaging, install instructions, credits and disclosures, Nexus Mods page (if released there).
- Safeguards: never ship game files or copyrighted assets; backup prompts before touching saves.
- **Exit gate:** Fresh-machine install guide produces a working two-player LAN session.

### Stage 09 — Beyond LAN ⬜ *(future)*

- 3+ players while preserving the host-authoritative contract.
- Port forwarding / direct external hosting, NAT traversal, optional relay.
- **Exit gate:** Remote sessions work without LAN; party size scales without breaking D1–D8.

---

## 06 · Research Queue

Nothing here is assumed to work yet — these are the leads to investigate in Stage 00–01, in the order they will be evaluated.

| Lead | Reference | What we need from it |
| --- | --- | --- |
| **Universal Modder** | https://github.com/rehan-remade/universal-modder | Whether it provides a usable route for game-agnostic co-op / mod integration, and its actual requirements. |
| **Coop Anything** | https://github.com/cranebeaker/coop-anything#quick-start | Its quick-start architecture, host/guest sync model, and how much of the sync contract it can carry for this game. |
| **Reverse Engineer Anything (REA)** | Skill / REA workflow | Decompiling or inspecting the game's binaries, save structures, and runtime state where documentation is absent. |
| **Nexus Mods** | https://www.nexusmods.com/ | What existing *Ghost of Tsushima* modders use for injection, scripting, save editing, and multiplayer-adjacent features; compatibility and load-order lessons. |
| **Game save & runtime** | Local install (not yet inspected) | Default save path, save format/validation rules, executable version, loader compatibility, anti-cheat behavior. |

Research outputs must record exact game version, tool versions, and what was actually verified — so findings survive game patches.

---

## 07 · Scope Ladder

| Tier | Scope | Status |
| --- | --- | --- |
| **Now** | 2 players, local network only, host save authority, per-player builds, shared enemies/loot/leveling, two horses, host-view cutscenes, in-game `Enter` chat, host teleport menu, player name/health HUD (overhead + screen-side), 3-tab launcher with room controls | Target v1.0 |
| **Next** | 3+ players, reconnect/host-leave handling, hardened moderation, wider content QA | Post-v1.0 |
| **Later** | Port forwarding / self-hosted remote rooms, manual address as a first-class path, optional matchmaking | Future |

---

## 08 · Risk Register & Decisions

### Risks

| Risk | Impact | Mitigation direction |
| --- | --- | --- |
| Game executable is patched and offsets/signatures move | High | Prefer version-tolerant hooks; record exact version per build; keep research notes dated. |
| Anti-cheat or integrity checks block injection | High | Determine early in Stage 01; evaluate user-approved local-only approaches before committing architecture. |
| Save tampering or concurrent writes corrupt the host save | Critical | Host-only writes, automatic backup before launch, test exclusively on copies. |
| Guest character progression has no clean persistence slot | High | Launcher-managed profile is locked (Decision 1); storage format remains research-gated until save/character structure is known. |
| Cutscene camera cannot be shared cleanly | Medium | Host timeline + guest view lock; define fallback (e.g., skip/vote) if forced camera desyncs. |
| Enemy AI diverges between clients | Medium | Host-authoritative simulation with frequent state snapshots; guest renders interpolated state. |
| Loot duplication or missed awards on packet loss | Medium | Acknowledged loot events with idempotent award IDs. |
| LAN discovery fails on some Windows network profiles | Low/Medium | Manual address field from day one; clear firewall guidance. |

### Locked decisions

| # | Decision | Choice | Rationale / note |
| --- | --- | --- | --- |
| 1 | Guest persistence | **Launcher-managed local profile per guest** (separate from host save), keyed by username/ID. Load on join; never write guest progression into the host's story save. | Satisfies D2 (own progress) and D1 (host owns story). *(2026-12-25)* |
| 1b | Guest profile storage format | **Launcher-managed JSON profile** (username/ID keyed), independent of game `.sav` format. | Sandbox `.sav` payloads are encrypted/authenticated (`mbedtls`/`BCrypt`); parsing them is unnecessary for co-op. *(2026-12-28)* |
| 2 | Guest identity / appearance | **Baseline: second Jin model (distinct/copy) + own horse.** Configurable skin/model is a later cosmetic option if recon proves it feasible. | Satisfies D7; distinct non-Jin model is a research-gated upgrade. *(2026-12-25)* |
| 3 | Empty room Play | **Allowed.** Host may start solo (host-only room, host Ready) for testing or to keep session open. Play stays grayed when settings are invalid or any present player is not Ready. | No conflict with D1–D8; useful for testing. *(2026-12-25)* |
| 4 | Ban scope | **Persistent local ban list per host profile** (launcher config), with unban support. Mute remains session-scoped. | Bad-actor control without touching game files. *(2026-12-25)* |
| 5 | Network transport & protocol | **Own lightweight LAN TCP/JSON protocol between launcher and hook processes; host authoritative.** No EOS/Legends session dependency; sync via named game facts (183 descriptors at `0x1418D89F0`, 0x88 stride) + gameplay hooks, with NxSave vtable `0x141105A00` as the save boundary. | Legends packet registry is inactive in Story single-player; cracked/EOS build cannot rely on EOS services; named facts give a version-tolerant, host-owned state surface. *(2026-12-28)* |
| 6 | Distribution | **Dev: source + local build. Release: packaged launcher + hook; Nexus Mods as public distribution channel when stable.** | Fast iteration now, one-click install later. *(2026-12-25)* |
| 7 | Injection/load route & integrity constraints | **Launcher-managed injection** preserving `EOSAuthLauncher.exe -> GhostOfTsushima.exe` + `GOT_COOP_ROLE=host|guest`; no `winmm.dll`/`version.dll` proxy (occupied), no `d3d12.dll` proxy needed. | Verified in real game with coexistence (Online-Fix, DLSS, EOS, d3d12), no anti-cheat, and functional NxSave guest guard. *(2026-12-28)* |

### Open decisions (research-gated)

| # | Decision | Why it waits | Evidence needed | Gate |
| --- | --- | --- | --- | --- |
| 2b | Distinct non-Jin guest model | Engine/model support unknown. | Runtime entity/model spawn tests after hook works. | Stage 01/02 |
| 8 | Steam/Epic legit launch parity | No legit Steam files available locally (blocked). | Launch-chain and version comparison against legit install. | Post-Stage 02 |

---

## 09 · Repository Conventions

- **One living document.** Everything known and planned lives in this `README.md` — no per-feature or per-phase doc files. When a stage completes, update its status and exit-gate notes here.
- **No game files or copyrighted assets** are committed at any point.
- **Never commit personal saves, usernames, passwords, or tokens.**
- **Project-local tooling only.** Do not install project tools/SDKs/dependencies to `C:`. All tools, cloned references, SDKs, and build artifacts used by this project live inside this repo folder (`tools/`, `research/`, etc.).
- Stage updates should briefly record what was verified, against which game version, and on which date.

---

## 10 · Credits & References

- **Game:** *Ghost of Tsushima* (Sucker Punch Productions / Nixxes Software).
- **Tooling under evaluation:** [Universal Modder](https://github.com/rehan-remade/universal-modder), [Coop Anything](https://github.com/cranebeaker/coop-anything#quick-start), Reverse Engineer Anything (REA), [Nexus Mods](https://www.nexusmods.com/).
