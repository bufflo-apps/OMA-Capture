//! OMA-Capture core: settings, filename rules, capture command planning,
//! history scan, and raster annotation helpers (mosaic / blur / shapes).
//! No GUI code lives here so everything is unit-testable headlessly.

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub capture_dir: String,
    pub name_pattern: String, // {date} {time} {datetime} {n}
    pub format: String,       // "png" | "jpg"
    pub delay_ms: u32,
    pub copy_after_capture: bool,
    pub shortcut_region: String,
    pub shortcut_full: String,
    pub shortcut_window: String,
    pub shortcut_save: String,
    pub shortcut_copy: String,
    pub theme: String,
    pub language: String, // "en" | "ko"
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            capture_dir: String::new(), // empty = ~/Pictures/OMACapture
            name_pattern: "capture-{datetime}".into(),
            format: "png".into(),
            delay_ms: 300,
            copy_after_capture: false,
            shortcut_region: "Ctrl+Shift+R".into(),
            shortcut_full: "Ctrl+Shift+F".into(),
            shortcut_window: "Ctrl+Shift+W".into(),
            shortcut_save: "Ctrl+S".into(),
            shortcut_copy: "Ctrl+Shift+C".into(),
            theme: "caramel".into(),
            language: "en".into(),
        }
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn settings_path() -> PathBuf {
    home_dir().join(".config/omacapture/settings.json")
}

pub fn load_settings() -> Settings {
    let p = settings_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    let p = settings_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(s).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- autostart
/// Linux desktop autostart (freedesktop): a .desktop file in
/// $XDG_CONFIG_HOME/autostart (default ~/.config/autostart).
/// Registration is NEVER done automatically; only when the user turns
/// the Settings toggle on and saves.
#[derive(Debug, Clone, Serialize)]
pub struct AutostartStatus {
    pub enabled: bool,
    pub path: String,
}

pub fn autostart_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.trim().is_empty() {
            return PathBuf::from(x).join("autostart");
        }
    }
    home_dir().join(".config/autostart")
}

pub fn autostart_path_in(dir: &Path) -> PathBuf {
    dir.join("omacapture.desktop")
}

