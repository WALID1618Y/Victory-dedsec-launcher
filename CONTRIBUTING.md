# Contributing to VIctory Leonida Launcher

Thank you for helping improve VIctory Leonida Launcher. This project is free software licensed under **GPL-3.0-or-later** (see [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md)). By opening a pull request or submitting changes, you agree to release your contributions under the same license.

## Before You Start

- **Small fixes** (UI polish, bug fixes, doc updates): open a pull request directly.
- **Larger features** (new settings tabs, launcher bundle format changes, SDK installer changes): open an issue first to align on the design.

## Where Issues Belong

- **Emulator / DirectX 12 translation behavior** (shader glitches, HLE compatibility, GPU crashes inside `victory.exe`): belongs upstream in **VIctory-NVIDIA**.
- **Third-party mods or vendor DLLs** (DLSS, FSR 3, MFG Unlocker behavior): belongs to their respective maintainers.
- **Launcher UI, single-file bundler, SDK downloader UI, telemetry parser, and save backup manager**: belongs in this repository.

## Development Setup

1. Install **Rust** (MSVC toolchain, edition `2024`) and **Visual Studio Build Tools + Windows 10/11 SDK** (`link.exe` + `rc.exe`).
2. Place a built `VIctory-NVIDIA` checkout beside `launcher\` so `..\VIctory-NVIDIA\target\release\victory.exe` exists.
3. Run tests and verify everything compiles cleanly:

```powershell
cd launcher
cargo test
cargo build --release
```

For fast UI editing (`ui/index.html`, `ui/styles.css`, `ui/app.js`) without waiting on `--release`:

```powershell
$env:VICTORY_LAUNCHER_DEV = "1"
cargo run
```

## Code Rules

- **No copyrighted binaries or personal data.** Never commit `game_scarlett_master.exe`, proprietary SDK DLLs, save files, local log files, or personal paths (`cargo` build artifacts in `target/` are already ignored in `.gitignore`).
- **Keep `VIctory-NVIDIA` shader caches safe.** Do not modify upstream cache formats or path assumptions silently; keep `%LOCALAPPDATA%\victory\runtime\` path stability intact so users keep their warmed pipelines.
- **Respect GPL-3.0 compatibility.** Any new crate dependency in `Cargo.toml` must use a license compatible with `GPL-3.0-or-later`.
- **Add tests for behavior changes.** New `VICTORY_*` launch flags, IPC commands, ZIP operations, or bundle extraction changes should include a unit test in `cargo test`.

## Forks

You are welcome to fork this launcher and build your own variant under **GPL-3.0-or-later**. Any distributed fork must retain [LICENSE](LICENSE) and [LEGAL.md](LEGAL.md), provide full corresponding source code, credit upstream authors, and use a distinct name or clearly document changes so users can tell builds apart.
