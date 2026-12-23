"use strict";
/* OMA-Capture v3 — region/full/window capture + annotation editor.
   Runs inside Tauri (window.__TAURI__) or as a browser demo with a
   generated sample image when no backend is present. */
const TAURI = window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__.core : null;
const invoke = TAURI ? TAURI.invoke : null;
const DEMO = !invoke;

const THEMES = ["black","dark-green","navy","dark-gray","caramel","light-gray","slate","beige-pink","lavender","clean-white"];
const THEME_NAMES = {black:"Black","dark-green":"Dark Green",navy:"Navy","dark-gray":"Dark Gray",caramel:"Cafe Caramel","light-gray":"Light Gray",slate:"Slate Blue","beige-pink":"Beige Pink",lavender:"Lavender","clean-white":"Clean White"};

const I18N = {
  en:{region:"▭ Region",full:"⛶ Full screen",window:"▦ Window",delay:"Delay",open:"Open image",copy:"Copy",save:"Save",settings:"⚙ Settings",
    history:"History",historyEmpty:"No captures yet",width:"Width",fontSize:"Text",undo:"↩ Undo",redo:"↪ Redo",delShape:"Delete",clear:"Clear all",zoom:"Zoom",
    emptyHint:"Capture a region, the full screen, or a window — then annotate here.",
    captureDir:"Capture folder",namePattern:"File name rule",format:"Save format",copyAfter:"Copy to clipboard after capture",autostart:"Start OMA-Capture when I log in",autostartOn:"Autostart: on",autostartOff:"Autostart: off",autostartSavedOn:"Autostart registered",autostartSavedOff:"Autostart removed",
    shortcuts:"Shortcuts (while app is focused)",globalHint:"For a global hotkey, bind these commands in KDE System Settings → Shortcuts:",
    cancel:"Cancel",saveSettings:"Save settings",
    toolSelect:"Select / move",toolArrow:"Arrow",toolRect:"Rectangle",toolEllipse:"Ellipse",toolPen:"Pen",toolText:"Text",toolStep:"Step number",toolMosaic:"Mosaic",toolBlur:"Blur",
    capturing:"Select an area… (Esc to cancel)",cancelled:"Capture cancelled",captured:"Captured",saved:"Saved: ",copied:"Copied to clipboard",
    noImage:"Capture or open an image first",deleted:"Moved to trash",settingsSaved:"Settings saved",
    wayland:"Wayland session: X11 capture tools (maim/scrot) usually cannot grab the screen here. Log in with an X11 session for capture, or open an image file to annotate.",
    toolMissing:"No capture tool found. Install: sudo apt install maim xdotool xclip",
    confirmClear:"Remove all annotations?",confirmDelete:"Move this capture to trash?",
    demoNote:"Demo mode: sample image, capture/save need the desktop app."},
  ko:{region:"▭ 영역",full:"⛶ 전체 화면",window:"▦ 창",delay:"지연",open:"이미지 열기",copy:"복사",save:"저장",settings:"⚙ 설정",
    history:"히스토리",historyEmpty:"아직 캡처가 없어요",width:"굵기",fontSize:"글자",undo:"↩ 실행취소",redo:"↪ 다시실행",delShape:"삭제",clear:"전부 지우기",zoom:"확대",
    emptyHint:"영역·전체 화면·창을 캡처하면 여기서 바로 표시를 넣을 수 있어요.",
    captureDir:"캡처 폴더",namePattern:"파일 이름 규칙",format:"저장 형식",copyAfter:"캡처 후 클립보드에 복사",autostart:"로그인할 때 OMA-Capture 자동 시작",autostartOn:"자동 시작: 켜짐",autostartOff:"자동 시작: 꺼짐",autostartSavedOn:"시작 프로그램에 등록했어요",autostartSavedOff:"시작 프로그램 등록을 해제했어요",
    shortcuts:"단축키 (앱이 선택됐을 때)",globalHint:"전역 단축키는 KDE 시스템 설정 → 단축키에 아래 명령을 등록하세요:",
    cancel:"취소",saveSettings:"설정 저장",
    toolSelect:"선택 / 이동",toolArrow:"화살표",toolRect:"사각형",toolEllipse:"타원",toolPen:"펜",toolText:"글자",toolStep:"번호",toolMosaic:"모자이크",toolBlur:"흐림",
    capturing:"영역을 선택하세요… (Esc 취소)",cancelled:"캡처를 취소했어요",captured:"캡처했어요",saved:"저장했어요: ",copied:"클립보드에 복사했어요",
    noImage:"먼저 캡처하거나 이미지를 여세요",deleted:"휴지통으로 옮겼어요",settingsSaved:"설정을 저장했어요",
    wayland:"Wayland 세션에서는 X11 캡처 도구(maim/scrot)가 화면을 잡지 못하는 경우가 많아요. 캡처하려면 X11 세션으로 로그인하거나, 이미지 파일을 열어 표시를 넣으세요.",
    toolMissing:"캡처 도구가 없어요. 설치: sudo apt install maim xdotool xclip",
    confirmClear:"표시를 전부 지울까요?",confirmDelete:"이 캡처를 휴지통으로 옮길까요?",
    demoNote:"데모 모드: 샘플 이미지예요. 캡처·저장은 데스크탑 앱에서 돼요."}
};