fn desktop_exec_quote(path: &Path) -> String {
    // Desktop Entry spec: quote the program path; escape " \ ` $ and double %.
    let raw = path.to_string_lossy();
    let mut out = String::from("\"");
    for c in raw.chars() {
        match c {
            '"' | '\\' | '`' | '$' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn autostart_desktop_entry(exec_path: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=OMA-Capture\nComment=Screen capture and annotation (OneMoreApp)\nExec={}\nIcon=omacapture\nTerminal=false\nCategories=Graphics;Utility;\nX-GNOME-Autostart-enabled=true\nHidden=false\n",
        desktop_exec_quote(exec_path)
    )
}

pub fn autostart_status_in(dir: &Path) -> AutostartStatus {
    let path = autostart_path_in(dir);
    let enabled = std::fs::read_to_string(&path)
        .map(|s| {
            s.contains("[Desktop Entry]")
                && !s
                    .lines()
                    .any(|l| l.trim().eq_ignore_ascii_case("Hidden=true"))
                && !s.lines().any(|l| {
                    l.trim()
                        .eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
                })
        })
        .unwrap_or(false);
    AutostartStatus {
        enabled,
        path: path.to_string_lossy().to_string(),
    }
}

pub fn autostart_status() -> AutostartStatus {
    autostart_status_in(&autostart_dir())
}

/// Create (enabled=true) or remove (enabled=false) the autostart entry in
/// `dir`. Removing a missing entry is a no-op success.
pub fn set_autostart_in(
    dir: &Path,
    enabled: bool,
    exec_path: &Path,
) -> Result<AutostartStatus, String> {
    let path = autostart_path_in(dir);
    if enabled {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(".omacapture.desktop.tmp");
        std::fs::write(&tmp, autostart_desktop_entry(exec_path)).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(autostart_status_in(dir))
}

/// Executable to register: the AppImage file when running as AppImage
/// (APPIMAGE env), otherwise the current executable.
pub fn autostart_exec_path() -> PathBuf {
    if let Ok(appimage) = std::env::var("APPIMAGE") {
        if !appimage.trim().is_empty() {
            return PathBuf::from(appimage);
        }
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("omacapture"))
}

pub fn set_autostart(enabled: bool) -> Result<AutostartStatus, String> {
    set_autostart_in(&autostart_dir(), enabled, &autostart_exec_path())
}

impl Settings {
    pub fn resolved_capture_dir(&self) -> PathBuf {
        if self.capture_dir.trim().is_empty() {
            home_dir().join("Pictures/OMACapture")
        } else if let Some(rest) = self.capture_dir.strip_prefix("~/") {
            home_dir().join(rest)
        } else {
            PathBuf::from(self.capture_dir.trim())
        }
    }
    pub fn ext(&self) -> &'static str {
        if self.format.eq_ignore_ascii_case("jpg") || self.format.eq_ignore_ascii_case("jpeg") {
            "jpg"
        } else {
            "png"
        }
    }
}

// ------------------------------------------------------------- filename rule

/// Local date/time parts without a chrono dependency: derive from the
/// system clock offset via `date` is overkill; we use UTC parts plus the
/// TZ offset read from /etc/localtime is complex, so callers pass parts in.
/// `parts` = (year, month, day, hour, minute, second) in local time.
pub fn expand_name(pattern: &str, parts: (i32, u32, u32, u32, u32, u32), n: u32) -> String {
    let (y, mo, d, h, mi, s) = parts;
    let date = format!("{:04}{:02}{:02}", y, mo, d);
    let time = format!("{:02}{:02}{:02}", h, mi, s);
    let mut out = pattern
        .replace("{datetime}", &format!("{}-{}", date, time))
        .replace("{date}", &date)
        .replace("{time}", &time)
        .replace("{n}", &n.to_string());
    // strip characters that are unsafe in file names
    out = out
        .chars()
        .map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let out = out.trim().trim_matches('.').to_string();
    if out.is_empty() {
        format!("capture-{}-{}", date, time)
    } else {
        out
    }
}

/// Pick a non-existing file path in `dir` following the pattern. When the
/// pattern has no {n}, a numeric suffix is appended on collision so an
/// existing capture is never overwritten.
pub fn next_capture_path(
    dir: &Path,
    pattern: &str,
    ext: &str,
    parts: (i32, u32, u32, u32, u32, u32),
) -> PathBuf {
    for n in 1..100_000u32 {
        let mut name = expand_name(pattern, parts, n);
        if n > 1 && !pattern.contains("{n}") {
            name = format!("{}-{}", name, n);
        }
        let p = dir.join(format!("{}.{}", name, ext));
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("capture-{}.{}", now_millis(), ext))
}

pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Local time parts via libc-free approach: ask the `date` command once.
/// Falls back to UTC computed from the epoch.
pub fn local_parts() -> (i32, u32, u32, u32, u32, u32) {
    if let Ok(out) = std::process::Command::new("date")
        .arg("+%Y %m %d %H %M %S")
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        let v: Vec<i64> = s
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        if v.len() == 6 {
            return (
                v[0] as i32,
                v[1] as u32,
                v[2] as u32,
                v[3] as u32,
                v[4] as u32,
                v[5] as u32,
            );
        }
    }
    let secs = (now_millis() / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        y as i32,
        m as u32,
        d as u32,
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
    )
}

// --------------------------------------------------------- capture planning

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureMode {
    Region,
    Full,
    Window,
}

pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[derive(Debug, Clone, Serialize)]
pub struct CapturePlan {
    pub tool: String,
    /// Command to run; `{out}` is replaced with the output png path.
    pub argv: Vec<String>,
    /// For window mode with maim: first run this to let the user click a
    /// window; its stdout (window id) replaces `{win}` in argv.
    pub pick_window_argv: Option<Vec<String>>,
}

/// Plan an X11 capture command. Preference order: maim, scrot, ImageMagick
/// `import`. Returns None when no capture tool is installed.
pub fn plan_capture(mode: CaptureMode) -> Option<CapturePlan> {
    if find_in_path("maim").is_some() {
        return Some(match mode {
            CaptureMode::Region => CapturePlan {
                tool: "maim".into(),
                argv: vec!["maim".into(), "-s".into(), "-u".into(), "{out}".into()],
                pick_window_argv: None,
            },
            CaptureMode::Full => CapturePlan {
                tool: "maim".into(),
                argv: vec!["maim".into(), "-u".into(), "{out}".into()],
                pick_window_argv: None,
            },
            CaptureMode::Window => CapturePlan {
                tool: "maim".into(),
                argv: vec![
                    "maim".into(),
                    "-u".into(),
                    "-i".into(),
                    "{win}".into(),
                    "{out}".into(),
                ],
                pick_window_argv: if find_in_path("xdotool").is_some() {
                    Some(vec!["xdotool".into(), "selectwindow".into()])
                } else {
                    None
                },
            },
        });
    }
    if find_in_path("scrot").is_some() {
        return Some(match mode {
            // scrot -s: drag = region, click = window
            CaptureMode::Region | CaptureMode::Window => CapturePlan {
                tool: "scrot".into(),
                argv: vec!["scrot".into(), "-s".into(), "-f".into(), "{out}".into()],
                pick_window_argv: None,
            },
            CaptureMode::Full => CapturePlan {
                tool: "scrot".into(),
                argv: vec!["scrot".into(), "-f".into(), "{out}".into()],
                pick_window_argv: None,
            },
        });
    }
    if find_in_path("import").is_some() {
        return Some(match mode {
            CaptureMode::Region | CaptureMode::Window => CapturePlan {
                tool: "import".into(),
                argv: vec!["import".into(), "{out}".into()],
                pick_window_argv: None,
            },
            CaptureMode::Full => CapturePlan {
                tool: "import".into(),
                argv: vec![
                    "import".into(),
                    "-window".into(),
                    "root".into(),
                    "{out}".into(),
                ],
                pick_window_argv: None,
            },
        });
    }
    None
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvInfo {
    pub session_type: String, // x11 | wayland | unknown
    pub capture_tool: Option<String>,
    pub clipboard_tool: Option<String>,
    pub wayland_warning: bool,
}

pub fn env_info() -> EnvInfo {
    let session = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_lowercase();
    let wayland = session == "wayland" || std::env::var_os("WAYLAND_DISPLAY").is_some();
    EnvInfo {
        session_type: if wayland {
            "wayland".into()
        } else if session.is_empty() {
            "unknown".into()
        } else {
            session
        },
        capture_tool: plan_capture(CaptureMode::Full).map(|p| p.tool),
        clipboard_tool: ["xclip", "wl-copy"]
            .iter()
            .find(|t| find_in_path(t).is_some())
            .map(|s| s.to_string()),
        wayland_warning: wayland,
    }
}

// ------------------------------------------------------------------ history

#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_ms: u128,
    pub thumb_data_url: String,
}

pub fn is_image_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif"]
        .iter()
        .any(|e| lower.ends_with(e))
}

