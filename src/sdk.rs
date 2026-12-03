//! One-click NVIDIA Streamline (DLSS) and AMD FidelityFX (FSR 3) SDK installer/updater.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Serialize;

use crate::telemetry::local_app_data;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const NVIDIA_DLLS: &[&str] = &[
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.dlss.dll",
    "sl.dlss_g.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
    "nvngx_dlss.dll",
    "nvngx_dlssg.dll",
];

pub const AMD_DLLS: &[&str] = &[
    "amd_fidelityfx_loader_dx12.dll",
    "amd_fidelityfx_framegeneration_dx12.dll",
];

pub const MFG_FILES: &[&str] = &["MFGUnlocker.dll"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SdkStatus {
    pub id: String,
    pub installed: bool,
    pub dll_count: usize,
    pub dll_expected: usize,
    pub total_mb: f64,
    pub bin_path: String,
    pub version_hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SdkProgressEvent {
    pub target: String,
    pub phase: String,
    pub percent: u8,
    pub message: String,
    pub detail: String,
    pub refresh_telemetry: bool,
}

#[derive(Clone, Default)]
pub struct SdkController {
    active: Arc<Mutex<HashSet<String>>>,
}

pub fn dlss_bin_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(r"nvidia-sdk\Streamline\bin\x64")
}

pub fn fsr_bin_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(r"amd-sdk\FidelityFX\bin")
}

pub fn mfg_bin_dir() -> PathBuf {
    local_app_data().join("victory").join("mfg-unlocker")
}

pub fn mfg_dll_path() -> PathBuf {
    mfg_bin_dir().join("MFGUnlocker.dll")
}

pub fn inspect_sdks(repo_root: &Path) -> (SdkStatus, SdkStatus, SdkStatus) {
    (
        inspect_dir(
            "dlss",
            &dlss_bin_dir(repo_root),
            NVIDIA_DLLS,
            "Streamline v2.14.16",
        ),
        inspect_dir(
            "fsr",
            &fsr_bin_dir(repo_root),
            AMD_DLLS,
            "FidelityFX v2.4.0",
        ),
        inspect_dir("mfg", &mfg_bin_dir(), MFG_FILES, "MFG Unlocker v1.7.2"),
    )
}