let settings = {
  capture_dir:"", name_pattern:"capture-{datetime}", format:"png", delay_ms:300,
  copy_after_capture:false, shortcut_region:"Ctrl+Shift+R", shortcut_full:"Ctrl+Shift+F",
  shortcut_window:"Ctrl+Shift+W", shortcut_save:"Ctrl+S", shortcut_copy:"Ctrl+Shift+C",
  theme:"caramel", language:"en"
};
let lang = "en";
const t = k => (I18N[lang] && I18N[lang][k]) || I18N.en[k] || k;
const $ = id => document.getElementById(id);

const canvas = $("canvas"), ctx = canvas.getContext("2d");
let baseImg = null;            // HTMLImageElement of the capture
let shapes = [];               // annotation objects (image coordinates)
let undoStack = [], redoStack = [];
let tool = "arrow";
let selected = -1;
let drag = null;               // active pointer drag
let stepCounter = 1;
let currentPath = "";          // history path currently open
let envInfo = null;
let autostartInfo = null; // {enabled,path} read on startup; never auto-registered

function toast(msg){
  const el = $("toast"); el.textContent = msg; el.hidden = false;
  clearTimeout(toast._h); toast._h = setTimeout(()=>{ el.hidden = true; }, 3400);
}
function status(msg){ $("status-text").textContent = msg || ""; }

// ------------------------------------------------------------ settings/i18n
async function loadSettings(){
  if (invoke){
    try { settings = Object.assign(settings, await invoke("get_settings")); } catch(e){}
  } else {
    try { settings = Object.assign(settings, JSON.parse(localStorage.getItem("omacapture-settings")||"{}")); } catch(e){}
  }
  lang = settings.language === "ko" ? "ko" : "en";
  document.documentElement.dataset.theme = THEMES.includes(settings.theme) ? settings.theme : "caramel";
  $("theme-sel").value = document.documentElement.dataset.theme;
  $("lang-sel").value = lang;
  $("delay-sel").value = String(settings.delay_ms);
  applyI18n();
}
async function persistSettings(){
  settings.theme = document.documentElement.dataset.theme;
  settings.language = lang;
  settings.delay_ms = parseInt($("delay-sel").value, 10) || 0;
  if (invoke){ try { await invoke("save_settings", {settings}); } catch(e){ window.OMAProgress.toast(String(e), "fail", t("settings")); } }
  else localStorage.setItem("omacapture-settings", JSON.stringify(settings));
}
function applyI18n(){
  document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); });
  document.querySelectorAll("[data-i18n-title]").forEach(el => { el.title = t(el.dataset.i18nTitle); });
  $("empty-shortcuts").textContent =
    `${settings.shortcut_region} · ${t("region")}   ${settings.shortcut_full} · ${t("full")}   ${settings.shortcut_window} · ${t("window")}`;
  renderAutostart();
  if (envInfo && envInfo.wayland_warning){ $("wayland-bar").hidden = false; $("wayland-bar").textContent = t("wayland"); }
}

// ------------------------------------------------------------------- image
function setImage(dataUrl, path){
  const img = new Image();
  img.onload = () => {
    baseImg = img; shapes = []; undoStack = []; redoStack = []; selected = -1; stepCounter = 1;
    currentPath = path || "";
    $("empty-state").style.display = "none";
    fitCanvas(); redraw(); updateHistoryActive();
    $("img-info").textContent = `${img.naturalWidth} × ${img.naturalHeight}`;
  };
  img.src = dataUrl;
}
function displayScale(){
  if (!baseImg) return 1;
  const z = $("zoom-sel").value;
  if (z !== "fit") return parseFloat(z);
  const wrap = $("canvas-scroll");
  const availW = wrap.clientWidth - 40, availH = wrap.clientHeight - 40;
  return Math.min(1, availW / baseImg.naturalWidth, availH / baseImg.naturalHeight);
}
function fitCanvas(){
  if (!baseImg){ canvas.width = 900; canvas.height = 560; canvas.style.width = "900px"; canvas.style.height = "560px"; return; }
  const s = displayScale();
  canvas.width = baseImg.naturalWidth; canvas.height = baseImg.naturalHeight;
  canvas.style.width = Math.round(baseImg.naturalWidth * s) + "px";
  canvas.style.height = Math.round(baseImg.naturalHeight * s) + "px";
}
function toImageCoords(ev){
  const r = canvas.getBoundingClientRect();
  return {
    x: (ev.clientX - r.left) * canvas.width / r.width,
    y: (ev.clientY - r.top) * canvas.height / r.height
  };
}

