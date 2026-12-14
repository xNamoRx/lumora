//! Presets in the tray, settings import/export, update checks, notification listener, Claude Code hooks.

use crate::AppState;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;

pub const NOTIFY_PORT: u16 = 47820;

// ------------------------------------------------------------------ tray menu with presets
pub fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let st = app.state::<AppState>();
    let cfg = st.engine.config_json();
    let presets = cfg["presets"].as_array().cloned().unwrap_or_default();
    let en = cfg["lang"].as_str() == Some("en");
    let open = MenuItem::with_id(app, "open", if en { "Open" } else { "Відкрити" }, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", if en { "Quit" } else { "Вихід" }, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    if presets.is_empty() {
        return Menu::with_items(app, &[&open, &sep, &quit]);
    }
    let items: Vec<MenuItem<Wry>> = presets
        .iter()
        .enumerate()
        .filter_map(|(i, p)| MenuItem::with_id(app, format!("preset:{i}"), p["name"].as_str().unwrap_or("?"), true, None::<&str>).ok())
        .collect();
    let refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = items.iter().map(|m| m as &dyn tauri::menu::IsMenuItem<Wry>).collect();
    let sub = Submenu::with_items(app, if en { "Presets" } else { "Пресети" }, true, &refs)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&open, &sep, &sub, &sep2, &quit])
}

pub fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("tray"), tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn apply_preset(app: &AppHandle, i: usize) {
    let st = app.state::<AppState>();
    let cfg = st.engine.config_json();
    if let Some(s) = cfg["presets"].get(i).and_then(|p| p.get("settings")) {
        st.engine.update(s);
    }
}

// ------------------------------------------------------------------ import / export
#[tauri::command]
pub async fn export_settings(app: AppHandle) -> Result<String, String> {
    let Some(fp) = app
        .dialog()
        .file()
        .add_filter("Lumora settings", &["json"])
        .set_file_name("lumora-settings.json")
        .blocking_save_file()
    else {
        return Ok(String::new());
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    let st = app.state::<AppState>();
    let mut v = st.engine.config_json();
    v["_lumora"] = json!({"version": app.package_info().version.to_string()});
    // the phone-remote key belongs to this PC only — never put it in a file that may be shared
    if let Some(r) = v.get_mut("remote").and_then(|r| r.as_object_mut()) {
        r.remove("token");
        r.insert("enabled".into(), json!(false));
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn import_settings(app: AppHandle) -> Result<String, String> {
    let Some(fp) = app.dialog().file().add_filter("Lumora settings", &["json"]).blocking_pick_file() else {
        return Ok(String::new());
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("файл не є JSON: {e}"))?;
    if let Some(o) = v.as_object_mut() {
        o.remove("_lumora");
        o.remove("_rgb_studio"); // files exported before the rename
    }
    // keep this PC's own phone-remote settings and key
    v["remote"] = app.state::<AppState>().engine.config_json()["remote"].clone();
    app.state::<AppState>().engine.replace_config(&v)?;
    refresh_tray(&app);
    Ok(path.display().to_string())
}

// ------------------------------------------------------------------ updates
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Value, String> {
    let up = app.updater().map_err(|e| e.to_string())?;
    let r = match up.check().await.map_err(|e| e.to_string())? {
        Some(u) => json!({"available": true, "version": u.version, "notes": u.body}),
        None => json!({"available": false}),
    };
    *app.state::<AppState>().update.lock().unwrap() = Some(r.clone());
    Ok(r)
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let up = app.updater().map_err(|e| e.to_string())?;
    let Some(u) = up.check().await.map_err(|e| e.to_string())? else { return Err("оновлень немає".into()) };
    let bytes = u.download(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.state::<AppState>().engine.shutdown(); // leave the lights in a static colour while we restart
    u.install(bytes).map_err(|e| e.to_string())?;
    app.restart();
}

/// Background check shortly after start (result shown as a banner in the UI).
pub fn auto_check(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio_sleep(25).await;
        let _ = check_update(app).await;
    });
}

async fn tokio_sleep(secs: u64) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let _ = tx.send(());
    });
    let _ = tauri::async_runtime::spawn_blocking(move || rx.recv()).await;
}

