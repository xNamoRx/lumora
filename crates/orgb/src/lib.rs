//! Minimal client for the OpenRGB SDK network protocol.
//!
//! Only what Lumora needs: list controllers, set modes, resize zones and push LED colours.
//! Written from the public protocol description so the app is not bound to a copyleft client crate.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Highest protocol version we understand. The server answers with min(ours, its own).
pub const CLIENT_PROTOCOL: u32 = 4;

mod pkt {
    pub const REQUEST_CONTROLLER_COUNT: u32 = 0;
    pub const REQUEST_CONTROLLER_DATA: u32 = 1;
    pub const REQUEST_PROTOCOL_VERSION: u32 = 40;
    pub const SET_CLIENT_NAME: u32 = 50;
    pub const RESIZE_ZONE: u32 = 1000;
    pub const UPDATE_LEDS: u32 = 1050;
    pub const UPDATE_MODE: u32 = 1101;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }
}

/// Mode colour handling, as reported by the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    None,
    PerLed,
    ModeSpecific,
    Random,
    Other(u32),
}

impl From<u32> for ColorMode {
    fn from(v: u32) -> Self {
        match v {
            0 => ColorMode::None,
            1 => ColorMode::PerLed,
            2 => ColorMode::ModeSpecific,
            3 => ColorMode::Random,
            x => ColorMode::Other(x),
        }
    }
}

