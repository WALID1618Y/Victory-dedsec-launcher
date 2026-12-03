//! Save backup & restore manager (100% compatible with VIctory's `save_share.rs`).
//!
//! Exports `saves/` and `storage/` from `%LOCALAPPDATA%\victory\data\<title_id>`
//! into standard PKZIP archives inside `<game_dir>\Saves` while preserving the
//! player's personal `SettingsProfileSettings*` container on both export and restore.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::config::victory_home_dir;

const PARTS: [&str; 2] = ["saves", "storage"];
const SETTINGS_PREFIX: &str = "SettingsProfileSettings";
const MAX_UNPACK_BYTES: u64 = 1 << 30; // 1 GiB safety ceiling

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveZipInfo {
    pub name: String,
    pub path: String,
    pub size_kb: u64,
    pub modified_epoch: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveInventory {
    pub data_dir: String,
    pub share_dir: String,
    pub has_active_save: bool,
    pub backups: Vec<SaveZipInfo>,
}

pub fn find_title_data_dir() -> Option<PathBuf> {
    let data_root = if let Some(d) = std::env::var_os("VICTORY_DATA_DIR").filter(|v| !v.is_empty()) {
        PathBuf::from(d)
    } else {
        victory_home_dir().join("data")
    };
    let entries = std::fs::read_dir(&data_root).ok()?;
    let mut best: Option<PathBuf> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && p.join("saves").is_dir() {
            best = Some(p);
            break;
        }
    }
    best
}

pub fn saves_share_dir(game_exe: &str) -> PathBuf {
    if !game_exe.trim().is_empty() {
        if let Some(parent) = Path::new(game_exe.trim()).parent() {
            if parent.is_dir() {
                return parent.join("Saves");
            }
        }
    }
    victory_home_dir().join("backups")
}

pub fn list_inventory(game_exe: &str) -> SaveInventory {
    let data_dir = find_title_data_dir();
    let share_dir = saves_share_dir(game_exe);
    let has_active_save = data_dir
        .as_ref()
        .is_some_and(|d| d.join("saves").is_dir());

    let mut backups = Vec::new();
    if let Ok(read) = std::fs::read_dir(&share_dir) {
        for entry in read.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_zip = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
            if !is_zip {
                continue;
            }
            let meta = entry.metadata().ok();
            let size_bytes = meta.as_ref().map_or(0, |m| m.len());
            let modified_epoch = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                backups.push(SaveZipInfo {
                    name: name.to_owned(),
                    path: path.display().to_string(),
                    size_kb: (size_bytes + 1023) / 1024,
                    modified_epoch,
                });
            }
        }
    }
    backups.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch).then(b.name.cmp(&a.name)));

    SaveInventory {
        data_dir: data_dir.map_or_else(String::new, |p| p.display().to_string()),
        share_dir: share_dir.display().to_string(),
        has_active_save,
        backups,
    }
}

pub fn export_save(game_exe: &str, prefix: &str) -> Result<PathBuf, String> {
    let data_dir = find_title_data_dir()
        .ok_or_else(|| "No GTA VI save data folder found under %LOCALAPPDATA%\\victory\\data yet.".to_owned())?;
    let share_dir = saves_share_dir(game_exe);
    std::fs::create_dir_all(&share_dir)
        .map_err(|e| format!("Failed creating Saves folder {}: {e}", share_dir.display()))?;

    let mut entries = Vec::new();
    for part in PARTS {
        let root = data_dir.join(part);
        if root.is_dir() {
            collect_dir(&root, part, &mut entries)
                .map_err(|e| format!("Failed reading save folder {}: {e}", root.display()))?;
        }
    }
    if entries.is_empty() {
        return Err("No save files found to export.".to_owned());
    }

    let (stamp, dos_time, dos_date) = local_timestamp();
    let filename = format!("{prefix} {stamp}.zip");
    let dest = share_dir.join(filename);
    let archive = zip::encode(&entries, dos_time, dos_date);
    std::fs::write(&dest, archive)
        .map_err(|e| format!("Failed writing save ZIP {}: {e}", dest.display()))?;
    Ok(dest)
}

