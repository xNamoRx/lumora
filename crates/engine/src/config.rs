//! User settings. The JSON layout matches the Python prototype so existing settings carry over.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

fn d_effect() -> String { "static".into() }
fn d_color() -> String { "#0050ff".into() }
fn d_100() -> u32 { 100 }
fn d_50() -> u32 { 50 }
fn d_palette() -> String { "spectrum".into() }
fn d_custom() -> Vec<String> { vec!["#ff2bd6".into(), "#00d5ff".into(), "#ffd400".into()] }
fn d_spin() -> String { "palette".into() }
fn d_dir() -> String { "forward".into() }
fn d_lead() -> u32 { 250 }

/// Effect settings that a part group may override.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Override {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_palette: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spin_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<u32>,
}

/// A physical part of the build: a slice of one zone (or a whole device).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub id: String,
    pub label: String,
    /// Substring of the OpenRGB controller name.
    pub device: String,
    /// Substring of the zone name; None = whole device.
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub start: u32,
    /// Exclusive end inside the zone; None = to the end of the zone.
    #[serde(default)]
    pub end: Option<u32>,
    /// Vertical extent (LED order runs bottom→top across this span).
    #[serde(default)]
    pub span: f32,
    /// Rough left/right position in the case (0 = rear, 1 = front). None = spread along x.
    #[serde(default)]
    pub x: Option<f32>,
    /// LEDs form a ring (fan).
    #[serde(default)]
    pub ring: bool,
    /// Parts with the same strip id chase as one continuous line.
    #[serde(default)]
    pub strip: Option<String>,
    /// Group id for per-part effects.
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RingAdj {
    /// Where the first LED sits, in degrees (0–359).
    #[serde(default)]
    pub offset: f32,
    /// LEDs run the other way round.
    #[serde(default)]
    pub reverse: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "d_effect")]
    pub effect: String,
    #[serde(default = "d_color")]
    pub color: String,
    #[serde(default = "d_100")]
    pub brightness: u32,
    #[serde(default = "d_50")]
    pub speed: u32,
    #[serde(default = "d_palette")]
    pub palette: String,
    #[serde(default = "d_custom")]
    pub custom_palette: Vec<String>,
    #[serde(default = "d_spin")]
    pub spin_style: String,
    #[serde(default = "d_dir")]
    pub direction: String,
    #[serde(default)]
    pub overrides: BTreeMap<String, Override>,
    #[serde(default)]
    pub seg_off: Vec<String>,
    #[serde(default)]
    pub devices: BTreeMap<String, bool>,
    #[serde(default)]
    pub zone_sizes: BTreeMap<String, u32>,
    #[serde(default)]
    pub layout: BTreeMap<String, u32>,
    /// Per-fan ring tuning (part id → rotation / direction) for fans mounted at a different angle.
    #[serde(default)]
    pub rings: BTreeMap<String, RingAdj>,
    #[serde(default)]
    pub gamma: BTreeMap<String, f32>,
    #[serde(default = "d_lead")]
    pub dram_lead_ms: u32,
    #[serde(default)]
    pub dram_lead: BTreeMap<String, u32>,
    /// Physical parts; empty = generate from detected hardware.
    #[serde(default)]
    pub parts: Vec<Part>,
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Saved presets: [{name, settings}] (settings = a patch applied on top of the config).
    #[serde(default)]
    pub presets: Vec<serde_json::Value>,
    /// Notification flashes (Craft Agent hooks etc.).
    #[serde(default)]
    pub notify: Notify,
    /// UI language ("uk" / "en"); None = follow the system.
    #[serde(default)]
    pub lang: Option<String>,
    /// UI theme ("dark" / "light"); None = follow Windows.
    #[serde(default)]
    pub theme: Option<String>,
    /// OpenRGB devices the user excluded (left to their vendor software).
    #[serde(default)]
    pub excluded_devices: Vec<String>,
    /// Devices the user switched back on (kept visible even if OpenRGB cannot open them).
    #[serde(default)]
    pub watch_devices: Vec<String>,
    /// Phone remote control over the home network.
    #[serde(default)]
    pub remote: Remote,
    /// Vendor lighting services we disabled: service name -> previous start type (to restore).
    #[serde(default)]
    pub vendor_restore: BTreeMap<String, String>,
}

fn d_true() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Remote {
    #[serde(default)]
    pub enabled: bool,
    /// Secret key from the QR code (empty = generate on first enable).
    #[serde(default)]
    pub token: String,
}
fn d_done() -> String { "#00e05a".into() }
fn d_attn() -> String { "#ffb000".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notify {
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(default = "d_done")]
    pub done: String,
    #[serde(default = "d_attn")]
    pub attention: String,
}

impl Default for Notify {
    fn default() -> Self {
        Notify { enabled: true, done: d_done(), attention: d_attn() }
    }
}

impl Default for Config {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

impl Config {
    pub fn load(path: &Path) -> Config {
        let mut c: Config = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        c.sanitize();
        c
    }

