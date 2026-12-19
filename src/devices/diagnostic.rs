//! Describes the connected hardware, to help add a device. The report only
//! reads, contains no serial number, and is always in English for pull requests.
use super::*;
use std::fmt::Write;

/// Common HID++ features; true if logilite uses them.
const FEATURES: [(u16, &str, bool); 28] = [
    (0x0001, "feature list", true),
    (0x0003, "firmware version", false),
    (0x0005, "name and type", true),
    (0x1000, "battery", false),
    (0x1001, "battery voltage", false),
    (0x1004, "unified battery", false),
    (INDICATOR, "indicator lights (DPI…)", true),
    (0x1B04, "reprogrammable keys", false),
    (0x1D4B, "wireless status", false),
    (0x2110, "SmartShift", false),
    (0x2121, "high-resolution wheel", false),
    (DPI, "DPI", true),
    (0x2202, "extended DPI", false),
    (0x8010, "G keys", false),
    (0x8020, "M keys", false),
    (0x8030, "MR key", false),
    (0x8040, "brightness", false),
    (RATE, "polling rate", true),
    (0x8061, "extended polling rate", false),
    (LEDS, "zone lighting", true),
    (0x8071, "RGB lighting", false),
    (0x8080, "per-key lighting v1", false),
    (0x8081, "per-key lighting v2", false),
    (0x8090, "mode", false),
    (ONBOARD, "onboard profiles", true),
    (SPY, "mouse buttons", true),
    (0x8120, "axes", false),
    (0x8123, "force feedback", false),
];

pub fn report() -> String {
    let mut o = format!("logilite {}: hardware diagnostic\n", env!("CARGO_PKG_VERSION"));
    let pids = hid::pids();
    if pids.is_empty() { o += "\nNo Logitech device connected over USB.\n"; }
    for pid in pids {
        let known = MODELS.iter().find(|m| m.pid == pid).map_or("not supported yet", |m| m.name);
        let _ = writeln!(o, "\n== Device 046D:{pid:04X} ({known}) ==\nHID interfaces (page:usage, input/output/feature bytes):");
        for [usage, page, input, output, feature] in hid::capabilities(pid) {
            let _ = writeln!(o, "  {page:04X}:{usage:04X}  {input}/{output}/{feature}");
        }
        match Device::open(pid) {
            Ok(Some(d)) => if let Err(e) = describe(&d, &mut o) { let _ = writeln!(o, "Reading stopped: {e}"); },
            Ok(None) => o += "HID++ 2.0: no (no long-message interface)\n",
            Err(e) => { let _ = writeln!(o, "HID++ 2.0: no reply ({e})"); }
        }
    }
    o
}

fn describe(d: &Device, o: &mut String) -> io::Result<()> {
    if d.has(0x0005) {
        let len = d.call(0x0005, 0, &[])?[0] as usize;
        let mut name = vec![];
        while name.len() < len { name.extend(d.call(0x0005, 1, &[name.len() as u8])?); }
        let _ = writeln!(o, "Name: {}", String::from_utf8_lossy(&name[..len]));
    }
    *o += "HID++ 2.0: yes. Features:\n";
    for f in d.features().iter().skip(1) {
        let (what, used) = FEATURES.iter().find(|k| k.0 == *f).map_or(("?", false), |k| (k.1, k.2));
        let _ = writeln!(o, "  {f:04X}  {what}{}", if used { "  [used by logilite]" } else { "" });
    }
    if d.has(DPI) {
        let r = d.call(DPI, 1, &[0])?;
        let v: Vec<u16> = r[1..15].chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).take_while(|v| *v != 0).collect();
        let list: Vec<String> = v.iter().map(|v| if *v > 0xE000 { format!("(in steps of {})", v - 0xE000) } else { v.to_string() }).collect();
        let _ = writeln!(o, "DPI range: {}; current: {}", list.join(" "), get_dpi(d)?);
    }
    if d.has(SPY) { let _ = writeln!(o, "Buttons: {}", d.call(SPY, 0, &[])?[0]); }
    if d.has(LEDS) {
        *o += "Light zones (effects: 0 off, 1 fixed, 3 cycle, 10 breathing):\n";
        for zone in 0..d.call(LEDS, 0, &[])?[0] {
            let r = d.call(LEDS, 1, &[zone])?;
            let mut effects = vec![];
            for e in 0..r[3] {
                let r = d.call(LEDS, 2, &[zone, e])?;
                effects.push(u16::from_be_bytes([r[2], r[3]]).to_string());
            }
            let _ = writeln!(o, "  zone {zone}, location {}, effects {}", u16::from_be_bytes([r[1], r[2]]), effects.join(" "));
        }
    }
    Ok(())
}

/// Prints the number of each button pressed for 30 s, supported mouse or not.
pub fn buttons() -> io::Result<()> {
    for pid in hid::pids() {
        let Ok(Some(d)) = Device::open(pid) else { continue };
        if !d.has(SPY) { continue; }
        println!("{}", t!("Mouse 046D:{pid:04X}: press each button (30 seconds).", "Souris 046D:{pid:04X} : appuie sur chaque bouton (30 secondes)."));
        if d.has(ONBOARD) { d.call(ONBOARD, 1, &[2])?; }
        let result = spy_buttons(&d).and_then(|_| listen(&d));
        let _ = d.call(SPY, 2, &[]);
        if d.has(ONBOARD) { let _ = d.call(ONBOARD, 1, &[1]); }
        println!("{}", tr(("Done.", "Terminé.")));
        return result;
    }
    println!("{}", tr(("No compatible mouse (HID++ feature 8110 is required).", "Aucune souris compatible (il faut la fonction HID++ 8110).")));
    Ok(())
}

fn listen(d: &Device) -> io::Result<()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut held = 0;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
        if left == 0 { return Ok(()); }
        let Some(e) = d.event(left)? else { continue };
        if Some(e[2]) != d.index(SPY) || e[3] != 0 { continue; }
        let now = u16::from_be_bytes([e[4], e[5]]);
        for b in 0..16 {
            if now & !held & 1 << b != 0 { println!("{}", t!("  button {}", "  bouton {}", b + 1)); }
        }
        held = now;
    }
}