pub fn inspect_dir(id: &str, dir: &Path, expected: &[&str], version_hint: &str) -> SdkStatus {
    let mut dll_count = 0usize;
    let mut bytes = 0u64;
    for name in expected {
        let p = dir.join(name);
        if let Ok(meta) = fs::metadata(&p) {
            if meta.is_file() && meta.len() > 0 {
                dll_count += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    let total_mb = ((bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
    SdkStatus {
        id: id.to_string(),
        installed: dll_count == expected.len(),
        dll_count,
        dll_expected: expected.len(),
        total_mb,
        bin_path: dir.to_string_lossy().into_owned(),
        version_hint: version_hint.to_string(),
    }
}

impl SdkController {
    pub fn start_install<F>(
        &self,
        target: &str,
        force: bool,
        repo_root: PathBuf,
        emit: F,
    ) -> Result<(), String>
    where
        F: Fn(SdkProgressEvent) + Send + Sync + 'static,
    {
        if !matches!(target, "dlss" | "fsr" | "mfg") {
            return Err(format!("Unknown SDK target: {target}"));
        }

        {
            let mut active = self.active.lock().map_err(|_| "SDK state lock poisoned")?;
            if active.contains(target) {
                return Err(format!(
                    "{} install is already running.",
                    target.to_uppercase()
                ));
            }
            active.insert(target.to_string());
        }

        let target_owned = target.to_string();
        let active_guard = Arc::clone(&self.active);
        let emit = Arc::new(emit);

        thread::Builder::new()
            .name(format!("sdk-install-{target}"))
            .spawn(move || {
                let res = run_sdk_install(&target_owned, force, &repo_root, &emit);
                if let Ok(mut active) = active_guard.lock() {
                    active.remove(&target_owned);
                }
                if let Err(err) = res {
                    emit(SdkProgressEvent {
                        target: target_owned,
                        phase: "error".into(),
                        percent: 0,
                        message: "SDK installation failed".into(),
                        detail: err,
                        refresh_telemetry: false,
                    });
                }
            })
            .map_err(|e| format!("Failed to spawn SDK installer thread: {e}"))?;

        Ok(())
    }
}

fn run_sdk_install<F>(
    target: &str,
    force: bool,
    repo_root: &Path,
    emit: &Arc<F>,
) -> Result<(), String>
where
    F: Fn(SdkProgressEvent) + Send + Sync + 'static,
{
    let (script_name, script_rel, label, expected_dlls, version_hint, final_bin, default_to) =
        match target {
            "dlss" => (
                "get-nvidia-sdks.ps1",
                r"scripts\get-nvidia-sdks.ps1",
                "NVIDIA Streamline DLSS SDK v2.14.16",
                NVIDIA_DLLS,
                "Streamline v2.14.16",
                dlss_bin_dir(repo_root),
                repo_root.join("nvidia-sdk"),
            ),
            "fsr" => (
                "get-amd-fsr.ps1",
                r"scripts\get-amd-fsr.ps1",
                "AMD FidelityFX FSR 3 SDK v2.4.0",
                AMD_DLLS,
                "FidelityFX v2.4.0",
                fsr_bin_dir(repo_root),
                fsr_bin_dir(repo_root),
            ),
            _ => (
                "get-mfg-unlocker.ps1",
                r"scripts\get-mfg-unlocker.ps1",
                "MFG Unlocker v1.7.2 (RTX 20/30 DLSS FG)",
                MFG_FILES,
                "MFG Unlocker v1.7.2",
                mfg_bin_dir(),
                mfg_bin_dir(),
            ),
        };

    let repo_script = repo_root.join(script_rel);
    let script_path = if repo_script.is_file() {
        repo_script
    } else {
        crate::bundle::ensure_script(script_name)?
    };
    let _ = fs::create_dir_all(repo_root);

    emit(SdkProgressEvent {
        target: target.into(),
        phase: "starting".into(),
        percent: 4,
        message: format!("Preparing {label}..."),
        detail: if force {
            "Staging fresh download & checksum check".into()
        } else {
            "Connecting to official release CDN".into()
        },
        refresh_telemetry: false,
    });

    // When force-updating, stage into a temporary folder first so offline or
    // interrupted downloads never delete working DLLs in place.
    let staging_root = repo_root.join(format!(".sdk-staging-{target}"));
    if force && staging_root.exists() {
        let _ = fs::remove_dir_all(&staging_root);
    }

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script_path);
    if force {
        fs::create_dir_all(&staging_root)
            .map_err(|e| format!("Failed to create staging folder: {e}"))?;
        cmd.arg("-To").arg(&staging_root);
    } else {
        cmd.arg("-To").arg(&default_to);
    }
    cmd.current_dir(repo_root)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch PowerShell SDK downloader: {e}"))?;

    let state = Arc::new(Mutex::new(ProgressTracker::new(expected_dlls.len())));

    let stdout_handle = child.stdout.take().map(|out| {
        let state = Arc::clone(&state);
        let emit = Arc::clone(emit);
        let target = target.to_string();
        let expected: Vec<&'static str> = expected_dlls.to_vec();
        thread::spawn(move || {
            drain_stream(out, |line| {
                let maybe_ev = state
                    .lock()
                    .ok()
                    .and_then(|mut st| st.ingest_stdout(&target, &expected, line));
                if let Some(ev) = maybe_ev {
                    emit(ev);
                }
            })
        })
    });

    let stderr_handle = child.stderr.take().map(|err| {
        let state = Arc::clone(&state);
        let emit = Arc::clone(emit);
        let target = target.to_string();
        thread::spawn(move || {
            drain_stream(err, |line| {
                let maybe_ev = state
                    .lock()
                    .ok()
                    .and_then(|mut st| st.ingest_stderr(&target, line));
                if let Some(ev) = maybe_ev {
                    emit(ev);
                }
            })
        })
    });

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for SDK installer: {e}"))?;
    let out_tail = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let err_tail = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if !status.success() {
        if force && staging_root.exists() {
            let _ = fs::remove_dir_all(&staging_root);
        }
        let detail = err_tail
            .into_iter()
            .chain(out_tail)
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| format!("PowerShell exited with code {:?}", status.code()));
        return Err(detail);
    }

    if force {
        emit(SdkProgressEvent {
            target: target.into(),
            phase: "verifying".into(),
            percent: 95,
            message: "Installing staged SDK files...".into(),
            detail: "Replacing DLLs atomically".into(),
            refresh_telemetry: false,
        });

        let staged_bin = if target == "dlss" {
            staging_root.join(r"Streamline\bin\x64")
        } else {
            staging_root.clone()
        };

        let staged_status = inspect_dir(target, &staged_bin, expected_dlls, version_hint);
        if !staged_status.installed {
            let _ = fs::remove_dir_all(&staging_root);
            return Err(format!(
                "Staged SDK incomplete ({}/{} DLLs).",
                staged_status.dll_count, staged_status.dll_expected
            ));
        }

        copy_dir_files(&staged_bin, &final_bin)?;
        if target == "dlss" {
            // Also promote license text files written under staging_root\Streamline.
            let staged_sl = staging_root.join("Streamline");
            let final_sl = repo_root.join(r"nvidia-sdk\Streamline");
            copy_dir_files(&staged_sl, &final_sl)?;
        }
        let _ = fs::remove_dir_all(&staging_root);
    }

    let final_status = inspect_dir(target, &final_bin, expected_dlls, version_hint);
    if !final_status.installed {
        return Err(format!(
            "Verification incomplete ({}/{} DLLs present in {}).",
            final_status.dll_count,
            final_status.dll_expected,
            final_bin.display()
        ));
    }

    emit(SdkProgressEvent {
        target: target.into(),
        phase: "done".into(),
        percent: 100,
        message: format!("{version_hint} installed"),
        detail: format!(
            "{}/{} DLLs verified ({:.1} MB)",
            final_status.dll_count, final_status.dll_expected, final_status.total_mb
        ),
        refresh_telemetry: true,
    });

    Ok(())
}

fn copy_dir_files(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("Failed reading {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name() {
                fs::copy(&path, dst.join(name))
                    .map_err(|e| format!("Failed copying {}: {e}", name.to_string_lossy()))?;
            }
        }
    }
    Ok(())
}

struct ProgressTracker {
    seen_dlls: HashSet<String>,
    expected_count: usize,
    last_percent: u8,
    last_line: String,
    verifying: bool,
}

impl ProgressTracker {
    fn new(expected_count: usize) -> Self {
        Self {
            seen_dlls: HashSet::new(),
            expected_count,
            last_percent: 6,
            last_line: String::new(),
            verifying: false,
        }
    }

    fn ingest_stdout(
        &mut self,
        target: &str,
        expected: &[&str],
        raw_line: &str,
    ) -> Option<SdkProgressEvent> {
        let line = raw_line.trim();
        if line.is_empty() {
            return None;
        }
        self.last_line = line.to_string();
        for dll in expected {
            if line.contains(dll) {
                self.seen_dlls.insert((*dll).to_string());
            }
        }
        let lower = line.to_ascii_lowercase();
        let phase = if lower.contains("validating") || lower.contains("sha") {
            self.verifying = true;
            "verifying"
        } else {
            "downloading"
        };

        let floor = if self.expected_count > 0 {
            10 + ((self.seen_dlls.len() * 78) / self.expected_count) as u8
        } else {
            15
        };
        let pct = self.last_percent.max(floor).min(94);
        self.last_percent = pct;

        Some(SdkProgressEvent {
            target: target.to_string(),
            phase: phase.to_string(),
            percent: pct,
            message: if self.verifying {
                "Verifying SDK SHA-256 checksums...".into()
            } else {
                format!(
                    "Downloading {} ({}/{})",
                    target.to_uppercase(),
                    self.seen_dlls.len(),
                    self.expected_count
                )
            },
            detail: line.to_string(),
            refresh_telemetry: false,
        })
    }

    fn ingest_stderr(&mut self, target: &str, raw_line: &str) -> Option<SdkProgressEvent> {
        let line = raw_line.trim();
        if line.is_empty() {
            return None;
        }
        if let Some(pct) = parse_curl_percent(line) {
            let scaled = if target == "fsr" && self.expected_count > 0 {
                let slice = 80 / self.expected_count as u16;
                let base = 10
                    + (self.seen_dlls.len().min(self.expected_count.saturating_sub(1)) as u16)
                        * slice;
                (base + (pct as u16 * slice) / 100).min(90) as u8
            } else {
                let floor =
                    10 + ((self.seen_dlls.len() * 75) / self.expected_count.max(1)) as u8;
                floor.max(10 + ((pct as u16 * 80) / 100) as u8).min(92)
            };
            if scaled > self.last_percent {
                self.last_percent = scaled;
                return Some(SdkProgressEvent {
                    target: target.to_string(),
                    phase: "downloading".into(),
                    percent: scaled,
                    message: format!("Downloading {} runtime...", target.to_uppercase()),
                    detail: if self.last_line.is_empty() {
                        format!("Transfer {pct}%")
                    } else {
                        format!("{} ({pct}%)", self.last_line)
                    },
                    refresh_telemetry: false,
                });
            }
        }
        None
    }
}

pub fn parse_curl_percent(line: &str) -> Option<u8> {
    let idx = line.rfind('%')?;
    let prefix = &line[..idx];
    let token = prefix
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .rfind(|s| !s.is_empty())?;
    let val: f32 = token.parse().ok()?;
    if (0.0..=100.0).contains(&val) {
        Some(val.round() as u8)
    } else {
        None
    }
}

fn drain_stream<R: Read, F: FnMut(&str)>(mut reader: R, mut on_line: F) -> Vec<String> {
    let mut buf = [0u8; 512];
    let mut pending = Vec::<u8>::with_capacity(512);
    let mut tail = Vec::<String>::new();

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                for &b in &buf[..n] {
                    if b == b'\n' || b == b'\r' {
                        if !pending.is_empty() {
                            let line = String::from_utf8_lossy(&pending).into_owned();
                            pending.clear();
                            if !line.trim().is_empty() {
                                on_line(&line);
                                if tail.len() >= 12 {
                                    tail.remove(0);
                                }
                                tail.push(line);
                            }
                        }
                    } else {
                        pending.push(b);
                    }
                }
            }
            Err(_) => break,
        }
    }
    if !pending.is_empty() {
        let line = String::from_utf8_lossy(&pending).into_owned();
        if !line.trim().is_empty() {
            on_line(&line);
            if tail.len() >= 12 {
                tail.remove(0);
            }
            tail.push(line);
        }
    }
    tail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_curl_progress_bar_percentages() {
        assert_eq!(parse_curl_percent("###     42.7%"), Some(43));
        assert_eq!(parse_curl_percent("########## 100.0%"), Some(100));
        assert_eq!(parse_curl_percent("no percentage here"), None);
    }

    #[test]
    fn tracker_advances_monotonically_on_dll_lines() {
        let mut tracker = ProgressTracker::new(NVIDIA_DLLS.len());
        let ev1 = tracker
            .ingest_stdout("dlss", NVIDIA_DLLS, "  sl.interposer.dll   0.4 MB")
            .unwrap();
        let ev2 = tracker
            .ingest_stdout("dlss", NVIDIA_DLLS, "  sl.dlss_g.dll       18.2 MB")
            .unwrap();
        assert!(ev2.percent >= ev1.percent);
        assert_eq!(tracker.seen_dlls.len(), 2);
    }
}