// ------------------------------------------------------------------ drawing
function drawShape(c, s){
  c.save();
  c.strokeStyle = s.color; c.fillStyle = s.color;
  c.lineWidth = s.width; c.lineCap = "round"; c.lineJoin = "round";
  if (s.type === "arrow"){
    c.beginPath(); c.moveTo(s.x1, s.y1); c.lineTo(s.x2, s.y2); c.stroke();
    const ang = Math.atan2(s.y2 - s.y1, s.x2 - s.x1);
    const head = Math.min(48, Math.max(12, s.width * 4.5));
    c.beginPath();
    c.moveTo(s.x2, s.y2);
    c.lineTo(s.x2 - head * Math.cos(ang - 0.45), s.y2 - head * Math.sin(ang - 0.45));
    c.lineTo(s.x2 - head * Math.cos(ang + 0.45), s.y2 - head * Math.sin(ang + 0.45));
    c.closePath(); c.fill();
  } else if (s.type === "rect"){
    c.strokeRect(Math.min(s.x1,s.x2), Math.min(s.y1,s.y2), Math.abs(s.x2-s.x1), Math.abs(s.y2-s.y1));
  } else if (s.type === "ellipse"){
    c.beginPath();
    c.ellipse((s.x1+s.x2)/2, (s.y1+s.y2)/2, Math.abs(s.x2-s.x1)/2, Math.abs(s.y2-s.y1)/2, 0, 0, Math.PI*2);
    c.stroke();
  } else if (s.type === "pen" && s.points.length > 1){
    c.beginPath(); c.moveTo(s.points[0].x, s.points[0].y);
    for (const p of s.points.slice(1)) c.lineTo(p.x, p.y);
    c.stroke();
  } else if (s.type === "text"){
    c.font = `700 ${s.fontSize}px system-ui, "Noto Sans CJK KR", sans-serif`;
    c.textBaseline = "top";
    // white halo keeps text readable on any background
    c.lineWidth = Math.max(3, s.fontSize / 7); c.strokeStyle = "rgba(255,255,255,.85)";
    c.strokeText(s.text, s.x, s.y);
    c.fillText(s.text, s.x, s.y);
  } else if (s.type === "step"){
    const r = Math.max(14, s.fontSize * 0.72);
    c.beginPath(); c.arc(s.x, s.y, r, 0, Math.PI*2); c.fill();
    c.lineWidth = 2.5; c.strokeStyle = "#fff"; c.stroke();
    c.fillStyle = "#fff";
    c.font = `800 ${r * 1.15}px system-ui, sans-serif`;
    c.textAlign = "center"; c.textBaseline = "middle";
    c.fillText(String(s.n), s.x, s.y + 1);
  } else if (s.type === "mosaic" || s.type === "blur"){
    drawPixelRegion(c, s);
  }
  c.restore();
}
function drawPixelRegion(c, s){
  if (!baseImg) return;
  const x = Math.round(Math.min(s.x1, s.x2)), y = Math.round(Math.min(s.y1, s.y2));
  const w = Math.round(Math.abs(s.x2 - s.x1)), h = Math.round(Math.abs(s.y2 - s.y1));
  if (w < 4 || h < 4) return;
  const off = document.createElement("canvas");
  if (s.type === "mosaic"){
    const block = Math.max(6, Math.round(Math.min(w, h) / 10));
    off.width = Math.max(1, Math.round(w / block)); off.height = Math.max(1, Math.round(h / block));
    const oc = off.getContext("2d");
    oc.drawImage(baseImg, x, y, w, h, 0, 0, off.width, off.height);
    c.save(); c.imageSmoothingEnabled = false;
    c.drawImage(off, 0, 0, off.width, off.height, x, y, w, h);
    c.restore();
  } else {
    off.width = w; off.height = h;
    const oc = off.getContext("2d");
    oc.filter = "blur(9px)";
    oc.drawImage(baseImg, x - 12, y - 12, w + 24, h + 24, -12, -12, w + 24, h + 24);
    c.drawImage(off, x, y);
  }
}
function redraw(preview){
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  if (baseImg) ctx.drawImage(baseImg, 0, 0);
  shapes.forEach((s, i) => {
    drawShape(ctx, s);
    if (i === selected) drawSelection(s);
  });
  if (preview) drawShape(ctx, preview);
}
function shapeBounds(s){
  if (s.type === "text"){
    ctx.font = `700 ${s.fontSize}px system-ui, sans-serif`;
    return {x:s.x, y:s.y, w:ctx.measureText(s.text).width, h:s.fontSize * 1.25};
  }
  if (s.type === "step"){ const r = Math.max(14, s.fontSize * 0.72); return {x:s.x-r, y:s.y-r, w:r*2, h:r*2}; }
  if (s.type === "pen"){
    const xs = s.points.map(p=>p.x), ys = s.points.map(p=>p.y);
    return {x:Math.min(...xs), y:Math.min(...ys), w:Math.max(...xs)-Math.min(...xs), h:Math.max(...ys)-Math.min(...ys)};
  }
  return {x:Math.min(s.x1,s.x2), y:Math.min(s.y1,s.y2), w:Math.abs(s.x2-s.x1), h:Math.abs(s.y2-s.y1)};
}
function drawSelection(s){
  const b = shapeBounds(s);
  ctx.save();
  ctx.strokeStyle = "#2f7bff"; ctx.lineWidth = 1.6; ctx.setLineDash([6,4]);
  ctx.strokeRect(b.x - 6, b.y - 6, b.w + 12, b.h + 12);
  ctx.restore();
}
function pushUndo(){
  undoStack.push(JSON.stringify(shapes));
  if (undoStack.length > 80) undoStack.shift();
  redoStack = [];
}
function undo(){
  if (!undoStack.length) return;
  redoStack.push(JSON.stringify(shapes));
  shapes = JSON.parse(undoStack.pop()); selected = -1; redraw();
}
function redo(){
  if (!redoStack.length) return;
  undoStack.push(JSON.stringify(shapes));
  shapes = JSON.parse(redoStack.pop()); selected = -1; redraw();
}

