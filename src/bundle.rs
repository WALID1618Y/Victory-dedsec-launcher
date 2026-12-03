//! Embedded runtime bundle (`victory.exe`, splash banner, SDK scripts, default `bindings.ini`).
//!
//! At build time, `build.rs` compresses `VIctory-NVIDIA/target/release/victory.exe`
//! with raw DEFLATE (`zlib-rs` level 9). At runtime, this module extracts it once
//! into a permanent fixed directory (`%LOCALAPPDATA%\victory\runtime\victory.exe`)
//! so `GTA6-Leonida-Launcher.exe` runs 100% standalone anywhere on the PC while
//! keeping a stable executable path for NVIDIA's DX12 driver pipeline cache.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::config::{atomic_write, victory_home_dir};

static EXTRACT_LOCK: Mutex<()> = Mutex::new(());

include!(concat!(env!("OUT_DIR"), "/embedded_engine.rs"));

pub const DEFAULT_BINDINGS_INI: &str = include_str!("../../VIctory-NVIDIA/bindings.ini");
const SCRIPT_NVIDIA_DLSS: &str = include_str!("../../VIctory-NVIDIA/scripts/get-nvidia-sdks.ps1");
const SCRIPT_AMD_FSR: &str = include_str!("../../VIctory-NVIDIA/scripts/get-amd-fsr.ps1");
const SCRIPT_MFG_UNLOCKER: &str =
    include_str!("../../VIctory-NVIDIA/scripts/get-mfg-unlocker.ps1");

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Fixed extraction directory (`%LOCALAPPDATA%\victory\runtime`) for embedded runtime payloads.
pub fn runtime_dir() -> PathBuf {
    victory_home_dir().join("runtime")
}

/// Standalone fallback workspace (`%LOCALAPPDATA%\victory\portable`) used when no sibling
/// `VIctory-NVIDIA` folder exists (so running from Desktop never pollutes the Desktop).
pub fn portable_repo_dir() -> PathBuf {
    victory_home_dir().join("portable")
}

/// Decompresses the embedded `victory.exe` payload and verifies its byte length and FNV-1a hash.
pub fn decompress_victory_exe() -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; VICTORY_EXE_LEN];
    let (got, rc) = zlib_rs::decompress_slice(
        &mut out,
        VICTORY_EXE_ZLIB,
        zlib_rs::InflateConfig { window_bits: -15 },
    );
    if rc != zlib_rs::ReturnCode::Ok || got.len() != VICTORY_EXE_LEN {
        return Err(format!(
            "Failed decompressing embedded victory.exe (status={rc:?}, got {} / {} bytes)",
            got.len(),
            VICTORY_EXE_LEN
        ));
    }
    let actual_hash = format!("{:016x}", fnv1a_64(&out));
    if actual_hash != VICTORY_EXE_HASH {
        return Err(format!(
            "Embedded victory.exe integrity check failed (expected {VICTORY_EXE_HASH}, got {actual_hash})"
        ));
    }
    Ok(out)
}

/// Ensures `%LOCALAPPDATA%\victory\runtime\victory.exe` is extracted and up to date.
/// Fast path checks the stamp + file size with zero decompression or disk writes.
pub fn ensure_victory_exe() -> Result<PathBuf, String> {
    let _guard = EXTRACT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_victory_exe_in(&runtime_dir())
}