pub fn restore_save(game_exe: &str, zip_name: &str) -> Result<(PathBuf, usize), String> {
    if zip_name.contains(['/', '\\']) || zip_name.contains("..") {
        return Err("Invalid save filename.".to_owned());
    }
    let data_dir = find_title_data_dir()
        .ok_or_else(|| "No GTA VI save data folder found under %LOCALAPPDATA%\\victory\\data.".to_owned())?;
    let share_dir = saves_share_dir(game_exe);
    let zip_path = share_dir.join(zip_name);
    if !zip_path.is_file() {
        return Err(format!("Save ZIP not found: {}", zip_path.display()));
    }

    let raw = std::fs::read(&zip_path)
        .map_err(|e| format!("Failed reading {}: {e}", zip_path.display()))?;
    let decoded = zip::decode(&raw).map_err(|e| format!("Invalid save ZIP: {e}"))?;

    // Locate normalized relative destinations under `saves/` or `storage/`, skipping settings.
    let mut mapped: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut has_saves = false;
    for (name, bytes) in decoded {
        if name.ends_with('/') {
            continue;
        }
        let Some(rel) = normalize_save_entry(&name) else {
            continue;
        };
        if rel.components().any(|c| matches!(c, Component::Normal(s) if is_settings_component(s))) {
            continue;
        }
        if rel.starts_with("saves") {
            has_saves = true;
        }
        mapped.push((rel, bytes));
    }
    if !has_saves || mapped.is_empty() {
        return Err("ZIP does not contain a valid `saves/` folder.".to_owned());
    }

    // Always create an automatic safety backup before touching the live save!
    let backup = export_save(game_exe, "backup before import")?;

    // Clear existing non-settings files in `saves/` and `storage/`.
    for part in PARTS {
        let dir = data_dir.join(part);
        if dir.is_dir() {
            clear_preserving_settings(&dir)
                .map_err(|e| format!("Failed preparing {} for restore: {e}", dir.display()))?;
        }
    }

    // Write restored files.
    let mut count = 0usize;
    for (rel, bytes) in mapped {
        let out = data_dir.join(&rel);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        std::fs::write(&out, &bytes)
            .map_err(|e| format!("Failed restoring {}: {e}", out.display()))?;
        count += 1;
    }

    Ok((backup, count))
}

fn is_settings_component(s: &std::ffi::OsStr) -> bool {
    s.to_string_lossy().starts_with(SETTINGS_PREFIX)
}

fn collect_dir(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if is_settings_component(&name) {
            continue;
        }
        let name_str = name.to_string_lossy();
        let rel = format!("{prefix}/{name_str}");
        let path = entry.path();
        if path.is_dir() {
            collect_dir(&path, &rel, out)?;
        } else if path.is_file() {
            out.push((rel, std::fs::read(&path)?));
        }
    }
    Ok(())
}

fn normalize_save_entry(raw_name: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = raw_name
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.iter().any(|p| *p == "..") {
        return None;
    }
    let idx = parts
        .iter()
        .position(|p| p.eq_ignore_ascii_case("saves") || p.eq_ignore_ascii_case("storage"))?;
    let mut rel = PathBuf::new();
    for p in &parts[idx..] {
        rel.push(p);
    }
    Some(rel)
}