// ------------------------------------------------------------- pointer edit
function currentStyle(){
  return { color: $("color-input").value,
           width: parseInt($("width-input").value, 10) || 4,
           fontSize: parseInt($("font-input").value, 10) || 28 };
}
canvas.addEventListener("pointerdown", ev => {
  if (!baseImg || ev.button !== 0) return;
  const p = toImageCoords(ev);
  canvas.setPointerCapture(ev.pointerId);
  if (tool === "select"){
    selected = hitTest(p);
    if (selected >= 0) drag = {kind:"move", start:p, orig:JSON.parse(JSON.stringify(shapes[selected]))};
    redraw(); return;
  }
  if (tool === "text"){ startTextEdit(p); return; }
  if (tool === "step"){
    pushUndo();
    shapes.push(Object.assign({type:"step", x:p.x, y:p.y, n:stepCounter++}, currentStyle()));
    selected = shapes.length - 1; redraw(); return;
  }
  drag = {kind:"draw", start:p, points:[p]};
});
canvas.addEventListener("pointermove", ev => {
  if (!drag || !baseImg) return;
  const p = toImageCoords(ev);
  if (drag.kind === "move" && selected >= 0){
    moveShape(shapes[selected], drag.orig, p.x - drag.start.x, p.y - drag.start.y);
    redraw(); return;
  }
  if (drag.kind === "draw"){
    drag.points.push(p);
    redraw(previewShape(drag.start, p, drag.points));
  }
});
canvas.addEventListener("pointerup", ev => {
  if (!drag) return;
  const p = toImageCoords(ev);
  if (drag.kind === "draw"){
    const s = previewShape(drag.start, p, drag.points);
    const b = shapeBounds(s);
    if (tool === "pen" ? drag.points.length > 2 : (b.w > 6 || b.h > 6)){
      pushUndo(); shapes.push(s); selected = shapes.length - 1;
    }
    redraw();
  }
  drag = null;
});
function previewShape(a, b, points){
  const st = currentStyle();
  if (tool === "pen") return Object.assign({type:"pen", points:points.slice()}, st);
  return Object.assign({type:tool, x1:a.x, y1:a.y, x2:b.x, y2:b.y}, st);
}
function hitTest(p){
  for (let i = shapes.length - 1; i >= 0; i--){
    const b = shapeBounds(shapes[i]);
    if (p.x >= b.x - 8 && p.x <= b.x + b.w + 8 && p.y >= b.y - 8 && p.y <= b.y + b.h + 8) return i;
  }
  return -1;
}
function moveShape(s, orig, dx, dy){
  if (s.type === "text" || s.type === "step"){ s.x = orig.x + dx; s.y = orig.y + dy; }
  else if (s.type === "pen"){ s.points = orig.points.map(q => ({x:q.x+dx, y:q.y+dy})); }
  else { s.x1 = orig.x1+dx; s.y1 = orig.y1+dy; s.x2 = orig.x2+dx; s.y2 = orig.y2+dy; }
}
function startTextEdit(p){
  const input = $("text-editor");
  const holder = $("canvas-holder").getBoundingClientRect();
  const r = canvas.getBoundingClientRect();
  const scale = r.width / canvas.width;
  input.hidden = false; input.value = "";
  input.style.left = (r.left - holder.left + p.x * scale) + "px";
  input.style.top = (r.top - holder.top + p.y * scale) + "px";
  input.style.fontSize = Math.max(13, currentStyle().fontSize * scale) + "px";
  input.style.color = currentStyle().color;
  input.focus();
  const commit = () => {
    input.hidden = true;
    const text = input.value.trim();
    if (text){
      pushUndo();
      shapes.push(Object.assign({type:"text", x:p.x, y:p.y, text}, currentStyle()));
      selected = shapes.length - 1; redraw();
    }
    input.onkeydown = null; input.onblur = null;
  };
  input.onkeydown = e => {
    e.stopPropagation();
    if (e.key === "Enter") commit();
    if (e.key === "Escape"){ input.value = ""; commit(); }
  };
  input.onblur = commit;
}

