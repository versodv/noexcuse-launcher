# NoExcuse Launcher

> **NoExcuse Ecosystem:** **Launcher** · [NoExcuse-FG (2×–6× Frame Gen)](https://github.com/versodv/noexcuse-fg) · [NoExcuse-SR (FSR4+ / FSR4-)](https://github.com/versodv/noexcuse-sr) · [Troubleshooting & FAQ](docs/TROUBLESHOOTING.md)

**One app to install, update, and configure [NoExcuse-FG](https://github.com/versodv/noexcuse-fg) and [NoExcuse-SR](https://github.com/versodv/noexcuse-sr) for all your games.**

[![Latest Release](https://img.shields.io/github/v/release/versodv/noexcuse-launcher?label=Release&color=ff4ca6)](https://github.com/versodv/noexcuse-launcher/releases/latest)
[![License: Source-Available](https://img.shields.io/badge/License-Source--Available%20(All%20Rights%20Reserved)-orange.svg)](README.md#license)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6)](README.md)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/umutcancil)

> [!IMPORTANT]
> **License (Source-Available — All Rights Reserved):** Building from source for your own **personal use is allowed**. Redistributing the source code, modified versions, or compiled binaries is **prohibited**.

> [!CAUTION]
> **Single-Player Games Only:** Do not install NoExcuse-FG or NoExcuse-SR into online/multiplayer games protected by Anti-Cheat (EAC, BattlEye, Ricochet, Vanguard, VAC, etc.).

---

## What Is NoExcuse Launcher?

Instead of manually copying DLLs, editing `.ini` files, or tracking GitHub updates game by game, **NoExcuse Launcher** brings everything into one clean Windows app:

- **Finds your games automatically** across Steam, Epic Games, GOG, Xbox/Game Pass, EA, Ubisoft, and any custom folders you add.
- **Installs & updates with one click** — downloads the latest NoExcuse-FG and NoExcuse-SR releases from GitHub, verifies every file with SHA-256, and backs up your original game files safely.
- **Restores everything cleanly** whenever you want to uninstall a mod from a game.
- **Checks compatibility automatically** so you can immediately see whether a game's FG + SR setup supports the unified in-game `[Home]` menu (ABI v1) or needs an update.

---

## Quick Start (3 Steps)

1. **Download:** Grab the latest `NoExcuseLauncher-Setup-v<version>.exe` from [Releases](https://github.com/versodv/noexcuse-launcher/releases/latest).
2. **Install:** Run the setup (no administrator rights needed). It creates Desktop & Start Menu shortcuts and can be uninstalled anytime from Windows Apps & Features.
3. **Pick a Game & Click Install:** Open the launcher, click any detected game, choose **NoExcuse-FG**, **NoExcuse-SR**, or both, and click **Install / Update**.

---

## Everyday Features

### Game & Mod Management
- **Easy Settings Editor:** Change Frame Gen mode (`DFG / Auto`, `2×–6×`), VRR cap, overlay theme, hotkeys (`Home` / `PageUp`), RDNA 2 speed profiles, and SR mode (`FSR4+` / `FSR4-` / `FSR4- Lite`) + RCAS sharpness without touching `.ini` files.
- **Update All:** Keep every modded game up to date in a single click, plus built-in **Self-Update** for the launcher itself.
- **Protected Folders Supported:** Automatically prompts for Windows permission (UAC) only when a game is installed inside a protected folder like `Program Files`.

### Personalization
- **8 Built-In Themes + Custom Accent:** Switch between `Vice Sunset`, `Fluent Glass`, `Tactical HUD`, `Minimal OLED`, `Compact Pro`, `Classic`, `Crimson`, and `Minimal Light` (with optional bidirectional overlay theme sync), adjust glass blur & opacity, and toggle **Turkish / English**.
- **Per-Game Customization:** Rename games, **pin favorites** to the top, **hide** games you don't need, set custom `.exe` / launch arguments, and pick your own **poster** or **hero banner** artwork.
- **Desktop Convenience:** Remembers window size & position, supports minimizing to the **System Tray**, optional **Start with Windows**, and quick shortcuts (`Ctrl+F` search, `Esc` close, `F5` rescan).

### Diagnostics & Maintenance
- **One-Click Support Bundle (`.zip`):** Collects your system summary, launcher log, and game FG/SR logs & configs into a single ZIP ready to attach to a bug report.
- **Cache & Disk Cleaner:** See how much disk space downloaded packages, shader caches, and cover art use, and clean old versions safely without deleting your custom covers.
- **Profile Backup & Templates:** Save a global default FG/SR template to apply across games, or export/import your entire launcher setup as JSON.

---

## Requirements

- **Windows 10 or Windows 11 (64-bit)**
- Microsoft Edge WebView2 Runtime *(pre-installed on Windows 11; automatically falls back to Edge app mode if missing)*

### Supported Games
- **DirectX 12 + Native AMD FSR 3.1+ (FidelityFX API):** Games must run in **DX12** mode and ship AMD's FidelityFX DX12 API (`amd_fidelityfx_framegeneration_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll`, `amd_fidelityfx_dx12.dll`, or `amd_fidelityfx_loader_dx12.dll`).
- **In-Game Setting Required:** Enable **FSR Frame Generation** (for NoExcuse-FG) and/or **FSR Upscaling** (for NoExcuse-SR) in the game's graphics settings — the in-game `[Home]` menu only activates once the game initializes FidelityFX DX12.
- **DLSS-Only / Legacy FSR 3.0 Games (e.g., Palworld):** Games without native FSR 3.1+ support (or games that default to DX11) will not load NoExcuse directly; they require **DirectX 12** (e.g., `-dx12` launch option) and a bridge such as **OptiScaler**.

### Official AMD FSR DLLs & First-Time Shader Compilation
- **Your own official AMD FSR DLLs are required:** Neither NoExcuse-FG nor NoExcuse-SR distributes AMD binaries, neural weights, or derived shaders. Their installers automatically locate your local official AMD DLLs (`4.0.2.4555` for FG, `4.1.2.4555` for SR) or offer to download the official AMD FidelityFX SDK `v2.4.0`.
- **One-time local shader compilation:**
  - **NoExcuse-SR:** Compiles 384 unified shaders once into `%LOCALAPPDATA%\FSR412_RDNA3_Opt\` on RDNA 3 / RDNA 2 (~1–2 minutes; shared cache avoids ~70 MB per-game duplication). On **RDNA 4 (`RX 9000`)**, shader compilation is automatically skipped.
  - **NoExcuse-FG:** No shader build is required on RDNA 4 (native FP8). On RDNA 3/3.5 and RDNA 2, local shader packs are built once into `%LOCALAPPDATA%\RDNA3-MLFG\`.

### Supported Hardware & Behavior on Unsupported GPUs
- **Supported GPUs:**
  - **AMD RDNA 4 (`RX 9000`):** Full **NoExcuse-FG** + **NoExcuse-SR** support. Installing NoExcuse-SR automatically via the launcher on RX 9000 GPUs is completely safe — it automatically runs in **Native FP8 passthrough** (skipping RDNA 2/3 shader patching) while still upgrading **FSR 3.1 → FSR 4.1.2** and providing live **RCAS** sharpness control (`FSR4-` / `FSR4- Lite` modes are RDNA 2/3-only).
  - **AMD RDNA 3 / 3.5 (`RX 7000` & handheld APUs):** Full **NoExcuse-FG** + **NoExcuse-SR** (`FSR4+`, `FSR4-`, `FSR4- Lite`, RCAS).
  - **AMD RDNA 2 (`RX 6000`):** **NoExcuse-FG** + **NoExcuse-SR** (SR's RDNA 2 backend has not yet been benchmarked on physical RDNA 2 hardware).
- **Other GPUs (NVIDIA, Intel, pre-RDNA 2 AMD):**
  - *Launcher (`src/launcher_main.cpp`):* Queries the primary DXGI adapter (`detectGpuName()`) for display and logging only; it does **not** block installation on unsupported GPUs.
  - *NoExcuse-SR (`src/fsr412_transpiler.cpp` / `src/proxy_dll.cpp`):* First-time setup aborts on non-AMD GPUs (`ERROR: No AMD GPU adapter found`) and fails on AMD GPUs lacking FSR 4.1.2 INT8 target shaders; at runtime without a valid shader cache, the proxy falls back to stock passthrough.
  - *NoExcuse-FG (`src/wrapper.cpp` `detectGpuPath()`):* Falls back to `GpuPath::RDNA2_SWM` (SM 6.6 Software-WMMA) when AMD's `AmdExtD3DCreateInterface` probe fails. This fallback is **untested and unsupported** on non-AMD or pre-RDNA 2 GPUs.

---

## Security & Verification

- **What SHA-256 verification guarantees:** When downloading packages or launcher updates, `src/updater.h` fetches `SHA256SUMS.txt` from the GitHub release and verifies the file using Windows CNG SHA-256. This detects corrupted or truncated downloads and rejects mismatched files.
- **What it does NOT guarantee:** Because `SHA256SUMS.txt` is hosted in the same GitHub release and binaries are not Authenticode-signed, SHA-256 verification does **not** protect against a compromised GitHub account, CI pipeline, or release where both files were modified together. Additionally, if a release omits `SHA256SUMS.txt` or it cannot be fetched, the launcher logs `[INFO]` and proceeds rather than failing closed.
- **Anti-Cheat Warning Guard (best-effort):** During scanning, the launcher checks game folders for common anti-cheat filenames (`EasyAntiCheat`, `BattlEye`, `Riot Vanguard`, `EA Anticheat`, `RICOCHET`, `GameGuard`, etc.). Flagged games show a warning badge and require explicit checkbox confirmation in a modal (enforced with HTTP `403` in `POST /api/install` and skipped in `Update All` unless confirmed; see [docs/design/anticheat-guard.md](docs/design/anticheat-guard.md)). This heuristic cannot detect server-side or external-only anti-cheat.
- **Planned:** Cryptographically signed releases / signed manifest verification and fail-closed checksum enforcement (**Planned**).

---

## Screenshots

`TODO` — Screenshots (Library view, Game Install drawer, FG/SR Settings editor, Diagnostics tab) will be added in [docs/screenshots/](docs/screenshots/).

---

## Building from Source (Optional — Personal Use Only)

Requires **MinGW-w64** (`w64devkit` with `g++`, `windres`, and `objdump`):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

Outputs are placed in `dist\`:
- `NoExcuseLauncher.exe` (standalone portable app)
- `NoExcuseLauncher-Setup-v<version>.exe` (standalone installer)

---

## Related Projects

- **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)** — 2×–6× / Auto ML Frame Generation for AMD RDNA 4, 3, and 2
- **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)** — FSR4+ / FSR4− / FSR4− Lite Super Resolution for AMD RDNA 3 & 2, plus automatic Native FP8 FSR 3.1 → FSR 4.1.2 upgrade & live RCAS on RDNA 4

---

## License

Copyright (c) 2026 **versodv** — **All Rights Reserved (Source-Available).**  
Personal builds from source are permitted. Redistribution of source code, modified versions, or compiled binaries is prohibited.  
Third-party `WebView2.h` license is located in `src/third_party/WebView2_LICENSE.txt`.
