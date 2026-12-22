# NoExcuse Ecosystem — Troubleshooting & FAQ

Applies to **[NoExcuse Launcher](https://github.com/versodv/noexcuse-launcher)**, **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)**, and **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)**.

---

## 1. The `[Home]` menu or `PageUp` FPS counter won't open in-game

Check these 4 things in order:

1. **In-game FSR / Frame Generation must be turned ON:**
   - NoExcuse-FG's `[Home]` menu and `PageUp` HUD only activate after the game initializes FidelityFX DX12 Frame Generation. Turn **FSR Frame Generation** ON in the game's graphics settings first.
2. **The game must be running in DirectX 12:**
   - Some Unreal Engine games (e.g., *Palworld*) default to **DirectX 11**. Add `-dx12` to Steam/Epic Launch Options if the game supports DX12.
3. **Does the game actually have native FSR 3.1+?**
   - Standalone mode requires a game shipping AMD's FidelityFX DX12 API (`amd_fidelityfx_framegeneration_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll`, `amd_fidelityfx_dx12.dll`, or `amd_fidelityfx_loader_dx12.dll`).
   - **DLSS-only or legacy FSR 3.0 games** require **[OptiScaler](https://github.com/optiscaler/OptiScaler)** to bridge inputs to NoExcuse. When running inside OptiScaler v10+, press **`Insert`** (OptiScaler's menu) → **`PLUGINS`** tab — the standalone `[Home]` overlay is intentionally suppressed to prevent UI overlap.
4. **Check if the DLL actually loaded:**
   - Look for `rdna_mlfg.log` (FG) or `fsr412_rdna3_opt.log` (SR) in the game's binary folder. If neither log exists after launching the game, the game never loaded the DLL (wrong folder, DX11 mode, or missing native FSR 3.1+).

---

## 2. Windows Defender / Antivirus warning (False Positive)

- All NoExcuse binaries are **unsigned open/source-available C++ DLLs and tools** that use standard DX12 / DXGI proxy techniques. Heuristic antivirus scanners occasionally flag unsigned DLL proxies.
- **How to verify authenticity:**
  1. Every official release is built publicly from source on **GitHub Actions** (you can inspect the workflow logs on the Actions tab).
  2. Each release includes **`SHA256SUMS.txt`** so you can verify the exact file hash locally (`Get-FileHash <file> -Algorithm SHA256`).
  3. You can also compile directly from source yourself using `scripts/build.ps1`.
- If Defender quarantines the file, add an exclusion for your NoExcuse / game folder or restore it after verifying the SHA-256 hash.

---

## 3. RDNA 4 (RX 9060 / 9070 / 9070 XT) Notes

- **NoExcuse-FG:** Automatically detects RDNA 4 and runs in **Native FP8 mode** (zero shader emulation, zero shader build needed — pure `Auto / 2×–6×` MFG).
- **NoExcuse-SR (`v2.2.2+`):** Automatically detects RDNA 4 and runs in **Native FP8 passthrough mode** (zero shader patching, fixing the half-black screen bug from `v2.2.1` and earlier), while keeping **Monolithic FSR 3.1 → FSR 4.1.2 upgrade** and live pre-HUD **RCAS Sharpness** active.

---

## 4. RDNA 2 (RX 6000) Notes

- **NoExcuse-FG:** Fully supported with 4 live speed profiles (`FAST 75%`, `FAST 50%`, `BALANCED`, `QUALITY`, `NATIVE`) switchable in the `[Home]` menu.
- **NoExcuse-SR:** Implemented and dispatch-layout verified (`NumThreads=(8,4,1)`), though not yet formally benchmarked on physical RX 6000 hardware. Community reports with logs are very welcome!

---

## 5. Linux / Proton (Experimental)

- **NoExcuse-FG (`v1.5.9.2+`):** Confirmed working on Linux/Proton (`vkd3d-proton` + Mesa RADV) via manual modular install:
  1. Rename `amd_fidelityfx_framegeneration_dx12.dll` → `amd_fidelityfx_framegeneration_dx12.dll.old`.
  2. Copy NoExcuse-FG's `amd_fidelityfx_framegeneration_dx12.dll`, `rdna3_mlfg.ini`, and your official AMD FSR 4.0.2 DLL as `fsr402_core.dll`.
  3. On **RDNA 3 GPUs**, add the Steam launch option:
     ```bash
     DXIL_SPIRV_CONFIG=wmma_rdna3_workaround %command%
     ```
  4. Shader packs (`v1.5.9.2+`) use **LZNT1 / RAW** so they build and load cleanly under Wine/Proton.
- **NoExcuse Launcher** is Windows-only (Win32 + WebView2).

---

## 6. Online / Multiplayer Games & Anti-Cheat

- **Do NOT install NoExcuse-FG or NoExcuse-SR in games with kernel/user-mode Anti-Cheat** (EAC, BattlEye, Ricochet, Vanguard, VAC, EA Anticheat, etc.). DLL proxies and hooks are designed strictly for **single-player games** and can trigger bans in online titles.

---

## 7. How to Report a Bug (Fastest Fix)

1. Open **NoExcuse Launcher** and click **Collect Diagnostics** (or grab `rdna_mlfg.log` / `fsr412_rdna3_opt.log` from your game folder).
2. Open an issue in the matching repository and drag-and-drop the `.zip` / `.log` + any screenshots:
   - Launcher / Game detection / Install issues → **[noexcuse-launcher/issues](https://github.com/versodv/noexcuse-launcher/issues)**
   - Frame Generation / MFG / Pacing / HUD / Linux issues → **[noexcuse-fg/issues](https://github.com/versodv/noexcuse-fg/issues)**
   - Super Resolution (`FSR4+ / FSR4- / Lite`) / RCAS issues → **[noexcuse-sr/issues](https://github.com/versodv/noexcuse-sr/issues)**