    /// Settings may come from an imported file: keep only well-formed values.
    pub fn sanitize(&mut self) {
        if !matches!(self.theme.as_deref(), None | Some("dark") | Some("light")) {
            self.theme = None;
        }
        fn hex(s: &mut String, d: &str) {
            let ok = s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
            if ok { *s = s.to_lowercase() } else { *s = d.to_string() }
        }
        fn hexes(v: &mut Vec<String>) {
            v.retain(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()));
            v.truncate(8);
            if v.is_empty() { *v = d_custom() }
        }
        fn ident(s: &str) -> String {
            s.chars().filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-').take(64).collect()
        }
        let known_pal = |p: &str| p == "custom" || crate::palette::PALETTES.iter().any(|(n, _)| *n == p);
        hex(&mut self.color, "#0050ff");
        hexes(&mut self.custom_palette);
        if !known_pal(&self.palette) { self.palette = "spectrum".into() }
        hex(&mut self.notify.done, "#00e05a");
        hex(&mut self.notify.attention, "#ffb000");
        self.brightness = self.brightness.min(100);
        self.speed = self.speed.min(100);
        for o in self.overrides.values_mut() {
            if let Some(c) = o.color.as_mut() { hex(c, "#0050ff") }
            if let Some(cp) = o.custom_palette.as_mut() { hexes(cp) }
            if o.palette.as_deref().map_or(false, |p| !known_pal(p)) { o.palette = Some("spectrum".into()) }
            if let Some(s) = o.speed.as_mut() { *s = (*s).min(100) }
        }
        for p in &mut self.parts {
            p.id = ident(&p.id);
            p.group = p.group.as_deref().map(ident);
            p.strip = p.strip.as_deref().map(ident);
        }
        for g in &mut self.groups {
            g.id = ident(&g.id);
        }
        let layout: Vec<(String, u32)> = self.layout.iter().map(|(k, v)| (ident(k), (*v).min(100))).collect();
        self.layout = layout.into_iter().collect();
        let rings: Vec<(String, RingAdj)> = self.rings.iter().take(64)
            .map(|(k, v)| (ident(k), RingAdj { offset: if v.offset.is_finite() { v.offset.rem_euclid(360.0) } else { 0.0 }, reverse: v.reverse }))
            .collect();
        self.rings = rings.into_iter().collect();
        for g in self.gamma.values_mut() {
            *g = g.clamp(0.5, 4.0);
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap())?;
        std::fs::rename(tmp, path)
    }

    /// Merge a partial JSON patch from the UI (same semantics as the prototype: maps merge one level).
    pub fn apply_patch(&mut self, patch: &serde_json::Value) -> bool {
        let mut cur = serde_json::to_value(&*self).unwrap();
        let mut resize = false;
        if let (Some(c), Some(p)) = (cur.as_object_mut(), patch.as_object()) {
            for (k, v) in p {
                match (c.get_mut(k), v) {
                    (Some(serde_json::Value::Object(dst)), serde_json::Value::Object(src)) if k != "overrides" => {
                        for (kk, vv) in src {
                            dst.insert(kk.clone(), vv.clone());
                        }
                    }
                    (Some(serde_json::Value::Object(dst)), serde_json::Value::Object(src)) => {
                        // overrides: replace each group's object entirely
                        for (kk, vv) in src {
                            dst.insert(kk.clone(), vv.clone());
                        }
                    }
                    _ => {
                        c.insert(k.clone(), v.clone());
                    }
                }
                if k == "zone_sizes" {
                    resize = true;
                }
            }
        }
        if let Ok(mut n) = serde_json::from_value::<Config>(cur) {
            n.sanitize();
            *self = n;
        }
        resize
    }

    /// Effective effect settings for a group (global ones, replaced by the group's own effect).
    pub fn effective(&self, group: Option<&str>) -> Effective {
        let mut e = Effective {
            effect: self.effect.clone(),
            color: self.color.clone(),
            palette: self.palette.clone(),
            custom_palette: self.custom_palette.clone(),
            spin_style: self.spin_style.clone(),
            direction: self.direction.clone(),
            speed: self.speed,
        };
        if let Some(o) = group.and_then(|g| self.overrides.get(g)) {
            if o.effect.is_some() {
                if let Some(v) = &o.effect { e.effect = v.clone(); }
                if let Some(v) = &o.color { e.color = v.clone(); }
                if let Some(v) = &o.palette { e.palette = v.clone(); }
                if let Some(v) = &o.custom_palette { e.custom_palette = v.clone(); }
                if let Some(v) = &o.spin_style { e.spin_style = v.clone(); }
                if let Some(v) = &o.direction { e.direction = v.clone(); }
                if let Some(v) = o.speed { e.speed = v; }
            }
        }
        e
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effective {
    pub effect: String,
    pub color: String,
    pub palette: String,
    pub custom_palette: Vec<String>,
    pub spin_style: String,
    pub direction: String,
    pub speed: u32,
}

pub fn hex_to_rgb(h: &str) -> [f32; 3] {
    let h = h.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32;
    [p(0), p(2), p(4)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_rejects_injection() {
        let v = serde_json::json!({
            "color": "red\" onmouseover=\"alert(1)",
            "custom_palette": ["#ff0000", "red);background:url(x)", "<img src=x>"],
            "palette": "<script>",
            "notify": {"enabled": true, "done": "javascript:alert(1)", "attention": "#ABCDEF"},
            "overrides": {"ram": {"effect": "static", "color": "\"><b>", "palette": "x"}},
            "parts": [{"id": "a\"><img>", "label": "<b>ok</b>", "device": "X", "group": "g<1>"}],
            "brightness": 999
        });
        let mut c: Config = serde_json::from_value(v).unwrap();
        c.sanitize();
        assert_eq!(c.color, "#0050ff");
        assert_eq!(c.custom_palette, vec!["#ff0000".to_string()]);
        assert_eq!(c.palette, "spectrum");
        assert_eq!(c.notify.done, "#00e05a");
        assert_eq!(c.notify.attention, "#abcdef");
        assert_eq!(c.overrides["ram"].color.as_deref(), Some("#0050ff"));
        assert_eq!(c.overrides["ram"].palette.as_deref(), Some("spectrum"));
        assert_eq!(c.parts[0].id, "aimg");
        assert_eq!(c.parts[0].group.as_deref(), Some("g1"));
        assert_eq!(c.brightness, 100);
    }
}
