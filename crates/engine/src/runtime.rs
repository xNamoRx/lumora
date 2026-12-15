//! The running engine: OpenRGB supervision, one worker thread per controller, state for the UI.

use crate::capture::{Audio, Screen};
use crate::config::{hex_to_rgb, Config, Group, Part};
use crate::effects::{self, Ctx, Led};
use crate::layout::{self, group_of, Kind};
use crate::palette::{self, Rgbf};
use orgb::{Client, ColorMode, Controller, Rgb};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const ADDR: &str = "127.0.0.1:6742";
const FPS: f32 = 30.0;
/// Crossfade time when the effect, colour or palette changes.
const FADE: f32 = 0.9;

#[derive(Clone)]
pub struct DevInfo {
    pub name: String,
    pub leds: usize,
    pub kind: Kind,
    pub device_type: i32,
    pub vendor: String,
}

struct Shared {
    cfg: RwLock<Arc<Config>>,
    parts: RwLock<Arc<(Vec<Part>, Vec<Group>)>>,
    version: AtomicU64,
    highlight: Mutex<Option<(String, Instant)>>,
    /// Setup-wizard test pattern: device name -> [(zone substring, start, end, colour)], until.
    test: Mutex<Option<(HashMap<String, Vec<(String, u32, u32, Rgb)>>, Instant)>>,
    /// Notification flash: (colour, started).
    notify: Mutex<Option<(Rgbf, Instant)>>,
    status: Mutex<HashMap<String, String>>,
    start: Instant,
    audio: Arc<Audio>,
    screen: Arc<Screen>,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

pub struct Engine {
    sh: Arc<Shared>,
    cfg_path: PathBuf,
    openrgb_exe: Option<PathBuf>,
    child: Mutex<Option<Child>>,
    devices: Mutex<Vec<DevInfo>>,
    workers: Mutex<Vec<(Arc<AtomicBool>, JoinHandle<()>)>>,
    state: Mutex<String>,
    parts_source: Mutex<&'static str>,
}

impl Engine {
    pub fn new(cfg_path: PathBuf, openrgb_exe: Option<PathBuf>, log: impl Fn(&str) + Send + Sync + 'static) -> Arc<Engine> {
        let cfg = Config::load(&cfg_path);
        Arc::new(Engine {
            sh: Arc::new(Shared {
                cfg: RwLock::new(Arc::new(cfg)),
                parts: RwLock::new(Arc::new((Vec::new(), Vec::new()))),
                version: AtomicU64::new(1),
                highlight: Mutex::new(None),
                test: Mutex::new(None),
                notify: Mutex::new(None),
                status: Mutex::new(HashMap::new()),
                start: Instant::now(),
                audio: Audio::new(),
                screen: Screen::new(),
                log: Box::new(log),
            }),
            cfg_path,
            openrgb_exe,
            child: Mutex::new(None),
            devices: Mutex::new(Vec::new()),
            workers: Mutex::new(Vec::new()),
            state: Mutex::new("idle".into()),
            parts_source: Mutex::new("auto"),
        })
    }

    fn log(&self, s: &str) {
        (self.sh.log)(s)
    }

    // ------------------------------------------------------------------ lifecycle
    pub fn start(self: &Arc<Self>) {
        *self.state.lock().unwrap() = "starting".into();
        match self.try_start() {
            Ok(()) => *self.state.lock().unwrap() = "running".into(),
            Err(e) => {
                self.log(&format!("start failed: {e}"));
                *self.state.lock().unwrap() = format!("error: {e}");
            }
        }
    }

    fn try_start(self: &Arc<Self>) -> Result<(), String> {
        self.ensure_server()?;
        let ctrls = self.discover()?;
        let n = ctrls.len().max(1);
        let mut ws = self.workers.lock().unwrap();
        for (i, c) in ctrls.iter().enumerate() {
            let stop = Arc::new(AtomicBool::new(false));
            let (sh, name, stop2) = (self.sh.clone(), c.name.clone(), stop.clone());
            let phase = i as f32 / n as f32;
            let h = std::thread::Builder::new()
                .name(format!("dev-{i}"))
                .spawn(move || worker(sh, name, phase, stop2))
                .map_err(|e| e.to_string())?;
            ws.push((stop, h));
        }
        self.log(&format!("running with {:?}", ctrls.iter().map(|c| &c.name).collect::<Vec<_>>()));
        Ok(())
    }