// ------------------------------------------------------------ capture/save
async function doCapture(mode){
  if (DEMO){ toast(t("demoNote")); return; }
  status(t("capturing"));
  const job = window.OMAProgress.start(t(mode), t("capturing"));
  try {
    settings.delay_ms = parseInt($("delay-sel").value, 10) || 0;
    await invoke("save_settings", {settings});
    const res = await invoke("capture", {mode});
    setImage(res.data_url, "");
    status(`${t("captured")} · ${res.width}×${res.height} · ${res.tool}`);
    if (settings.copy_after_capture) await doCopy(true);
    job.done(`${t("captured")} · ${res.width}×${res.height} · ${res.tool}`);
  } catch(e){
    const msg = String(e);
    status("");
    job.fail(msg === "cancelled" ? t("cancelled") : msg);
  }
}
function flattenedDataUrl(){
  if (!baseImg) return null;
  const off = document.createElement("canvas");
  off.width = baseImg.naturalWidth; off.height = baseImg.naturalHeight;
  const oc = off.getContext("2d");
  if (settings.format === "jpg"){ oc.fillStyle = "#fff"; oc.fillRect(0,0,off.width,off.height); }
  oc.drawImage(baseImg, 0, 0);
  const keep = selected; selected = -1;
  shapes.forEach(s => drawShape(oc, s));
  selected = keep;
  return settings.format === "jpg" ? off.toDataURL("image/jpeg", 0.92) : off.toDataURL("image/png");
}
async function doSave(){
  const url = flattenedDataUrl();
  if (!url){ toast(t("noImage")); return; }
  if (DEMO){
    const a = document.createElement("a");
    a.href = url; a.download = "capture." + (settings.format === "jpg" ? "jpg" : "png"); a.click();
    toast(t("demoNote")); return;
  }
  const job = window.OMAProgress.start(t("save"), settings.format.toUpperCase());
  try {
    const path = await invoke("save_image", {dataUrl: url});
    currentPath = path;
    toast(t("saved") + path); status(t("saved") + path);
    job.done(t("saved") + path);
    refreshHistory();
  } catch(e){ job.fail(String(e)); }
}
async function doCopy(silent){
  if (!baseImg){ if (!silent) toast(t("noImage")); return; }
  // Clipboard always gets PNG regardless of the save format.
  const off = document.createElement("canvas");
  off.width = baseImg.naturalWidth; off.height = baseImg.naturalHeight;
  const oc = off.getContext("2d");
  oc.drawImage(baseImg, 0, 0);
  shapes.forEach(s => drawShape(oc, s));
  const url = off.toDataURL("image/png");
  if (DEMO){
    try {
      const blob = await (await fetch(url)).blob();
      await navigator.clipboard.write([new ClipboardItem({"image/png": blob})]);
      toast(t("copied"));
    } catch(e){ toast(t("demoNote")); }
    return;
  }
  const job = silent ? null : window.OMAProgress.start(t("copy"));
  try { await invoke("copy_image", {dataUrl: url}); toast(t("copied")); if (job) job.done(t("copied")); }
  catch(e){ if (job) job.fail(String(e)); else toast(String(e)); }
}

// ----------------------------------------------------------------- history
async function refreshHistory(){
  const job = window.OMAProgress.start(t("history"));
  const list = $("history-list");
  list.innerHTML = "";
  let items = [];
  if (invoke){
    try { items = await invoke("list_history"); job.done(`${items.length} · ${t("history")}`); }
    catch(e){ job.fail(String(e)); }
  } else {
    items = demoHistory;
    job.done(`${items.length} · ${t("history")}`);
  }
  $("history-empty").style.display = items.length ? "none" : "block";
  for (const it of items){
    const div = document.createElement("div");
    div.className = "hist-item"; div.dataset.path = it.path;
    const img = document.createElement("img");
    img.src = it.thumb_data_url || ""; img.alt = it.name;
    const meta = document.createElement("div"); meta.className = "hist-meta";
    const name = document.createElement("span"); name.className = "name"; name.textContent = it.name; name.title = it.path;
    const del = document.createElement("button"); del.textContent = "🗑"; del.title = t("delShape");
    del.onclick = async ev => {
      ev.stopPropagation();
      if (!confirm(t("confirmDelete"))) return;
      if (invoke){
        const job = window.OMAProgress.start(t("delShape"), it.name);
        try { await invoke("delete_history", {path: it.path}); job.done(t("deleted") + " · " + it.name); refreshHistory(); }
        catch(e){ job.fail(String(e)); }
      } else { demoHistory = demoHistory.filter(d => d.path !== it.path); refreshHistory(); }
    };
    meta.append(name, del);
    div.append(img, meta);
    div.onclick = async () => {
      if (invoke){
        const job = window.OMAProgress.start(t("open"), it.name);
        try { setImage(await invoke("open_image", {path: it.path}), it.path); job.done(it.name); }
        catch(e){ job.fail(String(e)); }
      } else setImage(it.thumb_data_url, it.path);
    };
    list.appendChild(div);
  }
  updateHistoryActive();
}
function updateHistoryActive(){
  document.querySelectorAll(".hist-item").forEach(el =>
    el.classList.toggle("active", el.dataset.path === currentPath && currentPath !== ""));
}