// ------------------------------------------------------------------ notifications (localhost listener)
/// GET http://127.0.0.1:47820/notify/<done|attention|#rrggbb> flashes the case.
pub fn notify_server(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(l) = TcpListener::bind(("127.0.0.1", NOTIFY_PORT)) else { return };
        for s in l.incoming().flatten() {
            let mut s = s;
            let mut buf = [0u8; 1024];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req.split_whitespace().nth(1).unwrap_or("/");
            // Web pages cannot send custom headers to us without a CORS preflight (which we never answer),
            // and a foreign Host means DNS rebinding — so require our header, a local Host and no Origin.
            let header = |name: &str| {
                req.lines().find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
                })
            };
            let host_ok = header("Host").map_or(false, |h| h == format!("127.0.0.1:{NOTIFY_PORT}") || h == format!("localhost:{NOTIFY_PORT}"));
            // X-RGB-Studio: header used by hooks written before the app was renamed
            let ours = header("X-Lumora").is_some() || header("X-RGB-Studio").is_some();
            let trusted = host_ok && header("Origin").is_none() && ours;
            let ok = if !trusted {
                false
            } else if let Some(kind) = path.strip_prefix("/notify/") {
                let kind = kind.replace("%23", "#");
                app.state::<AppState>().engine.notify(&kind)
            } else {
                false
            };
            let body = if ok { "ok" } else { "ignored" };
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
}

#[tauri::command]
pub fn notify_test(st: tauri::State<AppState>, kind: String) -> bool {
    st.engine.notify(&kind)
}

// ------------------------------------------------------------------ Claude Code / Craft Agent hooks
const HOOK_MARK: &str = "127.0.0.1:47820";

fn claude_settings() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    home.join(".claude").join("settings.json")
}

fn hook_cmd(kind: &str) -> String {
    format!("curl -s -m 2 -H \"X-Lumora: 1\" http://{HOOK_MARK}/notify/{kind} >/dev/null 2>&1; exit 0")
}

/// Older versions wrote hooks without the X-Lumora header: rewrite them once at start.
pub fn migrate_hooks() {
    let Ok(t) = std::fs::read_to_string(claude_settings()) else { return };
    if t.contains(HOOK_MARK) && !t.contains("X-Lumora") {
        let _ = set_hooks(true);
    }
}

fn has_mark(entry: &Value) -> bool {
    entry["hooks"].as_array().map_or(false, |hs| hs.iter().any(|h| h["command"].as_str().map_or(false, |c| c.contains(HOOK_MARK))))
}

#[tauri::command]
pub fn hooks_installed() -> bool {
    let Ok(t) = std::fs::read_to_string(claude_settings()) else { return false };
    let v: Value = serde_json::from_str(&t).unwrap_or(json!({}));
    v["hooks"]["Stop"].as_array().map_or(false, |a| a.iter().any(has_mark))
}

/// Add / remove our Stop (agent finished) and Notification (needs attention) hooks.
#[tauri::command]
pub fn set_hooks(on: bool) -> Result<bool, String> {
    let p = claude_settings();
    let text = std::fs::read_to_string(&p).unwrap_or_else(|_| "{}".into());
    let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("settings.json: {e}"))?;
    let bak = p.with_extension("json.lumora.bak");
    if p.exists() && !bak.exists() {
        let _ = std::fs::copy(&p, &bak);
    }
    if !v["hooks"].is_object() {
        v["hooks"] = json!({});
    }
    for (event, kind) in [("Stop", "done"), ("Notification", "attention")] {
        let list = v["hooks"][event].as_array().cloned().unwrap_or_default();
        let mut list: Vec<Value> = list.into_iter().filter(|e| !has_mark(e)).collect();
        if on {
            list.push(json!({"hooks": [{"type": "command", "command": hook_cmd(kind)}]}));
        }
        if list.is_empty() {
            v["hooks"].as_object_mut().unwrap().remove(event);
        } else {
            v["hooks"][event] = Value::Array(list);
        }
    }
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&p, serde_json::to_vec_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    Ok(hooks_installed())
}

// ------------------------------------------------------------------ vendor lighting software
struct VendorApp {
    id: &'static str,
    name: &'static str,
    /// Lighting service we can stop/disable ourselves (None = only detect and advise).
    service: Option<&'static str>,
    /// Helper processes to stop together with the service.
    helpers: &'static [&'static str],
    /// Process names that reveal the app is running.
    procs: &'static [&'static str],
    /// Device brands this software usually drives (for "exclude this device" advice).
    brands: &'static [&'static str],
}

