# Design Proposal: Pre-Install Anti-Cheat Guard

> [!IMPORTANT]
> **Status:** **Implemented (Option B — Mandatory Warning Modal + Backend Enforcement).** Originally designed for the `v1.x` C++/WebView2 launcher and carried forward into the current native **Rust (`launcher-rs/`)** implementation: when anti-cheat artifacts are detected, the launcher displays a warning badge, drawer alert, and mandatory confirmation modal before installation, and skips flagged games in `Update All` unless explicitly confirmed.
>
> *Note: File paths (`src/game_scanner.h`, `ui/app.js`, `POST /api/install`) below reflect the original `v1.x` design document.*

## 1. Overview & Threat Model

NoExcuse-FG and NoExcuse-SR deploy DX12 proxy DLLs and runtime hooks that are strictly intended for **single-player games**. Installing them into online/multiplayer games protected by anti-cheat can trigger account bans.

The proposed **Anti-Cheat Guard** performs a lightweight, local, filename-only scan during game discovery and prior to installation/update so users cannot accidentally install into detected anti-cheat-protected folders.

### Limitations (Threat Model)
- **Best-effort heuristic only:** It cannot detect server-side-only anti-cheat, launcher-side anti-cheat stored outside `g.rootDir`, or anti-cheat drivers already running externally with no local artifacts in the game folder.
- A clean scan does **not** guarantee a game is safe for online play.

---

## 2. Detection Mechanism (`src/game_scanner.h`)

### Scan Scope
- Bounded breadth-first scan of `g.rootDir` (max depth `4`) and `g.dllDir` during `inspectFfxInDir()` (or a dedicated helper `scanAntiCheatArtifacts(GameEntry& g)`).
- Respects `wutil::isExcludedPath()` and skips unrelated large asset folders (`movies`, `paks`, `textures`, `assets`, etc.), while **explicitly not skipping** anti-cheat subdirectories.
- Filename/directory-name matching only (zero file content reads, zero hashing) for negligible scan overhead.

### Candidate Signatures

| Vendor / System | Directory & File Patterns (case-insensitive) |
| :--- | :--- |
| **Easy Anti-Cheat / EOS** | `EasyAntiCheat/`, `EasyAntiCheat_EOS/`, `EasyAntiCheat_EOS_Setup.exe`, `EasyAntiCheat*.dll`, `EasyAntiCheat*.exe`, `EasyAntiCheat*.sys`, `start_protected_game.exe` |
| **BattlEye** | `BattlEye/`, `BEService*.exe`, `BEClient*.dll`, `BEDaisy.sys` |
| **Riot Vanguard** | `vgk.sys`, `vgk*`, `vgc.exe`, `vgtray.exe` |
| **EA Anticheat / Javelin** | `EAAntiCheat.GameServiceLauncher.exe`, `EAAntiCheat*.dll` |
| **RICOCHET** | `randgrid.sys`, `atvi-randgrid*` |
| **Other PC Anti-Cheats** | `GameGuard/`, `GameMon*.des`, `x3.xem`, `denuvo-anti-cheat*`, `ACE-BASE.sys`, `SGuard*` |

### Data Model (`GameEntry` & `gameToJson()`)
Add three fields to `scanner::GameEntry` in `src/game_scanner.h` and expose them in `gameToJson()` (`src/launcher_main.cpp`):
- `bool antiCheatDetected = false;`
- `std::vector<std::string> antiCheatVendors;` (deduplicated vendor labels, e.g. `"Easy Anti-Cheat"`, `"BattlEye"`)
- `std::vector<std::string> antiCheatMatches;` (relative paths capped, e.g. max 10 entries)

---

## 3. Enforcement & Policy Options (`src/launcher_main.cpp` + `ui/app.js`)

Enforcement **must live in the backend** (`POST /api/install` and `POST /api/update-all`), not solely in the UI, so scripts or stale UI states cannot bypass it.

### Selected Policy: Option B (Mandatory Warning Modal + Backend Enforcement)

| Option | Behavior | Pros / Cons |
| :--- | :--- | :--- |
| **Option A — Hard Block by Default** | Disable `#btnDoInstall` in UI and return HTTP `403` from `POST /api/install` when `antiCheatDetected == true`, unless an explicit per-game `"Allow offline/single-player override"` toggle is enabled by the user (e.g., for games like *Elden Ring* where EAC can be disabled offline). `POST /api/update-all` always skips flagged games unless previously overridden. | Strongest accidental-ban protection; still supports legitimate offline single-player workflows. |
| **Option B — Mandatory Confirmation Modal *(Implemented)*** | Keep `#btnDoInstall` clickable, display a prominent red warning modal listing exact matched paths, and require a checkbox + confirmation before calling `POST /api/install` with `acknowledgeAntiCheatRisk: true`. Backend rejects requests missing that flag with HTTP `403` (`ANTI_CHEAT_CONFIRM_REQUIRED`), and `POST /api/update-all` skips flagged games unless confirmed. | Matches maintainer decision; warns clearly while keeping final confirmation with the user. |

### Audit Logging
Log every detection and any user override/acknowledgement to `launcher.log` via `appLog()` (game name, matched vendors/paths, timestamp, and action taken).

---

## 4. UI/UX Design (`ui/app.js`, `ui/index.html`)

- **Library Card Badge:** Show a compact warning badge (e.g., `AC`) on game cards where `antiCheatDetected === true`.
- **Install Drawer Alert Box:** Above the `NoExcuse-FG` / `NoExcuse-SR` checkboxes, render a high-contrast danger callout listing `antiCheatVendors` and `antiCheatMatches`.
- **Localization (TR / EN):**
  - **TR:** *"Anti-Cheat izi tespit edildi (<vendors>). Bu oyun için çevrimiçi yasaklanma riski vardır."*
  - **EN:** *"Anti-Cheat artifacts detected (<vendors>). Online play carries a high risk of account ban."*

---

## 5. False Positives, Edge Cases & Performance

- **Offline-capable titles:** Games such as *Elden Ring* ship EAC files on disk even when launched offline with EAC disabled; Option A's per-game override accommodates this cleanly without weakening the default.
- **Uninstall remnants:** Empty or leftover `EasyAntiCheat/` directories may trigger a warning; showing exact matched paths lets users inspect and verify why a game was flagged.
- **Performance:** Only checks entry filenames within depth `4`, keeping scan time minimal alongside the existing `findFfxDllDirRecursive()` BFS pass.

---

## 6. Verification Plan (Post-Approval)

Once approved and implemented, test against synthetic temporary directories containing:
1. `EasyAntiCheat/EasyAntiCheat_EOS_Setup.exe` — detected as Easy Anti-Cheat; blocked by backend without override/acknowledgement.
2. `BattlEye/BEService_x64.exe` — detected as BattlEye; skipped by `POST /api/update-all`.
3. `vgk.sys` — detected as Riot Vanguard.
4. Clean single-player game folder with only `amd_fidelityfx_framegeneration_dx12.dll` — `antiCheatDetected == false`, installs normally.
5. `POST /api/install` called directly without override/acknowledgement on a flagged game — returns HTTP `403`.
