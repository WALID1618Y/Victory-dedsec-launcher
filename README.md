<h1 align="center">
  <img src="assets/showcase/artwork-01.jpg" alt="VIctory Leonida Launcher — Single-File Desktop Launcher for VIctory-NVIDIA over GTA VI Key Art by Rockstar Games" width="960">
</h1>

<h3 align="center">VIctory Leonida Launcher</h3>

<p align="center">
  Single-file native Rust &amp; WebView2 desktop launcher for running <strong>Grand Theft Auto VI</strong> via <strong>VIctory-NVIDIA</strong> — with the full <code>victory.exe</code> engine, showcase art, boot splash, controls, and SDK installers packed inside one portable <code>.exe</code>.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-ff4fa8"></a>
  <img alt="Platform: Windows 10/11 x64" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-fcaf17">
  <img alt="Built with Rust & WebView2" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20WebView2-38e8ff">
  <img alt="Packaging: Single-File Portable ~12 MB" src="https://img.shields.io/badge/packaging-Single--File%20EXE%20(~12%20MB)-3ef2b2">
  <img alt="Unit Tests: 14 Passing" src="https://img.shields.io/badge/cargo%20test-14%20passed-3ef2b2">
</p>

> **No game files are included.** VIctory Leonida Launcher ships no copyrighted game binaries, downloads no game files, and is not affiliated with or endorsed by Rockstar Games, Take-Two Interactive, NVIDIA, or AMD. You must supply your own local copy of `game_scarlett_master.exe`. See [LEGAL.md](LEGAL.md).

---

## Why This Launcher Exists

Running `VIctory-NVIDIA` manually usually means juggling `.cmd` launchers, environment variables (`VICTORY_*`), raw `victory-settings.txt` edits, `bindings.ini` tweaking, manual SDK downloads, and black startup screens while thousands of D3D12 pipelines warm up.

**VIctory Leonida Launcher** wraps the entire runtime workflow into one **~12 MB portable executable** (`GTA6-Leonida-Launcher.exe`) with:

- Zero external runtime files needed on your Desktop or USB drive — `victory.exe`, `intro-banner.jpg`, default `bindings.ini`, and official SDK downloaders are compiled directly inside the launcher binary.
- A persistent local runtime path (`%LOCALAPPDATA%\victory\runtime\victory.exe`) so NVIDIA's DX12 driver cache and all warmed shaders remain valid across restarts even if you move `GTA6-Leonida-Launcher.exe` to another folder.
- Full replacement of the legacy in-game `F1` menu (`VICTORY_F1_MENU=0`) with real-time VRAM estimation, profile switching, save backups, and automatic telemetry parsing.

---

## Download & Quick Start

1. Download **`GTA6-Leonida-Launcher.exe`** from your GitHub **Releases** tab and place it anywhere on Windows 10/11 (x64).
2. Double-click **`GTA6-Leonida-Launcher.exe`** (Microsoft Edge WebView2 ships built into Windows 10/11).
3. Open **Settings → General → Locate .exe** and point it to your local `game_scarlett_master.exe`.
4. Open **Settings → Saves & SDKs** and click **Install SDK** on:
   - **NVIDIA Streamline DLSS SDK** (`v2.14.16`) for DLSS Super Resolution & Reflex.
   - **AMD FidelityFX FSR 3 SDK** (`v2.4.0`) for smooth 2× Frame Generation on RTX 20/30/40+ and AMD/Intel GPUs.
   - *(Optional)* **MFG Unlocker** (`v1.7.2`) if you want to experiment with NVIDIA DLSS Frame Generation (2×–4×) on RTX 20/30 series cards.
5. Tune resolution, DLSS mode, and texture budget in **Settings → Graphics & Upscaling**, then return to **GAMES** and click **PLAY**.

### Windows Defender / SmartScreen Note

