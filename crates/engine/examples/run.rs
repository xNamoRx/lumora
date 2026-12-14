use std::time::{Duration, Instant};

fn main() {
    let cfg = std::env::args().nth(1).expect("config path");
    let secs: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    // OpenRGB.exe: 3rd argument or OPENRGB_EXE (only used when no OpenRGB server is running yet)
    let exe = std::env::args().nth(3).or_else(|| std::env::var("OPENRGB_EXE").ok()).map(std::path::PathBuf::from);
    let e = engine::Engine::new(cfg.into(), exe, |s| eprintln!("[log] {s}"));
    let t = Instant::now();
    e.start();
    println!("started in {:.1}s", t.elapsed().as_secs_f32());
    std::thread::sleep(Duration::from_secs(secs / 2));
    let st = e.state_json();
    println!("engine={} effect={}", st["engine"], st["effect"]);
    for d in st["device_list"].as_array().unwrap() { println!("  {} {} {}", d["name"], d["leds"], d["status"]); }
    println!("parts: {}", st["segments"].as_array().unwrap().iter().map(|s| format!("{}:{}", s["id"].as_str().unwrap(), s["leds"])).collect::<Vec<_>>().join(", "));
    std::thread::sleep(Duration::from_secs(secs / 2));
    e.stop_workers();
    println!("stopped");
}
