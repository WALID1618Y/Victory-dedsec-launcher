//! Persistent launcher configuration, `victory-settings.txt` sync,
//! `bindings.ini` editor, and native Win32 file picker.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::telemetry::local_app_data;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherConfig {
    pub profile: String,
    pub game_exe: String,
    // Display & Upscaling
    pub console: String,
    pub output_res: String,
    pub x_res: String,
    pub dlss: String,
    pub dlss_preset: String,
    pub fg_mult: String,
    pub fg_type: String,
    pub mfg_unlocker: bool,
    pub fps: String,
    pub fullscreen: bool,
    // Launcher Behavior
    pub auto_close: bool,
    pub auto_warm: bool,
    // Controls & Input (F1 + M&K)
    pub mnk: bool,
    pub prompts: String,
    pub native_mouse: bool,
    pub vehicle_auto_center: bool,
    pub mouse_capture: bool,
    pub ime_english: bool,
    // Lighting & Visuals (F1 + Step 2)
    pub mirror_ambient: bool,
    pub ambient: String,
    pub ambient_specular: bool,
    pub ambient_air: String,
    pub nan_scrub: bool,
    pub mesh_link: bool,
    pub water_light: bool,
    pub rt_bvh: bool,
    pub leave_out: bool,
    // In-Game HUD / F1 Replacement
    pub disable_f1: bool,
    pub f3_panel: bool,
    pub fps_hud: bool,
    // Engine & Memory (F1 + Step 1)
    pub tex_dim: String,
    pub thin_threads: String,
    pub join_parts: bool,
    pub async_submit: bool,
    pub upq: String,
    pub relay: String,
    pub card_steps: String,
    pub indirect_batch: String,
    pub card_min_kb: String,
    pub alias_rt: bool,
    pub heap_hooks: bool,
    pub card_cpu_heap: bool,
    pub card_win_late: bool,
    pub upload_pool: bool,
    pub buffer_pool: bool,
    pub oom_guards: bool,
    pub early_depth: bool,
    pub wc_no_back: bool,
    pub soft_views: bool,
    pub texture_no_wait: bool,
    pub narrow_barriers: bool,
    pub port_constants: bool,
    pub card_meter: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            profile: "maxfps".to_owned(),
            game_exe: String::new(),
            console: "series-s".to_owned(),
            output_res: String::new(),
            x_res: "1440".to_owned(),
            dlss: "performance".to_owned(),
            dlss_preset: String::new(),
            fg_mult: "2".to_owned(),
            fg_type: "fsr".to_owned(),
            mfg_unlocker: false,
            fps: "1000".to_owned(),
            fullscreen: true,
            auto_close: true,
            auto_warm: true,
            mnk: true,
            prompts: String::new(),
            native_mouse: true,
            vehicle_auto_center: false,
            mouse_capture: false,
            ime_english: true,
            mirror_ambient: true,
            ambient: "0.8".to_owned(),
            ambient_specular: true,
            ambient_air: "1.5".to_owned(),
            nan_scrub: true,
            mesh_link: true,
            water_light: false,
            rt_bvh: false,
            leave_out: true,
            disable_f1: true,
            f3_panel: false,
            fps_hud: false,
            tex_dim: "512".to_owned(),
            thin_threads: "4".to_owned(),
            join_parts: true,
            async_submit: false,
            upq: "0".to_owned(),
            relay: "2".to_owned(),
            card_steps: "2".to_owned(),
            indirect_batch: "2".to_owned(),
            card_min_kb: "512".to_owned(),
            alias_rt: true,
            heap_hooks: true,
            card_cpu_heap: true,
            card_win_late: true,
            upload_pool: true,
            buffer_pool: true,
            oom_guards: true,
            early_depth: true,
            wc_no_back: true,
            soft_views: true,
            texture_no_wait: true,
            narrow_barriers: true,
            port_constants: false,
            card_meter: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyBindEntry {
    pub key: String,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BindingsConfig {
    pub sensitivity: f32,
    pub entries: Vec<KeyBindEntry>,
}

const DEFAULT_BIND_ROWS: &[(&str, &str, &str)] = &[
    ("MoveUp", "Move Forward / Accelerate", "W"),
    ("MoveDown", "Move Back / Brake", "S"),
    ("MoveLeft", "Strafe / Steer Left", "A"),
    ("MoveRight", "Strafe / Steer Right", "D"),
    ("RT", "Shoot / Right Trigger", "Mouse1"),
    ("LT", "Aim / Left Trigger", "Mouse2"),
    ("A", "Sprint / Confirm (A)", "Enter, Shift"),
    ("B", "Reload / Cancel (B)", "Backspace, R"),
    ("X", "Jump / Climb (X)", "Space"),
    ("Y", "Enter Vehicle / Interact (Y)", "F"),
    ("LB", "Weapon Wheel / LB", "Tab"),
    ("RB", "Cover / RB", "Q"),
    ("LS", "Crouch / Stealth (LS)", "Ctrl"),
    ("RS", "Look Behind / RS", "Mouse3"),
    ("Menu", "Pause Menu", "Esc"),
    ("View", "Camera View", "V"),
    ("DpadUp", "Phone / D-Pad Up", "Up"),
    ("DpadDown", "D-Pad Down", "Down"),
    ("DpadLeft", "D-Pad Left", "Left"),
    ("DpadRight", "D-Pad Right", "Right"),
];

impl Default for BindingsConfig {
    fn default() -> Self {
        Self {
            sensitivity: 0.135,
            entries: DEFAULT_BIND_ROWS
                .iter()
                .map(|(k, label, v)| KeyBindEntry {
                    key: (*k).to_owned(),
                    label: (*label).to_owned(),
                    value: (*v).to_owned(),
                })
                .collect(),
        }
    }
}

pub fn victory_home_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("VICTORY_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    local_app_data().join("victory")
}

pub fn launcher_config_path() -> PathBuf {
    victory_home_dir().join("launcher-config.json")
}

pub fn last_exe_path() -> PathBuf {
    victory_home_dir().join("last-exe.txt")
}

pub fn bindings_ini_path() -> PathBuf {
    if let Some(p) = std::env::var_os("VICTORY_MNK_BINDINGS").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    victory_home_dir().join("bindings.ini")
}

/// Loads persisted `LauncherConfig`, seeding from `victory-settings.txt` + `last-exe.txt`
/// on first run, while enforcing Phase 3's Always Fullscreen & No-F1 rules.
pub fn load_config(repo_root: &Path, detected_exe: &str) -> LauncherConfig {
    let cfg_path = launcher_config_path();
    let mut cfg = if let Ok(text) = std::fs::read_to_string(&cfg_path) {
        serde_json::from_str::<LauncherConfig>(&text).unwrap_or_default()
    } else {
        let mut seeded = LauncherConfig::default();
        seed_from_victory_settings(&mut seeded, &repo_root.join("victory-settings.txt"));
        seeded
    };

    // Phase 3 invariants: always launch fullscreen and replace F1 menu cleanly.
    cfg.fullscreen = true;
    cfg.disable_f1 = true;

    if cfg.game_exe.trim().is_empty() || !Path::new(&cfg.game_exe).is_file() {
        if let Ok(saved_exe) = std::fs::read_to_string(last_exe_path()) {
            let trimmed = saved_exe.trim();
            if !trimmed.is_empty() && Path::new(trimmed).is_file() {
                cfg.game_exe = trimmed.to_owned();
            }
        }
    }
    if cfg.game_exe.trim().is_empty() && !detected_exe.trim().is_empty() {
        cfg.game_exe = detected_exe.trim().to_owned();
    }
    cfg
}

fn seed_from_victory_settings(cfg: &mut LauncherConfig, settings_path: &Path) {
    let Ok(text) = std::fs::read_to_string(settings_path) else {
        return;
    };
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            map.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    if let Some(v) = map.get("VICTORY_MENU_CONSOLE") {
        if matches!(v.as_str(), "series-s" | "series-x") {
            cfg.console = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_MENU_RES") {
        if matches!(v.as_str(), "1440" | "1080to1440" | "4k") {
            cfg.x_res = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_OUTPUT") {
        if matches!(v.as_str(), "" | "1280x720" | "1664x936" | "1920x1080") {
            cfg.output_res = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_MENU_DLSS") {
        if matches!(
            v.as_str(),
            "ultraperformance" | "performance" | "balanced" | "quality" | "dlaa" | "off"
        ) {
            cfg.dlss = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_DLSS_PRESET") {
        if matches!(v.as_str(), "" | "k" | "j" | "m" | "l" | "e") {
            cfg.dlss_preset = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_MENU_FRAMEGEN") {
        if matches!(v.as_str(), "0" | "2" | "3" | "4" | "5" | "6") {
            cfg.fg_mult = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_MENU_FG_TYPE") {
        if matches!(v.as_str(), "auto" | "fsr" | "dlss") {
            cfg.fg_type = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_MFG_UNLOCKER") {
        cfg.mfg_unlocker = v == "1";
    }
    if let Some(v) = map.get("VICTORY_MENU_FPS") {
        if matches!(v.as_str(), "1000" | "120" | "60" | "30") {
            cfg.fps = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_IME_ENGLISH") {
        cfg.ime_english = v == "1";
    }
    if let Some(v) = map.get("VICTORY_PROMPTS") {
        if matches!(v.as_str(), "" | "keys" | "gamepad") {
            cfg.prompts = v.clone();
        }
    }
    if let Some(v) = map.get("VICTORY_NATIVE_MOUSE") {
        cfg.native_mouse = v != "0";
    }
    if let Some(v) = map.get("VICTORY_VEHICLE_AUTO_CENTER") {
        cfg.vehicle_auto_center = v == "1";
    }
    if let Some(v) = map.get("VICTORY_MOUSE_CAPTURE") {
        cfg.mouse_capture = v == "1";
    }
    if let Some(v) = map.get("VICTORY_FPS_LINE") {
        cfg.fps_hud = v == "1";
    }
    if let Some(v) = map.get("VICTORY_PANEL") {
        cfg.f3_panel = v == "1";
    }
    if let Some(v) = map.get("VICTORY_WATER_LIGHT") {
        cfg.water_light = v != "0";
    }
    if let Some(v) = map.get("VICTORY_BVH_BUILDER") {
        cfg.rt_bvh = v == "1";
    }
    if let Some(v) = map.get("VICTORY_AMBIENT_SPECULAR") {
        cfg.ambient_specular = v == "1";
    }
}

/// Saves `launcher-config.json`, updates `last-exe.txt`, and syncs `victory-settings.txt`.
pub fn save_config(cfg: &LauncherConfig, repo_root: &Path) -> Result<(), String> {
    let mut sanitized = cfg.clone();
    sanitized.fullscreen = true;
    sanitized.disable_f1 = true;

    let home = victory_home_dir();
    std::fs::create_dir_all(&home).map_err(|e| format!("Failed creating {}: {e}", home.display()))?;

    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| format!("Failed serializing config: {e}"))?;
    atomic_write(&launcher_config_path(), json.as_bytes())?;

    if !sanitized.game_exe.trim().is_empty() {
        let _ = atomic_write(&last_exe_path(), sanitized.game_exe.trim().as_bytes());
    }

    sync_victory_settings(&sanitized, &repo_root.join("victory-settings.txt"))?;
    Ok(())
}

/// Writes `victory-settings.txt` with every setting previously managed by F1
/// plus Step 1/2 launcher settings.
pub fn sync_victory_settings(cfg: &LauncherConfig, path: &Path) -> Result<(), String> {
    let mut existing = BTreeMap::<String, String>::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                existing.insert(k.trim().to_owned(), v.trim().to_owned());
            }
        }
    }

    let s_res = match cfg.dlss.as_str() {
        "dlaa" => "1080",
        "quality" => "720",
        "balanced" => "626",
        "performance" => "540",
        "ultraperformance" => "360",
        _ => "720",
    };
    let ambient_val = if cfg.ambient.is_empty() {
        String::new()
    } else {
        format!("{},0.14", cfg.ambient)
    };
    let leave_out = if cfg.leave_out {
        "02384a60fda6f2d0,731a39171b568298"
    } else {
        ""
    };

    let managed: &[(&str, &str)] = &[
        ("VICTORY_MENU_CONSOLE", &cfg.console),
        ("VICTORY_OUTPUT", &cfg.output_res),
        ("VICTORY_MENU_RES", &cfg.x_res),
        ("VICTORY_MENU_S_RES", s_res),
        ("VICTORY_MENU_DLSS", &cfg.dlss),
        ("VICTORY_DLSS_PRESET", &cfg.dlss_preset),
        ("VICTORY_MENU_FRAMEGEN", &cfg.fg_mult),
        ("VICTORY_MENU_FG_TYPE", &cfg.fg_type),
        ("VICTORY_MFG_UNLOCKER", if cfg.mfg_unlocker { "1" } else { "" }),
        ("VICTORY_MENU_FPS", &cfg.fps),
        ("VICTORY_FULLSCREEN", "1"),
        ("VICTORY_F1_MENU", "0"),
        ("VICTORY_MNK", if cfg.mnk { "1" } else { "0" }),
        ("VICTORY_PROMPTS", &cfg.prompts),
        ("VICTORY_NATIVE_MOUSE", if cfg.native_mouse { "" } else { "0" }),
        ("VICTORY_VEHICLE_AUTO_CENTER", if cfg.vehicle_auto_center { "1" } else { "" }),
        ("VICTORY_MOUSE_CAPTURE", if cfg.mouse_capture { "1" } else { "" }),
        ("VICTORY_IME_ENGLISH", if cfg.ime_english { "1" } else { "" }),
        ("VICTORY_FPS_LINE", if cfg.fps_hud { "1" } else { "0" }),
        ("VICTORY_PANEL", if cfg.f3_panel { "1" } else { "0" }),
        ("VICTORY_TEXTURE_MAX_DIM", &cfg.tex_dim),
        ("VICTORY_THIN", if cfg.thin_threads == "0" { "0" } else { "1" }),
        ("VICTORY_THIN_THREADS", if cfg.thin_threads == "0" { "4" } else { &cfg.thin_threads }),
        ("VICTORY_JOIN_PARTS", if cfg.join_parts { "8" } else { "" }),
        ("VICTORY_ASYNC_SUBMIT", if cfg.async_submit { "1" } else { "" }),
        ("VICTORY_UPLOAD_QUEUE", &cfg.upq),
        ("VICTORY_RELAY", &cfg.relay),
        ("VICTORY_CARD_STEPS", &cfg.card_steps),
        ("VICTORY_INDIRECT_BATCH", &cfg.indirect_batch),
        ("VICTORY_CARD_BUFFERS_MIN_KB", &cfg.card_min_kb),
        ("VICTORY_ALIAS_TARGETS", if cfg.alias_rt { "1" } else { "0" }),
        ("VICTORY_HEAP_HOOKS", if cfg.heap_hooks { "1" } else { "0" }),
        ("VICTORY_CARD_CPU_HEAP", if cfg.card_cpu_heap { "1" } else { "0" }),
        ("VICTORY_CARD_WINDOWS_LATE", if cfg.card_win_late { "1" } else { "0" }),
        ("VICTORY_UPLOAD_POOL_MB", if cfg.upload_pool { "64" } else { "0" }),
        ("VICTORY_BUFFER_POOL", if cfg.buffer_pool { "1" } else { "" }),
        ("VICTORY_EARLY_DEPTH", if cfg.early_depth { "1" } else { "" }),
        ("VICTORY_WC_NO_BACK", if cfg.wc_no_back { "1" } else { "" }),
        ("VICTORY_SOFT_VIEWS", if cfg.soft_views { "copies" } else { "" }),
        ("VICTORY_TEXTURE_NO_WAIT", if cfg.texture_no_wait { "1" } else { "" }),
        ("VICTORY_NARROW_BARRIERS", if cfg.narrow_barriers { "1" } else { "" }),
        ("VICTORY_PORT_CONSTANTS", if cfg.port_constants { "1" } else { "" }),
        ("VICTORY_CARD_METER", if cfg.card_meter { "1" } else { "0" }),
        ("VICTORY_MIRROR_AMBIENT", if cfg.mirror_ambient { "1" } else { "0" }),
        ("VICTORY_AMBIENT", &ambient_val),
        ("VICTORY_AMBIENT_SPECULAR", if cfg.ambient_specular { "1" } else { "" }),
        ("VICTORY_AMBIENT_AIR", &cfg.ambient_air),
        ("VICTORY_NAN_SCRUB", if cfg.nan_scrub { "1" } else { "0" }),
        ("VICTORY_MESH_LINK", if cfg.mesh_link { "1" } else { "0" }),
        ("VICTORY_WATER_LIGHT", if cfg.water_light { "1" } else { "0" }),
        ("VICTORY_LEAVE_OUT", leave_out),
        ("VICTORY_BVH_BUILDER", if cfg.rt_bvh { "1" } else { "" }),
        ("VICTORY_BVH_MISS", if cfg.rt_bvh { "0" } else { "1" }),
    ];

    for (k, v) in managed {
        existing.insert((*k).to_owned(), (*v).to_owned());
    }

    let mut out = String::from(
        "# Saved by VIctory Leonida Launcher (replaces F1 menu); applied at every start.\r\n",
    );
    for (k, v) in &existing {
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push_str("\r\n");
    }
    atomic_write(path, out.as_bytes())
}

/// Loads user `bindings.ini` (falling back to repo default `bindings.ini` if needed).
pub fn load_bindings(repo_root: &Path) -> BindingsConfig {
    let user_path = bindings_ini_path();
    let text = std::fs::read_to_string(&user_path)
        .or_else(|_| std::fs::read_to_string(repo_root.join("bindings.ini")))
        .unwrap_or_else(|_| crate::bundle::DEFAULT_BINDINGS_INI.to_owned());
    parse_bindings_ini(&text)
}

pub fn parse_bindings_ini(text: &str) -> BindingsConfig {
    let mut cfg = BindingsConfig::default();
    let mut values = BTreeMap::<String, String>::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            values.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    if let Some(s) = values.get("sensitivity") {
        if let Ok(parsed) = s.parse::<f32>() {
            if parsed.is_finite() && parsed > 0.0 {
                cfg.sensitivity = parsed.clamp(0.01, 1.0);
            }
        }
    }
    for entry in &mut cfg.entries {
        if let Some(v) = values.get(&entry.key.to_ascii_lowercase()) {
            entry.value = v.clone();
        }
    }
    cfg
}

/// Saves `bindings.ini` to `%LOCALAPPDATA%\victory\bindings.ini`, preserving
/// original header comments and formatting cleanly.
pub fn save_bindings(cfg: &BindingsConfig, repo_root: &Path) -> Result<PathBuf, String> {
    let path = bindings_ini_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }

    let existing = std::fs::read_to_string(&path)
        .or_else(|_| std::fs::read_to_string(repo_root.join("bindings.ini")))
        .unwrap_or_else(|_| crate::bundle::DEFAULT_BINDINGS_INI.to_owned());

    let mut header_comments = Vec::new();
    for line in existing.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            header_comments.push(line.to_owned());
        } else if !t.is_empty() {
            break;
        }
    }
    if header_comments.is_empty() {
        header_comments.push(
            "# Edited by VIctory Leonida Launcher. Restart to refresh in-game button icons."
                .to_owned(),
        );
    }

    let mut out = String::new();
    for c in header_comments {
        out.push_str(&c);
        out.push_str("\r\n");
    }
    out.push_str(&format!("Sensitivity = {:.3}\r\n", cfg.sensitivity.clamp(0.01, 1.0)));
    for entry in &cfg.entries {
        let val = entry.value.trim();
        out.push_str(&format!("{} = {}\r\n", entry.key, val));
    }

    atomic_write(&path, out.as_bytes())?;
    Ok(path)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp.victory");
    std::fs::write(&tmp, bytes).map_err(|e| format!("Failed writing {}: {e}", tmp.display()))?;
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path).map_err(|e2| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed saving {} ({err}; retry: {e2})", path.display())
        })?;
    }
    Ok(())
}

/// Opens a native Windows File Open dialog to locate `game_scarlett_master.exe`.
#[cfg(windows)]
pub fn pick_game_exe(initial_path: &str) -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let mut file_buf = vec![0u16; 1024];
    let title: Vec<u16> = "Locate Grand Theft Auto VI Executable (game_scarlett_master.exe)\0"
        .encode_utf16()
        .collect();
    let filter: Vec<u16> = "Xbox / Title Executable (*.exe)\0*.exe\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();

    let init_dir_wide: Option<Vec<u16>> = Path::new(initial_path)
        .parent()
        .filter(|p| p.is_dir())
        .map(|p| {
            p.as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect()
        });

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    if let Some(ref dir) = init_dir_wide {
        ofn.lpstrInitialDir = dir.as_ptr();
    }
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let picked = String::from_utf16_lossy(&file_buf[..len]);
    (!picked.is_empty()).then_some(picked)
}

#[cfg(not(windows))]
pub fn pick_game_exe(_initial_path: &str) -> Option<String> {
    None
}
