use image::{DynamicImage, Rgba, RgbaImage};
use omacapture_core::*;
use std::path::PathBuf;

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("omacapture-test-{}-{}", name, now_millis()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn filename_rules() {
    let parts = (2026, 12, 22, 20, 15, 30);
    assert_eq!(
        expand_name("capture-{datetime}", parts, 1),
        "capture-20261222-201530"
    );
    assert_eq!(expand_name("shot_{date}_{n}", parts, 3), "shot_20261222_3");
    assert_eq!(expand_name("a/b:c", parts, 1), "a_b_c");
    assert_eq!(expand_name("", parts, 1), "capture-20261222-201530");
}

#[test]
fn next_path_never_overwrites() {
    let dir = tmpdir("next");
    let parts = (2026, 12, 22, 20, 15, 30);
    let p1 = next_capture_path(&dir, "capture-{datetime}", "png", parts);
    std::fs::write(&p1, b"x").unwrap();
    let p2 = next_capture_path(&dir, "capture-{datetime}", "png", parts);
    assert_ne!(p1, p2);
    assert!(p2.file_name().unwrap().to_string_lossy().contains("-2."));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn settings_defaults_and_dir() {
    let s = Settings::default();
    assert_eq!(s.ext(), "png");
    assert!(s.resolved_capture_dir().ends_with("Pictures/OMACapture"));
    let mut s2 = s.clone();
    s2.capture_dir = "~/Shots".into();
    s2.format = "jpg".into();
    assert_eq!(s2.ext(), "jpg");
    assert!(s2.resolved_capture_dir().ends_with("Shots"));
    // round trip through JSON keeps unknown-safe defaults
    let j = serde_json::to_string(&s2).unwrap();
    let back: Settings = serde_json::from_str(&j).unwrap();
    assert_eq!(back.capture_dir, "~/Shots");
    let partial: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(partial.name_pattern, "capture-{datetime}");
}

#[test]
fn capture_plan_shape() {
    // Whatever tool exists here, a plan must write to {out}; with no tool
    // installed the plan is None and the UI shows install guidance.
    if let Some(plan) = plan_capture(CaptureMode::Region) {
        assert!(plan.argv.iter().any(|a| a == "{out}"), "{:?}", plan.argv);
    }
    if let Some(plan) = plan_capture(CaptureMode::Full) {
        assert!(plan.argv.iter().any(|a| a == "{out}"));
    }
    let env = env_info();
    assert!(!env.session_type.is_empty());
}

#[test]
fn mosaic_and_blur_change_pixels() {
    // checkerboard: mosaic must flatten each block to one colour
    let mut img = RgbaImage::new(40, 40);
    for y in 0..40 {
        for x in 0..40 {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            img.put_pixel(x, y, Rgba([v, v, v, 255]));
        }
    }
    let mut m = img.clone();
    apply_mosaic(
        &mut m,
        RectI {
            x: 0,
            y: 0,
            w: 40,
            h: 40,
        },
        10,
    );
    assert_eq!(m.get_pixel(1, 1), m.get_pixel(8, 8));
    let mid = m.get_pixel(5, 5)[0];
    assert!((100..=155).contains(&mid), "mosaic average {mid}");

    let mut b = img.clone();
    apply_blur(
        &mut b,
        RectI {
            x: 0,
            y: 0,
            w: 40,
            h: 40,
        },
        3,
    );
    let mid = b.get_pixel(20, 20)[0];
    assert!((80..=175).contains(&mid), "blur average {mid}");
    // out-of-bounds rect must not panic
    apply_mosaic(
        &mut b,
        RectI {
            x: -50,
            y: -50,
            w: 20,
            h: 20,
        },
        8,
    );
    apply_blur(
        &mut b,
        RectI {
            x: 100,
            y: 100,
            w: 20,
            h: 20,
        },
        3,
    );
}

#[test]
fn shapes_draw_and_arrow_head() {
    let mut img = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
    let red = Rgba([255, 0, 0, 255]);
    draw_rect(&mut img, RectI::normalized(80, 70, 10, 10), red, 3);
    assert_eq!(*img.get_pixel(10, 10), red);
    draw_arrow(&mut img, 10, 90, 90, 90, red, 3);
    assert_eq!(*img.get_pixel(50, 90), red);
    // arrow pointing right: wings go back-left of the tip
    let wings = arrow_head(0.0, 0.0, 100.0, 0.0, 20.0);
    assert!(wings[0].0 < 100.0 && wings[1].0 < 100.0);
    assert!(wings[0].1 * wings[1].1 < 0.0);
}

#[test]
fn save_and_history_round_trip() {
    let dir = tmpdir("hist");
    let mut s = Settings::default();
    s.capture_dir = dir.to_string_lossy().to_string();
    let img = DynamicImage::new_rgba8(24, 16);
    let url = encode_data_url(&img, image::ImageFormat::Png).unwrap();
    let saved = save_capture(&url, &s).unwrap();
    assert!(saved.exists());
    assert_eq!(image_size(&saved), Some((24, 16)));

    s.format = "jpg".into();
    let saved_jpg = save_capture(&url, &s).unwrap();
    assert!(saved_jpg.to_string_lossy().ends_with(".jpg"));

    std::fs::write(dir.join("note.txt"), b"not an image").unwrap();
    let hist = scan_history(&dir, 50, true);
    assert_eq!(hist.len(), 2);
    assert!(hist[0].thumb_data_url.starts_with("data:image/png;base64,"));
    assert!(file_data_url(&saved)
        .unwrap()
        .starts_with("data:image/png;base64,"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn autostart_create_status_delete() {
    let dir = tmpdir("autostart").join("autostart");
    let exec = PathBuf::from("/home/user/My Apps/OMA-Capture.AppImage");
    // not registered initially; status check must not create anything
    let st = autostart_status_in(&dir);
    assert!(!st.enabled);
    assert!(!autostart_path_in(&dir).exists());
    // register
    let st = set_autostart_in(&dir, true, &exec).unwrap();
    assert!(st.enabled);
    let body = std::fs::read_to_string(autostart_path_in(&dir)).unwrap();
    assert!(body.contains("[Desktop Entry]"));
    assert!(body.contains("Name=OMA-Capture"));
    assert!(
        body.contains("Exec=\"/home/user/My Apps/OMA-Capture.AppImage\""),
        "{body}"
    );
    assert!(body.contains("X-GNOME-Autostart-enabled=true"));
    // re-register is idempotent, Hidden=true counts as off
    assert!(set_autostart_in(&dir, true, &exec).unwrap().enabled);
    std::fs::write(
        autostart_path_in(&dir),
        body.replace("Hidden=false", "Hidden=true"),
    )
    .unwrap();
    assert!(!autostart_status_in(&dir).enabled);
    // unregister removes the file; removing again is a no-op success
    assert!(!set_autostart_in(&dir, false, &exec).unwrap().enabled);
    assert!(!autostart_path_in(&dir).exists());
    assert!(!set_autostart_in(&dir, false, &exec).unwrap().enabled);
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}
