use omacapture_core as core;
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tauri::{Emitter, Manager};

#[derive(Serialize)]
struct CaptureResult {
    data_url: String,
    width: u32,
    height: u32,
    tool: String,
}

#[tauri::command]
fn get_settings() -> core::Settings {
    core::load_settings()
}

#[tauri::command]
fn save_settings(settings: core::Settings) -> Result<(), String> {
    core::save_settings(&settings)
}

#[tauri::command]
fn get_autostart() -> core::AutostartStatus {
    // Read-only status check on startup; never registers by itself.
    core::autostart_status()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<core::AutostartStatus, String> {
    // Only called when the user saves Settings with the toggle changed.
    core::set_autostart(enabled)
}

#[tauri::command]
fn get_env() -> core::EnvInfo {
    core::env_info()
}

#[tauri::command]
fn get_startup_mode() -> Option<String> {
    // `omacapture --region|--full|--window` (bind these in KDE shortcuts
    // for a global hotkey; in-app shortcuts work while the app is focused).
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--region" => return Some("region".into()),
            "--full" => return Some("full".into()),
            "--window" => return Some("window".into()),
            _ => {}
        }
    }
    None
}

/// Hide our window, run the X11 capture tool, show the window again and
/// hand the PNG to the editor. Cancelling the region selection returns
/// Err("cancelled").
#[tauri::command]
async fn capture(app: tauri::AppHandle, mode: String) -> Result<CaptureResult, String> {
    let mode = match mode.as_str() {
        "full" => core::CaptureMode::Full,
        "window" => core::CaptureMode::Window,
        _ => core::CaptureMode::Region,
    };
    let plan = core::plan_capture(mode).ok_or_else(|| {
        "No capture tool found. Install maim (recommended) or scrot: sudo apt install maim xdotool xclip".to_string()
    })?;
    if mode == core::CaptureMode::Window && plan.tool == "maim" && plan.pick_window_argv.is_none() {
        return Err("Window capture needs xdotool: sudo apt install xdotool".into());
    }
    let settings = core::load_settings();
    let out: PathBuf =
        std::env::temp_dir().join(format!(".omacapture-tmp-{}.png", core::now_millis()));

    let window = app.get_webview_window("main");
    if let Some(w) = &window {
        let _ = w.hide();
    }
    // Let the window disappear (and honour the user delay) before grabbing.
    std::thread::sleep(std::time::Duration::from_millis(
        250 + settings.delay_ms as u64,
    ));

    let result = run_capture(&plan, &out);

    if let Some(w) = &window {
        let _ = w.show();
        let _ = w.set_focus();
    }
    result?;
    let (width, height) = core::image_size(&out).unwrap_or((0, 0));
    let data_url = core::file_data_url(&out)?;
    let _ = std::fs::remove_file(&out);
    Ok(CaptureResult {
        data_url,
        width,
        height,
        tool: plan.tool,
    })
}

fn run_capture(plan: &core::CapturePlan, out: &PathBuf) -> Result<(), String> {
    let mut win_id = String::new();
    if let Some(pick) = &plan.pick_window_argv {
        let output = Command::new(&pick[0])
            .args(&pick[1..])
            .output()
            .map_err(|e| format!("{} failed: {}", pick[0], e))?;
        win_id = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if win_id.is_empty() {
            return Err("cancelled".into());
        }
    }
    let argv: Vec<String> = plan
        .argv
        .iter()
        .map(|a| {
            a.replace("{out}", &out.to_string_lossy())
                .replace("{win}", &win_id)
        })
        .collect();
    let status = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("{} failed: {}", argv[0], e))?;
    if !status.success() || !out.exists() {
        // maim/scrot exit non-zero when the user presses Esc.
        return Err("cancelled".into());
    }
    Ok(())
}

#[tauri::command]
fn save_image(data_url: String) -> Result<String, String> {
    let settings = core::load_settings();
    let path = core::save_capture(&data_url, &settings)?;
    Ok(path.to_string_lossy().to_string())
}

/// Copy a PNG to the clipboard via xclip (X11) or wl-copy (Wayland).
/// xclip must stay alive to own the selection, so it is spawned detached.
#[tauri::command]
fn copy_image(data_url: String) -> Result<(), String> {
    let bytes = core::decode_data_url(&data_url)?;
    let tmp = std::env::temp_dir().join(format!(".omacapture-clip-{}.png", core::now_millis()));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    if core::find_in_path("xclip").is_some() {
        Command::new("xclip")
            .args(["-selection", "clipboard", "-t", "image/png", "-i"])
            .arg(&tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("xclip failed: {}", e))?;
        return Ok(());
    }
    if core::find_in_path("wl-copy").is_some() {
        let mut child = Command::new("wl-copy")
            .args(["--type", "image/png"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("wl-copy failed: {}", e))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(&bytes);
        }
        return Ok(());
    }
    Err("No clipboard tool found. Install xclip: sudo apt install xclip".into())
}

#[tauri::command]
fn list_history() -> Vec<core::HistoryItem> {
    let settings = core::load_settings();
    core::scan_history(&settings.resolved_capture_dir(), 200, true)
}

#[tauri::command]
fn open_image(path: String) -> Result<String, String> {
    core::file_data_url(std::path::Path::new(&path))
}

#[tauri::command]
fn delete_history(path: String) -> Result<(), String> {
    // Only delete inside the capture folder.
    let settings = core::load_settings();
    let dir = settings.resolved_capture_dir();
    let p = PathBuf::from(&path);
    let canon_dir = dir.canonicalize().unwrap_or(dir);
    let canon_p = p.canonicalize().map_err(|e| e.to_string())?;
    if !canon_p.starts_with(&canon_dir) {
        return Err("outside capture folder".into());
    }
    // Prefer the trash when available.
    if core::find_in_path("gio").is_some() {
        let ok = Command::new("gio")
            .args(["trash"])
            .arg(&canon_p)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            return Ok(());
        }
    }
    std::fs::remove_file(&canon_p).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Let the frontend know if we were launched for a capture.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                let _ = handle.emit("startup-ready", ());
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_autostart,
            set_autostart,
            get_env,
            get_startup_mode,
            capture,
            save_image,
            copy_image,
            list_history,
            open_image,
            delete_history
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Capture");
}
