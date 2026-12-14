// Lumora — Tauri shell: tray, single instance, window on demand, autostart, engine bridge.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;
mod remote;

use engine::Engine;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const TASK: &str = "Lumora";
// Developer convenience for debug builds only: RGB_STUDIO_DEV_OPENRGB points at a local OpenRGB.exe.
// An elevated release build never runs files from user-writable locations.

pub struct AppState {
    pub engine: Arc<Engine>,
    autostart: Mutex<bool>,
    /// Last update check result.
    pub update: Mutex<Option<Value>>,
    pub remote: remote::Remote,
}

/// The app used to be called "RGB Studio": carry its settings, autostart and firewall rule over once.
fn migrate_from_rgb_studio(new_dir: &Path) {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let old = base.join("RGB Studio");
    if old.join("config.json").exists() && !new_dir.join("config.json").exists() {
        let _ = std::fs::copy(old.join("config.json"), new_dir.join("config.json"));
        if let Ok(rd) = std::fs::read_dir(old.join("backup")) {
            let _ = std::fs::create_dir_all(new_dir.join("backup"));
            for e in rd.flatten() {
                let _ = std::fs::copy(e.path(), new_dir.join("backup").join(e.file_name()));
            }
        }
    }
    if schtasks(&["/Query", "/TN", "RGB Studio"]) {
        schtasks(&["/Delete", "/F", "/TN", "RGB Studio"]);
    }
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("netsh")
        .args(["advfirewall", "firewall", "delete", "rule", "name=RGB Studio Remote"])
        .creation_flags(0x0800_0000)
        .output();
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let d = base.join("Lumora");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn logger(dir: &Path) -> impl Fn(&str) + Send + Sync + 'static {
    let path = dir.join("lumora.log");
    move |msg: &str| {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let _ = writeln!(f, "{t} {msg}");
        }
    }
}

fn find_openrgb(app: &AppHandle) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            c.push(d.join("openrgb").join("OpenRGB.exe"));
        }
    }
    if let Ok(r) = app.path().resource_dir() {
        c.push(r.join("openrgb").join("OpenRGB.exe"));
    }
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var("RGB_STUDIO_DEV_OPENRGB") {
        c.push(PathBuf::from(p));
    }
    c.into_iter().find(|p| p.exists())
}

// ------------------------------------------------------------------ autostart (Task Scheduler, elevated)
fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn autostart_enabled() -> bool {
    schtasks(&["/Query", "/TN", TASK])
}

/// The elevated logon task may only point at a copy under Program Files (not writable by normal users).
fn exe_in_program_files() -> bool {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["ProgramFiles", "ProgramW6432"].iter().filter_map(|v| std::env::var(v).ok()).any(|pf| exe.starts_with(&pf.to_lowercase()))
}

fn set_autostart(on: bool) -> bool {
    use std::os::windows::process::CommandExt;
    if on && !exe_in_program_files() {
        return autostart_enabled();
    }
    // Register-ScheduledTask quotes paths correctly and lets us lift the default 72h run limit.
    let script = if on {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default().replace('\'', "''");
        format!(
            r#"$u="$env:USERDOMAIN\$env:USERNAME";
$a=New-ScheduledTaskAction -Execute '{exe}' -Argument '--tray' -WorkingDirectory (Split-Path '{exe}');
$t=New-ScheduledTaskTrigger -AtLogOn -User $u; $t.Delay='PT15S';
$p=New-ScheduledTaskPrincipal -UserId $u -LogonType Interactive -RunLevel Highest;
$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero);
Register-ScheduledTask -TaskName '{TASK}' -Action $a -Trigger $t -Principal $p -Settings $s -Force | Out-Null"#
        )
    } else {
        format!("Unregister-ScheduledTask -TaskName '{TASK}' -Confirm:$false -ErrorAction SilentlyContinue")
    };
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x0800_0000)
        .output();
    autostart_enabled()
}

// ------------------------------------------------------------------ commands for the UI
fn with_autostart(mut v: Value, st: &AppState) -> Value {
    v["autostart"] = Value::Bool(*st.autostart.lock().unwrap());
    v["update"] = st.update.lock().unwrap().clone().unwrap_or(Value::Null);
    v["hooks"] = Value::Bool(features::hooks_installed());
    v["app_version"] = Value::String(env!("CARGO_PKG_VERSION").into());
    v
}

#[tauri::command]
fn state(st: tauri::State<AppState>) -> Value {
    with_autostart(st.engine.state_json(), &st)
}

