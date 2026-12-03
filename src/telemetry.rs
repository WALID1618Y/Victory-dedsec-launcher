//! Read-only system, SDK, shader cache, and playtest log inspection.
//!
//! Strictly non-destructive: Phase 1 UI/UX reads real hardware and recent
//! benchmark runs from disk without modifying `victory-settings.txt` or
//! spawning the engine yet.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::{BindingsConfig, LauncherConfig, load_bindings, load_config};
use crate::launch::find_victory_exe;
use crate::saves::{SaveInventory, list_inventory};
use crate::sdk::{SdkStatus, inspect_sdks};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub gpu_name: String,
    pub vram_total_mb: u32,
    pub vram_budget_mb: u32,
    pub ram_total_gb: u32,
    pub dlss_installed: bool,
    pub fsr_fg_installed: bool,
    pub mfg_installed: bool,
    pub dlss_status: SdkStatus,
    pub fsr_status: SdkStatus,
    pub mfg_status: SdkStatus,
    pub victory_exe_found: bool,
    pub warmed_pipelines: u32,
    pub cache_ready: bool,
    pub game_exe_path: String,
    pub repo_path: String,
    pub photos_path: String,
    pub logs_path: String,
    pub extra_banners: Vec<String>,
    pub current_settings: BTreeMap<String, String>,
    pub config: LauncherConfig,
    pub bindings: BindingsConfig,
    pub saves: SaveInventory,
    pub recent_runs: Vec<BenchmarkRun>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkRun {
    pub id: String,
    pub label: String,
    pub world_frames: usize,
    pub medium_p50_ms: f64,
    pub heavy_p50_ms: f64,
    pub vram_peak_mib: u32,
    pub errors: usize,
    pub is_latest: bool,
}

pub fn collect_snapshot(launcher_root: &Path) -> SystemSnapshot {
    let repo_root = find_repo_root(launcher_root);
    let logs_dir = local_app_data().join("victory").join("logs");
    let cache_dir = local_app_data().join("victory").join("cache").join("pipelines");

    let (dlss_status, fsr_status, mfg_status) = inspect_sdks(&repo_root);
    let dlss_installed = dlss_status.installed;
    let fsr_fg_installed = fsr_status.installed;
    let mfg_installed = mfg_status.installed;

    let cache_ready = cache_dir.join("known-pipelines.bin").is_file()
        && cache_dir.join("known-shaders.bin").is_file();

    let (gpu_name, vram_total_mb, vram_budget_mb, warmed_pipelines, detected_exe) =
        inspect_latest_logs(&logs_dir);

    let config = load_config(&repo_root, &detected_exe);
    let bindings = load_bindings(&repo_root);
    let game_exe_path = if !config.game_exe.is_empty() {
        config.game_exe.clone()
    } else {
        detected_exe
    };
    let saves = list_inventory(&game_exe_path);
    let victory_exe_found = find_victory_exe(&repo_root).is_some();

    let current_settings = read_settings_file(&repo_root.join("victory-settings.txt"));
    let recent_runs = parse_recent_runs(&logs_dir);
    let extra_banners = discover_extra_photos(&launcher_root.join("photo to use"));

    SystemSnapshot {
        gpu_name,
        vram_total_mb,
        vram_budget_mb,
        ram_total_gb: total_ram_gb(),
        dlss_installed,
        fsr_fg_installed,
        mfg_installed,
        dlss_status,
        fsr_status,
        mfg_status,
        victory_exe_found,
        warmed_pipelines,
        cache_ready,
        game_exe_path,
        repo_path: repo_root.display().to_string(),
        photos_path: launcher_root.join("photo to use").display().to_string(),
        logs_path: logs_dir.display().to_string(),
        extra_banners,
        current_settings,
        config,
        bindings,
        saves,
        recent_runs,
    }
}

pub fn find_repo_root(launcher_root: &Path) -> PathBuf {
    let direct = launcher_root.join("VIctory-NVIDIA");
    if direct.is_dir() {
        return direct;
    }
    if let Some(parent) = launcher_root.parent() {
        let sibling = parent.join("VIctory-NVIDIA");
        if sibling.is_dir() {
            return sibling;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(3) {
            let candidate = ancestor.join("VIctory-NVIDIA");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    let portable = crate::bundle::portable_repo_dir();
    let _ = std::fs::create_dir_all(&portable);
    portable
}

pub fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn discover_extra_photos(photos_dir: &Path) -> Vec<String> {
    let known = ["game-background.jpg", "gta-vi-icon.webp", "intro-banner.jpg"];
    let mut extras = Vec::new();
    if let Ok(entries) = std::fs::read_dir(photos_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let is_img = lower.ends_with(".jpg")
                || lower.ends_with(".jpeg")
                || lower.ends_with(".png")
                || lower.ends_with(".webp");
            if is_img && !known.contains(&lower.as_str()) {
                extras.push(name.to_owned());
            }
        }
    }
    extras.sort();
    extras
}

fn read_settings_file(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if key.starts_with("VICTORY_") {
                map.insert(key.to_owned(), v.trim().to_owned());
            }
        }
    }
    map
}

