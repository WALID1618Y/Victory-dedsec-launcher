//! VIctory Leonida Launcher — Rockstar Games Launcher-inspired native Rust GUI.
//!
//! Uses `tao` (native Win32 frameless window with DWM rounded corners & shadow)
//! and `wry` (built-in Windows Edge WebView2) with a custom `victory://` asset
//! protocol so 4K artwork loads directly from `photo to use/` at zero bloat.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod bundle;
mod config;
mod ipc;
mod launch;
mod saves;
mod sdk;
mod telemetry;

use std::path::Path;
use std::process::Command;

use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

#[cfg(windows)]
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};

#[derive(Debug)]
enum UserEvent {
    Ipc(ipc::ClientCommand),
    LaunchStatus(launch::LaunchStatusEvent),
    SdkProgress(sdk::SdkProgressEvent),
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--extract-runtime") {
        match bundle::ensure_runtime_ready() {
            Ok(_) => std::process::exit(0),
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
    }
    if let Err(err) = run() {
        show_fatal_error(&format!("VIctory Leonida Launcher failed to start:\n\n{err}"));
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Unpack embedded runtime (`victory.exe`, splash banner, SDK scripts) in the
    // background so startup stays instant and standalone launches never pause.
    std::thread::spawn(|| {
        let _ = bundle::ensure_runtime_ready();
    });

    let asset_roots = assets::AssetRoots::discover();
    let repo_root = telemetry::find_repo_root(&asset_roots.launcher_root);
    let launch_ctrl = launch::LaunchController::default();
    let sdk_ctrl = sdk::SdkController::default();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let ipc_proxy = event_loop.create_proxy();
    let status_proxy = event_loop.create_proxy();
    let sdk_proxy = event_loop.create_proxy();

    let builder = WindowBuilder::new()
        .with_title("VIctory Leonida Launcher")
        .with_inner_size(LogicalSize::new(1240.0, 720.0))
        .with_min_inner_size(LogicalSize::new(980.0, 620.0))
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(false)
        .with_window_icon(make_brand_icon())
        .with_theme(Some(Theme::Dark));

    #[cfg(windows)]
    let builder = builder.with_undecorated_shadow(true);

    let window = builder.build(&event_loop)?;
    center_window(&window);
    apply_windows_chrome(&window);

    // Keep WebView2 user data cleanly under %LOCALAPPDATA%\victory\launcher-webview.
    let webview_data = telemetry::local_app_data()
        .join("victory")
        .join("launcher-webview");
    let _ = std::fs::create_dir_all(&webview_data);
    let mut web_context = WebContext::new(Some(webview_data));

    let protocol_roots = asset_roots.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((0, 0, 0, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_custom_protocol("victory".into(), move |_id, request| {
            assets::handle_request(&protocol_roots, request)
        })
        .with_ipc_handler(move |msg| {
            if let Ok(cmd) = serde_json::from_str::<ipc::ClientCommand>(msg.body()) {
                let _ = ipc_proxy.send_event(UserEvent::Ipc(cmd));
            }
        })
        .with_url("victory://localhost/")
        .build(&window)?;

    // Reveal immediately now that the dark WebView2 host surface is attached (0 white flash).
    window.set_visible(true);
    window.set_focus();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let max = window.is_maximized();
                let _ = webview.evaluate_script(&format!(
                    "window.__onWindowState && window.__onWindowState({{ maximized: {max} }});"
                ));
            }
            Event::UserEvent(UserEvent::LaunchStatus(ev)) => {
                let should_close = ev.should_close_launcher;
                let refresh = ev.refresh_telemetry;
                if let Ok(json) = serde_json::to_string(&ev) {
                    let _ = webview.evaluate_script(&format!(
                        "window.__onLaunchStatus && window.__onLaunchStatus({json});"
                    ));
                }
                if refresh {
                    push_snapshot(&webview, &asset_roots.launcher_root);
                }
                if should_close {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::SdkProgress(ev)) => {
                let refresh = ev.refresh_telemetry;
                if let Ok(json) = serde_json::to_string(&ev) {
                    let _ = webview.evaluate_script(&format!(
                        "window.__onSdkProgress && window.__onSdkProgress({json});"
                    ));
                }
                if refresh {
                    push_snapshot(&webview, &asset_roots.launcher_root);
                }
            }
            Event::UserEvent(UserEvent::Ipc(cmd)) => match cmd {
                ipc::ClientCommand::UiReady | ipc::ClientCommand::RequestBootstrap => {
                    push_snapshot(&webview, &asset_roots.launcher_root);
                }
                ipc::ClientCommand::WindowMinimize => {
                    window.set_minimized(true);
                }
                ipc::ClientCommand::WindowToggleMaximize => {
                    window.set_maximized(!window.is_maximized());
                    let max = window.is_maximized();
                    let _ = webview.evaluate_script(&format!(
                        "window.__onWindowState && window.__onWindowState({{ maximized: {max} }});"
                    ));
                }
                ipc::ClientCommand::WindowClose => {
                    *control_flow = ControlFlow::Exit;
                }
                ipc::ClientCommand::WindowDrag => {
                    let _ = window.drag_window();
                }
                ipc::ClientCommand::OpenFolder { target } => {
                    let path = match target.as_str() {
                        "logs" => telemetry::local_app_data().join("victory").join("logs"),
                        "photos" => asset_roots.photos_dir(),
                        "saves" => {
                            let snap = telemetry::collect_snapshot(&asset_roots.launcher_root);
                            saves::saves_share_dir(&snap.game_exe_path)
                        }
                        "dlss_sdk" => sdk::dlss_bin_dir(&repo_root),
                        "fsr_sdk" => sdk::fsr_bin_dir(&repo_root),
                        "mfg_sdk" => sdk::mfg_bin_dir(),
                        _ => repo_root.clone(),
                    };
                    open_in_explorer(&path);
                }
                ipc::ClientCommand::SaveConfig { config, bindings } => {
                    let mut result = config::save_config(&config, &repo_root);
                    if result.is_ok() {
                        if let Some(b) = bindings {
                            result = config::save_bindings(&b, &repo_root).map(|_| ());
                        }
                    }
                    match result {
                        Ok(()) => {
                            push_reply(
                                &webview,
                                true,
                                "Saved to victory-settings.txt & bindings.ini",
                            );
                            push_snapshot(&webview, &asset_roots.launcher_root);
                        }
                        Err(err) => push_reply(&webview, false, &err),
                    }
                }
                ipc::ClientCommand::LaunchGame {
                    config,
                    bindings,
                    warm_only,
                    preload_all,
                } => {
                    if let Err(err) = config::save_config(&config, &repo_root) {
                        push_reply(&webview, false, &err);
                        return;
                    }
                    if let Some(b) = bindings {
                        if let Err(err) = config::save_bindings(&b, &repo_root) {
                            push_reply(&webview, false, &err);
                            return;
                        }
                    }
                    let tx = status_proxy.clone();
                    if let Err(err) = launch_ctrl.start(
                        config,
                        repo_root.clone(),
                        asset_roots.launcher_root.clone(),
                        warm_only,
                        preload_all,
                        move |ev| {
                            let _ = tx.send_event(UserEvent::LaunchStatus(ev));
                        },
                    ) {
                        push_reply(&webview, false, &err);
                    }
                }
                ipc::ClientCommand::CancelLaunch => {
                    if launch_ctrl.cancel_active() {
                        push_reply(&webview, true, "Stopped active process");
                    } else if !launch_ctrl.is_busy() {
                        push_reply(&webview, true, "No active process to stop");
                    }
                }
                ipc::ClientCommand::PickGameExe => {
                    let snap = telemetry::collect_snapshot(&asset_roots.launcher_root);
                    if let Some(picked) = config::pick_game_exe(&snap.game_exe_path) {
                        let mut updated = snap.config;
                        updated.game_exe = picked.clone();
                        match config::save_config(&updated, &repo_root) {
                            Ok(()) => {
                                push_reply(
                                    &webview,
                                    true,
                                    &format!("Executable linked: {picked}"),
                                );
                                push_snapshot(&webview, &asset_roots.launcher_root);
                            }
                            Err(err) => push_reply(&webview, false, &err),
                        }
                    }
                }
                ipc::ClientCommand::ExportSave => {
                    let snap = telemetry::collect_snapshot(&asset_roots.launcher_root);
                    match saves::export_save(&snap.game_exe_path, "save") {
                        Ok(path) => {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            push_reply(&webview, true, &format!("Save exported: {name}"));
                            push_snapshot(&webview, &asset_roots.launcher_root);
                        }
                        Err(err) => push_reply(&webview, false, &err),
                    }
                }
                ipc::ClientCommand::RestoreSave { name } => {
                    let snap = telemetry::collect_snapshot(&asset_roots.launcher_root);
                    match saves::restore_save(&snap.game_exe_path, &name) {
                        Ok((backup, count)) => {
                            let bname = backup
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            push_reply(
                                &webview,
                                true,
                                &format!("Restored {count} files (old save backed up as {bname})"),
                            );
                            push_snapshot(&webview, &asset_roots.launcher_root);
                        }
                        Err(err) => push_reply(&webview, false, &err),
                    }
                }
                ipc::ClientCommand::InstallSdk { target, force } => {
                    let tx = sdk_proxy.clone();
                    if let Err(err) = sdk_ctrl.start_install(
                        &target,
                        force,
                        repo_root.clone(),
                        move |ev| {
                            let _ = tx.send_event(UserEvent::SdkProgress(ev));
                        },
                    ) {
                        push_reply(&webview, false, &err);
                    }
                }
            },
            _ => {}
        }
    });
}