/// Window theme from the config: Some(Dark/Light), or None = follow Windows.
fn ui_theme(app: &AppHandle) -> Option<tauri::Theme> {
    let st = app.try_state::<AppState>()?;
    match st.engine.config_json()["theme"].as_str() {
        Some("light") => Some(tauri::Theme::Light),
        Some("dark") => Some(tauri::Theme::Dark),
        _ => None,
    }
}

#[tauri::command]
fn update(app: AppHandle, st: tauri::State<AppState>, patch: Value) -> Value {
    let v = with_autostart(st.engine.update(&patch), &st);
    if patch.get("theme").is_some() {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.set_theme(ui_theme(&app));
        }
    }
    if patch.get("presets").is_some() || patch.get("lang").is_some() {
        features::refresh_tray(&app);
    }
    v
}

#[tauri::command]
fn show_segment(st: tauri::State<AppState>, seg: String) -> bool {
    st.engine.show_segment(&seg);
    true
}

#[tauri::command]
fn wizard_info(st: tauri::State<AppState>) -> Value {
    st.engine.wizard_info()
}

#[tauri::command]
fn test_pattern(st: tauri::State<AppState>, pattern: Value) -> bool {
    st.engine.test_pattern(&pattern);
    true
}

#[tauri::command]
fn set_autostart_cmd(st: tauri::State<AppState>, on: bool) -> Value {
    *st.autostart.lock().unwrap() = set_autostart(on);
    with_autostart(st.engine.state_json(), &st)
}

// ------------------------------------------------------------------ window
/// Windows "app mode" (AppsUseLightTheme = 1 means light).
fn system_light() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("0x1"))
        .unwrap_or(false)
}

fn open_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let theme = ui_theme(app);
    let light = match theme {
        Some(t) => t == tauri::Theme::Light,
        None => system_light(),
    };
    let bg = if light { tauri::window::Color(242, 243, 246, 255) } else { tauri::window::Color(14, 15, 18, 255) };
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Lumora")
        .theme(theme)
        .inner_size(1180.0, 800.0)
        .min_inner_size(720.0, 560.0)
        .background_color(bg)
        // the window shows our own pages only — never navigate to the web
        .on_navigation(|url| url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost"))
        .build();
}

fn main() {
    let dir = data_dir();
    migrate_from_rgb_studio(&dir);
    let cfg_path = dir.join("config.json");
    let log = logger(&dir);
    let start_hidden = std::env::args().any(|a| a == "--tray");
    // First run of an installed copy: start with Windows by default (never for dev builds in target\).
    let first_run = dir.join(".first_run_done");
    let installed = exe_in_program_files();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_window(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            state, update, show_segment, set_autostart_cmd, wizard_info, test_pattern,
            features::export_settings, features::import_settings, features::check_update, features::install_update,
            features::notify_test, features::hooks_installed, features::set_hooks,
            features::vendor_status, features::set_vendor_disabled, features::set_device_excluded,
            remote::remote_status, remote::set_remote, remote::reset_remote_key, remote::make_network_private
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let engine = Engine::new(cfg_path.clone(), find_openrgb(&handle), log);
            let mut auto = autostart_enabled();
            if installed && !first_run.exists() {
                auto = set_autostart(true);
                let _ = std::fs::write(&first_run, b"1");
            }
            app.manage(AppState { engine: engine.clone(), autostart: Mutex::new(auto), update: Mutex::new(None), remote: remote::Remote::default() });
            std::thread::spawn(move || engine.start());
            features::migrate_hooks();
            features::notify_server(handle.clone());
            remote::autostart(&handle);
            features::auto_check(handle.clone());

            let menu = features::tray_menu(&handle)?;
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Lumora")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "open" => open_window(app),
                    id if id.starts_with("preset:") => {
                        if let Ok(i) = id["preset:".len()..].parse::<usize>() {
                            features::apply_preset(app, i);
                        }
                    }
                    "quit" => {
                        remote::stop(app);
                        let st = app.state::<AppState>();
                        st.engine.shutdown();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        open_window(tray.app_handle());
                    }
                })
                .build(app)?;
            if !start_hidden {
                open_window(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Lumora");

    app.run(|_app, ev| {
        // closing the window keeps the app (and the lighting) running in the tray
        if let RunEvent::ExitRequested { api, code: None, .. } = ev {
            api.prevent_exit();
        }
    });
}