// --------------------------------------------------------------- autostart
function renderAutostart(){
  const badge = $("autostart-badge");
  if (autostartInfo){
    badge.hidden = false;
    badge.textContent = autostartInfo.enabled ? t("autostartOn") : t("autostartOff");
    $("set-autostart").checked = !!autostartInfo.enabled;
    $("autostart-status").textContent =
      (autostartInfo.enabled ? t("autostartOn") : t("autostartOff")) + " · " + autostartInfo.path;
  }
}
async function loadAutostart(){
  if (invoke){
    try { autostartInfo = await invoke("get_autostart"); } catch(e){}
  } else {
    const on = localStorage.getItem("omacapture-autostart") === "1";
    autostartInfo = {enabled:on, path:"~/.config/autostart/omacapture.desktop (demo)"};
  }
  renderAutostart();
}

// ---------------------------------------------------------------- settings
function openSettings(){
  $("set-dir").value = settings.capture_dir || "";
  $("set-pattern").value = settings.name_pattern || "";
  $("set-format").value = settings.format === "jpg" ? "jpg" : "png";
  $("set-copy-after").checked = !!settings.copy_after_capture;
  $("set-sc-region").value = settings.shortcut_region;
  $("set-sc-full").value = settings.shortcut_full;
  $("set-sc-window").value = settings.shortcut_window;
  $("set-sc-save").value = settings.shortcut_save;
  $("set-sc-copy").value = settings.shortcut_copy;
  $("settings-env").textContent = envInfo
    ? `Session: ${envInfo.session_type} · Capture: ${envInfo.capture_tool || "—"} · Clipboard: ${envInfo.clipboard_tool || "—"}`
    : t("demoNote");
  renderAutostart();
  $("settings-modal").hidden = false;
}
async function saveSettingsFromModal(){
  const job = window.OMAProgress.start(t("settings"));
  settings.capture_dir = $("set-dir").value.trim();
  settings.name_pattern = $("set-pattern").value.trim() || "capture-{datetime}";
  settings.format = $("set-format").value;
  settings.copy_after_capture = $("set-copy-after").checked;
  settings.shortcut_region = $("set-sc-region").value.trim();
  settings.shortcut_full = $("set-sc-full").value.trim();
  settings.shortcut_window = $("set-sc-window").value.trim();
  settings.shortcut_save = $("set-sc-save").value.trim();
  settings.shortcut_copy = $("set-sc-copy").value.trim();
  await persistSettings();
  const wantAutostart = $("set-autostart").checked;
  if (!autostartInfo || wantAutostart !== !!autostartInfo.enabled){
    try {
      if (invoke) autostartInfo = await invoke("set_autostart", {enabled: wantAutostart});
      else {
        localStorage.setItem("omacapture-autostart", wantAutostart ? "1" : "0");
        autostartInfo = {enabled:wantAutostart, path:"~/.config/autostart/omacapture.desktop (demo)"};
      }
      renderAutostart();
      toast(wantAutostart ? t("autostartSavedOn") : t("autostartSavedOff"));
    } catch(e){ job.fail(String(e)); return; }
  }
  $("settings-modal").hidden = true;
  applyI18n(); refreshHistory();
  toast(t("settingsSaved"));
  job.done(t("settingsSaved"));
}

// --------------------------------------------------------------- shortcuts
function shortcutMatches(ev, spec){
  if (!spec) return false;
  const parts = spec.toLowerCase().split("+").map(s => s.trim());
  const key = parts[parts.length - 1];
  const need = name => parts.includes(name);
  if (!!ev.ctrlKey !== (need("ctrl") || need("control"))) return false;
  if (!!ev.shiftKey !== need("shift")) return false;
  if (!!ev.altKey !== need("alt")) return false;
  return ev.key.toLowerCase() === key;
}
document.addEventListener("keydown", ev => {
  const tag = (ev.target.tagName || "").toLowerCase();
  if (tag === "input" || tag === "select" || tag === "textarea") return;
  if (shortcutMatches(ev, settings.shortcut_region)){ ev.preventDefault(); doCapture("region"); }
  else if (shortcutMatches(ev, settings.shortcut_full)){ ev.preventDefault(); doCapture("full"); }
  else if (shortcutMatches(ev, settings.shortcut_window)){ ev.preventDefault(); doCapture("window"); }
  else if (shortcutMatches(ev, settings.shortcut_save)){ ev.preventDefault(); doSave(); }
  else if (shortcutMatches(ev, settings.shortcut_copy)){ ev.preventDefault(); doCopy(); }
  else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "z" && !ev.shiftKey){ ev.preventDefault(); undo(); }
  else if ((ev.ctrlKey || ev.metaKey) && (ev.key.toLowerCase() === "y" || (ev.key.toLowerCase() === "z" && ev.shiftKey))){ ev.preventDefault(); redo(); }
  else if ((ev.key === "Delete" || ev.key === "Backspace") && selected >= 0){
    pushUndo(); shapes.splice(selected, 1); selected = -1; redraw();
  }
});

