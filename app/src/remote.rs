//! Phone remote: a tiny HTTP server on the home network, protected by a secret key from a QR code.
//!
//! Safety rules:
//! - off by default, starts only when the Windows network profile is Private (never on Public Wi-Fi);
//! - only private-range client addresses (home LAN) are served;
//! - every request needs the secret key (cookie after the first QR visit); "reset key" revokes all phones;
//! - repeated wrong keys from one address are blocked for a while;
//! - the API can change lighting only (whitelisted keys, validated values) — nothing else.

use crate::AppState;
use engine::Engine;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub const PORT: u16 = 47830;
const PAGE: &str = include_str!("../../ui/remote.html");
const FW_RULE: &str = "Lumora Remote";
const EFFECTS: &[&str] = &[
    "static", "breathing", "heartbeat", "strobe", "meteor", "scanner", "rainbow", "wave", "spin", "fill",
    "ambiance", "twinkle", "fire", "music", "curtain", "radar", "pulse", "dynamic", "screen",
    "lightning", "starfield", "relay", "comet2", "orbit",
];
const DIRECTIONS: &[&str] = &["forward", "reverse", "bounce", "up", "down"];

#[derive(Default)]
pub struct Remote {
    server: Mutex<Option<Arc<tiny_http::Server>>>,
    /// Brightness to come back to after "turn everything off".
    last_on: Mutex<Option<u64>>,
}

fn hidden(cmd: &str, args: &[&str]) -> String {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(cmd)
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn local_ip() -> Option<IpAddr> {
    local_ip_address::local_ip().ok()
}

/// Windows network category of the adapter that owns our LAN address: Private / Public / DomainAuthenticated.
fn network_category(ip: &IpAddr) -> String {
    let ps = format!("(Get-NetIPAddress -IPAddress '{ip}' -ErrorAction SilentlyContinue | Get-NetConnectionProfile).NetworkCategory");
    hidden("powershell", &["-NoProfile", "-NonInteractive", "-Command", &ps]).trim().to_string()
}

fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local(),
        IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80,
    }
}

fn new_token() -> String {
    let mut b = [0u8; 18];
    getrandom::getrandom(&mut b).expect("random");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn firewall(on: bool) {
    hidden("netsh", &["advfirewall", "firewall", "delete", "rule", &format!("name={FW_RULE}")]);
    if on {
        hidden("netsh", &["advfirewall", "firewall", "add", "rule", &format!("name={FW_RULE}"), "dir=in", "action=allow",
            "protocol=TCP", &format!("localport={PORT}"), "profile=private", "remoteip=localsubnet"]);
    }
}

// ------------------------------------------------------------------ status / control (Tauri commands)
fn status(engine: &Engine, running: bool) -> Value {
    let cfg = engine.config_json();
    let ip = local_ip();
    let cat = ip.as_ref().map(network_category).unwrap_or_default();
    let token = cfg["remote"]["token"].as_str().unwrap_or("").to_string();
    let url = ip.map(|ip| format!("http://{ip}:{PORT}/?k={token}")).unwrap_or_default();
    let qr = if running && !url.is_empty() {
        qrcode::QrCode::new(url.as_bytes())
            .map(|q| q.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).quiet_zone(true).build())
            .unwrap_or_default()
    } else {
        String::new()
    };
    json!({"enabled": cfg["remote"]["enabled"].as_bool().unwrap_or(false), "running": running,
           "ip": ip.map(|i| i.to_string()), "network": cat, "url": if running { url } else { String::new() }, "qr": qr})
}

#[tauri::command]
pub fn remote_status(app: AppHandle) -> Value {
    let st = app.state::<AppState>();
    let running = st.remote.server.lock().unwrap().is_some();
    status(&st.engine, running)
}

#[tauri::command]
pub fn set_remote(app: AppHandle, on: bool) -> Result<Value, String> {
    let st = app.state::<AppState>();
    let mut cfg = st.engine.config_json();
    if on && cfg["remote"]["token"].as_str().unwrap_or("").is_empty() {
        cfg["remote"]["token"] = json!(new_token());
    }
    st.engine.update(&json!({"remote": {"enabled": on, "token": cfg["remote"]["token"]}}));
    stop(&app);
    if on {
        start(&app)?;
    }
    Ok(remote_status(app))
}

/// New key: every phone has to scan the new QR code.
#[tauri::command]
pub fn reset_remote_key(app: AppHandle) -> Result<Value, String> {
    let st = app.state::<AppState>();
    let enabled = st.engine.config_json()["remote"]["enabled"].as_bool().unwrap_or(false);
    st.engine.update(&json!({"remote": {"enabled": enabled, "token": new_token()}}));
    Ok(remote_status(app))
}