fn push_snapshot(webview: &wry::WebView, launcher_root: &Path) {
    let snapshot = telemetry::collect_snapshot(launcher_root);
    if let Ok(json) = serde_json::to_string(&snapshot) {
        let _ = webview.evaluate_script(&format!(
            "window.__onLauncherData && window.__onLauncherData({json});"
        ));
    }
}

fn push_reply(webview: &wry::WebView, ok: bool, message: &str) {
    let payload = serde_json::json!({ "ok": ok, "message": message });
    if let Ok(json) = serde_json::to_string(&payload) {
        let _ = webview.evaluate_script(&format!(
            "window.__onActionReply && window.__onActionReply({json});"
        ));
    }
}

fn center_window(window: &Window) {
    if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let w_size = window.outer_size();
        let x = m_pos.x + (m_size.width as i32 - w_size.width as i32) / 2;
        let y = m_pos.y + (m_size.height as i32 - w_size.height as i32) / 2;
        window.set_outer_position(PhysicalPosition::new(x.max(0), y.max(0)));
    }
}

/// Generates a crisp 32x32 golden Rockstar-style rounded `V` taskbar icon in pure Rust.
fn make_brand_icon() -> Option<Icon> {
    const S: usize = 32;
    let mut rgba = vec![0u8; S * S * 4];
    for y in 0..S {
        for x in 0..S {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 16.0).abs() - 10.0;
            let dy = (fy - 16.0).abs() - 10.0;
            let outside = (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)) - 5.0;
            if outside > 0.5 {
                continue;
            }
            let alpha = ((0.5 - outside).clamp(0.0, 1.0) * 255.0) as u8;
            let in_v = fy >= 7.0 && fy <= 25.0 && {
                let t = (fy - 7.0) / 18.0;
                let left_cx = 8.5 + t * 5.8;
                let right_cx = 20.1 - t * 5.8;
                (fx - left_cx).abs() <= 2.35 || (fx - right_cx).abs() <= 2.35
            };
            let in_star = (fx - 23.8).hypot(fy - 21.5) <= 2.9;
            let idx = (y * S + x) * 4;
            if in_v || in_star {
                rgba[idx..idx + 4].copy_from_slice(&[11, 11, 13, alpha]);
            } else {
                rgba[idx..idx + 4].copy_from_slice(&[252, 175, 23, alpha]);
            }
        }
    }
    Icon::from_rgba(rgba, S as u32, S as u32).ok()
}