pub fn scan_history(dir: &Path, limit: usize, with_thumbs: bool) -> Vec<HistoryItem> {
    let mut items: Vec<HistoryItem> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return items;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_image_name(&name) || name.starts_with(".omacapture-tmp") {
            continue;
        }
        let meta = entry.metadata().ok();
        let modified_ms = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        items.push(HistoryItem {
            path: path.to_string_lossy().to_string(),
            name,
            size: meta.map(|m| m.len()).unwrap_or(0),
            modified_ms,
            thumb_data_url: String::new(),
        });
    }
    items.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    items.truncate(limit);
    if with_thumbs {
        for it in items.iter_mut() {
            it.thumb_data_url = thumbnail_data_url(Path::new(&it.path), 320).unwrap_or_default();
        }
    }
    items
}

pub fn thumbnail_data_url(path: &Path, max_w: u32) -> Result<String, String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let thumb = img.thumbnail(max_w, max_w);
    encode_data_url(&thumb, ImageFormat::Png)
}

pub fn encode_data_url(img: &DynamicImage, fmt: ImageFormat) -> Result<String, String> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, fmt).map_err(|e| e.to_string())?;
    let mime = match fmt {
        ImageFormat::Jpeg => "image/jpeg",
        _ => "image/png",
    };
    Ok(format!(
        "data:{};base64,{}",
        mime,
        B64.encode(buf.into_inner())
    ))
}

