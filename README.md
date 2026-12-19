# NoExcuse Launcher

Unified, lightweight, zero-dependency Windows desktop manager for **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)** (2×–6× ML Frame Generation) and **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)** (FSR4+ / FSR4− Super Resolution).

Built as a standalone single-file native Win32/C++17 binary hosting an embedded WebView2 UI (with automatic Edge `--app` fallback), zero MinGW/pthread runtime dependencies, and a standalone native Setup installer.

---

## Key Features

- **Automatic Multi-Store Game Discovery**
  - Detects FidelityFX-capable games across **Steam**, **Epic Games**, **GOG**, **Xbox/Game Pass**, **EA**, **Ubisoft**, and **all fixed drives**, plus user-added custom folders.
  - Identifies DLL layouts (`modular`, `monolithic`, `loader`, **Zero-Touch proxy** `version.dll`/`dxgi.dll`/`d3d12.dll`) and original backup status (`.old` / `_orig`).
  - Fetches local Steam artwork offline first, with automatic Steam storesearch/CDN poster & hero fallback.

- **Unified `[Home]` Menu C ABI v1 Compatibility**
  - Read-only PE export scanner (no `LoadLibrary`) detects `NoExcuseSR_MenuGetCount`, `NoExcuseSR_MenuGetRow`, and `NoExcuseSR_MenuAction` (C ABI v1) in installed SR DLLs and verifies FG (`>= 1.5.7.7`) ↔ SR (`>= 2.1.3`) compatibility.
  - Displays clear ABI status badges (`ABI v1 Active`, `Legacy SR`, `Legacy FG`, etc.) right inside the game drawer.

- **Safe Install, Update & Config Management**
  - Pulls latest GitHub releases with Windows CNG **SHA-256** checksum verification and subfolder-aware ZIP cache resolution.
  - Unified **UAC elevation** (`runas`) for protected folders (e.g. `Program Files`) across install, uninstall, update-all, and INI config saving.
  - Writes full **NoExcuse-FG v1.5.7.7** (`ConfigVersion=158`, `DFG`, `VRR Cap`, `RDNA2Int8`, `NeuralScale`, `DisableHudless`, `DepthAwareMfg`, `FgGuardMfg`, `TearFree`, `MenuKey`, `FpsCounterKey`, `Telemetry`, `BlockInputInMenu`) and **NoExcuse-SR** (`Mode`, `Sharpness`) settings safely without silent failures.
  - Per-game & per-component concurrency locks prevent race conditions during parallel downloads or installs.
  - Built-in **Self-Update** support for `NoExcuseLauncher-Setup-*.exe` release assets.

- **System & Diagnostics Center**
  - One-click **Support Bundle (`.zip`)** collecting `system_report.txt`, `launcher.log`, game INIs, FG logs (`rdna_mlfg.log` / `last_run.log`), and SR logs (`fsr412_rdna3_opt.log`).
  - **Cache & Disk Management**: inspect and clean old downloaded packages, FG/SR shader caches, automatic cover cache (preserving custom artwork), and launcher logs.
  - **Global Default Profile Template** + JSON profile **Export / Import**.

- **Customization & UX**
  - 6 glassmorphism themes (`Vice Sunset`, `Fluent Dark`, `Tactical`, `Midnight OLED`, `Crimson`, `Minimal Light`), custom accent color, blur, surface opacity, card layout/size, and **TR / EN** language toggle.
  - Per-game overrides: custom display name, **pin/favorite**, **hide**, custom `.exe` & launch arguments, custom **poster** & **hero banner** with one-click reset.
  - Persistent window position/size, optional **System Tray** minimize-on-close, **Start with Windows**, and keyboard shortcuts (`Ctrl+F` search, `Esc` close/clear, `F5` rescan).

---

## Requirements

- **Windows 10 / 11 (x64)**
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11; falls back to Edge `--app` mode if unavailable)
- No administrator privileges required unless installing mods into protected game folders (`Program Files`, etc.)

---

## Installation

### Option 1: Standalone Setup (Recommended)
Run `NoExcuseLauncher-Setup-v1.0.0.exe` (or pass `/S` for silent install).
- Installs to `%LOCALAPPDATA%\Programs\NoExcuse Launcher`
- Creates Desktop & Start Menu shortcuts and registers in Windows Apps & Features
- Uninstall supports optional user data cleanup (`--purge-data` or interactive prompt)

### Option 2: PowerShell Script
```powershell
powershell -ExecutionPolicy Bypass -File scripts\install_launcher.ps1
```

---

## Building from Source

Requires **MinGW-w64** (`w64devkit` with `g++`, `windres`, and `objdump`).

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

Outputs (version read from `src\version.h`):
- `dist\NoExcuseLauncher.exe`
- `dist\NoExcuseLauncher-Setup-v<version>.exe`

The build script automatically audits PE DLL imports to ensure zero MinGW/pthread runtime dependencies.

---

## Project Structure

```text
noexcuse-launcher/
├── assets/
│   └── noexcuse.ico              # Application icon
├── scripts/
│   ├── build.ps1                 # Single-source build + PE import audit
│   ├── install_launcher.ps1      # Scripted per-user installer
│   └── Install_NoExcuse_Launcher.bat
├── src/
│   ├── version.h                 # Single source of truth for launcher version
│   ├── launcher_main.cpp         # Loopback HTTP API, job manager, diagnostics, profiles
│   ├── game_scanner.h            # Multi-store / fixed-drive scanner + ABI v1 PE check
│   ├── updater.h                 # GitHub release fetcher, SHA-256 verifier, self-update
│   ├── webview2_host.h           # Frameless native Win32 WebView2 host + tray & bounds
│   ├── win_util.h                # PowerShell escaping, UAC, PE exports, logs, dialogs
│   ├── json_mini.h               # Zero-dependency RFC 8259 JSON parser/serializer
│   ├── setup_main.cpp            # Standalone native Win32 installer & uninstaller
│   ├── launcher.rc / setup.rc    # Embedded resources & VERSIONINFO
│   └── third_party/              # WebView2 header & license
└── ui/
    ├── index.html
    ├── styles.css
    └── app.js
```

---

## Related Projects

- **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)** — Multi-Frame Generation (2×–6× / DFG) for RDNA 4, 3, and 2
- **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)** — FSR4+ / FSR4− Super Resolution for RDNA 3 and 2

---

## License

Copyright (c) 2026 **versodv** — All Rights Reserved (Source-Available).
Third-party `WebView2.h` license is included in `src/third_party/WebView2_LICENSE.txt`.