#[cfg(windows)]
fn apply_windows_chrome(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
        WM_SETICON,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
    let dark: i32 = 1;
    let round: i32 = DWMWCP_ROUND as i32;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const round).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let hinst = GetModuleHandleW(std::ptr::null());
        let res_id = 1usize as *const u16;
        let big = LoadImageW(hinst, res_id, IMAGE_ICON, 64, 64, LR_SHARED);
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
        }
        let small = LoadImageW(
            hinst,
            res_id,
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTSIZE | LR_SHARED,
        );
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
        }
    }
}

#[cfg(not(windows))]
fn apply_windows_chrome(_window: &Window) {}

#[cfg(windows)]
fn show_fatal_error(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let title: Vec<u16> = "VIctory Leonida Launcher\0".encode_utf16().collect();
    let body: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_fatal_error(msg: &str) {
    eprintln!("{msg}");
}

fn open_in_explorer(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_icon_generates_clean_32x32_rgba() {
        assert!(make_brand_icon().is_some());
    }

    #[test]
    fn custom_protocol_serves_ui_and_all_4k_artwork() {
        let roots = assets::AssetRoots::discover();
        for (path, expected_mime) in [
            ("/", "text/html"),
            ("/styles.css", "text/css"),
            ("/app.js", "application/javascript"),
            ("/assets/game-background.jpg", "image/jpeg"),
            ("/assets/GTA-VI-ICON.webp", "image/webp"),
            ("/assets/intro-banner.jpg", "image/jpeg"),
            ("/assets/showcase/artwork-01.jpg", "image/jpeg"),
            ("/assets/showcase/artwork-02.jpg", "image/jpeg"),
            ("/assets/showcase/artwork-03.jpg", "image/jpeg"),
            ("/assets/showcase/artwork-04.jpg", "image/jpeg"),
            ("/assets/showcase/artwork-05.jpg", "image/jpeg"),
        ] {
            let req = wry::http::Request::builder()
                .uri(format!("victory://localhost{path}"))
                .body(Vec::new())
                .unwrap();
            let resp = assets::handle_request(&roots, req);
            assert_eq!(resp.status(), wry::http::StatusCode::OK, "path {path}");
            let mime = resp.headers().get("content-type").unwrap().to_str().unwrap();
            assert!(mime.starts_with(expected_mime), "mime for {path}: {mime}");
            assert!(!resp.body().is_empty(), "empty body for {path}");
        }
        let bad = wry::http::Request::builder()
            .uri("victory://localhost/assets/..%2FCargo.toml")
            .body(Vec::new())
            .unwrap();
        assert_eq!(
            assets::handle_request(&roots, bad).status(),
            wry::http::StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn telemetry_snapshot_reads_real_workspace_and_runs() {
        let roots = assets::AssetRoots::discover();
        let snap = telemetry::collect_snapshot(&roots.launcher_root);
        assert!(snap.ram_total_gb >= 4);
        assert!(snap.vram_budget_mb >= 1000);
        assert!(!snap.gpu_name.is_empty());
        assert!(!snap.game_exe_path.is_empty());
        assert!(snap.victory_exe_found);
        assert!((0.01..=1.0).contains(&snap.bindings.sensitivity));
    }

    #[test]
    fn ipc_commands_deserialize_cleanly() {
        for raw in [
            r#"{"type":"ui_ready"}"#,
            r#"{"type":"window_minimize"}"#,
            r#"{"type":"window_toggle_maximize"}"#,
            r#"{"type":"window_close"}"#,
            r#"{"type":"window_drag"}"#,
            r#"{"type":"open_folder","target":"logs"}"#,
            r#"{"type":"pick_game_exe"}"#,
            r#"{"type":"export_save"}"#,
            r#"{"type":"restore_save","name":"save 2026-12-02.zip"}"#,
            r#"{"type":"install_sdk","target":"dlss","force":true}"#,
            r#"{"type":"install_sdk","target":"fsr"}"#,
            r#"{"type":"install_sdk","target":"mfg"}"#,
            r#"{"type":"cancel_launch"}"#,
            r#"{"type":"save_config","config":{"profile":"maxfps","dlss":"performance"}}"#,
            r#"{"type":"launch_game","config":{"profile":"maxfps"},"warm_only":true}"#,
        ] {
            let parsed: ipc::ClientCommand = serde_json::from_str(raw).expect(raw);
            let _ = format!("{parsed:?}");
        }
    }

    #[test]
    fn bindings_ini_parses_real_format_cleanly() {
        let sample = "# comment\nSensitivity = 0.175\nMoveUp = W\nRT = Mouse1\nY = E\n";
        let parsed = config::parse_bindings_ini(sample);
        assert!((parsed.sensitivity - 0.175).abs() < 1e-5);
        assert_eq!(
            parsed.entries.iter().find(|e| e.key == "Y").unwrap().value,
            "E"
        );
    }

    #[test]
    fn launch_env_matches_rtx3050_step1_and_step2_switches() {
        let roots = assets::AssetRoots::discover();
        let repo = telemetry::find_repo_root(&roots.launcher_root);
        let cfg = config::LauncherConfig::default();
        let env = launch::build_launch_env(&cfg, &repo, Path::new(r"C:\tmp\run.frames.csv"));

        assert_eq!(env.get("VICTORY_UPLOAD_QUEUE").map(String::as_str), Some("0"));
        assert_eq!(env.get("VICTORY_F1_MENU").map(String::as_str), Some("0"));
        assert_eq!(env.get("VICTORY_FULLSCREEN").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_RELAY").map(String::as_str), Some("2"));
        assert_eq!(env.get("VICTORY_AMBIENT").map(String::as_str), Some("0.8,0.14"));
        assert_eq!(env.get("VICTORY_THIN").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_THIN_THREADS").map(String::as_str), Some("4"));
        assert_eq!(env.get("VICTORY_TEXTURE_MAX_DIM").map(String::as_str), Some("512"));
        assert_eq!(env.get("VICTORY_NAN_SCRUB").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_MESH_LINK").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_BVH_MISS").map(String::as_str), Some("1"));
        assert!(!env.contains_key("VICTORY_BVH_BUILDER"));
        assert_eq!(env.get("VICTORY_DLSS").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_FSR_FRAMEGEN").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_TEXTURE_ROOM_PERCENT").map(String::as_str), Some("86"));
    }

    #[test]
    fn launch_env_supports_720p_ultraperf_256px_and_card_meter() {
        let roots = assets::AssetRoots::discover();
        let repo = telemetry::find_repo_root(&roots.launcher_root);
        let mut cfg = config::LauncherConfig::default();
        cfg.output_res = "1280x720".to_owned();
        cfg.dlss = "ultraperformance".to_owned();
        cfg.tex_dim = "256".to_owned();
        cfg.card_meter = true;
        cfg.fg_type = "dlss".to_owned();
        cfg.fg_mult = "3".to_owned();
        cfg.mfg_unlocker = true;
        let env = launch::build_launch_env(&cfg, &repo, Path::new(r"C:\tmp\run.frames.csv"));

        assert_eq!(env.get("VICTORY_OUTPUT").map(String::as_str), Some("1280x720"));
        assert_eq!(
            env.get("VICTORY_DLSS_MODE").map(String::as_str),
            Some("ultraperformance")
        );
        assert_eq!(env.get("VICTORY_TEXTURE_MAX_DIM").map(String::as_str), Some("256"));
        assert_eq!(env.get("VICTORY_CARD_METER").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_FRAMEGEN").map(String::as_str), Some("1"));
        assert_eq!(env.get("VICTORY_FRAMEGEN_X").map(String::as_str), Some("3"));
        assert_eq!(env.get("VICTORY_MFG_UNLOCKER").map(String::as_str), Some("1"));
    }

    #[test]
    fn zip_round_trip_compresses_and_verifies_crc32() {
        let entries = vec![
            (
                "saves/0009000000000001/slot1/data.bin".to_owned(),
                b"LEONIDA_SAVE_PAYLOAD_REPEATED_REPEATED_REPEATED_12345".to_vec(),
            ),
            ("storage/meta.json".to_owned(), b"{\"ok\":true}".to_vec()),
        ];
        let packed = saves::zip::encode(&entries, 0, (46 << 9) | (12 << 5) | 2);
        let unpacked = saves::zip::decode(&packed).expect("valid zip");
        assert_eq!(unpacked, entries);
    }
}