pub fn file_data_url(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let mime = if name.ends_with(".jpg") || name.ends_with(".jpeg") {
        "image/jpeg"
    } else if name.ends_with(".webp") {
        "image/webp"
    } else if name.ends_with(".bmp") {
        "image/bmp"
    } else if name.ends_with(".gif") {
        "image/gif"
    } else {
        "image/png"
    };
    Ok(format!("data:{};base64,{}", mime, B64.encode(bytes)))
}

pub fn decode_data_url(data_url: &str) -> Result<Vec<u8>, String> {
    let comma = data_url.find(',').ok_or("bad data url")?;
    B64.decode(&data_url[comma + 1..])
        .map_err(|e| e.to_string())
}

/// Save editor output (data URL from the canvas) into the capture folder.
/// Converts to the requested format; never overwrites an existing file.
pub fn save_capture(data_url: &str, settings: &Settings) -> Result<PathBuf, String> {
    let bytes = decode_data_url(data_url)?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let dir = settings.resolved_capture_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ext = settings.ext();
    let path = next_capture_path(&dir, &settings.name_pattern, ext, local_parts());
    save_image(&img, &path, ext)?;
    Ok(path)
}

pub fn save_image(img: &DynamicImage, path: &Path, ext: &str) -> Result<(), String> {
    if ext == "jpg" {
        // JPEG has no alpha: flatten onto white first.
        let rgba = img.to_rgba8();
        let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
        for (x, y, p) in rgba.enumerate_pixels() {
            let a = p[3] as f32 / 255.0;
            rgb.put_pixel(
                x,
                y,
                image::Rgb([
                    (p[0] as f32 * a + 255.0 * (1.0 - a)) as u8,
                    (p[1] as f32 * a + 255.0 * (1.0 - a)) as u8,
                    (p[2] as f32 * a + 255.0 * (1.0 - a)) as u8,
                ]),
            );
        }
        rgb.save_with_format(path, ImageFormat::Jpeg)
            .map_err(|e| e.to_string())
    } else {
        img.save_with_format(path, ImageFormat::Png)
            .map_err(|e| e.to_string())
    }
}

// ------------------------------------------------------- annotation raster

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    pub fn normalized(x1: i32, y1: i32, x2: i32, y2: i32) -> RectI {
        RectI {
            x: x1.min(x2),
            y: y1.min(y2),
            w: (x1 - x2).abs(),
            h: (y1 - y2).abs(),
        }
    }
    fn clamp(&self, img_w: u32, img_h: u32) -> Option<(u32, u32, u32, u32)> {
        let x0 = self.x.max(0) as u32;
        let y0 = self.y.max(0) as u32;
        let x1 = (self.x + self.w).clamp(0, img_w as i32) as u32;
        let y1 = (self.y + self.h).clamp(0, img_h as i32) as u32;
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some((x0, y0, x1, y1))
        }
    }
}