const VENDORS: &[VendorApp] = &[
    VendorApp { id: "aura", name: "ASUS Aura (Armoury Crate)", service: Some("LightingService"),
        helpers: &["Aac*"], procs: &["LightingService"], brands: &[] },
    VendorApp { id: "icue", name: "Corsair iCUE", service: None, helpers: &[], procs: &["iCUE", "Corsair.Service"], brands: &["Corsair"] },
    VendorApp { id: "mystic", name: "MSI Center / Mystic Light", service: None, helpers: &[], procs: &["MSI.CentralServer", "MysticLight", "LEDKeeper2"], brands: &["MSI"] },
    VendorApp { id: "fusion", name: "Gigabyte RGB Fusion", service: None, helpers: &[], procs: &["RGBFusion", "GCC"], brands: &["Gigabyte", "AORUS"] },
    VendorApp { id: "synapse", name: "Razer Synapse", service: None, helpers: &[], procs: &["Razer Synapse", "RazerCentralService", "Razer Synapse 3"], brands: &["Razer"] },
    VendorApp { id: "ghub", name: "Logitech G HUB", service: None, helpers: &[], procs: &["lghub", "lghub_agent"], brands: &["Logitech"] },
    VendorApp { id: "nzxt", name: "NZXT CAM", service: None, helpers: &[], procs: &["NZXT CAM"], brands: &["NZXT"] },
    VendorApp { id: "signal", name: "SignalRGB", service: None, helpers: &[], procs: &["SignalRgb", "SignalRGB"], brands: &[] },
    VendorApp { id: "ssgg", name: "SteelSeries GG", service: None, helpers: &[], procs: &["SteelSeriesGG", "SteelSeriesEngine"], brands: &["SteelSeries"] },
    VendorApp { id: "ngenuity", name: "HyperX NGENUITY", service: None, helpers: &[], procs: &["NGenuity2Helper", "NGENUITY"], brands: &["HyperX"] },
];

fn hidden(cmd: &str, args: &[&str]) -> String {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(cmd)
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn running_processes() -> Vec<String> {
    hidden("tasklist", &["/FO", "CSV", "/NH"])
        .lines()
        .filter_map(|l| l.split("\",\"").next().map(|s| s.trim_matches('"').trim_end_matches(".exe").to_string()))
        .collect()
}

/// (exists, running, start type) of a Windows service.
fn service_info(name: &str) -> (bool, bool, String) {
    let q = hidden("sc", &["query", name]);
    if !q.contains("SERVICE_NAME") {
        return (false, false, String::new());
    }
    let running = q.contains("RUNNING");
    let qc = hidden("sc", &["qc", name]);
    let start = qc.lines().find(|l| l.contains("START_TYPE")).map(|l| {
        if l.contains("DISABLED") { "disabled" } else if l.contains("DEMAND") { "demand" } else if l.contains("AUTO") { "auto" } else { "?" }
    }).unwrap_or("?").to_string();
    (true, running, start)
}

#[tauri::command]
pub fn vendor_status(st: tauri::State<AppState>) -> Value {
    let procs = running_processes();
    let has = |names: &[&str]| names.iter().any(|n| procs.iter().any(|p| p.eq_ignore_ascii_case(n)));
    let cfg = st.engine.config_json();
    let list: Vec<Value> = VENDORS
        .iter()
        .filter_map(|v| {
            let (exists, running, start) = match v.service { Some(s) => service_info(s), None => (false, false, String::new()) };
            let proc_running = has(v.procs);
            if !exists && !proc_running {
                return None;
            }
            let disabled_by_us = v.service.map_or(false, |s| cfg["vendor_restore"].get(s).is_some());
            Some(json!({"id": v.id, "name": v.name, "controllable": v.service.is_some(),
                "running": running || proc_running, "start": start, "disabled_by_us": disabled_by_us, "brands": v.brands}))
        })
        .collect();
    json!(list)
}

/// Stop and disable a vendor lighting service (remembering how it was set up), or restore it.
#[tauri::command]
pub fn set_vendor_disabled(st: tauri::State<AppState>, id: String, disabled: bool) -> Result<Value, String> {
    let v = VENDORS.iter().find(|v| v.id == id).ok_or("unknown")?;
    let svc = v.service.ok_or("cannot control this app")?;
    let cfg = st.engine.config_json();
    let mut restore = cfg["vendor_restore"].as_object().cloned().unwrap_or_default();
    if disabled {
        let (_, _, start) = service_info(svc);
        if !restore.contains_key(svc) {
            restore.insert(svc.into(), json!(if start == "disabled" { "auto".to_string() } else { start }));
        }
        hidden("sc", &["stop", svc]);
        hidden("sc", &["config", svc, "start=", "disabled"]);
        for h in v.helpers {
            hidden("taskkill", &["/F", "/IM", &format!("{h}.exe")]);
        }
    } else {
        let start = restore.remove(svc).and_then(|s| s.as_str().map(String::from)).unwrap_or_else(|| "auto".into());
        hidden("sc", &["config", svc, "start=", if start == "demand" { "demand" } else { "auto" }]);
        hidden("sc", &["start", svc]);
    }
    st.engine.update(&json!({"vendor_restore": restore}));
    Ok(vendor_status(st))
}

#[tauri::command]
pub fn set_device_excluded(st: tauri::State<AppState>, name: String, excluded: bool) -> Result<usize, String> {
    st.engine.set_device_excluded(&name, excluded)
}