Unsigned standalone executables that unpack an embedded native `.exe` runtime at first start may occasionally trigger heuristic warnings in Windows Defender or third-party AV tools. Always verify the release SHA-256 hash, or build the executable yourself directly from this repository using [Build from Source](#build-from-source).

---

## Features

- **Single-File Portable Bundling (`build.rs` + `src/bundle.rs`).** At compile time, `victory.exe` is compressed with raw DEFLATE (`zlib-rs`, level 9) and linked alongside a multi-resolution Win32 `.exe` icon (`app.rc` + `app.ico`). At first launch, it atomically unpacks `victory.exe`, `intro-banner.jpg`, and SDK scripts into `%LOCALAPPDATA%\victory\runtime\` with an FNV-1a 64-bit hash and byte-size stamp, hitting a zero-write fast path on every subsequent start.
- **Dual Workspace / Standalone Discovery.** If placed next to a `VIctory-NVIDIA` checkout, it automatically uses that repo's `target\release\victory.exe`, SDKs, and warmed pipeline cache (`known-pipelines.bin` / `known-shaders.bin`). When run standalone elsewhere on your PC, config and downloaded SDKs are kept cleanly under `%LOCALAPPDATA%\victory\portable\` without cluttering your Desktop.
- **VRAM Budget Estimator & 6 GB GPU Tuning.** Live stacked bar (`World Textures` / `Render Targets` / `Card Buffers`) checks your total allocation against your adapter's DXGI local budget before launch. Includes Series S output scaling (`1920×1080`, `1664×936`, `1280×720`), **World Texture Cap** (`256 px`, `512 px`, `1024 px`, `Native`), and **Async Upload Queue** toggles tuned specifically for 6 GB cards (e.g. RTX 3050 on PCIe 3.0 x8) and 16 GB RAM PCs.
- **DLSS, Transformer Presets & Frame Generation Control.** Supports DLSS modes (`Ultra Performance`, `Performance`, `Balanced`, `Quality`, `DLAA`, `Off`), Streamline presets (`K`, `J`, `M`, `L`, `E`), and Frame Generation backends (`AMD FSR 3`, `Auto`, `NVIDIA DLSS` 2×–6×). Automatically syncs `RTXMFG-Universal.json` / `RTXMFG-UI.ini` (`followGame=true`, `xemfgStandalone=0`, `vsyncMode=0`) when MFG Unlocker is enabled.
- **Fullscreen Boot Splash & RAM-Saving Launch.** Always launches borderless fullscreen (`VICTORY_FULLSCREEN=1`) displaying `intro-banner.jpg` until the first rendered world frame fades in. Redirects child stdout/stderr straight to the OS log handle so **Close Launcher on Game Start** frees 100% of launcher + WebView2 memory while GTA VI runs.
- **1-Click Staged SDK Installers (`src/sdk.rs`).** Runs official PowerShell downloaders (`get-nvidia-sdks.ps1`, `get-amd-fsr.ps1`, `get-mfg-unlocker.ps1`) with live progress bars parsed from `curl` and PowerShell output, staging updates before replacing files so an interrupted download never breaks working DLLs.
- **Automated Playtest Telemetry (`Benchmarks` Tab).** Scans `rtx3050-*.frames.csv` and `.log` files in `%LOCALAPPDATA%\victory\logs` to compute world-frame counts, medium/heavy draw p50 frametimes, base vs. FG FPS estimates, peak local VRAM, and `ERROR` / TDR counts across recent runs.
- **CRC-32 Verified Save Backup Manager (`src/saves.rs`).** Pure-Rust PKZIP encoder/decoder exports and restores `saves/` and `storage/` under `<game_dir>\Saves`, automatically preserving your personal `SettingsProfileSettings*` profile data and creating a safety backup ZIP before every restore.
- **Controls, `bindings.ini` & Lighting Editor.** Edit mouse sensitivity, key bindings, prompt icon style, EN-US keyboard lock (`VICTORY_IME_ENGLISH`), indirect lighting multipliers (`VICTORY_AMBIENT`, `VICTORY_AMBIENT_AIR`), shader keys (`NaN Scrub`, `Mesh Attribute Linking`, `Water Lighting`, `Title RT BVH`), and low-level runtime switches under **Settings → Advanced**.

---

## Showcase Artwork Gallery

Built-in 1600×900 showcase cards rendered natively via the custom `victory://` asset protocol:

| Vice City Sunset | Xero Gas Heist |
| :---: | :---: |
| ![Jason & Lucia — Vice City Sunset Key Art](assets/showcase/artwork-01.jpg) | ![Jason & Lucia — Xero Gas Heist Artwork](assets/showcase/artwork-02.jpg) |
| **Marina Waterfront Pursuit** | **Visit Vice City Postcard** |
| ![Jason & Lucia — Marina Waterfront Artwork](assets/showcase/artwork-03.jpg) | ![Visit Vice City — State of Leonida Postcard](assets/showcase/artwork-05.jpg) |

> **Tip:** Drop extra `.jpg`, `.png`, or `.webp` images into `photo to use/` when running beside source assets to append them automatically to the launcher showcase gallery.

---

## Architecture & Data Folders

```text
  GTA6-Leonida-Launcher.exe (~12.1 MB)
   ├── PE Resource Icon (app.res · 16–256px)
   ├── WebView2 UI (index.html, styles.css, app.js, 5× showcase art)
   ├── Embedded Scripts & Config (get-*.ps1, bindings.ini, intro-banner.jpg)
   └── Compressed Engine (victory.exe · zlib-rs level-9 + FNV-1a stamp)
          │
          ▼  first run / version update only
  %LOCALAPPDATA%\victory\runtime\victory.exe   (13.0 MB clean child VA space)
```

Spawning `victory.exe` as a separate child process is intentional: `victory_hle` reserves fixed Xbox Series virtual-address ranges immediately at process entry, which would conflict with WebView2/Chromium allocations if hosted in the same process.

| Folder | Purpose |
| --- | --- |
| `%LOCALAPPDATA%\victory\runtime\` | Extracted `victory.exe`, `victory.exe.stamp`, `intro-banner.jpg`, and SDK installer scripts |
| `%LOCALAPPDATA%\victory\portable\` | Standalone working directory (`victory-settings.txt`, `nvidia-sdk\`, `amd-sdk\`) when run outside a workspace |
| `%LOCALAPPDATA%\victory\mfg-unlocker\` | Installed `MFGUnlocker.dll` and license files (`v1.7.2`) |
| `%LOCALAPPDATA%\victory\launcher-config.json` | Persisted launcher UI profile, graphics selections, and linked executable path |
| `%LOCALAPPDATA%\victory\bindings.ini` | User mouse sensitivity and keyboard/mouse bindings |
| `%LOCALAPPDATA%\victory\logs\` | `rtx3050-*.log` and `.frames.csv` session logs read by the Benchmarks tab |
| `%LOCALAPPDATA%\victory\cache\` | Pre-warmed D3D12 pipelines (`known-pipelines.bin`) and translated shader cache |
| `%LOCALAPPDATA%\victory\data\` | Title save & storage containers (`<game_dir>\Saves` holds exported ZIP backups) |

---

## Requirements

- **OS:** Windows 10 or Windows 11 (64-bit) with Microsoft Edge WebView2 Runtime
- **GPU:** DirectX 12 capable GPU (presets & VRAM gauge tuned for 6 GB cards like RTX 3050 through 8 GB+ GPUs)
- **Title Files:** Your own copy of `game_scarlett_master.exe`

---

## Build from Source

### Prerequisites

1. **Rust toolchain** (MSVC target, supporting Rust edition `2024`)
2. **Visual Studio Build Tools + Windows 10/11 SDK** (`link.exe` and `rc.exe`)
3. A sibling `..\VIctory-NVIDIA` folder relative to `launcher\` containing:
   - `VIctory-NVIDIA\target\release\victory.exe`
   - `VIctory-NVIDIA\bindings.ini`
   - `VIctory-NVIDIA\scripts\get-nvidia-sdks.ps1`
   - `VIctory-NVIDIA\scripts\get-amd-fsr.ps1`
   - `VIctory-NVIDIA\scripts\get-mfg-unlocker.ps1`

### Test & Compile

```powershell
cd launcher

# Run all 14 unit tests (IPC deserialization, switch parity, ZIP CRC-32, bundle extraction)
cargo test

# Build optimized single-file release executable (LTO + symbol stripping)
cargo build --release
```

Output binary: `launcher\target\release\victory-launcher.exe` (distributed as `GTA6-Leonida-Launcher.exe`).

### Developer Options

| Flag / Env Var | Effect |
| --- | --- |
| `--extract-runtime` | Pre-extracts `victory.exe`, `intro-banner.jpg`, and SDK scripts to `%LOCALAPPDATA%\victory\runtime\`, then exits `0` without opening the GUI |
| `VICTORY_LAUNCHER_DEV=1` | Serves `ui/index.html`, `ui/styles.css`, and `ui/app.js` live from disk instead of embedded bytes |
| `VICTORY_HOME=<path>` | Overrides `%LOCALAPPDATA%\victory` for isolated testing or portable USB installs |

---

## Project Layout

| Path | Role |
| --- | --- |
| [`build.rs`](build.rs) | Compresses `victory.exe` with `zlib-rs`, generates hash/length constants, and links `app.res` via `rc.exe` |
| [`Cargo.toml`](Cargo.toml) | Dependencies (`tao`, `wry`, `serde`, `serde_json`, `zlib-rs`, `windows-sys`) and release size/LTO profile |
| [`src/main.rs`](src/main.rs) | Frameless DWM window host, WebView2 initialization, tray/taskbar icons, and IPC dispatch |
| [`src/bundle.rs`](src/bundle.rs) | Compile-time payload embedding and stamp-verified atomic runtime extraction |
| [`src/assets.rs`](src/assets.rs) | `victory://` custom protocol serving UI files, embedded showcase art, and `photo to use/` |
| [`src/launch.rs`](src/launch.rs) | Shader pre-warm runner, `VICTORY_*` environment synthesis, MFG JSON sync, and log redirection |
| [`src/sdk.rs`](src/sdk.rs) | Threaded SDK downloader with staging directory and live PowerShell/`curl` progress tracking |
| [`src/saves.rs`](src/saves.rs) | Pure-Rust PKZIP save export/restore preserving `SettingsProfileSettings*` containers |
| [`src/config.rs`](src/config.rs) | JSON config, `victory-settings.txt`, `bindings.ini`, and native Win32 file picker |
| [`src/telemetry.rs`](src/telemetry.rs) | GPU/RAM/SDK detection and `rtx3050-*.frames.csv` benchmark log parser |
| [`src/ipc.rs`](src/ipc.rs) | Strongly typed frontend ↔ backend IPC message definitions |
| [`ui/`](ui/) | Launcher frontend (`index.html`, `styles.css`, `app.js`) |
| [`assets/`](assets/) | Multi-resolution `.ico`, Win32 `.rc`, and 5× embedded 1600×900 showcase artworks |

---

## Legal Notice & License

VIctory Leonida Launcher is open-source software licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)** — see [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md).

