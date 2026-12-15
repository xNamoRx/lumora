//! All lighting effects. Pure functions of time + LED geometry, ported 1:1 from the prototype.

use crate::config::Effective;
use crate::palette::{Lut, Rgbf};
use std::f32::consts::TAU;

/// Geometry of one LED.
#[derive(Debug, Clone, Copy)]
pub struct Led {
    /// Index into the part list (usize::MAX = not part of any known part).
    pub part: usize,
    /// Height in the case 0 (bottom) .. 1 (top).
    pub y: f32,
    /// Position around a fan ring / along a case strip, 0..1.
    pub ring: Option<f32>,
    /// Point on a front view of the case.
    pub px: f32,
    pub py: f32,
}

/// Small screen colour grid (rows top→bottom).
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Rgbf>,
}

pub struct Ctx<'a> {
    pub t: f32,
    pub e: &'a Effective,
    pub rgb: Rgbf,
    /// Brightness 0..1.
    pub k: f32,
    pub lut: &'a Lut,
    pub audio: f32,
    pub screen: Option<std::sync::Arc<Grid>>,
    /// Device phase offset (spreads plain waves between devices).
    pub phase: f32,
    /// Number of parts in the whole case (for effects that walk part by part).
    pub nparts: usize,
}

pub fn speed_period(speed: u32, slow: f32, fast: f32) -> f32 {
    let s = speed.min(100) as f32 / 100.0;
    slow * (fast / slow).powf(s)
}

fn sign(dir: &str) -> f32 {
    if dir == "reverse" || dir == "down" { -1.0 } else { 1.0 }
}

fn motion(t: f32, p: f32, dir: &str) -> f32 {
    match dir {
        "reverse" | "down" => t / p,
        "bounce" => (((t / (2.0 * p)).rem_euclid(1.0)) * 2.0 - 1.0).abs(),
        _ => -t / p,
    }
}

#[inline]
fn scale(c: Rgbf, v: f32) -> Rgbf {
    [c[0] * v, c[1] * v, c[2] * v]
}

fn h(i: f32) -> f32 {
    let x = (i * 12.9898 + 78.233).sin() * 43758.5453;
    x - x.floor()
}

fn vnoise(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    h(i) + (h(i + 1.0) - h(i)) * u
}

fn dist(px: f32, py: f32) -> f32 {
    ((px - 0.5).powi(2) + ((py - 0.5) * 1.3).powi(2)).sqrt()
}

