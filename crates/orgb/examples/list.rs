use orgb::Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut c = Client::connect("127.0.0.1:6742", "orgb-list")?;
    println!("protocol {}", c.protocol);
    for d in c.controllers()? {
        let active = d.active().map(|m| m.name.clone()).unwrap_or_default();
        println!("[{}] {} | type {} | {} LEDs | active: {}", d.index, d.name, d.device_type, d.led_count(), active);
        for z in &d.zones {
            println!("     zone {} '{}' {} LEDs (min {} max {})", z.index, z.name, z.leds_count, z.leds_min, z.leds_max);
        }
        let modes: Vec<_> = d.modes.iter().map(|m| format!("{}({:?})", m.name, m.color_mode)).collect();
        println!("     modes: {}", modes.join(", "));
    }
    let t = std::time::Instant::now();
    for _ in 0..20 { c.sync()?; }
    println!("sync round-trip avg {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 20.0);
    Ok(())
}