    fn ensure_server(&self) -> Result<(), String> {
        if TcpStream::connect_timeout(&ADDR.parse().unwrap(), Duration::from_millis(400)).is_ok() {
            return Ok(());
        }
        let exe = self.openrgb_exe.clone().ok_or("OpenRGB not found")?;
        let mut cmd = Command::new(&exe);
        cmd.args(["--server", "--noautoconnect"]).current_dir(exe.parent().unwrap_or(&exe));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = cmd.spawn().map_err(|e| format!("OpenRGB: {e}"))?;
        *self.child.lock().unwrap() = Some(child);
        for _ in 0..120 {
            if TcpStream::connect_timeout(&ADDR.parse().unwrap(), Duration::from_millis(300)).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Err("OpenRGB server did not start".into())
    }

    /// Wait for detection, apply zone sizes, resolve parts.
    fn discover(&self) -> Result<Vec<Controller>, String> {
        let mut c = Client::connect(ADDR, "Lumora-setup").map_err(|e| e.to_string())?;
        let mut last = 0;
        for _ in 0..40 {
            let n = c.controller_count().map_err(|e| e.to_string())?;
            if n > 0 && n == last {
                break;
            }
            last = n;
            std::thread::sleep(Duration::from_millis(800));
        }
        let cfg = self.sh.cfg.read().unwrap().clone();
        let ctrls = c.controllers().map_err(|e| e.to_string())?;
        for d in &ctrls {
            for z in &d.zones {
                if let Some(&want) = cfg.zone_sizes.get(&z.name) {
                    if z.leds_max > z.leds_min && z.leds_count != want {
                        let _ = c.resize_zone(d.index, z.index as u32, want);
                    }
                }
            }
        }
        c.sync().ok();
        let ctrls = c.controllers().map_err(|e| e.to_string())?;
        let (parts, groups, src) = layout::resolve_parts_src(&cfg, &ctrls);
        *self.parts_source.lock().unwrap() = src;
        *self.sh.parts.write().unwrap() = Arc::new((parts, groups));
        *self.devices.lock().unwrap() =
            ctrls.iter().map(|d| DevInfo { name: d.name.clone(), leds: d.led_count(), kind: layout::kind_of(d),
                device_type: d.device_type, vendor: d.vendor.clone() }).collect();
        Ok(ctrls)
    }

    pub fn stop_workers(&self) {
        let ws: Vec<_> = self.workers.lock().unwrap().drain(..).collect();
        for (s, _) in &ws {
            s.store(true, Ordering::SeqCst);
        }
        for (_, h) in ws {
            let _ = h.join();
        }
    }

    pub fn restart(self: &Arc<Self>) {
        self.stop_workers();
        self.start();
    }

    /// Leave every LED in its static colour so lighting survives without us, then stop OpenRGB.
    pub fn shutdown(&self) {
        let cfg = self.sh.cfg.read().unwrap().clone();
        let parts = self.sh.parts.read().unwrap().clone();
        self.stop_workers();
        if let Ok(mut c) = Client::connect(ADDR, "Lumora-exit") {
            if let Ok(ctrls) = c.controllers() {
                let k = cfg.brightness as f32 / 100.0;
                for d in &ctrls {
                    let leds = layout::led_map(d, &parts.0, &cfg);
                    let cols: Vec<Rgb> = leds
                        .iter()
                        .map(|l| match parts.0.get(l.part) {
                            Some(p) if cfg.seg_off.contains(&p.id) => Rgb::BLACK,
                            p => {
                                let g = p.map(group_of);
                                let c = hex_to_rgb(&cfg.effective(g).color);
                                let c = effects::gamma([c[0] * k, c[1] * k, c[2] * k], gamma_for(&cfg, p));
                                Rgb::new(c[0] as u8, c[1] as u8, c[2] as u8)
                            }
                        })
                        .collect();
                    apply_static(&mut c, d, &cols);
                }
                let _ = c.sync();
            }
        }
        if let Some(mut ch) = self.child.lock().unwrap().take() {
            let _ = ch.kill();
        }
    }

    // ------------------------------------------------------------------ UI API
    pub fn update(self: &Arc<Self>, patch: &Value) -> Value {
        let resize = {
            let mut cur = (**self.sh.cfg.read().unwrap()).clone();
            let r = cur.apply_patch(patch);
            if let Err(e) = cur.save(&self.cfg_path) {
                self.log(&format!("save: {e}"));
            }
            *self.sh.cfg.write().unwrap() = Arc::new(cur);
            self.sh.version.fetch_add(1, Ordering::SeqCst);
            r || patch.get("parts").is_some()
        };
        if resize {
            let me = self.clone();
            std::thread::spawn(move || me.restart());
        }
        self.state_json()
    }

    // ------------------------------------------------------------------ setup wizard
    /// Controllers and zones as the wizard needs them (fresh from OpenRGB).
    pub fn wizard_info(&self) -> Value {
        let mut out = Vec::new();
        if let Ok(mut c) = Client::connect(ADDR, "Lumora-wizard") {
            if let Ok(ctrls) = c.controllers() {
                for d in ctrls {
                    out.push(json!({
                        "name": d.name, "kind": layout::kind_str(layout::kind_of(&d)), "leds": d.led_count(),
                        "zones": d.zones.iter().map(|z| json!({"name": z.name, "index": z.index, "leds": z.leds_count,
                            "min": z.leds_min, "max": z.leds_max, "resizable": z.leds_max > z.leds_min})).collect::<Vec<_>>()
                    }));
                }
            }
        }
        json!({"devices": out, "source": *self.parts_source.lock().unwrap()})
    }

    /// Light arbitrary ranges (everything else off) for ~90 s; null / {} clears it.
    pub fn test_pattern(&self, v: &Value) {
        let mut map: HashMap<String, Vec<(String, u32, u32, Rgb)>> = HashMap::new();
        if let Some(o) = v.as_object() {
            for (dev, ranges) in o {
                for r in ranges.as_array().into_iter().flatten() {
                    let c = hex_to_rgb(r["color"].as_str().unwrap_or("#ffffff"));
                    map.entry(dev.clone()).or_default().push((
                        r["zone"].as_str().unwrap_or("").to_string(),
                        r["start"].as_u64().unwrap_or(0) as u32,
                        r["end"].as_u64().unwrap_or(u32::MAX as u64) as u32,
                        Rgb::new(c[0] as u8, c[1] as u8, c[2] as u8),
                    ));
                }
            }
        }
        *self.sh.test.lock().unwrap() =
            if map.is_empty() { None } else { Some((map, Instant::now() + Duration::from_secs(90))) };
        self.sh.version.fetch_add(1, Ordering::SeqCst);
    }

    /// Flash the whole case: kind = "done" | "attention" | "#rrggbb".
    pub fn notify(&self, kind: &str) -> bool {
        let cfg = self.sh.cfg.read().unwrap().clone();
        if !cfg.notify.enabled {
            return false;
        }
        let hex = match kind {
            "done" => cfg.notify.done.clone(),
            "attention" => cfg.notify.attention.clone(),
            h if h.starts_with('#') => h.to_string(),
            _ => cfg.notify.done.clone(),
        };
        *self.sh.notify.lock().unwrap() = Some((hex_to_rgb(&hex), Instant::now()));
        true
    }

    /// Full settings as JSON (for export).
    pub fn config_json(&self) -> Value {
        serde_json::to_value(&**self.sh.cfg.read().unwrap()).unwrap()
    }

    /// Replace all settings (import), then restart so parts/zones apply.
    pub fn replace_config(self: &Arc<Self>, v: &Value) -> Result<(), String> {
        let mut cfg: Config = serde_json::from_value(v.clone()).map_err(|e| format!("невірний файл налаштувань: {e}"))?;
        cfg.sanitize();
        cfg.save(&self.cfg_path).map_err(|e| e.to_string())?;
        *self.sh.cfg.write().unwrap() = Arc::new(cfg);
        self.sh.version.fetch_add(1, Ordering::SeqCst);
        let me = self.clone();
        std::thread::spawn(move || me.restart());
        Ok(())
    }

    // ------------------------------------------------------------------ device exclusion
    /// Exclude / include an OpenRGB device: toggles its detectors in OpenRGB.json and restarts OpenRGB,
    /// so excluded hardware is never opened (vendor software keeps full control of it).
    pub fn set_device_excluded(self: &Arc<Self>, name: &str, excluded: bool) -> Result<usize, String> {
        let path = PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA")?).join("OpenRGB").join("OpenRGB.json");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("OpenRGB.json: {e}"))?;
        let mut j: Value = serde_json::from_str(&text).map_err(|e| format!("OpenRGB.json: {e}"))?;
        let dets = j["Detectors"]["detectors"].as_object_mut().ok_or("OpenRGB.json: no detectors")?;
        let lname = name.to_lowercase();
        // exact name, then variants such as "<name> Wired", then the longest detector the name contains
        let mut keys: Vec<String> = dets.keys().filter(|k| {
            let lk = k.to_lowercase();
            lk == lname || lk.starts_with(&format!("{lname} "))
        }).cloned().collect();
        if keys.is_empty() {
            if let Some(k) = dets.keys().filter(|k| lname.contains(&k.to_lowercase())).max_by_key(|k| k.len()).cloned() {
                keys.push(k);
            }
        }
        for k in &keys {
            dets.insert(k.clone(), Value::Bool(!excluded));
        }
        std::fs::write(&path, serde_json::to_vec_pretty(&j).unwrap()).map_err(|e| e.to_string())?;
        // remember the choice so the UI can offer to include it again
        let cur = self.sh.cfg.read().unwrap().clone();
        let mut list = cur.excluded_devices.clone();
        let mut watch = cur.watch_devices.clone();
        list.retain(|n| n != name);
        watch.retain(|n| n != name);
        if excluded {
            list.push(name.to_string());
        } else {
            watch.push(name.to_string()); // stays visible even if OpenRGB cannot open it
        }
        self.update(&json!({"excluded_devices": list, "watch_devices": watch}));
        let me = self.clone();
        std::thread::spawn(move || me.restart_openrgb());
        Ok(keys.len())
    }

    /// Stop OpenRGB (ours or a stray one) and start everything again with fresh detection.
    pub fn restart_openrgb(self: &Arc<Self>) {
        self.stop_workers();
        if let Some(mut ch) = self.child.lock().unwrap().take() {
            let _ = ch.kill();
            let _ = ch.wait();
        } else {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill").args(["/F", "/IM", "OpenRGB.exe"]).creation_flags(0x0800_0000).output();
            }
        }
        std::thread::sleep(Duration::from_millis(800));
        self.start();
    }