### What you can and can't do with it

- **You can fork, modify, and share it.** You may study, customize, and redistribute this launcher or its single-file build, provided any distributed version stays under **GPL-3.0-or-later**, includes its complete source code (including build scripts), preserves copyright and license notices, and clearly notes your changes.
- **You cannot make it closed-source.** Because it packages and distributes the GPL-3.0 `victory.exe` binary inside `GTA6-Leonida-Launcher.exe`, proprietary/closed-source redistribution is prohibited by the GPL.
- **No game files & no affiliation.** This utility requires your own locally supplied `game_scarlett_master.exe`. Third-party upscaler SDKs (NVIDIA Streamline DLSS, AMD FidelityFX FSR 3) and mods (`dashdogy/MFG-Unlocker`) are downloaded directly by you at runtime under their own licenses.

For bug reports, pull requests, and fork guidelines, see [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Credits

- **VIctory Compatibility Layer:** VIctory-NVIDIA / Marvisak and contributors (GPL-3.0)
- **Optional DLSS Frame Generation Unlocker:** [dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker) (`MIT`)
- **Upscaling & Frame Generation Runtimes:** NVIDIA Streamline DLSS SDK & AMD FidelityFX SDK (downloaded by user)
- **Promotional Artwork & Key Art:** Official *Grand Theft Auto VI* illustrations by Rockstar Games, used solely to identify the game
- **Rust Crates:** `tao`, `wry`, `zlib-rs`, `serde`, `serde_json`, `windows-sys`

---

## License

**GPL-3.0-or-later**. See [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md). Third-party SDKs and components retain their respective licenses.