/// Mark the home network as Private (Windows setting) so the remote is allowed to run.
#[tauri::command]
pub fn make_network_private(app: AppHandle) -> Value {
    if let Some(ip) = local_ip() {
        let ps = format!("Get-NetIPAddress -IPAddress '{ip}' | Get-NetConnectionProfile | Set-NetConnectionProfile -NetworkCategory Private");
        hidden("powershell", &["-NoProfile", "-NonInteractive", "-Command", &ps]);
    }
    remote_status(app)
}

/// Start if enabled in settings (called at app start).
pub fn autostart(app: &AppHandle) {
    let st = app.state::<AppState>();
    if st.engine.config_json()["remote"]["enabled"].as_bool().unwrap_or(false) {
        let _ = start(app);
    }
}

pub fn stop(app: &AppHandle) {
    let st = app.state::<AppState>();
    if let Some(s) = st.remote.server.lock().unwrap().take() {
        s.unblock();
    }
    firewall(false);
}

fn start(app: &AppHandle) -> Result<(), String> {
    let ip = local_ip().ok_or("немає мережі / no network")?;
    let cat = network_category(&ip);
    if cat != "Private" && cat != "DomainAuthenticated" {
        return Err("public-network".into());
    }
    firewall(true);
    let server = Arc::new(tiny_http::Server::http(("0.0.0.0", PORT)).map_err(|e| e.to_string())?);
    *app.state::<AppState>().remote.server.lock().unwrap() = Some(server.clone());
    let app = app.clone();
    std::thread::spawn(move || serve(app, server));
    Ok(())
}

// ------------------------------------------------------------------ HTTP
fn serve(app: AppHandle, server: Arc<tiny_http::Server>) {
    let mut fails: HashMap<IpAddr, (u32, Instant)> = HashMap::new();
    for mut req in server.incoming_requests() {
        let peer = req.remote_addr().map(SocketAddr::ip);
        let Some(peer) = peer.filter(is_private) else {
            let _ = req.respond(tiny_http::Response::empty(403));
            continue;
        };
        if let Some((n, since)) = fails.get(&peer) {
            if *n >= 10 && since.elapsed() < Duration::from_secs(600) {
                let _ = req.respond(tiny_http::Response::empty(429));
                continue;
            }
        }
        let st = app.state::<AppState>();
        let token = st.engine.config_json()["remote"]["token"].as_str().unwrap_or("").to_string();
        let url = req.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let q_key = query.split('&').find_map(|kv| kv.strip_prefix("k=")).unwrap_or("");
        let c_key = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Cookie"))
            .and_then(|h| h.value.as_str().split(';').find_map(|c| c.trim().strip_prefix("rgbk=").map(String::from)))
            .unwrap_or_default();
        let ok = !token.is_empty() && (ct_eq(q_key, &token) || ct_eq(&c_key, &token));
        if !ok && (!q_key.is_empty() || !c_key.is_empty()) {
            let e = fails.entry(peer).or_insert((0, Instant::now()));
            if e.1.elapsed() > Duration::from_secs(600) {
                *e = (0, Instant::now());
            }
            e.0 += 1;
        }
        let html = |code: u16, body: String| {
            tiny_http::Response::from_string(body)
                .with_status_code(code)
                .with_header("Content-Type: text/html; charset=utf-8".parse::<tiny_http::Header>().unwrap())
                .with_header("Cache-Control: no-store".parse::<tiny_http::Header>().unwrap())
                .with_header("X-Frame-Options: DENY".parse::<tiny_http::Header>().unwrap())
                .with_header("X-Content-Type-Options: nosniff".parse::<tiny_http::Header>().unwrap())
                .with_header("Referrer-Policy: no-referrer".parse::<tiny_http::Header>().unwrap())
                .with_header("Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'".parse::<tiny_http::Header>().unwrap())
        };
        let jsonr = |v: Value| {
            tiny_http::Response::from_string(v.to_string())
                .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
                .with_header("Cache-Control: no-store".parse::<tiny_http::Header>().unwrap())
        };
        match (req.method(), path) {
            (tiny_http::Method::Get, "/") => {
                if !ok {
                    let _ = req.respond(html(401, PAGE.replace("/*LOCKED*/false", "true")));
                } else if !q_key.is_empty() {
                    // Keep ?k= in the address bar: bookmarks and home-screen shortcuts then carry the key
                    // themselves (iOS home-screen apps don't share Safari's cookies, some browsers wipe cookies on exit).
                    // The cookie is a fallback; Lax so it is also sent when the page is opened from another app.
                    let r = html(200, PAGE.to_string())
                        .with_header(format!("Set-Cookie: rgbk={token}; Max-Age=31536000; Path=/; HttpOnly; SameSite=Lax").parse::<tiny_http::Header>().unwrap());
                    let _ = req.respond(r);
                } else {
                    let _ = req.respond(html(200, PAGE.to_string()));
                }
            }
            (tiny_http::Method::Get, "/api/state") if ok => {
                let _ = req.respond(jsonr(public_state(&st.engine)));
            }
            (tiny_http::Method::Post, "/api/set") if ok => {
                let mut body = String::new();
                let _ = req.as_reader().take(4096).read_to_string(&mut body);
                let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                apply(&st, &v);
                let _ = req.respond(jsonr(public_state(&st.engine)));
            }
            _ => {
                let _ = req.respond(tiny_http::Response::empty(if ok { 404 } else { 401 }));
            }
        }
    }
}