fn clear_preserving_settings(dir: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if is_settings_component(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            clear_preserving_settings(&path)?;
            let _ = std::fs::remove_dir(&path);
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn local_timestamp() -> (String, u16, u16) {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let stamp = format!(
        "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let dos_time = ((t.wHour & 0x1f) << 11) | ((t.wMinute & 0x3f) << 5) | ((t.wSecond / 2) & 0x1f);
    let dos_date = ((t.wYear.saturating_sub(1980) & 0x7f) << 9)
        | ((t.wMonth & 0x0f) << 5)
        | (t.wDay & 0x1f);
    (stamp, dos_time, dos_date)
}

#[cfg(not(windows))]
pub fn local_timestamp() -> (String, u16, u16) {
    ("2026-01-01 00-00-00".to_owned(), 0, (46 << 9) | (1 << 5) | 1)
}

/// Minimal, standard PKZIP encoder/decoder using `zlib-rs` (raw DEFLATE / Stored).
pub mod zip {
    use super::MAX_UNPACK_BYTES;

    const LOCAL_SIG: u32 = 0x0403_4b50;
    const CENTRAL_SIG: u32 = 0x0201_4b50;
    const EOCD_SIG: u32 = 0x0605_4b50;

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }

    fn deflate(data: &[u8]) -> Option<Vec<u8>> {
        if data.is_empty() {
            return None;
        }
        let mut buf = vec![0u8; zlib_rs::compress_bound(data.len())];
        let cfg = zlib_rs::DeflateConfig {
            window_bits: -15,
            ..zlib_rs::DeflateConfig::new(6)
        };
        let (packed, rc) = zlib_rs::compress_slice(&mut buf, data, cfg);
        (rc == zlib_rs::ReturnCode::Ok && packed.len() < data.len()).then(|| packed.to_vec())
    }

    fn inflate(packed: &[u8], expected_len: usize) -> Option<Vec<u8>> {
        if expected_len == 0 {
            return Some(Vec::new());
        }
        let mut out = vec![0u8; expected_len];
        let (got, rc) = zlib_rs::decompress_slice(
            &mut out,
            packed,
            zlib_rs::InflateConfig { window_bits: -15 },
        );
        (rc == zlib_rs::ReturnCode::Ok && got.len() == expected_len).then_some(out)
    }

    pub fn encode(entries: &[(String, Vec<u8>)], dos_time: u16, dos_date: u16) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();

        for (name, data) in entries {
            let name_bytes = name.as_bytes();
            let crc = crc32(data);
            let (method, body): (u16, Vec<u8>) = match deflate(data) {
                Some(p) => (8, p),
                None => (0, data.clone()),
            };
            let local_off = out.len() as u32;

            // Local file header
            out.extend_from_slice(&LOCAL_SIG.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&dos_time.to_le_bytes());
            out.extend_from_slice(&dos_date.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&body);

            // Central directory header
            central.extend_from_slice(&CENTRAL_SIG.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0x0800u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&dos_time.to_le_bytes());
            central.extend_from_slice(&dos_date.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(body.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&local_off.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }

        let central_off = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend_from_slice(&central);

        // End of central directory
        let count = entries.len() as u16;
        out.extend_from_slice(&EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn rd16(b: &[u8], i: usize) -> Option<u16> {
        Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
    }

    fn rd32(b: &[u8], i: usize) -> Option<u32> {
        Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
    }

    pub fn decode(raw: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
        if raw.len() < 22 {
            return Err("Archive too small".to_owned());
        }
        let search_start = raw.len().saturating_sub(65_557);
        let eocd = (search_start..=raw.len() - 22)
            .rev()
            .find(|&i| rd32(raw, i) == Some(EOCD_SIG))
            .ok_or_else(|| "Missing ZIP end-of-central-directory".to_owned())?;

        let count = rd16(raw, eocd + 10).ok_or("Truncated EOCD")? as usize;
        let cd_size = rd32(raw, eocd + 12).ok_or("Truncated EOCD")? as usize;
        let cd_off = rd32(raw, eocd + 16).ok_or("Truncated EOCD")? as usize;
        let cd_end = cd_off.checked_add(cd_size).ok_or("Central dir overflow")?;
        if cd_end > raw.len() {
            return Err("Central directory out of bounds".to_owned());
        }

        let mut pos = cd_off;
        let mut total_unpacked = 0u64;
        let mut out = Vec::with_capacity(count);

        for _ in 0..count {
            if rd32(raw, pos) != Some(CENTRAL_SIG) {
                return Err("Corrupt central directory entry".to_owned());
            }
            let method = rd16(raw, pos + 10).ok_or("Truncated entry")?;
            let expected_crc = rd32(raw, pos + 16).ok_or("Truncated entry")?;
            let comp_len = rd32(raw, pos + 20).ok_or("Truncated entry")? as usize;
            let uncomp_len = rd32(raw, pos + 24).ok_or("Truncated entry")? as usize;
            let name_len = rd16(raw, pos + 28).ok_or("Truncated entry")? as usize;
            let extra_len = rd16(raw, pos + 30).ok_or("Truncated entry")? as usize;
            let comment_len = rd16(raw, pos + 32).ok_or("Truncated entry")? as usize;
            let local_off = rd32(raw, pos + 42).ok_or("Truncated entry")? as usize;

            let name_bytes = raw
                .get(pos + 46..pos + 46 + name_len)
                .ok_or("Truncated entry name")?;
            let name = String::from_utf8_lossy(name_bytes).into_owned();
            pos = pos + 46 + name_len + extra_len + comment_len;

            total_unpacked = total_unpacked.saturating_add(uncomp_len as u64);
            if total_unpacked > MAX_UNPACK_BYTES {
                return Err("Save ZIP exceeds 1 GiB safety limit".to_owned());
            }

            if rd32(raw, local_off) != Some(LOCAL_SIG) {
                return Err("Corrupt local file header".to_owned());
            }
            let l_name_len = rd16(raw, local_off + 26).ok_or("Truncated local header")? as usize;
            let l_extra_len = rd16(raw, local_off + 28).ok_or("Truncated local header")? as usize;
            let data_start = local_off + 30 + l_name_len + l_extra_len;
            let data_slice = raw
                .get(data_start..data_start + comp_len)
                .ok_or("Truncated compressed data")?;

            let data = match method {
                0 => data_slice.to_vec(),
                8 => inflate(data_slice, uncomp_len).ok_or("Failed inflating ZIP entry")?,
                other => return Err(format!("Unsupported ZIP compression method {other}")),
            };
            if crc32(&data) != expected_crc {
                return Err(format!("CRC32 mismatch for {name}"));
            }
            out.push((name, data));
        }

        Ok(out)
    }
}