    pub fn show_segment(&self, id: &str) {
        *self.sh.highlight.lock().unwrap() = Some((id.to_string(), Instant::now() + Duration::from_millis(2500)));
    }

    pub fn state_json(&self) -> Value {
        let cfg = self.sh.cfg.read().unwrap().clone();
        let parts = self.sh.parts.read().unwrap().clone();
        let devs = self.devices.lock().unwrap().clone();
        let status = self.sh.status.lock().unwrap().clone();
        let mut st = serde_json::to_value(&*cfg).unwrap();
        let o = st.as_object_mut().unwrap();
        o.insert("engine".into(), json!(*self.state.lock().unwrap()));
        o.insert("parts_source".into(), json!(*self.parts_source.lock().unwrap()));
        o.insert("palettes".into(), palette::palettes_json());
        o.insert("groups".into(), json!(parts.1.iter().map(|g| json!({"id": g.id, "label": g.label})).collect::<Vec<_>>()));
        let segs: Vec<Value> = parts
            .0
            .iter()
            .map(|p| {
                let dev = devs.iter().find(|d| d.name.contains(&p.device));
                let (n, where_) = match (&p.zone, dev) {
                    (Some(z), _) if z.starts_with("Header") || z.contains("Addressable") => {
                        let zone_full = if z.starts_with("Header") { format!("Addressable RGB {z}") } else { z.clone() };
                        let end = p.end.unwrap_or(*cfg.zone_sizes.get(&zone_full).unwrap_or(&0));
                        (end.saturating_sub(p.start) as usize, format!("роз'єм ARGB {}, світлодіоди {}–{}", z.chars().last().unwrap_or('?'), p.start + 1, end))
                    }
                    (Some(z), _) if z == "Aura Mainboard" => (2, "12V роз'єм материнки".to_string()),
                    (_, Some(d)) => (d.leds, d.name.clone()),
                    _ => (0, String::new()),
                };
                json!({"id": p.id, "label": p.label, "leds": n, "where": where_,
                       "kind": dev.map(|d| layout::kind_str(d.kind)).unwrap_or("default"),
                       "status": dev.and_then(|d| status.get(&d.name)).cloned().unwrap_or("-".into())})
            })
            .collect();
        o.insert("segments".into(), json!(segs));
        o.insert(
            "device_list".into(),
            json!(devs.iter().map(|d| json!({"name": d.name, "leds": d.leds, "kind": layout::kind_str(d.kind),
                "type": d.device_type, "vendor": d.vendor,
                "status": status.get(&d.name).cloned().unwrap_or("-".into())})).collect::<Vec<_>>()),
        );
        st
    }
}

fn gamma_for(cfg: &Config, p: Option<&Part>) -> f32 {
    p.and_then(|p| cfg.gamma.get(&p.id)).copied().unwrap_or(1.0)
}

/// Static colours: hardware Static (keeps without us) when the whole device has one colour
/// and supports it, otherwise Direct per LED.
fn apply_static(c: &mut Client, d: &Controller, cols: &[Rgb]) {
    let uniform = cols.windows(2).all(|w| w[0] == w[1]);
    let kind = layout::kind_of(d);
    if uniform && kind != Kind::Other {
        if let Some(m) = d.mode("Static") {
            let mut m = m.clone();
            let col = cols.first().copied().unwrap_or(Rgb::BLACK);
            if m.color_mode == ColorMode::ModeSpecific {
                m.colors = vec![col];
                let _ = c.update_mode(d.index, &m);
            } else {
                let _ = c.update_mode(d.index, &m);
                let _ = c.update_leds(d.index, cols);
            }
            return;
        }
    }
    if let Some(m) = d.mode("Direct") {
        let _ = c.update_mode(d.index, m);
    }
    let _ = c.update_leds(d.index, cols);
}

// ---------------------------------------------------------------------- per-device worker
fn worker(sh: Arc<Shared>, name: String, phase: f32, stop: Arc<AtomicBool>) {
    let set_status = |s: &str| {
        sh.status.lock().unwrap().insert(name.clone(), s.to_string());
    };
    let mut frame = 0usize;
    while !stop.load(Ordering::SeqCst) {
        let r = run_device(&sh, &name, phase, &stop, &mut frame, &set_status);
        if let Err(e) = r {
            set_status(&format!("error: {e}"));
            (sh.log)(&format!("[{name}] {e}"));
            std::thread::sleep(Duration::from_secs(3));
        }
    }
}

fn run_device(
    sh: &Arc<Shared>, name: &str, phase: f32, stop: &AtomicBool, frame: &mut usize, set_status: &dyn Fn(&str),
) -> Result<(), String> {
    let mut c = Client::connect(ADDR, &format!("Lumora-{name}")).map_err(|e| e.to_string())?;
    let ctrls = c.controllers().map_err(|e| e.to_string())?;
    let dev = ctrls.into_iter().find(|d| d.name == name).ok_or("device not found")?;
    let kind = layout::kind_of(&dev);
    let n = dev.led_count();
    let direct = dev.mode("Direct").cloned();
    let zone_of: Vec<(String, u32)> = dev.zones.iter().flat_map(|z| (0..z.leds_count).map(move |i| (z.name.clone(), i))).collect();
    let hw_static = dev.mode("Static").cloned();
    set_status("ok");

    let mut applied: Option<(u64, &'static str)> = None;
    let mut map_key = String::new();
    let mut leds: Vec<Led> = Vec::new();
    let mut hue: Rgbf = [0.0, 80.0, 255.0];
    let mut cols: Vec<Rgbf> = vec![[0.0; 3]; n];
    let mut out: Vec<Rgb> = vec![Rgb::BLACK; n];
    // crossfade between effects: what is on the LEDs now (before gamma) and the snapshot we fade from
    let mut last: Vec<Rgbf> = vec![[0.0; 3]; n];
    let mut shown = false;
    let mut sig_prev = String::new();
    let mut fade: Option<(Instant, Vec<Rgbf>)> = None;

    while !stop.load(Ordering::SeqCst) {
        let t0 = Instant::now();
        let cfg = sh.cfg.read().unwrap().clone();
        let parts = sh.parts.read().unwrap().clone();
        let ver = sh.version.load(Ordering::SeqCst);
        let key = format!("{:?}{}", cfg.layout, parts.0.len());
        if key != map_key {
            leds = layout::led_map(&dev, &parts.0, &cfg);
            leds.resize(n, Led { part: usize::MAX, y: 0.5, ring: None, px: 0.5, py: 0.5 });
            map_key = key;
        }
        let part = |l: &Led| parts.0.get(l.part);
        let off: Vec<bool> = leds.iter().map(|l| part(l).map_or(false, |p| cfg.seg_off.contains(&p.id))).collect();
        let enabled = *cfg.devices.get(name).unwrap_or(&true) && !(n > 0 && off.iter().all(|&o| o));

        // ---- setup wizard test pattern
        let test = sh.test.lock().unwrap().clone();
        if let Some((map, until)) = test {
            if Instant::now() < until {
                let ranges = map.get(name).cloned().unwrap_or_default();
                let v: Vec<Rgb> = (0..n)
                    .map(|i| {
                        let (zn, zi) = zone_of.get(i).cloned().unwrap_or_default();
                        ranges.iter().find(|(z, a, b, _)| zn.contains(z.as_str()) && zi >= *a && zi < *b).map_or(Rgb::BLACK, |r| r.3)
                    })
                    .collect();
                if kind == Kind::Dram {
                    if let Some(m) = &hw_static {
                        let mut m = m.clone();
                        m.colors = vec![v.iter().copied().find(|c| *c != Rgb::BLACK).unwrap_or(Rgb::BLACK)];
                        c.update_mode(dev.index, &m).map_err(|e| e.to_string())?;
                    }
                } else {
                    if applied.map(|a| a.1) != Some("test") {
                        if let Some(m) = &direct {
                            c.update_mode(dev.index, m).map_err(|e| e.to_string())?;
                        }
                    }
                    c.update_leds(dev.index, &v).map_err(|e| e.to_string())?;
                }
                c.sync().map_err(|e| e.to_string())?;
                applied = Some((ver, "test"));
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
        }
        if applied.map(|a| a.1) == Some("test") {
            applied = None;
        }

        // ---- notification flash: three soft pulses over ~2.4 s on top of everything
        let nt = *sh.notify.lock().unwrap();
        if let Some((col, t0n)) = nt {
            let el = t0n.elapsed().as_secs_f32();
            if el < 2.4 {
                let v = (std::f32::consts::PI * (el / 0.8)).sin().abs().powf(1.5);
                let c0 = Rgb::new((col[0] * v) as u8, (col[1] * v) as u8, (col[2] * v) as u8);
                if kind == Kind::Dram {
                    if let Some(m) = &hw_static {
                        let mut m = m.clone();
                        m.colors = vec![c0];
                        c.update_mode(dev.index, &m).map_err(|e| e.to_string())?;
                    }
                } else {
                    if applied.map(|a| a.1) != Some("notify") {
                        if let Some(m) = &direct {
                            c.update_mode(dev.index, m).map_err(|e| e.to_string())?;
                        }
                    }
                    c.update_leds(dev.index, &vec![c0; n]).map_err(|e| e.to_string())?;
                }
                c.sync().map_err(|e| e.to_string())?;
                applied = Some((ver, "notify"));
                pace(t0, 1.0 / 30.0);
                continue;
            }
        }
        if applied.map(|a| a.1) == Some("notify") {
            applied = None;
        }

        // ---- highlight ("Показати")
        let hl = sh.highlight.lock().unwrap().clone();
        if let Some((seg, until)) = hl.filter(|(_, u)| Instant::now() < *u) {
            let _ = until;
            if let Some(m) = &direct {
                if applied.map(|a| a.1) != Some("hl") {
                    c.update_mode(dev.index, m).map_err(|e| e.to_string())?;
                }
            }
            let white = Rgb::new(255, 255, 255);
            let v: Vec<Rgb> = leds.iter().map(|l| if part(l).map_or(false, |p| p.id == seg) { white } else { Rgb::BLACK }).collect();
            if kind == Kind::Dram {
                if let Some(m) = &hw_static {
                    let mut m = m.clone();
                    m.colors = vec![if v.iter().any(|x| *x == white) { white } else { Rgb::BLACK }];
                    c.update_mode(dev.index, &m).map_err(|e| e.to_string())?;
                }
            } else {
                c.update_leds(dev.index, &v).map_err(|e| e.to_string())?;
            }
            c.sync().map_err(|e| e.to_string())?;
            applied = Some((ver, "hl"));
            std::thread::sleep(Duration::from_millis(150));
            continue;
        }
        if applied.map(|a| a.1) == Some("hl") {
            applied = None;
        }

        if !enabled {
            if applied != Some((ver, "off")) {
                apply_static(&mut c, &dev, &vec![Rgb::BLACK; n]);
                c.sync().map_err(|e| e.to_string())?;
                applied = Some((ver, "off"));
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }

        let k = cfg.brightness as f32 / 100.0;
        // group LEDs by effect group
        let mut groups: Vec<(Option<String>, Vec<usize>)> = Vec::new();
        for (i, l) in leds.iter().enumerate() {
            let g = part(l).map(|p| group_of(p).to_string());
            match groups.iter_mut().find(|(k2, _)| *k2 == g) {
                Some((_, v)) => v.push(i),
                None => groups.push((g, vec![i])),
            }
        }
        let effs: Vec<_> = groups.iter().map(|(g, _)| cfg.effective(g.as_deref())).collect();
        let t = sh.start.elapsed().as_secs_f32();

        // ---- crossfade: when the effect / colour / palette changes, blend from the last frame over FADE s
        let sig = effs
            .iter()
            .map(|e| format!("{}|{}|{}|{:?}|{}|{}", e.effect, e.color, e.palette, e.custom_palette, e.spin_style, e.direction))
            .collect::<Vec<_>>()
            .join(";");
        if sig != sig_prev {
            if shown {
                fade = Some((Instant::now(), last.clone()));
            }
            sig_prev = sig;
        }
        let mix = fade.as_ref().and_then(|(f0, _)| {
            let u = f0.elapsed().as_secs_f32() / FADE;
            (u < 1.0).then(|| u * u * (3.0 - 2.0 * u))
        });
        if mix.is_none() {
            fade = None;
        }
        let blend = |from: Rgbf, to: Rgbf, m: f32| [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * m);

        // ---- RAM: one colour through hardware Static, paced by the server (SMBus is slow)
        if kind == Kind::Dram {
            let e = &effs[0];
            let rgb = hex_to_rgb(&e.color);
            if e.effect == "static" && mix.is_none() {
                if applied != Some((ver, "static")) {
                    let c0 = [rgb[0] * k, rgb[1] * k, rgb[2] * k];
                    last.iter_mut().for_each(|l| *l = c0);
                    shown = true;
                    apply_static(&mut c, &dev, &vec![Rgb::new(c0[0] as u8, c0[1] as u8, c0[2] as u8); n]);
                    c.sync().map_err(|e| e.to_string())?;
                    applied = Some((ver, "static"));
                }
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            let Some(m) = &hw_static else { std::thread::sleep(Duration::from_millis(500)); continue };
            let lead = *cfg.dram_lead.get(&e.effect).unwrap_or(&cfg.dram_lead_ms) as f32 / 1000.0;
            let lut = palette::lut(&e.palette, &e.custom_palette);
            let ymean = leds.iter().map(|l| l.y).sum::<f32>() / leds.len().max(1) as f32;
            let one = [Led { part: leds.first().map_or(usize::MAX, |l| l.part), y: ymean, ring: None, px: 0.45, py: ymean }];
            let mut o1 = [[0f32; 3]];
            let ctx = ctx_for(sh, e, rgb, k, &lut, t + lead, phase);
            effects::render(&ctx, &one, &[0], &mut o1);
            let mut col = o1[0];
            // keep a 10% floor in the last hue: no dithering possible on RAM
            let mx = col[0].max(col[1]).max(col[2]);
            if mx > 12.0 {
                hue = [col[0] * 255.0 / mx, col[1] * 255.0 / mx, col[2] * 255.0 / mx];
            }
            col = [0, 1, 2].map(|i| 0.90 * col[i] + 0.10 * hue[i] * k);
            if let (Some(m), Some((_, from))) = (mix, &fade) {
                col = blend(from.first().copied().unwrap_or([0.0; 3]), col, m);
            }
            last.iter_mut().for_each(|l| *l = col);
            shown = true;
            let mut m = m.clone();
            m.colors = vec![Rgb::new(col[0] as u8, col[1] as u8, col[2] as u8)];
            c.update_mode(dev.index, &m).map_err(|e| e.to_string())?;
            c.sync().map_err(|e| e.to_string())?; // back-pressure: wait for the SMBus write
            applied = Some((ver, "dram"));
            pace(t0, 1.0 / 25.0);
            continue;
        }

        // ---- all parts static: write once
        if effs.iter().all(|e| e.effect == "static") && mix.is_none() {
            if applied != Some((ver, "static")) {
                let mut v = vec![Rgb::BLACK; n];
                last.iter_mut().for_each(|l| *l = [0.0; 3]);
                shown = true;
                for ((_, idx), e) in groups.iter().zip(&effs) {
                    let rgb = hex_to_rgb(&e.color);
                    for &i in idx {
                        if !off[i] {
                            last[i] = [rgb[0] * k, rgb[1] * k, rgb[2] * k];
                            let c0 = effects::gamma([rgb[0] * k, rgb[1] * k, rgb[2] * k], gamma_for(&cfg, part(&leds[i])));
                            v[i] = Rgb::new(c0[0].round() as u8, c0[1].round() as u8, c0[2].round() as u8);
                        }
                    }
                }
                apply_static(&mut c, &dev, &v);
                c.sync().map_err(|e| e.to_string())?;
                applied = Some((ver, "static"));
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }

        // ---- animated: render per group, Direct mode
        if applied.map(|a| a.1) != Some("direct") {
            if let Some(m) = &direct {
                c.update_mode(dev.index, m).map_err(|e| e.to_string())?;
            }
            applied = Some((ver, "direct"));
        }
        for ((_, idx), e) in groups.iter().zip(&effs) {
            let rgb = hex_to_rgb(&e.color);
            let lut = palette::lut(&e.palette, &e.custom_palette);
            let ctx = ctx_for(sh, e, rgb, k, &lut, t, phase);
            effects::render(&ctx, &leds, idx, &mut cols);
        }
        *frame += 1;
        for i in 0..n {
            let mut lin = if off[i] { [0.0; 3] } else { cols[i] };
            if let (Some(m), Some((_, from))) = (mix, &fade) {
                lin = blend(from.get(i).copied().unwrap_or([0.0; 3]), lin, m);
            }
            last[i] = lin;
            let c0 = effects::gamma(lin, gamma_for(&cfg, part(&leds[i])));
            out[i] = effects::quantize(c0, *frame, i);
        }
        shown = true;
        c.update_leds(dev.index, &out).map_err(|e| e.to_string())?;
        c.sync().map_err(|e| e.to_string())?; // never let frames queue up in OpenRGB
        pace(t0, 1.0 / FPS);
    }
    Ok(())
}

fn ctx_for<'a>(sh: &Arc<Shared>, e: &'a crate::config::Effective, rgb: Rgbf, k: f32, lut: &'a palette::Lut, t: f32, phase: f32) -> Ctx<'a> {
    let audio = if effects::needs_audio(&e.effect) { sh.audio.level() } else { 0.0 };
    let screen = if effects::needs_screen(&e.effect) { sh.screen.grid() } else { None };
    let nparts = sh.parts.read().unwrap().0.len();
    Ctx { t, e, rgb, k, lut, audio, screen, phase, nparts }
}

fn pace(t0: Instant, budget: f32) {
    let el = t0.elapsed().as_secs_f32();
    if el < budget {
        std::thread::sleep(Duration::from_secs_f32(budget - el));
    }
}
