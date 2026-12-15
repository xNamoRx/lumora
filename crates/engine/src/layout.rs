//! Maps every LED of a controller to a physical part and a position in the case.

use crate::config::{Config, Group, Part};
use crate::effects::Led;
use orgb::Controller;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dram,
    Gpu,
    Other,
}

pub fn kind_of(c: &Controller) -> Kind {
    match c.device_type {
        1 => Kind::Dram,
        2 => Kind::Gpu,
        _ => Kind::Other,
    }
}

pub fn kind_str(k: Kind) -> &'static str {
    match k {
        Kind::Dram => "dram",
        Kind::Gpu => "gpu",
        Kind::Other => "default",
    }
}

fn part_matches(p: &Part, c: &Controller, zone_name: &str) -> bool {
    c.name.contains(&p.device) && p.zone.as_deref().map_or(true, |z| zone_name.contains(z))
}

/// Per-LED geometry for one controller (zone order, same as OpenRGB's LED order).
pub fn led_map(c: &Controller, parts: &[Part], cfg: &Config) -> Vec<Led> {
    let mut out = Vec::with_capacity(c.led_count());
    for z in &c.zones {
        let n = z.leds_count;
        for i in 0..n {
            let mut led = Led { part: usize::MAX, y: 0.5, ring: None, px: 0.5, py: 0.5 };
            for (pi, p) in parts.iter().enumerate() {
                let end = p.end.unwrap_or(u32::MAX);
                if !(part_matches(p, c, &z.name) && i >= p.start && i < end) {
                    continue;
                }
                let end = end.min(n);
                let frac = (i - p.start) as f32 / ((end - p.start).saturating_sub(1)).max(1) as f32;
                let y = *cfg.layout.get(&p.id).unwrap_or(&50) as f32 / 100.0 + p.span * (frac - 0.5);
                let ring = if p.ring {
                    let mut f = (i - p.start) as f32 / (end - p.start).max(1) as f32;
                    if let Some(adj) = cfg.rings.get(&p.id) {
                        if adj.reverse {
                            f = 1.0 - f;
                        }
                        f = (f + adj.offset / 360.0).rem_euclid(1.0);
                    }
                    Some(f)
                } else if let Some(sid) = &p.strip {
                    // all parts of the same strip in this zone form one line
                    let g0 = parts
                        .iter()
                        .filter(|q| q.strip.as_deref() == Some(sid) && part_matches(q, c, &z.name))
                        .map(|q| q.start)
                        .min()
                        .unwrap_or(p.start);
                    Some((i - g0) as f32 / (n - g0).max(1) as f32)
                } else {
                    None
                };
                let (px, py) = match (p.x, p.ring) {
                    (Some(x), true) => {
                        let a = TAU * ring.unwrap_or(0.0);
                        (x + 0.07 * a.cos(), y + 0.07 * a.sin())
                    }
                    (Some(x), false) => (x, y),
                    (None, _) if p.strip.is_some() => (0.95 - 0.90 * frac, y),
                    (None, _) => (0.20 + 0.50 * frac, y),
                };
                led = Led { part: pi, y, ring, px, py };
                break;
            }
            out.push(led);
        }
    }
    out
}

/// Parts for detected hardware: the ones described in the config (setup wizard),
/// otherwise one part per device / lit zone.
pub fn resolve_parts(cfg: &Config, ctrls: &[Controller]) -> (Vec<Part>, Vec<Group>) {
    let (p, g, _) = resolve_parts_src(cfg, ctrls);
    (p, g)
}

/// Same as resolve_parts, plus where the parts came from: "config", "builtin" or "auto".
pub fn resolve_parts_src(cfg: &Config, ctrls: &[Controller]) -> (Vec<Part>, Vec<Group>, &'static str) {
    if !cfg.parts.is_empty() {
        let groups = if cfg.groups.is_empty() { groups_from(&cfg.parts) } else { cfg.groups.clone() };
        return (cfg.parts.clone(), groups, "config");
    }
    let mut parts = Vec::new();
    for c in ctrls {
        let single = kind_of(c) != Kind::Other || c.zones.len() <= 1;
        if single {
            parts.push(Part {
                id: slug(&c.name), label: c.name.clone(), device: c.name.clone(), zone: None, start: 0, end: None,
                span: 0.0, x: None, ring: false, strip: None, group: None,
            });
        } else {
            for z in c.zones.iter().filter(|z| z.leds_count > 0 || z.leds_max > z.leds_min) {
                parts.push(Part {
                    id: slug(&format!("{}-{}", c.name, z.name)), label: format!("{} · {}", c.name, z.name),
                    device: c.name.clone(), zone: Some(z.name.clone()), start: 0, end: None, span: 0.0, x: None,
                    ring: false, strip: None, group: None,
                });
            }
        }
    }
    let groups = groups_from(&parts);
    (parts, groups, "auto")
}

fn groups_from(parts: &[Part]) -> Vec<Group> {
    let mut g: Vec<Group> = Vec::new();
    for p in parts {
        let id = p.group.clone().unwrap_or_else(|| p.id.clone());
        if !g.iter().any(|x| x.id == id) {
            g.push(Group { id, label: p.label.clone() });
        }
    }
    g
}

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}

pub fn group_of(p: &Part) -> &str {
    p.group.as_deref().unwrap_or(&p.id)
}
