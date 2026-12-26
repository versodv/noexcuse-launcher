# NoExcuse Ecosystem — Troubleshooting & FAQ

Applies to **[NoExcuse Launcher](https://github.com/versodv/noexcuse-launcher)**, **[NoExcuse-FG](https://github.com/versodv/noexcuse-fg)**, **[NoExcuse-SR](https://github.com/versodv/noexcuse-sr)**, and **[NoExcuse-QC](https://github.com/versodv/NoExcuse-QC)**.

---

## 1. The `[Home]` menu or `PageUp` FPS counter won't open in-game

Check these 4 things in order:

1. **In-game FSR / Frame Generation must be turned ON:**
   - NoExcuse-FG's `[Home]` menu and `PageUp` HUD only activate after the game initializes FidelityFX DX12 Frame Generation. Turn **FSR Frame Generation** ON in the game's graphics settings first.
   - **Tip (e.g., *Cyberpunk 2077*):** If a game lists **both** *FSR 3.1 Frame Generation* and *FSR 4 Frame Generation*, **always select FSR 3.1 Frame Generation**. NoExcuse-FG automatically upgrades it to full **FSR 4.0.2 MLFG + Adaptive / `2×–6×` MFG** while keeping the game's clean `HUDLess` pipeline (zero HUD ghosting).
2. **The game must be running in DirectX 12:**
   - Some Unreal Engine games (e.g., *Palworld*) default to **DirectX 11**. Add `-dx12` to Steam/Epic Launch Options if the game supports DX12.
3. **Does the game actually have native FSR 3.1+?**
   - Standalone mode requires a game shipping AMD's FidelityFX DX12 API (`amd_fidelityfx_framegeneration_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll`, `amd_fidelityfx_dx12.dll`, or `amd_fidelityfx_loader_dx12.dll`).
   - **DLSS-only or legacy FSR 3.0 games** require **[OptiScaler v10+](https://github.com/optiscaler/OptiScaler)** to bridge inputs to NoExcuse. When running as an OptiScaler plugin, press **`Insert`** → **`PLUGINS`** tab — the standalone `[Home]` overlay is automatically hidden to prevent UI overlap.
4. **Check if the DLL actually loaded:**
   - Look for `rdna_mlfg.log` (FG) or `fsr412_rdna3_opt.log` (SR) in the game's binary folder. If neither log exists after launching the game, the game never loaded the DLL (wrong folder, DX11 mode, or missing native FSR 3.1+).

---

## 2. Why is `QueueCut` showing `NativeAL2` / locked Off in some games?

- **That is intentional and working as designed.** When a game already has native **AMD Radeon Anti-Lag 2** active (e.g. *Cyberpunk 2077*, *Crimson Desert*), **NoExcuse-QC (QueueCut)** automatically steps aside (`0.00 ms` overhead) so there is zero conflict with AMD's native low-latency pipeline.
- In DX12 games **without** native Anti-Lag 2 (e.g. *Pragmata*), QueueCut activates automatically in `Auto` mode to trim render-queue input lag.

---

## 3. Windows Defender / Antivirus warning (False Positive)

- All NoExcuse binaries are **unsigned source-available DLLs and tools** that use standard DX12 / DXGI proxy techniques. Heuristic antivirus scanners occasionally flag unsigned DLL proxies.
- **How to verify authenticity:**
  1. Every official release is built publicly from source on **GitHub Actions** (you can inspect the workflow logs on the Actions tab).
  2. Each release includes **`SHA256SUMS.txt`** so you can verify the exact file hash locally (`Get-FileHash <file> -Algorithm SHA256`).
  3. You can also compile directly from source yourself using `scripts/build.ps1`.
- If Defender quarantines a file, restore it and add an exclusion for your NoExcuse or game folder after verifying the SHA-256 hash.

---

## 4. RDNA 4 (`RX 9060 / 9070 / 9070 XT`) Notes

- **NoExcuse-FG:** Automatically runs in **Native FP8 mode** (zero shader emulation, zero shader build needed — pure Adaptive / `2×–6×` MFG).
- **NoExcuse-SR:** **Not recommended on RX 9000.** RDNA 4 GPUs already have native hardware FSR 4 through AMD Adrenalin, and users have reported issues with NoExcuse-SR on RDNA 4. Install **NoExcuse-FG only** and keep the game's stock upscaler / Adrenalin FSR 4.

---

## 5. RDNA 2 (`RX 6000` & APUs) Notes

- **NoExcuse-FG:** Fully supported with **5 live speed profiles** (`FAST 75%`, `FAST 50%`, `BALANCED`, `QUALITY`, `NATIVE`) switchable live in the `[Home]` menu.
- **NoExcuse-SR:** Supported with a Navi 2 APU compatibility shim; community RX 6000 benchmarks and logs are welcome!

---

## 6. Linux / Proton (Experimental)

- **NoExcuse-FG:** Works on Linux/Proton (`vkd3d-proton` + Mesa RADV) via manual modular install:
  1. Rename `amd_fidelityfx_framegeneration_dx12.dll` → `amd_fidelityfx_framegeneration_dx12.dll.old`.
  2. Copy NoExcuse-FG's `amd_fidelityfx_framegeneration_dx12.dll`, `rdna3_mlfg.ini`, and your official AMD FSR 4.0.2 DLL as `fsr402_core.dll`.
  3. On **RDNA 3 GPUs**, add the Steam launch option:
     ```bash
     DXIL_SPIRV_CONFIG=wmma_rdna3_workaround %command%
     ```
  4. Shader packs use **LZNT1 / RAW** so they build and load cleanly under Wine/Proton.
- **NoExcuse Launcher** is Windows-only (native Rust `iced`/DX12 desktop app).

---

## 7. Online / Multiplayer Games & Anti-Cheat

- **Do NOT install NoExcuse-FG or NoExcuse-SR in games with Anti-Cheat** (EAC, BattlEye, Ricochet, Vanguard, VAC, EA Anticheat, etc.). DLL proxies and hooks are strictly for **single-player games** and can trigger bans in online titles.

---

## 8. How to Report a Bug (Fastest Fix)

1. Open **NoExcuse Launcher** and click **Collect Diagnostics** (or press **`Home` → `COLLECT LOG`** in-game, or grab `rdna_mlfg.log` / `fsr412_rdna3_opt.log` from your game folder).
2. Open an issue in the matching repository and drag-and-drop the `.zip` / `.log` + any screenshots:
   - Launcher / Game detection / Install issues → **[noexcuse-launcher/issues](https://github.com/versodv/noexcuse-launcher/issues)**
   - Frame Generation / MFG / Pacing / HUD / Linux issues → **[noexcuse-fg/issues](https://github.com/versodv/noexcuse-fg/issues)**
   - Super Resolution (`FSR4+ / FSR4- / Lite`) / RCAS issues → **[noexcuse-sr/issues](https://github.com/versodv/noexcuse-sr/issues)**