/// Pixelate a region in place (mosaic). `block` is the cell size in px.
pub fn apply_mosaic(img: &mut RgbaImage, rect: RectI, block: u32) {
    let block = block.max(2);
    let Some((x0, y0, x1, y1)) = rect.clamp(img.width(), img.height()) else {
        return;
    };
    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + block).min(x1);
            let ey = (by + block).min(y1);
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in by..ey {
                for x in bx..ex {
                    let p = img.get_pixel(x, y);
                    r += p[0] as u64;
                    g += p[1] as u64;
                    b += p[2] as u64;
                    a += p[3] as u64;
                    n += 1;
                }
            }
            if n > 0 {
                let avg = Rgba([(r / n) as u8, (g / n) as u8, (b / n) as u8, (a / n) as u8]);
                for y in by..ey {
                    for x in bx..ex {
                        img.put_pixel(x, y, avg);
                    }
                }
            }
            bx += block;
        }
        by += block;
    }
}

/// Box-blur a region in place (two passes for a softer result).
pub fn apply_blur(img: &mut RgbaImage, rect: RectI, radius: u32) {
    let radius = radius.max(1) as i32;
    let Some((x0, y0, x1, y1)) = rect.clamp(img.width(), img.height()) else {
        return;
    };
    for _ in 0..2 {
        let src = img.clone();
        for y in y0..y1 {
            for x in x0..x1 {
                let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let sx = (x as i32 + dx).clamp(x0 as i32, x1 as i32 - 1) as u32;
                        let sy = (y as i32 + dy).clamp(y0 as i32, y1 as i32 - 1) as u32;
                        let p = src.get_pixel(sx, sy);
                        r += p[0] as u64;
                        g += p[1] as u64;
                        b += p[2] as u64;
                        a += p[3] as u64;
                        n += 1;
                    }
                }
                img.put_pixel(
                    x,
                    y,
                    Rgba([(r / n) as u8, (g / n) as u8, (b / n) as u8, (a / n) as u8]),
                );
            }
        }
    }
}

fn put(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, color);
    }
}

pub fn draw_line(
    img: &mut RgbaImage,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: Rgba<u8>,
    width: i32,
) {
    let steps = ((x2 - x1).abs().max((y2 - y1).abs())).max(1);
    let r = (width.max(1) - 1) / 2;
    for i in 0..=steps {
        let x = x1 + (x2 - x1) * i / steps;
        let y = y1 + (y2 - y1) * i / steps;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r + r {
                    put(img, x + dx, y + dy, color);
                }
            }
        }
    }
}

/// Arrow head wing points for an arrow from (x1,y1) to (x2,y2).
pub fn arrow_head(x1: f32, y1: f32, x2: f32, y2: f32, head_len: f32) -> [(f32, f32); 2] {
    let ang = (y2 - y1).atan2(x2 - x1);
    let spread = 0.45f32;
    [
        (
            x2 - head_len * (ang - spread).cos(),
            y2 - head_len * (ang - spread).sin(),
        ),
        (
            x2 - head_len * (ang + spread).cos(),
            y2 - head_len * (ang + spread).sin(),
        ),
    ]
}

pub fn draw_arrow(
    img: &mut RgbaImage,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: Rgba<u8>,
    width: i32,
) {
    draw_line(img, x1, y1, x2, y2, color, width);
    let head = (width as f32 * 4.5).clamp(10.0, 48.0);
    for (hx, hy) in arrow_head(x1 as f32, y1 as f32, x2 as f32, y2 as f32, head) {
        draw_line(
            img,
            x2,
            y2,
            hx.round() as i32,
            hy.round() as i32,
            color,
            width,
        );
    }
}

pub fn draw_rect(img: &mut RgbaImage, rect: RectI, color: Rgba<u8>, width: i32) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    draw_line(img, x, y, x + w, y, color, width);
    draw_line(img, x + w, y, x + w, y + h, color, width);
    draw_line(img, x + w, y + h, x, y + h, color, width);
    draw_line(img, x, y + h, x, y, color, width);
}

pub fn image_size(path: &Path) -> Option<(u32, u32)> {
    image::open(path).ok().map(|i| i.dimensions())
}