impl ColorMode {
    fn raw(self) -> u32 {
        match self {
            ColorMode::None => 0,
            ColorMode::PerLed => 1,
            ColorMode::ModeSpecific => 2,
            ColorMode::Random => 3,
            ColorMode::Other(x) => x,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mode {
    pub index: usize,
    pub name: String,
    pub value: i32,
    pub flags: u32,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: u32,
    pub color_mode: ColorMode,
    pub colors: Vec<Rgb>,
}

impl Mode {
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
}

#[derive(Debug, Clone)]
pub struct Zone {
    pub index: usize,
    pub name: String,
    pub zone_type: i32,
    pub leds_min: u32,
    pub leds_max: u32,
    pub leds_count: u32,
}

#[derive(Debug, Clone)]
pub struct Controller {
    pub index: u32,
    pub device_type: i32,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    pub active_mode: usize,
    pub modes: Vec<Mode>,
    pub zones: Vec<Zone>,
    pub led_names: Vec<String>,
    pub colors: Vec<Rgb>,
}

impl Controller {
    pub fn led_count(&self) -> usize {
        self.led_names.len()
    }
    pub fn mode(&self, name: &str) -> Option<&Mode> {
        self.modes.iter().find(|m| m.is(name))
    }
    pub fn active(&self) -> Option<&Mode> {
        self.modes.get(self.active_mode)
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Protocol(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Protocol(s) => write!(f, "protocol: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// One TCP connection to an OpenRGB server. Not thread-safe: use one per worker thread.
pub struct Client {
    stream: TcpStream,
    pub protocol: u32,
}

impl Client {
    pub fn connect(addr: &str, name: &str) -> Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut c = Client { stream, protocol: 0 };
        c.send(0, pkt::REQUEST_PROTOCOL_VERSION, &CLIENT_PROTOCOL.to_le_bytes())?;
        let (_, data) = c.recv(pkt::REQUEST_PROTOCOL_VERSION)?;
        let server = u32_at(&data, 0)?;
        c.protocol = server.min(CLIENT_PROTOCOL);
        let mut n = name.as_bytes().to_vec();
        n.push(0);
        c.send(0, pkt::SET_CLIENT_NAME, &n)?;
        Ok(c)
    }

    pub fn set_timeout(&self, t: Duration) -> Result<()> {
        self.stream.set_read_timeout(Some(t))?;
        Ok(())
    }

    pub fn controller_count(&mut self) -> Result<u32> {
        self.send(0, pkt::REQUEST_CONTROLLER_COUNT, &[])?;
        let (_, data) = self.recv(pkt::REQUEST_CONTROLLER_COUNT)?;
        u32_at(&data, 0)
    }

    pub fn controller(&mut self, index: u32) -> Result<Controller> {
        self.send(index, pkt::REQUEST_CONTROLLER_DATA, &self.protocol.to_le_bytes())?;
        let (_, data) = self.recv(pkt::REQUEST_CONTROLLER_DATA)?;
        parse_controller(index, &data, self.protocol)
    }

    pub fn controllers(&mut self) -> Result<Vec<Controller>> {
        let n = self.controller_count()?;
        (0..n).map(|i| self.controller(i)).collect()
    }

    /// Round-trip that returns only after the server handled everything sent before it.
    /// Used as back-pressure so frames never queue up inside OpenRGB.
    pub fn sync(&mut self) -> Result<()> {
        self.controller_count().map(|_| ())
    }

    pub fn resize_zone(&mut self, dev: u32, zone: u32, size: u32) -> Result<()> {
        let mut d = Vec::with_capacity(8);
        d.extend_from_slice(&(zone as i32).to_le_bytes());
        d.extend_from_slice(&(size as i32).to_le_bytes());
        self.send(dev, pkt::RESIZE_ZONE, &d)
    }

    /// Set every LED of a controller (device must be in a per-LED mode such as Direct).
    pub fn update_leds(&mut self, dev: u32, colors: &[Rgb]) -> Result<()> {
        let n = colors.len();
        let size = 4 + 2 + 4 * n;
        let mut d = Vec::with_capacity(size);
        d.extend_from_slice(&(size as u32).to_le_bytes());
        d.extend_from_slice(&(n as u16).to_le_bytes());
        for c in colors {
            d.extend_from_slice(&[c.r, c.g, c.b, 0]);
        }
        self.send(dev, pkt::UPDATE_LEDS, &d)
    }

    /// Activate a mode, optionally with its mode-specific colours / speed changed.
    pub fn update_mode(&mut self, dev: u32, mode: &Mode) -> Result<()> {
        let body = pack_mode(mode, self.protocol);
        let mut d = Vec::with_capacity(8 + body.len());
        d.extend_from_slice(&((8 + body.len()) as u32).to_le_bytes());
        d.extend_from_slice(&(mode.index as i32).to_le_bytes());
        d.extend_from_slice(&body);
        self.send(dev, pkt::UPDATE_MODE, &d)
    }

    // ------------------------------------------------------------------ wire
    fn send(&mut self, dev: u32, id: u32, data: &[u8]) -> Result<()> {
        let mut buf = Vec::with_capacity(16 + data.len());
        buf.extend_from_slice(b"ORGB");
        buf.extend_from_slice(&dev.to_le_bytes());
        buf.extend_from_slice(&id.to_le_bytes());
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(data);
        self.stream.write_all(&buf)?;
        Ok(())
    }

    /// Read packets until one with the wanted id arrives (skips e.g. device-list-updated notices).
    fn recv(&mut self, want: u32) -> Result<(u32, Vec<u8>)> {
        loop {
            let mut h = [0u8; 16];
            self.stream.read_exact(&mut h)?;
            if &h[0..4] != b"ORGB" {
                return Err(Error::Protocol("bad magic".into()));
            }
            let dev = u32::from_le_bytes(h[4..8].try_into().unwrap());
            let id = u32::from_le_bytes(h[8..12].try_into().unwrap());
            let len = u32::from_le_bytes(h[12..16].try_into().unwrap()) as usize;
            let mut data = vec![0u8; len];
            self.stream.read_exact(&mut data)?;
            if id == want {
                return Ok((dev, data));
            }
        }
    }
}

// ---------------------------------------------------------------------- parsing
struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.p + n > self.b.len() {
            return Err(Error::Protocol(format!("truncated at {} (+{n} of {})", self.p, self.b.len())));
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        let raw = self.take(n)?;
        let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
        Ok(String::from_utf8_lossy(raw).into_owned())
    }
    fn rgb(&mut self) -> Result<Rgb> {
        let b = self.take(4)?;
        Ok(Rgb { r: b[0], g: b[1], b: b[2] })
    }
}

fn u32_at(d: &[u8], at: usize) -> Result<u32> {
    d.get(at..at + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| Error::Protocol("short reply".into()))
}

fn parse_controller(index: u32, data: &[u8], ver: u32) -> Result<Controller> {
    let mut r = Rd { b: data, p: 0 };
    let _size = r.u32()?;
    let device_type = r.i32()?;
    let name = r.string()?;
    let vendor = if ver >= 1 { r.string()? } else { String::new() };
    let description = r.string()?;
    let version = r.string()?;
    let serial = r.string()?;
    let location = r.string()?;
    let num_modes = r.u16()? as usize;
    let active_mode = r.i32()?.max(0) as usize;
    let mut modes = Vec::with_capacity(num_modes);
    for i in 0..num_modes {
        let name = r.string()?;
        let value = r.i32()?;
        let flags = r.u32()?;
        let speed_min = r.u32()?;
        let speed_max = r.u32()?;
        let (brightness_min, brightness_max) = if ver >= 3 { (r.u32()?, r.u32()?) } else { (0, 0) };
        let colors_min = r.u32()?;
        let colors_max = r.u32()?;
        let speed = r.u32()?;
        let brightness = if ver >= 3 { r.u32()? } else { 0 };
        let direction = r.u32()?;
        let color_mode = ColorMode::from(r.u32()?);
        let nc = r.u16()? as usize;
        let colors = (0..nc).map(|_| r.rgb()).collect::<Result<Vec<_>>>()?;
        modes.push(Mode {
            index: i, name, value, flags, speed_min, speed_max, brightness_min, brightness_max,
            colors_min, colors_max, speed, brightness, direction, color_mode, colors,
        });
    }
    let num_zones = r.u16()? as usize;
    let mut zones = Vec::with_capacity(num_zones);
    for i in 0..num_zones {
        let name = r.string()?;
        let zone_type = r.i32()?;
        let leds_min = r.u32()?;
        let leds_max = r.u32()?;
        let leds_count = r.u32()?;
        let matrix_len = r.u16()? as usize;
        if matrix_len > 0 {
            r.take(matrix_len)?;
        }
        if ver >= 4 {
            let segs = r.u16()? as usize;
            for _ in 0..segs {
                r.string()?;
                r.i32()?;
                r.u32()?;
                r.u32()?;
            }
        }
        zones.push(Zone { index: i, name, zone_type, leds_min, leds_max, leds_count });
    }
    let num_leds = r.u16()? as usize;
    let mut led_names = Vec::with_capacity(num_leds);
    for _ in 0..num_leds {
        led_names.push(r.string()?);
        r.u32()?;
    }
    let nc = r.u16()? as usize;
    let colors = (0..nc).map(|_| r.rgb()).collect::<Result<Vec<_>>>()?;
    Ok(Controller {
        index, device_type, name, vendor, description, version, serial, location,
        active_mode, modes, zones, led_names, colors,
    })
}

fn pack_mode(m: &Mode, ver: u32) -> Vec<u8> {
    let mut d = Vec::new();
    let mut s = m.name.as_bytes().to_vec();
    s.push(0);
    d.extend_from_slice(&(s.len() as u16).to_le_bytes());
    d.extend_from_slice(&s);
    d.extend_from_slice(&m.value.to_le_bytes());
    d.extend_from_slice(&m.flags.to_le_bytes());
    d.extend_from_slice(&m.speed_min.to_le_bytes());
    d.extend_from_slice(&m.speed_max.to_le_bytes());
    if ver >= 3 {
        d.extend_from_slice(&m.brightness_min.to_le_bytes());
        d.extend_from_slice(&m.brightness_max.to_le_bytes());
    }
    d.extend_from_slice(&m.colors_min.to_le_bytes());
    d.extend_from_slice(&m.colors_max.to_le_bytes());
    d.extend_from_slice(&m.speed.to_le_bytes());
    if ver >= 3 {
        d.extend_from_slice(&m.brightness.to_le_bytes());
    }
    d.extend_from_slice(&m.direction.to_le_bytes());
    d.extend_from_slice(&m.color_mode.raw().to_le_bytes());
    d.extend_from_slice(&(m.colors.len() as u16).to_le_bytes());
    for c in &m.colors {
        d.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    d
}