use std::io::Read;

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Only what the phone page needs.
fn public_state(engine: &Engine) -> Value {
    let c = engine.config_json();
    let presets: Vec<Value> = c["presets"].as_array().map(|a| a.iter().map(|p| p["name"].clone()).collect()).unwrap_or_default();
    let full = engine.state_json();
    json!({"effect": c["effect"], "color": c["color"], "brightness": c["brightness"], "speed": c["speed"],
           "palette": c["palette"], "direction": c["direction"], "spin_style": c["spin_style"], "lang": c["lang"],
           "presets": presets, "palettes": full["palettes"], "seg_off": c["seg_off"],
           "parts": full["segments"].as_array().map(|a| a.iter().map(|x| json!({"id": x["id"], "label": x["label"]})).collect::<Vec<_>>()).unwrap_or_default()})
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Whitelisted, validated changes only.
fn apply(st: &AppState, v: &Value) {
    let mut p = Map::new();
    if let Some(e) = v["effect"].as_str().filter(|e| EFFECTS.contains(e)) {
        p.insert("effect".into(), json!(e));
    }
    if let Some(c) = v["color"].as_str().filter(|c| is_hex(c)) {
        p.insert("color".into(), json!(c.to_lowercase()));
    }
    if let Some(b) = v["brightness"].as_u64() {
        p.insert("brightness".into(), json!(b.min(100)));
        if b > 0 {
            *st.remote.last_on.lock().unwrap() = Some(b.min(100));
        }
    }
    if let Some(s) = v["speed"].as_u64() {
        p.insert("speed".into(), json!(s.min(100)));
    }
    if let Some(d) = v["direction"].as_str().filter(|d| DIRECTIONS.contains(d)) {
        p.insert("direction".into(), json!(d));
    }
    if let Some(s) = v["spin_style"].as_str().filter(|s| *s == "palette" || *s == "comet") {
        p.insert("spin_style".into(), json!(s));
    }
    if let Some(name) = v["palette"].as_str() {
        let known = st.engine.state_json()["palettes"].get(name).is_some() || name == "custom";
        if known {
            p.insert("palette".into(), json!(name));
        }
    }
    if let Some(list) = v["seg_off"].as_array() {
        // only ids of existing parts; anything else is dropped
        let known: Vec<String> = st.engine.state_json()["segments"].as_array()
            .map(|a| a.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect()).unwrap_or_default();
        let off: Vec<&str> = list.iter().filter_map(|x| x.as_str()).filter(|id| known.iter().any(|k| k == id)).take(64).collect();
        p.insert("seg_off".into(), json!(off));
    }
    if let Some(on) = v["power"].as_bool() {
        let cur = st.engine.config_json()["brightness"].as_u64().unwrap_or(100);
        if on {
            let back = st.remote.last_on.lock().unwrap().unwrap_or(100);
            p.insert("brightness".into(), json!(if cur == 0 { back } else { cur }));
        } else {
            if cur > 0 {
                *st.remote.last_on.lock().unwrap() = Some(cur);
            }
            p.insert("brightness".into(), json!(0));
        }
    }
    if !p.is_empty() {
        st.engine.update(&Value::Object(p));
    }
    if let Some(i) = v["preset"].as_u64() {
        if let Some(s) = st.engine.config_json()["presets"].get(i as usize).and_then(|x| x.get("settings")).cloned() {
            st.engine.update(&s);
        }
    }
}
