# VIctory Leonida Launcher Legal Notice

VIctory Leonida Launcher is a utility frontend and portable runtime packager for running **VIctory-NVIDIA** on Windows.

1. **You must provide the game.** VIctory Leonida Launcher does not include, download, host, or distribute any game, game build, game executable (`game_scarlett_master.exe`), or copyrighted game assets. It operates only with local game files that you already own and supply from a folder on your own PC. Without your own copy, it cannot launch any title.

2. **Third-party runtimes and mods.** Optional upscaling, frame-generation runtimes, and community mods (such as NVIDIA Streamline DLSS, AMD FidelityFX FSR 3, and MFG Unlocker) are **not** bundled inside the repository or executable. When you click **Install SDK** in **Settings → Saves & SDKs**, the launcher invokes the included PowerShell scripts to download those files directly from their official upstream release locations and verify them against pinned SHA-256 digests. Each runtime remains governed by its respective vendor or author license (`NVIDIA`, `AMD`, `MIT`). You alone choose what to download and run, and you are responsible for complying with the licenses and terms that apply to you.

3. **Executable unpacking & system changes.** `GTA6-Leonida-Launcher.exe` embeds the compiled **VIctory-NVIDIA** runtime (`victory.exe`, GPL-3.0) and helper scripts, extracting them into `%LOCALAPPDATA%\victory\runtime\` with hash verification. Running the launcher writes configuration and telemetry locally and spawns `victory.exe` and the linked game executable on your hardware at your request.

4. **No warranty.** VIctory Leonida Launcher is free software provided **"as is"**, without warranty of any kind, express or implied, as set out in Sections 15 and 16 of the GNU General Public License version 3. Its authors and contributors are not liable for any damage, instability, data loss, hardware issue, or account impact arising from using this software or any third-party component.

5. **Not affiliated.** VIctory Leonida Launcher and its contributors are not affiliated with, endorsed by, sponsored by, or connected to **Rockstar Games**, **Take-Two Interactive**, **NVIDIA Corporation**, **Advanced Micro Devices, Inc. (AMD)**, or **Microsoft Corporation**. All trademarks, game titles, logos, and artwork belong to their respective owners and are shown solely for identification.

6. **License and forks.** This launcher is licensed under the **GNU General Public License version 3 or later** (see [LICENSE](LICENSE)), matching the upstream **VIctory-NVIDIA** runtime it packages. You may fork, modify, and redistribute it under GPL-3.0-or-later, provided any distributed version:
   - remains licensed under the GPL-3.0-or-later and includes (or offers) complete corresponding source code (including build scripts),
   - preserves all original copyright notices, license text, and upstream credits, and
   - clearly marks what was modified.

7. **Local data & zero telemetry.** All settings, keybinds, save backups, shader caches, and frame-time logs stay strictly on your PC inside `%LOCALAPPDATA%\victory\` (or `<game_dir>\Saves` for exported save archives). The launcher contains **zero** analytics, tracking, or background telemetry uploads.

By using VIctory Leonida Launcher, you confirm that you have read and understand this notice.