// -------------------------------------------------------------------- demo
let demoHistory = [];
function makeDemoImage(){
  const c = document.createElement("canvas"); c.width = 1280; c.height = 800;
  const g = c.getContext("2d");
  const grad = g.createLinearGradient(0,0,1280,800);
  grad.addColorStop(0,"#2b4a73"); grad.addColorStop(1,"#7a4a8c");
  g.fillStyle = grad; g.fillRect(0,0,1280,800);
  // fake window
  g.fillStyle = "#f4f6f8"; roundRect(g,140,90,1000,620,14); g.fill();
  g.fillStyle = "#dde3ea"; roundRect(g,140,90,1000,52,14); g.fill(); g.fillRect(140,120,1000,22);
  ["#e03131","#f2b01e","#2fae4e"].forEach((col,i)=>{
    g.fillStyle = col; g.beginPath(); g.arc(178+i*34,116,10,0,Math.PI*2); g.fill();
  });
  g.fillStyle = "#33404f"; g.font = "600 22px system-ui, sans-serif";
  g.fillText("Quarterly report — sales dashboard", 300, 124);
  g.fillStyle = "#fff"; roundRect(g,180,180,420,210,10); g.fill();
  g.strokeStyle = "#ccd4dd"; roundRect(g,180,180,420,210,10); g.stroke();
  const bars = [70,110,90,150,130,175];
  bars.forEach((h,i)=>{
    g.fillStyle = i===5 ? "#2fae4e" : "#4a7fc4";
    g.fillRect(215+i*62, 365-h, 42, h);
  });
  g.fillStyle = "#5a6a7a"; g.font = "17px system-ui, sans-serif";
  g.fillText("Monthly revenue", 200, 212);
  g.fillStyle = "#fff"; roundRect(g,640,180,460,210,10); g.fill();
  g.strokeStyle = "#ccd4dd"; roundRect(g,640,180,460,210,10); g.stroke();
  g.fillStyle = "#33404f"; g.font = "600 19px system-ui, sans-serif";
  g.fillText("Account", 670, 216);
  g.font = "18px system-ui, sans-serif"; g.fillStyle = "#5a6a7a";
  g.fillText("user@example.com", 670, 256);
  g.fillText("Card  1234-5678-9012-3456", 670, 296);
  g.fillText("Password  ••••••••", 670, 336);
  g.fillStyle = "#2fae4e"; roundRect(g,180,440,240,56,10); g.fill();
  g.fillStyle = "#fff"; g.font = "700 21px system-ui, sans-serif";
  g.fillText("Export report", 222, 476);
  g.fillStyle = "#8a99aa"; g.font = "16px system-ui, sans-serif";
  g.fillText("Last updated 2026-12-22 19:42 · 1,248 rows", 180, 545);
  g.fillText("Drag to select a region, then annotate with arrows and steps.", 180, 580);
  // taskbar
  g.fillStyle = "rgba(18,24,34,.92)"; g.fillRect(0,748,1280,52);
  g.fillStyle = "#dfe7f0"; g.font = "17px system-ui, sans-serif";
  g.fillText("▭  Files    ◉  Browser    ✉  Mail", 30, 782);
  g.fillText("20:08", 1190, 782);
  return c.toDataURL("image/png");
}
function roundRect(g,x,y,w,h,r){
  g.beginPath();
  g.moveTo(x+r,y); g.arcTo(x+w,y,x+w,y+h,r); g.arcTo(x+w,y+h,x,y+h,r);
  g.arcTo(x,y+h,x,y,r); g.arcTo(x,y,x+w,y,r); g.closePath();
}
function seedDemo(){
  $("demo-badge").hidden = false;
  const url = makeDemoImage();
  demoHistory = [1,2,3].map(i => ({
    path:"demo-"+i, name:`capture-2026122${i}-20150${i}.png`, thumb_data_url:url
  }));
  setImage(url, "");
  // sample annotations so the editor state is visible at a glance
  setTimeout(() => {
    shapes = [
      {type:"rect", x1:640, y1:180, x2:1100, y2:390, color:"#e03131", width:4},
      {type:"mosaic", x1:720, y1:272, x2:1030, y2:312, color:"#e03131", width:4},
      {type:"arrow", x1:520, y1:520, x2:300, y2:470, color:"#e03131", width:5},
      {type:"step", x:180, y:440, n:1, color:"#e03131", width:4, fontSize:28},
      {type:"step", x:640, y:180, n:2, color:"#1971c2", width:4, fontSize:28},
      {type:"text", x:450, y:505, text:"Click here", color:"#e03131", width:4, fontSize:30}
    ];
    stepCounter = 3; redraw();
  }, 60);
  status(t("demoNote"));
}

