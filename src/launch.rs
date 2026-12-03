//! Real `victory.exe` shader pre-warming, environment builder, and game launcher.
//!
//! Maintains 1-to-1 switch parity with `VIctory-NVIDIA/scripts/play-rtx3050.ps1`,
//! writes standard `rtx3050-YYYYMMDD-HHMMSS-<pid>.log` + `.frames.csv` telemetry,
//! streams live pre-warm progress to the WebView2 UI, and supports zero-RAM-overhead
//! launcher auto-close via OS-handle log redirection.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;

use crate::config::{LauncherConfig, victory_home_dir};
use crate::telemetry::local_app_data;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchStatusEvent {
    /// `"idle" | "warming" | "launching" | "running" | "exited" | "error" | "cancelled"`
    pub phase: String,
    pub percent: u8,
    pub message: String,
    pub detail: String,
    pub should_close_launcher: bool,
    pub refresh_telemetry: bool,
}

#[derive(Default)]
struct ActiveState {
    busy: bool,
    child_pid: Option<u32>,
}

#[derive(Clone, Default)]
pub struct LaunchController {
    state: Arc<Mutex<ActiveState>>,
    cancel_flag: Arc<AtomicBool>,
}

impl LaunchController {
    pub fn is_busy(&self) -> bool {
        self.state.lock().map(|s| s.busy).unwrap_or(false)
    }

    /// Cancels an active shader warm or terminates the monitored game process.
    pub fn cancel_active(&self) -> bool {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let pid = self.state.lock().ok().and_then(|s| s.child_pid);
        if let Some(pid) = pid {
            kill_pid(pid);
            true
        } else {
            false
        }
    }

    /// Starts either `preload_all`, `warm_only`, or full (`warm` if enabled + `victory.exe run`) on a background thread.
    pub fn start<F>(
        &self,
        cfg: LauncherConfig,
        repo_root: PathBuf,
        launcher_root: PathBuf,
        warm_only: bool,
        preload_all: bool,
        emit: F,
    ) -> Result<(), String>
    where
        F: Fn(LaunchStatusEvent) + Send + Sync + 'static,
    {
        {
            let mut guard = self.state.lock().map_err(|_| "Launch state lock poisoned")?;
            if guard.busy {
                return Err("A launch or shader warm is already in progress.".to_owned());
            }
            guard.busy = true;
            guard.child_pid = None;
        }
        self.cancel_flag.store(false, Ordering::SeqCst);

        let victory_exe = find_victory_exe(&repo_root).ok_or_else(|| {
            self.clear_busy();
            format!(
                "victory.exe not found in {} or target\\release. Build VIctory-NVIDIA first.",
                repo_root.display()
            )
        })?;

        let game_exe = PathBuf::from(cfg.game_exe.trim());
        if !game_exe.is_file() {
            self.clear_busy();
            return Err(
                "Title executable (game_scarlett_master.exe) not found. Open Settings → General → Locate .exe."
                    .to_owned(),
            );
        }

        let ctrl = self.clone();
        std::thread::Builder::new()
            .name("victory-launcher-runner".into())
            .spawn(move || {
                run_pipeline(
                    &ctrl,
                    &cfg,
                    &repo_root,
                    &launcher_root,
                    &victory_exe,
                    &game_exe,
                    warm_only,
                    preload_all,
                    &emit,
                );
                ctrl.clear_busy();
            })
            .map_err(|e| {
                self.clear_busy();
                format!("Failed spawning launch thread: {e}")
            })?;

        Ok(())
    }

    fn set_pid(&self, pid: Option<u32>) {
        if let Ok(mut g) = self.state.lock() {
            g.child_pid = pid;
        }
    }

    fn clear_busy(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.busy = false;
            g.child_pid = None;
        }
    }
}

pub fn find_victory_exe(repo_root: &Path) -> Option<PathBuf> {
    let release = repo_root.join(r"target\release\victory.exe");
    if release.is_file() {
        return Some(release);
    }
    let root_exe = repo_root.join("victory.exe");
    if root_exe.is_file() {
        return Some(root_exe);
    }
    crate::bundle::ensure_victory_exe().ok()
}