fn ensure_victory_exe_in(dir: &Path) -> Result<PathBuf, String> {
    let exe_path = dir.join("victory.exe");
    let stamp_path = dir.join("victory.exe.stamp");

    let already_ready = fs::metadata(&exe_path)
        .map(|m| m.is_file() && m.len() == VICTORY_EXE_LEN as u64)
        .unwrap_or(false)
        && fs::read_to_string(&stamp_path)
            .map(|s| s.trim() == VICTORY_EXE_HASH)
            .unwrap_or(false);

    if already_ready {
        return Ok(exe_path);
    }

    fs::create_dir_all(dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    let bytes = decompress_victory_exe()?;
    atomic_write_unique(&exe_path, &bytes)?;
    atomic_write(&stamp_path, VICTORY_EXE_HASH.as_bytes())?;
    Ok(exe_path)
}

/// Ensures `%LOCALAPPDATA%\victory\runtime\intro-banner.jpg` exists so `victory.exe`
/// can display the fullscreen Leonida splash screen even outside the workspace.
pub fn ensure_splash_image() -> Result<PathBuf, String> {
    let _guard = EXTRACT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = runtime_dir();
    let splash_path = dir.join("intro-banner.jpg");
    let expected = crate::assets::EMBED_BANNER;

    if let Ok(meta) = fs::metadata(&splash_path) {
        if meta.is_file() && meta.len() == expected.len() as u64 {
            return Ok(splash_path);
        }
    }

    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;
    atomic_write(&splash_path, expected)?;
    Ok(splash_path)
}

/// Extracts an embedded SDK installer PowerShell script into `%LOCALAPPDATA%\victory\runtime\scripts\`.
pub fn ensure_script(name: &str) -> Result<PathBuf, String> {
    let _guard = EXTRACT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let content = match name {
        "get-nvidia-sdks.ps1" => SCRIPT_NVIDIA_DLSS,
        "get-amd-fsr.ps1" => SCRIPT_AMD_FSR,
        "get-mfg-unlocker.ps1" => SCRIPT_MFG_UNLOCKER,
        other => return Err(format!("Unknown embedded SDK script: {other}")),
    };

    let scripts_dir = runtime_dir().join("scripts");
    let script_path = scripts_dir.join(name);
    if let Ok(existing) = fs::read(&script_path) {
        if existing == content.as_bytes() {
            return Ok(script_path);
        }
    }

    fs::create_dir_all(&scripts_dir)
        .map_err(|e| format!("Failed creating {}: {e}", scripts_dir.display()))?;
    atomic_write(&script_path, content.as_bytes())?;
    Ok(script_path)
}

/// Pre-extracts the embedded runtime files cleanly in the background at launcher startup.
pub fn ensure_runtime_ready() -> Result<PathBuf, String> {
    let exe = ensure_victory_exe()?;
    let _ = ensure_splash_image();
    for script in [
        "get-nvidia-sdks.ps1",
        "get-amd-fsr.ps1",
        "get-mfg-unlocker.ps1",
    ] {
        let _ = ensure_script(script);
    }
    Ok(exe)
}

fn atomic_write_unique(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing {}: {e}", tmp.display()))?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e2| {
            let _ = fs::remove_file(&tmp);
            format!(
                "Failed installing embedded runtime {} (close any running game first; {err}; retry: {e2})",
                path.display()
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_victory_exe_decompresses_with_valid_pe_and_hash() {
        let bytes = decompress_victory_exe().expect("embedded victory.exe decompresses cleanly");
        assert_eq!(bytes.len(), VICTORY_EXE_LEN);
        assert!(bytes.len() > 1_000_000, "unexpectedly small victory.exe");
        assert_eq!(&bytes[..2], b"MZ", "must start with Windows PE MZ header");
        assert_eq!(format!("{:016x}", fnv1a_64(&bytes)), VICTORY_EXE_HASH);
        assert!(
            VICTORY_EXE_ZLIB.len() < VICTORY_EXE_LEN,
            "compressed payload should be smaller than raw executable"
        );
    }

    #[test]
    fn embedded_scripts_and_bindings_are_non_empty() {
        assert!(DEFAULT_BINDINGS_INI.contains("Sensitivity"));
        assert!(SCRIPT_NVIDIA_DLSS.contains("sl.interposer.dll"));
        assert!(SCRIPT_AMD_FSR.contains("amd_fidelityfx_framegeneration_dx12.dll"));
        assert!(SCRIPT_MFG_UNLOCKER.contains("MFGUnlocker.dll"));
    }

    #[test]
    fn runtime_and_portable_dirs_live_under_victory_home() {
        let home = victory_home_dir();
        assert_eq!(runtime_dir(), home.join("runtime"));
        assert_eq!(portable_repo_dir(), home.join("portable"));
    }

    #[test]
    fn ensure_victory_exe_extracts_stamps_and_hits_fast_path() {
        let tmp = std::env::temp_dir().join(format!("victory-bundle-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let first = ensure_victory_exe_in(&tmp).expect("initial extract succeeds");
        assert!(first.is_file());
        assert_eq!(fs::metadata(&first).unwrap().len(), VICTORY_EXE_LEN as u64);
        assert_eq!(
            fs::read_to_string(tmp.join("victory.exe.stamp")).unwrap().trim(),
            VICTORY_EXE_HASH
        );
        let mtime_before = fs::metadata(&first).unwrap().modified().ok();
        let second = ensure_victory_exe_in(&tmp).expect("fast-path hit succeeds");
        assert_eq!(first, second);
        assert_eq!(fs::metadata(&second).unwrap().modified().ok(), mtime_before);
        let _ = fs::remove_dir_all(&tmp);
    }
}