// -------------------------------------------------------------------- init
function buildChrome(){
  const themeSel = $("theme-sel");
  THEMES.forEach(name => {
    const o = document.createElement("option"); o.value = name; o.textContent = THEME_NAMES[name];
    themeSel.appendChild(o);
  });
  const sw = $("swatches");
  ["#e03131","#f08c00","#2fae4e","#1971c2","#7048e8","#111111","#ffffff"].forEach(col => {
    const b = document.createElement("button");
    b.className = "swatch"; b.style.background = col; b.title = col;
    b.onclick = () => { $("color-input").value = col; };
    sw.appendChild(b);
  });
  document.querySelectorAll(".tool").forEach(b => {
    b.onclick = () => {
      tool = b.dataset.tool;
      document.querySelectorAll(".tool").forEach(x => x.classList.toggle("active", x === b));
      canvas.className = tool === "select" ? "tool-select" : "";
    };
  });
  $("width-input").oninput = e => { $("width-val").textContent = e.target.value; };
  $("font-input").oninput = e => { $("font-val").textContent = e.target.value; };
  $("zoom-sel").onchange = () => { fitCanvas(); redraw(); };
  $("btn-region").onclick = () => doCapture("region");
  $("btn-full").onclick = () => doCapture("full");
  $("btn-window").onclick = () => doCapture("window");
  $("btn-save").onclick = doSave;
  $("btn-copy").onclick = () => doCopy();
  $("btn-undo").onclick = undo;
  $("btn-redo").onclick = redo;
  $("btn-delete-shape").onclick = () => {
    if (selected >= 0){ pushUndo(); shapes.splice(selected,1); selected = -1; redraw(); }
  };
  $("btn-clear").onclick = () => {
    if (shapes.length && confirm(t("confirmClear"))){
      pushUndo(); shapes = []; selected = -1; stepCounter = 1; redraw();
    }
  };
  $("btn-open").onclick = () => $("file-input").click();
  $("file-input").onchange = e => {
    const f = e.target.files[0]; if (!f) return;
    const r = new FileReader();
    r.onload = () => setImage(r.result, "");
    r.readAsDataURL(f);
  };
  $("btn-refresh-history").onclick = refreshHistory;
  $("btn-settings").onclick = openSettings;
  $("settings-close").onclick = () => { $("settings-modal").hidden = true; };
  $("settings-cancel").onclick = () => { $("settings-modal").hidden = true; };
  $("settings-save").onclick = saveSettingsFromModal;
  themeSel.onchange = () => { document.documentElement.dataset.theme = themeSel.value; persistSettings(); };
  $("lang-sel").onchange = e => { lang = e.target.value; applyI18n(); persistSettings(); };
  $("delay-sel").onchange = persistSettings;
  window.addEventListener("resize", () => { fitCanvas(); redraw(); });
  // drag & drop an image file onto the editor
  document.addEventListener("dragover", e => e.preventDefault());
  document.addEventListener("drop", e => {
    e.preventDefault();
    const f = e.dataTransfer.files && e.dataTransfer.files[0];
    if (f && f.type.startsWith("image/")){
      const r = new FileReader();
      r.onload = () => setImage(r.result, "");
      r.readAsDataURL(f);
    }
  });
  // paste an image from the clipboard
  document.addEventListener("paste", e => {
    const item = [...(e.clipboardData || {}).items || []].find(i => i.type.startsWith("image/"));
    if (item){
      const r = new FileReader();
      r.onload = () => setImage(r.result, "");
      r.readAsDataURL(item.getAsFile());
    }
  });
}

(async function init(){
  buildChrome();
  fitCanvas();
  await loadSettings();
  await loadAutostart();
  if (invoke){
    try {
      envInfo = await invoke("get_env");
      const badge = $("env-badge");
      badge.hidden = false;
      badge.textContent = `${envInfo.session_type.toUpperCase()} · ${envInfo.capture_tool || "no capture tool"}`;
      if (!envInfo.capture_tool) status(t("toolMissing"));
      applyI18n();
    } catch(e){}
    refreshHistory();
    try {
      const mode = await invoke("get_startup_mode");
      if (mode) setTimeout(() => doCapture(mode), 350);
    } catch(e){}
  } else {
    seedDemo();
    refreshHistory();
  }
})();
