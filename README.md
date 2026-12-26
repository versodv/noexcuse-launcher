# NoExcuse Launcher

> **NoExcuse Ecosystem:** **Launcher** · [NoExcuse-FG (Auto / 2×–6× Frame Gen)](https://github.com/versodv/noexcuse-fg) · [NoExcuse-SR (FSR4+ / FSR4−)](https://github.com/versodv/noexcuse-sr) · [NoExcuse-QC (QueueCut)](https://github.com/versodv/NoExcuse-QC) · [Troubleshooting & FAQ](docs/TROUBLESHOOTING.md)

**One fast native Windows app to install, update, and configure [NoExcuse-FG](https://github.com/versodv/noexcuse-fg) and [NoExcuse-SR](https://github.com/versodv/noexcuse-sr) for all your games.**

[![Latest Release](https://img.shields.io/github/v/release/versodv/noexcuse-launcher?label=Latest%20Release&color=ff4ca6)](https://github.com/versodv/noexcuse-launcher/releases/latest)
[![License: Source-Available](https://img.shields.io/badge/License-Source--Available%20(All%20Rights%20Reserved)-orange.svg)](README.md#license)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6)](README.md)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/umutcancil)

> [!IMPORTANT]
> **License (Source-Available — All Rights Reserved):** Building from source for your own **personal use is allowed**. Redistributing the source code, modified versions, or compiled binaries is **prohibited**.

> [!CAUTION]
> **Single-Player Games Only:** Do not install NoExcuse-FG or NoExcuse-SR into online/multiplayer games protected by Anti-Cheat (EAC, BattlEye, Ricochet, Vanguard, VAC, etc.).

---

## What Is NoExcuse Launcher?

Instead of manually copying DLLs, editing `.ini` files, or tracking GitHub updates game by game, **NoExcuse Launcher** brings everything into one lightweight native Rust (`iced` + DX12) desktop app — with **zero WebView2 dependency**:

- **Finds your games automatically** across Steam, Epic Games, GOG, Xbox/Game Pass, EA, Ubisoft, and any custom folders you add.
- **One-click install & update** — downloads the latest releases from GitHub (with **Stable** and **Pre-Release** channels), verifies downloads with SHA-256, and backs up original game files safely.
- **Standalone or OptiScaler v10+ Plugin:** Automatically detects OptiScaler-enabled games (including DLSS-only titles) and lets you toggle between **Standalone** and **OptiScaler Plugin** install modes per game.
- **Clean uninstall anytime** — restores your game's original files in one click.

---

## Quick Start (3 Steps)

1. **Download:** Grab the latest installer (`NoExcuseLauncher-Setup-*.exe`) or portable ZIP from **[Latest Release](https://github.com/versodv/noexcuse-launcher/releases/latest)**.
2. **Install:** Run the setup (no administrator rights needed). It creates Desktop & Start Menu shortcuts and can be uninstalled anytime from Windows Apps & Features.
3. **Pick a Game & Click Install:** Open the launcher, click any detected game, select **NoExcuse-FG**, **NoExcuse-SR**, or both, and click **Install / Update**.

---

## Key Features

### Game & Mod Management
- **Visual Settings Editor:** Configure **Adaptive FG (`1.0×–6.0×`)** or fixed **`2×–6×`**, **QueueCut** (`Auto / Conservative / Aggressive / Off`), VRR cap, target FPS, `UpgradeFsr31`, RDNA 2 speed profiles, **SR Mode** (`FSR4+ / FSR4- / FSR4- Lite`), and **RCAS** sharpness without manually editing `.ini` files.
- **Stable & Pre-Release Channels:** Switch between `Stable` and `Pre-Release` builds for NoExcuse-FG, NoExcuse-SR, and the Launcher right from the Updates bar.
- **Update All & Self-Update:** Keep every modded game and the launcher itself up to date in one click, with ETag caching so GitHub checks stay fast.
- **Protected Folders Supported:** Prompts for Windows permission (UAC) only when a game lives in a protected folder like `Program Files`.

### Personalization & Convenience
- **12 Built-In Themes + Bidirectional Overlay Sync:** Customize the launcher with 12 themes (`Vice Sunset`, `Fluent`, `Tactical`, `Minimal`, `Compact`, `Classic`, `Crimson`, `Light`, `Sakura`, `Aurora`, `Emerald`, `Amber`) and sync them automatically with the in-game `[Home]` overlay. Supports **Turkish / English**.
- **Per-Game Customization:** Pin favorites, hide games, rename titles, set custom `.exe` / launch arguments, and pick your own poster or hero banner artwork.
- **Desktop Integration:** Remembers window size & position, minimizes to the **System Tray**, optional **Start with Windows**, and quick shortcuts (`Ctrl+F` search, `F5` rescan, `Esc` close).

### Diagnostics & Safety
- **Anti-Cheat Warning Guard (Best-Effort):** Scans game folders for common anti-cheat files (`EasyAntiCheat`, `BattlEye`, `Riot Vanguard`, `EA Anticheat`, `RICOCHET`, `GameGuard`, etc.) and requires explicit confirmation before installing, while automatically skipping flagged games in `Update All`. *(Heuristic only — cannot detect server-side or external anti-cheat.)*
- **One-Click Support Bundle (`.zip`):** Collects your system summary, launcher log, and game FG/SR logs & configs into a single ZIP ready for bug reports.
- **Cache Cleaner & Profile Templates:** Clean old downloaded packages/caches safely, save default FG/SR templates, or export/import your launcher setup.

---

## Requirements & Hardware Support

- **OS:** Windows 10 or Windows 11 (64-bit) — no Edge WebView2 required.
- **Games:** **DirectX 12** games with native **AMD FSR 3.1+** work directly in Standalone mode (enable **FSR Frame Generation** and/or **FSR Upscaling** in-game). DLSS-only or legacy FSR 3.0 games work in DX12 via **OptiScaler v10+**.
- **Official AMD FSR DLLs:** No AMD binaries or shaders are distributed. First-time setup automatically locates your local official AMD FSR DLLs (or helps download the official AMD FidelityFX SDK) and builds shared local caches once:
  - **NoExcuse-FG:** No shader build needed on RDNA 4 (native FP8). Built once on RDNA 3/3.5 & RDNA 2 into `%LOCALAPPDATA%\RDNA3-MLFG\`.
  - **NoExcuse-SR:** Builds 528 shared shaders once on RDNA 3 & RDNA 2 into `%LOCALAPPDATA%\FSR412_RDNA3_Opt\`. Automatically skipped on RDNA 4.
- **Supported GPUs:**
  - **AMD RDNA 4 (`RX 9000`):** Full **NoExcuse-FG** support (Native FP8 `Auto / 2×–6×`). **NoExcuse-SR is not recommended on RX 9000** — RDNA 4 already has native hardware FSR 4 via AMD Adrenalin and users have reported issues with NoExcuse-SR on RX 9000, so install **NoExcuse-FG only** on RDNA 4 GPUs.
  - **AMD RDNA 3 / 3.5 (`RX 7000` & handheld APUs):** Full **NoExcuse-FG** + **NoExcuse-SR** (`FSR4+`, `FSR4-`, `FSR4- Lite`, RCAS).
  - **AMD RDNA 2 (`RX 6000` & APUs):** Full **NoExcuse-FG** (live speed profiles) + **NoExcuse-SR**.
  - **NVIDIA / Intel / Pre-RDNA 2 AMD:** Not supported.

---

## Security & Verification

- **SHA-256 Checksums:** Downloads are verified against the release's `SHA256SUMS.txt` to catch corrupted or truncated transfers. Because binaries are not Authenticode-signed and checksums live in the same GitHub release, SHA-256 protects against transfer corruption rather than a compromised upstream release.
- **100% Local:** Your game library, configs, and diagnostic bundles stay on your PC.

---

## Building from Source (Personal Use Only)

Requires **Rust (`cargo`)** and **MinGW-w64** (`w64devkit` with `g++` and `windres` for the standalone Windows setup wrapper):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

Outputs are placed in `dist\`:
- `NoExcuseLauncher.exe` (standalone portable Rust app)
- `NoExcuseLauncher-Setup-v<version>.exe` (single-file installer)

---

## Related Projects

- **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)** — Adaptive (`1.0×–6.0×`) & Fixed `2×–6×` ML Frame Generation for AMD RDNA 4, 3, and 2
- **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)** — `FSR4+` / `FSR4−` / `FSR4− Lite` Super Resolution & live RCAS for AMD RDNA 3 & RDNA 2
- **[NoExcuse-QC](https://github.com/versodv/NoExcuse-QC)** — Built-in low-latency render-queue controller (`QueueCut`) for DX12 games without native Anti-Lag 2

---

## License

Copyright (c) 2026 **versodv** — **All Rights Reserved (Source-Available).**  
Personal builds from source are permitted. Redistribution of source code, modified versions, or compiled binaries is prohibited.