fn run_pipeline<F>(
    ctrl: &LaunchController,
    cfg: &LauncherConfig,
    repo_root: &Path,
    launcher_root: &Path,
    victory_exe: &Path,
    game_exe: &Path,
    warm_only: bool,
    preload_all: bool,
    emit: &F,
) where
    F: Fn(LaunchStatusEvent),
{
    let logs_dir = local_app_data().join("victory").join("logs");
    if let Err(e) = std::fs::create_dir_all(&logs_dir) {
        emit(error_event(&format!("Could not create logs directory: {e}")));
        return;
    }

    let stamp = compact_timestamp();
    let pid = std::process::id();
    let log_path = logs_dir.join(format!("rtx3050-{stamp}-{pid}.log"));
    let csv_path = logs_dir.join(format!("rtx3050-{stamp}-{pid}.frames.csv"));

    let _ = std::fs::create_dir_all(repo_root);
    let mut env_map = build_launch_env(cfg, repo_root, &csv_path);
    let local_splash = launcher_root.join("photo to use").join("intro-banner.jpg");
    let splash_path = if local_splash.is_file() {
        Some(local_splash)
    } else {
        crate::bundle::ensure_splash_image().ok()
    };
    if let Some(sp) = splash_path {
        env_map.insert(
            "VICTORY_SPLASH_IMAGE".to_owned(),
            sp.display().to_string(),
        );
    }

    // Write the standard `# console=... build=release preload=false switches: ...` header line
    // so both `play-rtx3050.ps1` tools and our Benchmarks tab recognize every run identically.
    let mut header = format!(
        "# console={} build=release preload=false launcher=victory-rust switches:",
        cfg.console
    );
    for (k, v) in &env_map {
        header.push(' ');
        header.push_str(k);
        header.push('=');
        header.push_str(v);
    }
    header.push_str("\r\n");

    let mut log_file = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
    {
        Ok(f) => f,
        Err(e) => {
            emit(error_event(&format!("Failed creating log file: {e}")));
            return;
        }
    };
    let _ = log_file.write_all(header.as_bytes());
    let _ = log_file.flush();

    // ---- Stage 1: Conditional Shader / Pipeline Warm or Full Preload ----
    if preload_all || warm_only || cfg.auto_warm {
        let cache_root = std::env::var_os("VICTORY_CACHE_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| victory_home_dir().join("cache"));
        let pipeline_cache = cache_root.join("pipelines");
        let missing_history = ["known-pipelines.bin", "known-shaders.bin", "early-pipelines.txt"]
            .iter()
            .any(|name| {
                std::fs::metadata(pipeline_cache.join(name))
                    .map(|m| m.len() == 0)
                    .unwrap_or(true)
            });

        let title_dir = game_exe.parent().unwrap_or(repo_root);
        let (warm_args, init_msg): (Vec<String>, &str) = if preload_all {
            (
                vec!["preload".to_owned(), title_dir.display().to_string()],
                "Preloading every title shader ahead of time (takes several minutes)...",
            )
        } else if missing_history {
            (
                vec!["shaders".to_owned(), title_dir.display().to_string()],
                "Preparing shaders from game files (first run)...",
            )
        } else {
            (
                vec![
                    "warm".to_owned(),
                    "--used".to_owned(),
                    "--jobs".to_owned(),
                    "4".to_owned(),
                ],
                "Verifying warmed pipelines for this GPU & build...",
            )
        };

        emit(LaunchStatusEvent {
            phase: "warming".to_owned(),
            percent: 8,
            message: init_msg.to_owned(),
            detail: String::new(),
            should_close_launcher: false,
            refresh_telemetry: false,
        });

        let mut cmd = prepare_command(victory_exe, repo_root, &env_map);
        cmd.args(&warm_args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        match cmd.spawn() {
            Ok(mut child) => {
                ctrl.set_pid(Some(child.id()));
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();

                let log_shared = Arc::new(Mutex::new(log_file));
                let log_err = Arc::clone(&log_shared);
                let err_handle = stderr.map(|se| {
                    std::thread::spawn(move || {
                        let reader = BufReader::new(se);
                        for line in reader.lines().map_while(Result::ok) {
                            if let Ok(mut f) = log_err.lock() {
                                let _ = writeln!(f, "# warm(err): {line}");
                            }
                        }
                    })
                });

                let mut last_pct: u8 = 10;
                if let Some(so) = stdout {
                    let reader = BufReader::new(so);
                    for line in reader.lines().map_while(Result::ok) {
                        if let Ok(mut f) = log_shared.lock() {
                            let _ = writeln!(f, "# warm: {line}");
                        }
                        if let Some(p) = parse_progress_percent(&line) {
                            last_pct = p.clamp(10, 95);
                        } else if last_pct < 85 {
                            last_pct = (last_pct + 2).min(85);
                        }
                        let short = truncate_line(&line, 68);
                        if !short.is_empty() {
                            emit(LaunchStatusEvent {
                                phase: "warming".to_owned(),
                                percent: last_pct,
                                message: "Warming shader & pipeline cache...".to_owned(),
                                detail: short,
                                should_close_launcher: false,
                                refresh_telemetry: false,
                            });
                        }
                    }
                }

                if let Some(h) = err_handle {
                    let _ = h.join();
                }
                let status = child.wait();
                ctrl.set_pid(None);

                log_file = match Arc::try_unwrap(log_shared) {
                    Ok(m) => m.into_inner().unwrap_or_else(|e| e.into_inner()),
                    Err(_) => match OpenOptions::new().append(true).open(&log_path) {
                        Ok(f) => f,
                        Err(e) => {
                            emit(error_event(&format!("Failed reopening log: {e}")));
                            return;
                        }
                    },
                };
                let _ = log_file.flush();

                if ctrl.cancel_flag.load(Ordering::SeqCst) {
                    emit(LaunchStatusEvent {
                        phase: "cancelled".to_owned(),
                        percent: 0,
                        message: "Shader warm cancelled".to_owned(),
                        detail: String::new(),
                        should_close_launcher: false,
                        refresh_telemetry: false,
                    });
                    return;
                }

                let ok = status.as_ref().is_ok_and(|s| s.success());
                if warm_only || preload_all {
                    emit(LaunchStatusEvent {
                        phase: if ok { "idle" } else { "error" }.to_owned(),
                        percent: if ok { 100 } else { 0 },
                        message: if ok {
                            if preload_all {
                                "Full shader preload finished cleanly".to_owned()
                            } else {
                                "Shader cache is 100% warmed and ready".to_owned()
                            }
                        } else {
                            format!(
                                "Shader warm exited with {:?}",
                                status.ok().and_then(|s| s.code())
                            )
                        },
                        detail: String::new(),
                        should_close_launcher: false,
                        refresh_telemetry: true,
                    });
                    return;
                }
            }
            Err(e) => {
                emit(error_event(&format!("Failed running victory.exe warm: {e}")));
                return;
            }
        }
    }

    if ctrl.cancel_flag.load(Ordering::SeqCst) {
        emit(LaunchStatusEvent {
            phase: "cancelled".to_owned(),
            percent: 0,
            message: "Launch cancelled".to_owned(),
            detail: String::new(),
            should_close_launcher: false,
            refresh_telemetry: false,
        });
        return;
    }

    // ---- Stage 2: Launch `victory.exe run <Exe> --console <console> --execute` ----
    emit(LaunchStatusEvent {
        phase: "launching".to_owned(),
        percent: 96,
        message: "Launching Grand Theft Auto VI...".to_owned(),
        detail: format!("Log: {}", log_path.file_name().unwrap_or_default().to_string_lossy()),
        should_close_launcher: false,
        refresh_telemetry: false,
    });

    // Redirect stdout & stderr directly to the open OS log file handle!
    // This guarantees ZERO broken-pipe crashes when autoClose exits the launcher,
    // AND zero CPU overhead copying lines on the launcher process while playing.
    let err_file = match log_file.try_clone() {
        Ok(f) => f,
        Err(e) => {
            emit(error_event(&format!("Failed cloning log handle: {e}")));
            return;
        }
    };

    // Ensure MFG Unlocker follows the launcher's chosen multiplier & uses NVIDIA Ampere
    // DLSS-G rather than missing Intel XeMFG (`xemfgStandalone=1` causes runtime_not_found).
    if cfg.mfg_unlocker && env_map.contains_key("VICTORY_MFG_UNLOCKER_DLL") {
        sync_mfg_unlocker_config(victory_exe, cfg);
    }

    let mut game_cmd = prepare_command(victory_exe, repo_root, &env_map);
    game_cmd
        .arg("run")
        .arg(game_exe)
        .arg("--console")
        .arg(&cfg.console)
        .arg("--execute")
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(err_file));

    let mut child = match game_cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            emit(error_event(&format!("Failed launching victory.exe: {e}")));
            return;
        }
    };

    let game_pid = child.id();
    ctrl.set_pid(Some(game_pid));

    if cfg.auto_close {
        // Detach cleanly and ask main event loop to close launcher after brief confirmation
        // so 100% of launcher + WebView2 memory is freed on 16 GB RAM systems.
        emit(LaunchStatusEvent {
            phase: "running".to_owned(),
            percent: 100,
            message: "Grand Theft Auto VI launched — closing launcher to free RAM".to_owned(),
            detail: format!("PID {game_pid} · {}", cfg.console),
            should_close_launcher: true,
            refresh_telemetry: false,
        });
        // Give the UI ~900 ms to show feedback before the window exits cleanly.
        std::thread::sleep(Duration::from_millis(900));
        return;
    }

    emit(LaunchStatusEvent {
        phase: "running".to_owned(),
        percent: 100,
        message: "Grand Theft Auto VI is running".to_owned(),
        detail: format!("PID {game_pid} · {}", cfg.console),
        should_close_launcher: false,
        refresh_telemetry: false,
    });

    let exit_code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    ctrl.set_pid(None);

    if let Ok(mut f) = OpenOptions::new().append(true).open(&log_path) {
        let _ = writeln!(f, "# game exited code={exit_code} (0x{:08X})", exit_code as u32);
    }

    emit(LaunchStatusEvent {
        phase: "exited".to_owned(),
        percent: 0,
        message: if exit_code == 0 {
            "Session finished cleanly — Benchmarks updated".to_owned()
        } else {
            format!("Game exited (code {exit_code}) — check Logs for details")
        },
        detail: log_path.display().to_string(),
        should_close_launcher: false,
        refresh_telemetry: true,
    });
}

