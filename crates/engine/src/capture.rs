//! Audio level (WASAPI loopback) and a tiny screen colour grid (GDI), both started on demand.

use crate::effects::Grid;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Smoothed audio level 0..1 of everything the PC plays.
pub struct Audio {
    level: AtomicU32,
    started: AtomicBool,
    last_req: Mutex<Instant>,
}

impl Audio {
    pub fn new() -> Arc<Self> {
        Arc::new(Audio { level: AtomicU32::new(0), started: AtomicBool::new(false), last_req: Mutex::new(Instant::now()) })
    }
    pub fn level(self: &Arc<Self>) -> f32 {
        *self.last_req.lock().unwrap() = Instant::now();
        if !self.started.swap(true, Ordering::SeqCst) {
            #[cfg(windows)]
            win::start_audio(self.clone());
        }
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
    fn wanted(&self) -> bool {
        self.last_req.lock().unwrap().elapsed() < Duration::from_secs(5)
    }
    fn set(&self, v: f32) {
        self.level.store(v.to_bits(), Ordering::Relaxed);
    }
}

pub struct Screen {
    grid: Mutex<Option<Arc<Grid>>>,
    started: AtomicBool,
    last_req: Mutex<Instant>,
}

impl Screen {
    pub fn new() -> Arc<Self> {
        Arc::new(Screen { grid: Mutex::new(None), started: AtomicBool::new(false), last_req: Mutex::new(Instant::now()) })
    }
    pub fn grid(self: &Arc<Self>) -> Option<Arc<Grid>> {
        *self.last_req.lock().unwrap() = Instant::now();
        if !self.started.swap(true, Ordering::SeqCst) {
            #[cfg(windows)]
            win::start_screen(self.clone());
        }
        self.grid.lock().unwrap().clone()
    }
    fn wanted(&self) -> bool {
        self.last_req.lock().unwrap().elapsed() < Duration::from_secs(5)
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    /// One loopback reader per active output device (SteelSeries Sonar splits audio into
    /// several virtual devices); the level is the max of all of them.
    pub fn start_audio(a: Arc<Audio>) {
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let levels: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
            let Ok(col) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return };
            let n = col.GetCount().unwrap_or(0);
            levels.lock().unwrap().resize(n as usize, 0.0);
            for i in 0..n {
                if let Ok(dev) = col.Item(i) {
                    let id = dev.GetId().ok().map(|p| p.to_string().unwrap_or_default()).unwrap_or_default();
                    let (a2, l2) = (a.clone(), levels.clone());
                    std::thread::spawn(move || loopback(id, i as usize, a2, l2));
                }
            }
        });
    }

    fn loopback(id: String, slot: usize, a: Arc<Audio>, levels: Arc<Mutex<Vec<f32>>>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            loop {
                let r: windows::core::Result<()> = (|| {
                    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let wid: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
                    let dev = en.GetDevice(windows::core::PCWSTR(wid.as_ptr()))?;
                    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
                    let fmt = client.GetMixFormat()?;
                    let ch = (*fmt).nChannels.max(1) as usize;
                    let bits = (*fmt).wBitsPerSample;
                    client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, fmt, None)?;
                    let cap: IAudioCaptureClient = client.GetService()?;
                    client.Start()?;
                    let mut lvl = 0.0f32;
                    loop {
                        std::thread::sleep(Duration::from_millis(20));
                        if !a.wanted() {
                            client.Stop()?;
                            while !a.wanted() {
                                std::thread::sleep(Duration::from_millis(300));
                            }
                            client.Start()?;
                        }
                        let (mut sum, mut cnt) = (0.0f64, 0usize);
                        while cap.GetNextPacketSize()? > 0 {
                            let mut data = std::ptr::null_mut();
                            let mut frames = 0u32;
                            let mut flags = 0u32;
                            cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                            let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                            if !silent && bits == 32 && !data.is_null() {
                                let s = std::slice::from_raw_parts(data as *const f32, frames as usize * ch);
                                for v in s {
                                    sum += (*v as f64) * (*v as f64);
                                }
                            }
                            cnt += frames as usize * ch;
                            cap.ReleaseBuffer(frames)?;
                        }
                        let rms = if cnt > 0 { (sum / cnt as f64).sqrt() as f32 } else { 0.0 };
                        let db = 20.0 * (rms + 1e-9).log10();
                        let target = ((db + 48.0) / 40.0).clamp(0.0, 1.0);
                        lvl += (target - lvl) * if target > lvl { 0.6 } else { 0.12 };
                        let mx = {
                            let mut l = levels.lock().unwrap();
                            if slot < l.len() {
                                l[slot] = lvl;
                            }
                            l.iter().cloned().fold(0.0, f32::max)
                        };
                        a.set(mx);
                    }
                })();
                let _ = r;
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }

    const GW: usize = 8;
    const GH: usize = 6;
    const SUB: usize = 4;

    /// Downscale the primary screen with GDI HALFTONE into a 32x24 bitmap, average to 8x6.
    pub fn start_screen(s: Arc<Screen>) {
        std::thread::spawn(move || unsafe {
            let (bw, bh) = ((GW * SUB) as i32, (GH * SUB) as i32);
            loop {
                if !s.wanted() {
                    std::thread::sleep(Duration::from_millis(400));
                    continue;
                }
                let scr = GetDC(None);
                let w = GetSystemMetrics(SM_CXSCREEN);
                let h = GetSystemMetrics(SM_CYSCREEN);
                let mem = CreateCompatibleDC(Some(scr));
                let bmp = CreateCompatibleBitmap(scr, bw, bh);
                let old = SelectObject(mem, bmp.into());
                SetStretchBltMode(mem, HALFTONE);
                let _ = SetBrushOrgEx(mem, 0, 0, None);
                let _ = StretchBlt(mem, 0, 0, bw, bh, Some(scr), 0, 0, w, h, SRCCOPY);
                let mut bi = BITMAPINFO::default();
                bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.bmiHeader.biWidth = bw;
                bi.bmiHeader.biHeight = -bh;
                bi.bmiHeader.biPlanes = 1;
                bi.bmiHeader.biBitCount = 32;
                bi.bmiHeader.biCompression = BI_RGB.0;
                let mut buf = vec![0u8; (bw * bh * 4) as usize];
                GetDIBits(mem, bmp, 0, bh as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(mem);
                ReleaseDC(None, scr);

                let mut px = vec![[0f32; 3]; GW * GH];
                for gy in 0..GH {
                    for gx in 0..GW {
                        let mut acc = [0f32; 3];
                        for sy in 0..SUB {
                            for sx in 0..SUB {
                                let o = (((gy * SUB + sy) * GW * SUB) + gx * SUB + sx) * 4;
                                acc[0] += buf[o + 2] as f32;
                                acc[1] += buf[o + 1] as f32;
                                acc[2] += buf[o] as f32;
                            }
                        }
                        let n = (SUB * SUB) as f32;
                        let c = [acc[0] / n, acc[1] / n, acc[2] / n];
                        let mx = c[0].max(c[1]).max(c[2]) + 1e-3;
                        let mn = c[0].min(c[1]).min(c[2]);
                        let gain = (255.0 / mx).min(1.6) * (mx / 255.0).sqrt();
                        px[gy * GW + gx] = [0, 1, 2].map(|i| ((c[i] + (c[i] - mn) * 0.6) * gain).clamp(0.0, 255.0));
                    }
                }
                {
                    let mut g = s.grid.lock().unwrap();
                    let smoothed = match g.as_ref() {
                        Some(prev) => prev.px.iter().zip(&px).map(|(a, b)| [0, 1, 2].map(|i| a[i] * 0.6 + b[i] * 0.4)).collect(),
                        None => px,
                    };
                    *g = Some(Arc::new(Grid { w: GW, h: GH, px: smoothed }));
                }
                std::thread::sleep(Duration::from_millis(66));
            }
        });
    }
}
