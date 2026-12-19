# NoExcuse Launcher

**One app to install, update, and configure [NoExcuse-FG](https://github.com/versodv/noexcuse-fg) and [NoExcuse-SR](https://github.com/versodv/noexcuse-sr) for all your games.**

[![Latest Release](https://img.shields.io/github/v/release/versodv/noexcuse-launcher?label=Release&color=ff4ca6)](https://github.com/versodv/noexcuse-launcher/releases/latest)
[![License: Source-Available](https://img.shields.io/badge/License-Source--Available%20(All%20Rights%20Reserved)-orange.svg)](README.md#license)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6)](README.md)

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

1. **Download:** Grab `NoExcuseLauncher-Setup-v1.0.0.exe` from [Releases](https://github.com/versodv/noexcuse-launcher/releases/latest).
2. **Install:** Run the setup (no administrator rights needed). It creates Desktop & Start Menu shortcuts and can be uninstalled anytime from Windows Apps & Features.
3. **Pick a Game & Click Install:** Open the launcher, click any detected game, choose **NoExcuse-FG**, **NoExcuse-SR**, or both, and click **Install / Update**.

---

## Everyday Features

### Game & Mod Management
- **Easy Settings Editor:** Change Frame Gen mode (`DFG / Auto`, `2×–6×`), VRR cap, overlay theme, hotkeys (`Home` / `PageUp`), RDNA 2 speed profiles, and SR mode (`FSR4+` / `FSR4-`) + RCAS sharpness without touching `.ini` files.
- **Update All:** Keep every modded game up to date in a single click, plus built-in **Self-Update** for the launcher itself.
- **Protected Folders Supported:** Automatically prompts for Windows permission (UAC) only when a game is installed inside a protected folder like `Program Files`.

### Personalization
- **6 Built-In Themes + Custom Accent:** Switch between `Vice Sunset`, `Fluent Dark`, `Tactical`, `Midnight OLED`, `Crimson`, and `Minimal Light`, adjust glass blur & opacity, and toggle **Turkish / English**.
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
- **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)** — FSR4+ / FSR4− Super Resolution for AMD RDNA 3 and 2

---

## License

Copyright (c) 2026 **versodv** — **All Rights Reserved (Source-Available).**  
Personal builds from source are permitted. Redistribution of source code, modified versions, or compiled binaries is prohibited.  
Third-party `WebView2.h` license is located in `src/third_party/WebView2_LICENSE.txt`.