/// Render a group of LEDs (indices into `leds`) into `out` (same indices).
pub fn render(c: &Ctx, leds: &[Led], idx: &[usize], out: &mut [Rgbf]) {
    let n = idx.len();
    let e = c.e;
    let k = c.k;
    let t = c.t;
    let sp = e.speed;
    let dir = e.direction.as_str();
    // position along each LED's own line (ring/strip, else order within the group)
    let pos = |j: usize| leds[idx[j]].ring.unwrap_or(j as f32 / n.max(1) as f32);
    let mut put = |j: usize, col: Rgbf| out[idx[j]] = col;

    match e.effect.as_str() {
        "breathing" => {
            let p = speed_period(sp, 14.0, 1.2);
            let v = 0.10 + 0.90 * (1.0 - (TAU * t / p).cos()) / 2.0;
            for j in 0..n { put(j, scale(c.rgb, v * k)); }
        }
        "rainbow" => {
            let p = speed_period(sp, 120.0, 2.5);
            let col = scale(c.lut.at(-motion(t, p, dir)), k);
            for j in 0..n { put(j, col); }
        }
        "wave" => {
            let p = speed_period(sp, 60.0, 1.5);
            let off = motion(t, p, dir);
            for j in 0..n {
                let x = if dir == "up" || dir == "down" { -leds[idx[j]].y } else { j as f32 / n.max(1) as f32 + c.phase };
                put(j, scale(c.lut.at(x + off), k));
            }
        }
        "spin" => {
            let p = speed_period(sp, 30.0, 0.6);
            let d = match dir { "up" => "forward", "down" => "reverse", x => x };
            let off = motion(t, p, d);
            for j in 0..n {
                let r = leds[idx[j]].ring;
                let col = if e.spin_style == "comet" {
                    match r {
                        None => scale(c.rgb, 0.18 * k),
                        Some(r) => {
                            let q = (r + off).rem_euclid(1.0);
                            let v = (1.0 - q / 0.55).max(0.0).powf(2.2);
                            scale(c.rgb, (0.03 + 0.97 * v) * k)
                        }
                    }
                } else {
                    let x = match r { Some(r) => r + off, None => off * 0.25 };
                    scale(c.lut.at(x), k)
                };
                put(j, col);
            }
        }
        "meteor" => {
            let p = speed_period(sp, 8.0, 0.8);
            let (head, sg) = if dir == "bounce" {
                ((((t / (2.0 * p)).rem_euclid(1.0)) * 2.0 - 1.0).abs(), if (t / p).rem_euclid(2.0) < 1.0 { 1.0 } else { -1.0 })
            } else {
                let sg = sign(dir);
                ((sg * t / p).rem_euclid(1.0), sg)
            };
            let tick = (t * 12.0).floor();
            for j in 0..n {
                let d = ((head - pos(j)) * sg).rem_euclid(1.0);
                let mut v = if d < 0.6 { (-d * 9.0).exp() } else { 0.0 };
                v *= 0.75 + 0.25 * h(j as f32 * 7.0 + tick);
                put(j, scale(c.rgb, v * k));
            }
        }
        "heartbeat" => {
            let p = speed_period(sp, 2.2, 0.6);
            let u = (t / p).rem_euclid(1.0);
            let v = (-((u - 0.05) / 0.045).powi(2)).exp() + 0.7 * (-((u - 0.25) / 0.06).powi(2)).exp();
            let v = 0.06 + 0.94 * v.min(1.0);
            for j in 0..n { put(j, scale(c.rgb, v * k)); }
        }
        "ambiance" => {
            let p = speed_period(sp, 180.0, 20.0);
            for j in 0..n {
                put(j, scale(c.lut.at(t / p + 0.12 * (TAU * pos(j) + t / p * 3.0).sin()), k));
            }
        }
        "twinkle" => {
            let p = speed_period(sp, 6.0, 0.5);
            for j in 0..n {
                let jf = j as f32;
                let f = 0.6 + 0.8 * h(jf * 5.7);
                let w = (TAU * (t / p * f + h(jf * 3.1))).sin().max(0.0).powi(10);
                put(j, scale(c.lut.at(h(jf * 1.3)), (0.06 + 0.94 * w) * k));
            }
        }
        "fire" => {
            let s2 = 0.6 + 5.0 * sp as f32 / 100.0;
            for j in 0..n {
                let x = pos(j);
                let heat = 0.55 * vnoise(x * 9.0 + t * s2) + 0.45 * vnoise(x * 23.0 - t * s2 * 1.7 + 50.0);
                let heat = (heat * 1.25 - 0.1).clamp(0.0, 1.0);
                put(j, scale(c.lut.at(heat * 0.5), k * (0.15 + 0.85 * heat)));
            }
        }
        "scanner" => {
            let p = speed_period(sp, 10.0, 1.0);
            let head = (((t / (2.0 * p)).rem_euclid(1.0)) * 2.0 - 1.0).abs();
            for j in 0..n {
                let v = (1.0 - (pos(j) - head).abs() / 0.14).max(0.0).powf(1.6);
                put(j, scale(c.rgb, (0.03 + 0.97 * v) * k));
            }
        }
        "fill" => {
            let p = speed_period(sp, 12.0, 1.2);
            let step = (t / p).floor();
            let u = (t / p).rem_euclid(1.0);
            let cur = c.lut.at((step % 6.0) / 6.0);
            let nxt = c.lut.at(((step + 1.0) % 6.0) / 6.0);
            for j in 0..n {
                let x = if sign(dir) > 0.0 { pos(j) } else { 1.0 - pos(j) };
                let e2 = ((u * 1.1 - x) / 0.06).clamp(0.0, 1.0);
                put(j, scale([cur[0] + (nxt[0] - cur[0]) * e2, cur[1] + (nxt[1] - cur[1]) * e2, cur[2] + (nxt[2] - cur[2]) * e2], k));
            }
        }
        "strobe" => {
            let p = speed_period(sp, 1.5, 0.12);
            let on = (t / p).rem_euclid(1.0) < 0.08;
            for j in 0..n { put(j, if on { scale(c.rgb, k) } else { [0.0; 3] }); }
        }
        "music" => {
            let lvl = c.audio;
            let drift = t / speed_period(sp, 60.0, 4.0);
            for j in 0..n {
                let x = pos(j);
                let bar = ((lvl * 1.25 - x) * 5.0).clamp(0.0, 1.0);
                let v = 0.04 + 0.26 * lvl + 0.70 * bar;
                put(j, scale(c.lut.at(drift + x * 0.35), v * k));
            }
        }
        "curtain" => {
            let p = speed_period(sp, 10.0, 1.0);
            let step = (t / p).floor();
            let u = (t / p).rem_euclid(1.0);
            let cur = c.lut.at((step % 6.0) / 6.0);
            let nxt = c.lut.at(((step + 1.0) % 6.0) / 6.0);
            let close = dir == "reverse" || dir == "down";
            for j in 0..n {
                let l = &leds[idx[j]];
                let mut d = (dist(l.px, l.py) / 0.62).min(1.0);
                if close { d = 1.0 - d; }
                let e2 = ((u * 1.15 - d) / 0.08).clamp(0.0, 1.0);
                put(j, scale([cur[0] + (nxt[0] - cur[0]) * e2, cur[1] + (nxt[1] - cur[1]) * e2, cur[2] + (nxt[2] - cur[2]) * e2], k));
            }
        }
        "radar" => {
            let p = speed_period(sp, 8.0, 0.8);
            let sg = sign(dir);
            let beam = (sg * t / p).rem_euclid(1.0);
            for j in 0..n {
                let l = &leds[idx[j]];
                let ang = ((l.py - 0.5).atan2(l.px - 0.5) / TAU).rem_euclid(1.0);
                let d = ((beam - ang) * sg).rem_euclid(1.0);
                put(j, scale(c.rgb, (0.03 + 0.97 * (-d * 7.0).exp()) * k));
            }
        }
        "pulse" => {
            let p = speed_period(sp, 6.0, 0.7);
            let inward = dir == "reverse" || dir == "down";
            for j in 0..n {
                let l = &leds[idx[j]];
                let d = dist(l.px, l.py) / 0.62;
                let ph = t / p + if inward { d } else { -d } * 1.5;
                let v = (TAU * ph).cos().max(0.0).powi(3);
                let ring_no = (t / p - if inward { 0.0 } else { d * 1.5 }).floor();
                put(j, scale(c.lut.at(ring_no.rem_euclid(8.0) / 8.0), (0.04 + 0.96 * v) * k));
            }
        }
        "dynamic" => {
            let p = speed_period(sp, 20.0, 1.5);
            for j in 0..n {
                let seed = (leds[idx[j]].part as f32 * 1.91) % 7.0;
                put(j, scale(c.lut.at(vnoise(t / p + seed * 13.0) * 1.7 + seed), k));
            }
        }
        "screen" => {
            for j in 0..n {
                let col = match c.screen.as_deref() {
                    Some(g) if g.w > 0 && g.h > 0 => {
                        let l = &leds[idx[j]];
                        let gx = ((l.px * g.w as f32) as usize).min(g.w - 1);
                        let gy = (((1.0 - l.py) * g.h as f32) as usize).min(g.h - 1);
                        scale(g.px[gy * g.w + gx], k)
                    }
                    _ => [0.0; 3],
                };
                put(j, col);
            }
        }
        "lightning" => {
            // dark sky in the chosen colour, random parts flash with a double strike
            let p = speed_period(sp, 7.0, 0.9);
            let slot = (t / p).floor();
            let dt = t - (slot * p + h(slot * 1.7) * p * 0.55);
            let strike = |d: f32| if d >= 0.0 { (-d * 13.0).exp() } else { 0.0 };
            let v = (strike(dt) + 0.75 * strike(dt - 0.14) + 0.45 * strike(dt - 0.33)).min(1.0);
            let flash = [0, 1, 2].map(|i| c.rgb[i] * 0.5 + 255.0 * 0.5);
            for j in 0..n {
                let pf = (leds[idx[j]].part % 997) as f32;
                let hit = h(slot * 5.1 + pf * 1.37) > 0.4;
                let w = if hit { v } else { 0.0 };
                put(j, [0, 1, 2].map(|i| (c.rgb[i] * 0.03 + (flash[i] - c.rgb[i] * 0.03) * w) * k));
            }
        }
        "starfield" => {
            // dim sky in the chosen colour, sparse twinkling stars and the odd shooting star along fans/strips
            let p = speed_period(sp, 9.0, 1.2);
            let star_c = [255.0, 244.0, 225.0];
            let slot = (t / (p * 3.0)).floor();
            let u = (t / (p * 3.0)).rem_euclid(1.0);
            for j in 0..n {
                let id = idx[j] as f32;
                let f = 0.5 + h(id * 2.9);
                let tw = (TAU * (t / p * f + h(id * 7.3))).sin().max(0.0).powi(24);
                let star = if h(id * 11.1) > 0.6 { tw } else { 0.0 };
                let pf = (leds[idx[j]].part % 997) as f32;
                let d = (u * 1.5 - 0.25) - pos(j);
                let shoot = if h(slot * 4.7 + pf * 0.61) > 0.72 && d >= 0.0 { (-d * 11.0).exp() } else { 0.0 };
                let v = (star + shoot).min(1.0);
                let bg = scale(c.rgb, 0.05);
                put(j, [0, 1, 2].map(|i| (bg[i] + (star_c[i] - bg[i]) * v) * k));
            }
        }
        "relay" => {
            // parts breathe one after another, each in its own palette colour
            let p = speed_period(sp, 14.0, 1.8);
            let np = c.nparts.max(1) as f32;
            for j in 0..n {
                let part = leds[idx[j]].part;
                let r = if part == usize::MAX { 0.0 } else { (part % c.nparts.max(1)) as f32 };
                let r = if sign(dir) < 0.0 { np - 1.0 - r } else { r };
                let ph = t / p - r / np;
                let v = ((1.0 - (TAU * ph).cos()) / 2.0).powf(1.8);
                put(j, scale(c.lut.at(r / np), (0.04 + 0.96 * v) * k));
            }
        }
        "comet2" => {
            // two comets chasing each other round every fan / along every strip, colours from the palette
            let p = speed_period(sp, 30.0, 0.6);
            let d = match dir { "up" => "forward", "down" => "reverse", x => x };
            let off = motion(t, p, d);
            let (ca, cb) = (c.lut.at(0.0), c.lut.at(0.5));
            for j in 0..n {
                let x = pos(j);
                let tail = |hd: f32| (1.0 - (x + off + hd).rem_euclid(1.0) / 0.42).max(0.0).powf(2.2);
                let (a, b) = (tail(0.0), tail(0.5));
                put(j, [0, 1, 2].map(|i| ((ca[i] + cb[i]) * 0.012 + ca[i] * a + cb[i] * b).min(255.0) * k));
            }
        }
        "orbit" => {
            // smooth twin comets: long soft tails over half a ring each, colours flow into each other, no dark gaps
            let p = speed_period(sp, 30.0, 0.6);
            let d = match dir { "up" => "forward", "down" => "reverse", x => x };
            let off = motion(t, p, d);
            let (ca, cb) = (c.lut.at(0.0), c.lut.at(0.5));
            let bump = |q: f32| {
                // q = distance behind the head (0..1); soft 6 % glow in front of the head
                let tail = (1.0 - q / 0.5).max(0.0);
                let front = ((q - 0.94) / 0.06).clamp(0.0, 1.0);
                (tail * tail * (3.0 - 2.0 * tail)).max(front * front)
            };
            for j in 0..n {
                let x = pos(j);
                let a = bump((x + off).rem_euclid(1.0));
                let b = bump((x + off + 0.5).rem_euclid(1.0));
                let w = a / (a + b + 1e-4);
                let v = 0.14 + 0.86 * a.max(b);
                put(j, [0, 1, 2].map(|i| (cb[i] + (ca[i] - cb[i]) * w) * v * k));
            }
        }
        _ => {
            // static
            for j in 0..n { put(j, scale(c.rgb, k)); }
        }
    }
}

/// Effects that need the audio level.
pub fn needs_audio(effect: &str) -> bool {
    effect == "music"
}

pub fn needs_screen(effect: &str) -> bool {
    effect == "screen"
}

const DITHER: [f32; 8] = [0.06, 0.56, 0.31, 0.81, 0.19, 0.69, 0.44, 0.94];

/// Temporal + spatial ordered dithering: hides 8-bit steps in slow fades.
pub fn quantize(c: Rgbf, frame: usize, i: usize) -> orgb::Rgb {
    let d = DITHER[(frame + i) % 8];
    let q = |v: f32| (v + d).clamp(0.0, 255.0) as u8;
    orgb::Rgb { r: q(c[0]), g: q(c[1]), b: q(c[2]) }
}

pub fn gamma(c: Rgbf, g: f32) -> Rgbf {
    if (g - 1.0).abs() < 1e-3 {
        return c;
    }
    [255.0 * (c[0] / 255.0).powf(g), 255.0 * (c[1] / 255.0).powf(g), 255.0 * (c[2] / 255.0).powf(g)]
}
