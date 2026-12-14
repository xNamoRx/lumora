//! Palettes: gradients interpolated in OKLab (LED values treated as linear light), baked into LUTs.

use crate::config::hex_to_rgb;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub const PALETTES: &[(&str, &[&str])] = &[
    ("spectrum", &["#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000"]),
    ("red_fade", &["#ff0000", "#000000"]),
    ("yellow_fade", &["#ffc800", "#000000"]),
    ("blue_fade", &["#0030ff", "#000000"]),
    ("white_fade", &["#ffffff", "#000000"]),
    ("green_fade", &["#00ff40", "#000000"]),
    ("cyan_fade", &["#00e0ff", "#000000"]),
    ("purple_fade", &["#8a00ff", "#000000"]),
    ("pink_fade", &["#ff1aa0", "#000000"]),
    ("orange_fade", &["#ff5000", "#000000"]),
    ("ua_fade", &["#0040ff", "#000000", "#ffc800", "#000000", "#0040ff"]),
    ("neon_fade", &["#ff00b0", "#000000", "#00e0ff", "#000000", "#ff00b0"]),
    ("fire_fade", &["#ff0000", "#000000", "#ff6a00", "#000000", "#ff0000"]),
    ("blue_red", &["#1020ff", "#8a20c0", "#ff0010"]),
    ("police", &["#000000", "#0010ff", "#ff0010", "#000000"]),
    ("sunset", &["#ffb040", "#ff5a7a", "#ff2010"]),
    ("lime_cyan", &["#c8ff40", "#00d5ff"]),
    ("candy", &["#ffe000", "#ff20d0"]),
    ("violet", &["#ff10b0", "#5a10ff"]),
    ("fire", &["#ff0000", "#ff5a00", "#ffc000"]),
    ("ocean", &["#001060", "#0060ff", "#00e0ff", "#00ffa0"]),
    ("forest", &["#004010", "#00c030", "#a0ff40"]),
    ("ice", &["#ffffff", "#80e0ff", "#0040ff"]),
    ("aurora", &["#00ff80", "#00c0c0", "#6020ff", "#c000ff"]),
    ("cyberpunk", &["#ff00a0", "#7000ff", "#00f0ff"]),
    ("lava", &["#200000", "#ff1000", "#ff7000"]),
    ("ukraine", &["#0057b7", "#ffd700"]),
    ("pastel", &["#ffb3c6", "#b5e8ff", "#c9ffb5", "#fff3b0"]),
];

pub type Rgbf = [f32; 3];

fn to_oklab(c: Rgbf) -> [f32; 3] {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

fn from_oklab(o: [f32; 3]) -> Rgbf {
    let l = (o[0] + 0.3963377774 * o[1] + 0.2158037573 * o[2]).powi(3);
    let m = (o[0] - 0.1055613458 * o[1] - 0.0638541728 * o[2]).powi(3);
    let s = (o[0] - 0.0894841775 * o[1] - 1.2914855480 * o[2]).powi(3);
    let c = |v: f32| 255.0 * v.clamp(0.0, 1.0);
    [
        c(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        c(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        c(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s),
    ]
}

const LUT_N: usize = 512;

/// A palette baked into 512 colours around a seamless loop.
pub struct Lut(Vec<Rgbf>);

impl Lut {
    fn build(stops: &[String]) -> Lut {
        let mut loop_: Vec<String> = stops.to_vec();
        if loop_.is_empty() {
            loop_.push("#000000".into());
        }
        if loop_.len() == 1 {
            loop_.push(loop_[0].clone());
        }
        if !loop_[0].eq_ignore_ascii_case(loop_.last().unwrap()) {
            // mirror so the cycle has no hard jump
            let back: Vec<String> = loop_[..loop_.len() - 1].iter().rev().cloned().collect();
            loop_.extend(back);
        }
        let ok: Vec<[f32; 3]> = loop_.iter().map(|h| to_oklab(hex_to_rgb(h))).collect();
        let seg = ok.len() - 1;
        let mut v = Vec::with_capacity(LUT_N + 1);
        for i in 0..LUT_N {
            let f = i as f32 / LUT_N as f32 * seg as f32;
            let j = (f as usize).min(seg - 1);
            let u = f - j as f32;
            let (a, b) = (ok[j], ok[j + 1]);
            v.push(from_oklab([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]));
        }
        v.push(v[0]);
        Lut(v)
    }

    /// Colour at position x (wraps around).
    #[inline]
    pub fn at(&self, x: f32) -> Rgbf {
        let f = x.rem_euclid(1.0) * LUT_N as f32;
        let i = (f as usize).min(LUT_N - 1);
        let u = f - i as f32;
        let (a, b) = (self.0[i], self.0[i + 1]);
        [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]
    }
}

fn cache() -> &'static Mutex<HashMap<String, Arc<Lut>>> {
    static C: OnceLock<Mutex<HashMap<String, Arc<Lut>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// LUT for a named palette (or the custom one).
pub fn lut(name: &str, custom: &[String]) -> Arc<Lut> {
    let stops: Vec<String> = if name == "custom" && !custom.is_empty() {
        custom.to_vec()
    } else {
        PALETTES
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap_or(&PALETTES[0])
            .1
            .iter()
            .map(|s| s.to_string())
            .collect()
    };
    let key = format!("{name}|{}", stops.join(","));
    let mut c = cache().lock().unwrap();
    c.entry(key).or_insert_with(|| Arc::new(Lut::build(&stops))).clone()
}

/// Palettes as JSON for the UI.
pub fn palettes_json() -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for (n, st) in PALETTES {
        m.insert((*n).into(), serde_json::json!(st));
    }
    serde_json::Value::Object(m)
}