fn inspect_latest_logs(logs_dir: &Path) -> (String, u32, u32, u32, String) {
    let mut gpu = "NVIDIA GeForce RTX 3050".to_owned();
    let mut vram_total = 6002u32;
    let mut vram_budget = 5144u32;
    let mut warmed = 3508u32;
    let mut exe_path = r"C:\Users\Administrator\Downloads\gta 6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe".to_owned();

    let mut logs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(logs_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?;
            if name.starts_with("rtx3050-") && name.ends_with(".log") {
                let m = e.metadata().ok()?;
                if m.len() > 20_000 {
                    return Some((m.modified().ok()?, p));
                }
            }
            None
        })
        .collect();
    logs.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, path) in logs.into_iter().take(4) {
        let Ok(head) = read_head_text(&path, 48 * 1024) else {
            continue;
        };
        for raw in head.lines() {
            let line = strip_ansi(raw);
            if let Some(rest) = line.split("adapter=").nth(1) {
                if let Some((name, after)) = rest.split_once(" own_memory_mb=") {
                    gpu = name.trim().to_owned();
                    if let Some(mb) = after.split_whitespace().next().and_then(|s| s.parse().ok()) {
                        vram_total = mb;
                    }
                }
            }
            if let Some(rest) = line.split("the card's own: budget ").nth(1) {
                if let Some(mb) = rest.split_whitespace().next().and_then(|s| s.parse().ok()) {
                    vram_budget = mb;
                }
            }
            if let Some(rest) = line.split("# warm: ").nth(1) {
                if let Some((num, _)) = rest.split_once(" made in ") {
                    if let Ok(n) = num.trim().parse::<u32>() {
                        if n > 0 {
                            warmed = n;
                        }
                    }
                }
            }
            if let Some(rest) = line.split("-Exe '").nth(1) {
                if let Some((found, _)) = rest.split_once('\'') {
                    exe_path = found.to_owned();
                }
            }
        }
        break;
    }

    (gpu, vram_total, vram_budget, warmed, exe_path)
}

fn parse_recent_runs(logs_dir: &Path) -> Vec<BenchmarkRun> {
    let mut csvs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(logs_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?;
            if name.starts_with("rtx3050-") && name.ends_with(".frames.csv") {
                let m = e.metadata().ok()?;
                if m.len() > 25_000 {
                    return Some((m.modified().ok()?, p));
                }
            }
            None
        })
        .collect();
    csvs.sort_by(|a, b| b.0.cmp(&a.0));

    let mut out = Vec::new();
    for (idx, (_, csv_path)) in csvs.into_iter().take(5).enumerate() {
        let Ok(content) = std::fs::read_to_string(&csv_path) else {
            continue;
        };
        let mut med_ms = Vec::new();
        let mut heavy_ms = Vec::new();
        let mut vram_peak_bytes: u64 = 0;
        let mut world_frames = 0usize;

        for line in content.lines().skip(1) {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() < 15 {
                continue;
            }
            let Ok(frame_ms) = cols[2].trim().parse::<f64>() else {
                continue;
            };
            let Ok(draws) = cols[3].trim().parse::<u32>() else {
                continue;
            };
            if draws < 2000 {
                continue;
            }
            world_frames += 1;
            if draws < 8500 {
                med_ms.push(frame_ms);
            } else {
                heavy_ms.push(frame_ms);
            }
            if let Ok(vram) = cols[14].trim().parse::<u64>() {
                vram_peak_bytes = vram_peak_bytes.max(vram);
            }
        }
        if world_frames < 100 {
            continue;
        }
        let stem = csv_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .trim_end_matches(".frames.csv");
        let parts: Vec<&str> = stem.split('-').collect();
        let id = parts.get(2).copied().unwrap_or(stem).to_owned();

        let log_path = csv_path.with_file_name(format!("{stem}.log"));
        let (label, errors) = inspect_run_log(&log_path);

        out.push(BenchmarkRun {
            id,
            label,
            world_frames,
            medium_p50_ms: percentile(&mut med_ms, 0.50),
            heavy_p50_ms: percentile(&mut heavy_ms, 0.50),
            vram_peak_mib: (vram_peak_bytes / (1024 * 1024)) as u32,
            errors,
            is_latest: idx == 0,
        });
    }
    out
}

fn inspect_run_log(log_path: &Path) -> (String, usize) {
    let Ok(head) = read_head_text(log_path, 4096) else {
        return ("Playtest Run".to_owned(), 0);
    };
    let first = head.lines().next().unwrap_or("");
    let has_step2 = first.contains("VICTORY_NAN_SCRUB=1");
    let has_step1 = first.contains("VICTORY_CARD_WINDOWS_LATE=1");
    let upq0 = first.contains("VICTORY_UPLOAD_QUEUE=0");
    let upq1 = first.contains("VICTORY_UPLOAD_QUEUE=1");
    let label = if has_step2 && upq0 {
        "Step 1+2 · upq=0".to_owned()
    } else if has_step2 && upq1 {
        "Step 1+2 · upq=1".to_owned()
    } else if has_step1 {
        "Step 1 GPU/VRAM".to_owned()
    } else {
        "Baseline (Phase 4)".to_owned()
    };

    // Quick error check without loading giant logs into multiple strings.
    let errors = std::fs::read_to_string(log_path)
        .map(|text| {
            text.lines()
                .filter(|l| l.contains(" ERROR ") || l.contains("\x1b[31mERROR"))
                .count()
        })
        .unwrap_or(0);

    (label, errors)
}

fn percentile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let idx = ((values.len() - 1) as f64 * p).floor() as usize;
    (values[idx] * 10.0).round() / 10.0
}

fn read_head_text(path: &Path, limit: usize) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; limit];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for ch in chars.by_ref() {
                if ch == 'm' {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(windows)]
fn total_ram_gb() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: valid initialized MEMORYSTATUSEX with dwLength set.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 {
        ((status.ullTotalPhys as f64) / (1024.0 * 1024.0 * 1024.0)).round() as u32
    } else {
        16
    }
}

#[cfg(not(windows))]
fn total_ram_gb() -> u32 {
    16
}