fn prepare_command(
    victory_exe: &Path,
    repo_root: &Path,
    env_map: &BTreeMap<String, String>,
) -> Command {
    const KEEP_PATHS: &[&str] = &[
        "VICTORY_HOME",
        "VICTORY_MNK_BINDINGS",
        "VICTORY_CONFIG",
        "VICTORY_GAME_DIR",
        "VICTORY_CACHE_DIR",
        "VICTORY_DATA_DIR",
        "VICTORY_STREAMLINE_DIR",
        "VICTORY_FIDELITYFX_DIR",
    ];

    let mut cmd = Command::new(victory_exe);
    cmd.current_dir(repo_root);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    // Strip any stale VICTORY_* switches inherited from parent shell, preserving path overrides.
    for (k, _) in std::env::vars_os() {
        let ks = k.to_string_lossy();
        if ks.starts_with("VICTORY_") && !KEEP_PATHS.iter().any(|p| ks.eq_ignore_ascii_case(p)) {
            cmd.env_remove(&k);
        }
    }
    for (k, v) in env_map {
        cmd.env(k, v);
    }
    cmd
}

/// Builds the complete unified `VICTORY_*` environment map covering all F1
/// settings + `scripts/play-rtx3050.ps1` optimizations + Always Fullscreen + No F1.
pub fn build_launch_env(
    cfg: &LauncherConfig,
    repo_root: &Path,
    csv_path: &Path,
) -> BTreeMap<String, String> {
    let mut e = BTreeMap::<String, String>::new();
    let mut set = |k: &str, v: &str| {
        e.insert(k.to_owned(), v.to_owned());
    };

    let series_s = cfg.console == "series-s";
    let thin_on = cfg.thin_threads != "0";

    // Core input, prompts & M&K (replaces F1 input rows)
    set("VICTORY_MNK", if cfg.mnk { "1" } else { "0" });
    if !cfg.prompts.is_empty() {
        set("VICTORY_PROMPTS", &cfg.prompts);
    }
    if !cfg.native_mouse {
        set("VICTORY_NATIVE_MOUSE", "0");
    }
    if cfg.vehicle_auto_center {
        set("VICTORY_VEHICLE_AUTO_CENTER", "1");
    }
    if cfg.mouse_capture {
        set("VICTORY_MOUSE_CAPTURE", "1");
    }
    if cfg.ime_english {
        set("VICTORY_IME_ENGLISH", "1");
    }

    // Bake-safe parallel recording & submission pipeline
    set("VICTORY_THIN", if thin_on { "1" } else { "0" });
    if thin_on {
        set("VICTORY_THIN_THREADS", &cfg.thin_threads);
    }
    if cfg.join_parts {
        set("VICTORY_JOIN_PARTS", "8");
    }
    if cfg.async_submit {
        set("VICTORY_ASYNC_SUBMIT", "1");
    }
    set("VICTORY_HEAP_HOOKS", if cfg.heap_hooks { "1" } else { "0" });

    // Relay, card buffers & PCIe 3.0 x8 relief
    set("VICTORY_RELAY", &cfg.relay);
    set("VICTORY_RELAY_COPY", "1");
    set("VICTORY_WIDE_BACK", "1");
    set("VICTORY_CARD_REHASH_RUNS", "1");
    set("VICTORY_JOIN_COPIES", "1");
    set("VICTORY_CARD_STEPS", &cfg.card_steps);
    set("VICTORY_CARD_AWAKE", "0");
    set("VICTORY_CARD_BATCH", "1");
    set("VICTORY_SHARED_BUFFER_BLOCKS", "1");
    if cfg.buffer_pool {
        set("VICTORY_BUFFER_POOL", "1");
    }
    set("VICTORY_UPLOAD_POOL_MB", if cfg.upload_pool { "64" } else { "0" });
    set("VICTORY_CARD_CPU_HEAP", if cfg.card_cpu_heap { "1" } else { "0" });
    set("VICTORY_UPLOAD_QUEUE", &cfg.upq);
    set("VICTORY_CARD_METER", if cfg.card_meter { "1" } else { "0" });
    set("VICTORY_CARD_BUFFERS_MIN_KB", &cfg.card_min_kb);
    set("VICTORY_CARD_BUFFERS_MB", "768");
    set("VICTORY_CARD_WINDOWS_MB", "192");
    set("VICTORY_CARD_WINDOWS_LATE", if cfg.card_win_late { "1" } else { "0" });
    set("VICTORY_CARD_WINDOWS_PERCENT", "93");
    set("VICTORY_CARD_WINDOWS_IDLE_MS", "30000");

    // Lazy compare, narrow barriers, helpers, DirectStorage NVMe
    set("VICTORY_LAZY_COMPARE_MB", "64");
    set("VICTORY_LAZY_NARROW", "1");
    if cfg.narrow_barriers {
        set("VICTORY_NARROW_BARRIERS", "1");
    }
    if cfg.port_constants {
        set("VICTORY_PORT_CONSTANTS", "1");
    }
    set("VICTORY_INDIRECT_WINDOW", "1");
    set("VICTORY_INDIRECT_BATCH", &cfg.indirect_batch);
    set("VICTORY_UPLOAD_AHEAD", "1");
    set("VICTORY_SHOW_AFTER", "1");
    set("VICTORY_MAP_THREADS", "1");
    set("VICTORY_HELPER_PRIORITY", "1");
    set("VICTORY_TEXSPK_PASS_MS", "12");
    set("VICTORY_PASSES_HOT", "1");
    set("VICTORY_BAKE_TEXTURES_MS", "8");
    if cfg.wc_no_back {
        set("VICTORY_WC_NO_BACK", "1");
        set("VICTORY_WC_NO_BACK_MIN_KB", "1024");
    }
    if cfg.soft_views {
        set("VICTORY_SOFT_VIEWS", "copies");
    }
    set("VICTORY_DSTORAGE_IO", "handles");
    set("VICTORY_DSTORAGE_STAGING_MB", "256");

    // 6 GB VRAM anti-spill texture pipeline + transient RT aliasing
    set("VICTORY_ALIAS_TARGETS", if cfg.alias_rt { "1" } else { "0" });
    set("VICTORY_TEXTURE_POOL", "1");
    set("VICTORY_POOL_BLOCK_MB", "4");
    set("VICTORY_STAGING_BLOCK_MB", "8");
    set("VICTORY_RIPE_BLOCKS", "0");
    if cfg.texture_no_wait {
        set("VICTORY_TEXTURE_NO_WAIT", "1");
    }
    set("VICTORY_TEXTURE_CATCHUP", "0");
    set("VICTORY_TEXTURE_STAGE_MS", "24");
    set("VICTORY_LEVELS_ON_DEMAND", "0");
    set("VICTORY_PRELUDE_UPLOADS", "1");
    set("VICTORY_SHOW_NEW_LATER", "1");
    set("VICTORY_POOL_SMALL", "single");
    set("VICTORY_TABLED_REREAD", "1");
    set("VICTORY_QUEUE_HOST_TEXTURES", "0");
    set("VICTORY_TEXTURE_MAX_DIM", &cfg.tex_dim);
    set("VICTORY_E5_TARGETS", "r11g11b10");
    set("VICTORY_CARD_ROOM_FOR_TARGETS_MB", "900");
    set("VICTORY_CARD_ROOM_FOR_TARGETS_SETTLE_MS", "10000");
    set("VICTORY_SLOT_EVICT", "1");
    set("VICTORY_BINDLESS_EVICT", "1");
    set("VICTORY_TARGET_EVICT", "1");
    set("VICTORY_ALLOCATOR_TRIM", if cfg.oom_guards { "1" } else { "0" });
    set("VICTORY_BUDGET_PACK", "1");

    // Descriptor heap sync
    set("VICTORY_HEAP_SYNC_FIRST", "1");
    set("VICTORY_SYNC_IN_PLACE", "1");
    set("VICTORY_SPANS_QUICK", "1");
    set("VICTORY_SYNC_FINE", "1");
    set("VICTORY_HEAP_SYNC_AT_SUBMIT", "1");

    // Indirect lighting & Step 2 shader/visual upgrades
    if !cfg.ambient.is_empty() {
        set("VICTORY_AMBIENT", &format!("{},0.14", cfg.ambient));
        set("VICTORY_AMBIENT_ONCE", "1");
    }
    if !cfg.ambient_air.is_empty() {
        set("VICTORY_AMBIENT_AIR", &cfg.ambient_air);
        set("VICTORY_AMBIENT_ALPHA", &cfg.ambient_air);
    }
    if cfg.ambient_specular {
        set("VICTORY_AMBIENT_SPECULAR", "1");
    }
    set("VICTORY_MIRROR_AMBIENT", if cfg.mirror_ambient { "1" } else { "0" });
    if cfg.early_depth {
        set("VICTORY_EARLY_DEPTH", "1");
    }
    if cfg.leave_out {
        set("VICTORY_LEAVE_OUT", "02384a60fda6f2d0,731a39171b568298");
    }
    set("VICTORY_NAN_SCRUB", if cfg.nan_scrub { "1" } else { "0" });
    set("VICTORY_MESH_LINK", if cfg.mesh_link { "1" } else { "0" });
    set("VICTORY_WATER_LIGHT", if cfg.water_light { "1" } else { "0" });
    if cfg.rt_bvh {
        set("VICTORY_BVH_BUILDER", "1");
    } else {
        set("VICTORY_BVH_MISS", "1");
    }

    // Background pipeline compilation
    set("VICTORY_PIPELINE_BOOK", "1");
    set("VICTORY_PIPELINE_WORKERS", "12");
    set("VICTORY_PIPELINE_WAIT_MS", "32");

    // Console resolution if Series X
    if !series_s {
        match cfg.x_res.as_str() {
            "1080to1440" => set("VICTORY_RENDER_1080P", "1"),
            "4k" => {}
            _ => set("VICTORY_NATIVE_1440P", "1"),
        }
    }

    // NVIDIA DLSS & AMD FSR 3 FrameGen SDK wiring
    let sl_dir = std::env::var_os("VICTORY_STREAMLINE_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join(r"nvidia-sdk\Streamline\bin\x64"));
    let has_dlss = sl_dir.join("sl.interposer.dll").is_file();

    let fx_dir = std::env::var_os("VICTORY_FIDELITYFX_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join(r"amd-sdk\FidelityFX\bin"));
    let has_fsr = fx_dir
        .join("amd_fidelityfx_framegeneration_dx12.dll")
        .is_file();

    if cfg.dlss != "off" && has_dlss {
        set("VICTORY_DLSS", "1");
        set("VICTORY_STREAMLINE_PRESENT", "1");
        set("VICTORY_DLSS_MODE", &cfg.dlss);
        if !cfg.dlss_preset.is_empty() {
            set("VICTORY_DLSS_PRESET", &cfg.dlss_preset);
        }
        set("VICTORY_STREAMLINE_DIR", &sl_dir.display().to_string());
        if series_s && !cfg.output_res.is_empty() {
            set("VICTORY_OUTPUT", &cfg.output_res);
        }
    } else if series_s {
        let out_res = if cfg.output_res.is_empty() {
            "1280x720"
        } else {
            cfg.output_res.as_str()
        };
        set("VICTORY_OUTPUT", out_res);
        set("VICTORY_UPSCALER", "6");
        set("VICTORY_RENDER_SCALE", "0.67");
    }

    let mfg_dll = crate::sdk::mfg_dll_path();
    let has_mfg = mfg_dll.is_file();
    if cfg.mfg_unlocker {
        set("VICTORY_MFG_UNLOCKER", "1");
        if has_mfg {
            set("VICTORY_MFG_UNLOCKER_DLL", &mfg_dll.display().to_string());
        }
    }

    let mut fg_active = false;
    let fg_wanted = cfg.fg_mult != "0";
    if fg_wanted {
        let prefer_dlss_mfg = cfg.mfg_unlocker && has_mfg && has_dlss;
        let want_fsr = cfg.fg_type == "fsr"
            || (cfg.fg_type == "auto" && has_fsr && cfg.fg_mult == "2" && !prefer_dlss_mfg);
        if want_fsr && has_fsr {
            set("VICTORY_FSR_FRAMEGEN", "1");
            set("VICTORY_FIDELITYFX_DIR", &fx_dir.display().to_string());
            set("VICTORY_FRAMEGEN_X", "2");
            fg_active = true;
        } else if cfg.fg_type != "fsr" && has_dlss {
            set("VICTORY_FRAMEGEN", "1");
            set("VICTORY_FRAMEGEN_X", &cfg.fg_mult);
            fg_active = true;
        }
    }

    if fg_active {
        if series_s && cfg.output_res == "1280x720" {
            // 720p frees ~450 MiB of swapchain/RT VRAM; give texture pool room so slots
            // are not prematurely evicted or held back while still staying below DXGI budget.
            set("VICTORY_TEXTURE_ROOM_PERCENT", "90");
            set("VICTORY_SLOT_EVICT_PERCENT", "86");
            set("VICTORY_SLOT_EVICT_LOW_PERCENT", "79");
        } else {
            set("VICTORY_TEXTURE_ROOM_PERCENT", "86");
            set("VICTORY_SLOT_EVICT_PERCENT", "82");
            set("VICTORY_SLOT_EVICT_LOW_PERCENT", "75");
        }
        if !thin_on {
            set("VICTORY_ASYNC_SUBMIT", "1");
        }
    } else {
        set("VICTORY_TEXTURE_ROOM_PERCENT", "88");
        set("VICTORY_SLOT_EVICT_PERCENT", "84");
        set("VICTORY_SLOT_EVICT_LOW_PERCENT", "77");
    }

    // Frame rate cap
    let fps_val: u32 = cfg.fps.parse().unwrap_or(1000).clamp(1, 1000);
    let interval_us = ((1_000_000.0 / f64::from(fps_val)).round() as u32).max(1);
    set("VICTORY_FRAME_INTERVAL_US", &interval_us.to_string());

    // Phase 3 invariants: ALWAYS fullscreen & NEVER F1 menu
    set("VICTORY_FULLSCREEN", "1");
    set("VICTORY_F1_MENU", "0");
    set("VICTORY_PANEL", if cfg.f3_panel { "1" } else { "0" });
    set("VICTORY_FPS_LINE", if cfg.fps_hud { "1" } else { "0" });
    set("VICTORY_BENCH_CSV", &csv_path.display().to_string());
    set(
        "VICTORY_MENU_FILE",
        &repo_root.join("victory-settings.txt").display().to_string(),
    );

    // Keep menu metadata synced for telemetry & play scripts
    set("VICTORY_MENU_CONSOLE", &cfg.console);
    set("VICTORY_MENU_RES", &cfg.x_res);
    set("VICTORY_MENU_DLSS", &cfg.dlss);
    set("VICTORY_MENU_FPS", &fps_val.to_string());
    set("VICTORY_MENU_FRAMEGEN", if fg_active { &cfg.fg_mult } else { "0" });
    set("VICTORY_MENU_FG_TYPE", &cfg.fg_type);

    e
}

fn error_event(msg: &str) -> LaunchStatusEvent {
    LaunchStatusEvent {
        phase: "error".to_owned(),
        percent: 0,
        message: msg.to_owned(),
        detail: String::new(),
        should_close_launcher: false,
        refresh_telemetry: false,
    }
}

fn parse_progress_percent(line: &str) -> Option<u8> {
    // Recognizes patterns like `120 / 3508` or `120/3508` or `45%`
    for tok in line.split_whitespace() {
        if let Some(p) = tok.strip_suffix('%') {
            if let Ok(v) = p.parse::<f64>() {
                return Some((v.round() as i32).clamp(0, 100) as u8);
            }
        }
        if let Some((a, b)) = tok.split_once('/') {
            let a = a.trim_matches(|c: char| !c.is_ascii_digit());
            let b = b.trim_matches(|c: char| !c.is_ascii_digit());
            if let (Ok(num), Ok(den)) = (a.parse::<f64>(), b.parse::<f64>()) {
                if den > 0.0 && num <= den {
                    return Some(((num / den) * 100.0).round().clamp(0.0, 100.0) as u8);
                }
            }
        }
    }
    None
}

fn truncate_line(line: &str, max_chars: usize) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_owned()
    } else {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

#[cfg(windows)]
fn compact_timestamp() -> String {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[cfg(not(windows))]
fn compact_timestamp() -> String {
    "20261202-000000".to_owned()
}

#[cfg(windows)]
fn kill_pid(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(windows))]
fn kill_pid(_pid: u32) {}

/// Keeps `RTXMFG-Universal.json` and `RTXMFG-UI.ini` beside `victory.exe` synced
/// to the launcher's chosen multiplier (`2..=6`) with `xemfgStandalone = 0` so
/// missing Intel XeSS DLLs never block NVIDIA Ampere DLSS Multi-FrameGen.
fn sync_mfg_unlocker_config(victory_exe: &Path, cfg: &LauncherConfig) {
    let Some(dir) = victory_exe.parent() else {
        return;
    };
    let mult: u32 = cfg.fg_mult.parse().unwrap_or(2).clamp(2, 6);

    let json_path = dir.join("RTXMFG-Universal.json");
    if let Ok(raw) = std::fs::read_to_string(&json_path) {
        if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(obj) = val.as_object_mut() {
                obj.insert("followGame".to_owned(), serde_json::json!(true));
                obj.insert("mode".to_owned(), serde_json::json!("follow"));
                obj.insert("multiplier".to_owned(), serde_json::json!(mult));
                obj.insert("xemfgStandalone".to_owned(), serde_json::json!(0));
                obj.insert("vsyncMode".to_owned(), serde_json::json!(0));
                obj.insert("intervalLogging".to_owned(), serde_json::json!(false));
                obj.insert("dlssSrPreset".to_owned(), serde_json::json!(0));
            }
            if let Ok(out) = serde_json::to_string(&val) {
                let _ = std::fs::write(&json_path, out);
            }
        }
    }

    let ini_path = dir.join("RTXMFG-UI.ini");
    if let Ok(raw) = std::fs::read_to_string(&ini_path) {
        let mut lines = Vec::new();
        for line in raw.lines() {
            if line.starts_with("FollowGameMode=") {
                lines.push("FollowGameMode=1".to_owned());
            } else if line.starts_with("Multiplier=") {
                lines.push(format!("Multiplier={mult}"));
            } else {
                lines.push(line.to_owned());
            }
        }
        let _ = std::fs::write(&ini_path, format!("{}\r\n", lines.join("\r\n")));
    }
}
