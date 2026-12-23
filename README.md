# OMA-Capture

Screen capture and annotation for Linux (X11), part of OneMoreApp.
Rust + Tauri. English by default, Korean in Settings. 10 themes.

## Core features (v2)

- Capture: region (drag), full screen, window (click a window), with delay
- Annotate: arrow, rectangle, ellipse, pen, text, step numbers, mosaic, blur
- Select/move/delete annotations, undo/redo
- Save PNG/JPG to the capture folder (default `~/Pictures/OMACapture`),
  file name rule with `{date}` `{time}` `{datetime}` `{n}` — never overwrites
- Copy to clipboard (PNG), optional auto-copy after capture
- History list of past captures (open, delete to trash)
- Open / drag & drop / paste an image to annotate
- Optional autostart on login: Settings toggle creates/removes
  `~/.config/autostart/omacapture.desktop`. It is off unless you turn
  it on and save Settings; the app never registers itself automatically.
  The top bar shows the current autostart state on launch.
- Shortcuts while the app is focused (configurable in Settings).
  For a global hotkey, bind `omacapture --region`, `omacapture --full`,
  or `omacapture --window` in KDE System Settings → Shortcuts.

## Requirements (X11)

Capture uses an external X11 tool, in this order: `maim`, `scrot`,
ImageMagick `import`. Clipboard uses `xclip`. Window picking uses `xdotool`.

```bash
sudo apt install maim xdotool xclip
```

**Wayland:** X11 capture tools usually cannot grab the screen in a Wayland
session. Use an X11 session for capture; opening image files to annotate
works anywhere. The app shows a warning bar when it detects Wayland.

## Build

```bash
./build-appimage.sh --install-deps --install
```

Settings live in `~/.config/omacapture/settings.json`.
Version: omacapture-v4 · v0.4.0

## v3 (2026-12-23) — progress / status

- Common progress/status card (pastel caramel): capture, save, copy, history load/open/delete and settings save now show a status card at start (indeterminate — no fake %), a done notice with close button, and a failed notice that stays until closed. Existing toast/status text kept.
- Bottom of the window shows `omacapture-v4 · v0.4.0`.
