//! Description du matériel branché, pour ajouter un appareil.
//! Le rapport ne fait que lire et ne contient aucun numéro de série.
use super::*;
use std::fmt::Write;

/// Fonctions HID++ courantes. « oui » : logilite sait s'en servir.
const FEATURES: [(u16, &str, bool); 28] = [
    (0x0001, "liste des fonctions", true),
    (0x0003, "version du micrologiciel", false),
    (0x0005, "nom et type", true),
    (0x1000, "batterie", false),
    (0x1001, "tension de batterie", false),
    (0x1004, "batterie unifiée", false),
    (INDICATOR, "voyants (DPI…)", true),
    (0x1B04, "touches reprogrammables", false),
    (0x1D4B, "état sans fil", false),
    (0x2110, "SmartShift", false),
    (0x2121, "molette haute résolution", false),
    (DPI, "DPI", true),
    (0x2202, "DPI étendu", false),
    (0x8010, "touches G", false),
    (0x8020, "touches M", false),
    (0x8030, "touche MR", false),
    (0x8040, "luminosité", false),
    (RATE, "fréquence", true),
    (0x8061, "fréquence étendue", false),
    (LEDS, "éclairage par zones", true),
    (0x8071, "éclairage RGB", false),
    (0x8080, "éclairage par touche v1", false),
    (0x8081, "éclairage par touche v2", false),
    (0x8090, "mode", false),
    (ONBOARD, "profils internes", true),
    (SPY, "boutons de souris", true),
    (0x8120, "axes", false),
    (0x8123, "retour de force", false),
];

pub fn report() -> String {
    let mut o = format!("logilite {} : diagnostic du matériel\n", env!("CARGO_PKG_VERSION"));
    let pids = hid::pids();
    if pids.is_empty() { o += "\nAucun appareil Logitech branché en USB.\n"; }
    for pid in pids {
        let known = MODELS.iter().find(|m| m.pid == pid).map_or("pas encore pris en charge", |m| m.name);
        let _ = writeln!(o, "\n== Appareil 046D:{pid:04X} ({known}) ==\nInterfaces HID (page:usage, octets entrée/sortie/fonction) :");
        for [usage, page, input, output, feature] in hid::capabilities(pid) {
            let _ = writeln!(o, "  {page:04X}:{usage:04X}  {input}/{output}/{feature}");
        }
        match Device::open(pid) {
            Ok(Some(d)) => if let Err(e) = describe(&d, &mut o) { let _ = writeln!(o, "Lecture interrompue : {e}"); },
            Ok(None) => o += "HID++ 2.0 : non (pas d'interface à messages longs)\n",
            Err(e) => { let _ = writeln!(o, "HID++ 2.0 : pas de réponse ({e})"); }
        }
    }
    o
}

fn describe(d: &Device, o: &mut String) -> io::Result<()> {
    if d.has(0x0005) {
        let len = d.call(0x0005, 0, &[])?[0] as usize;
        let mut name = vec![];
        while name.len() < len { name.extend(d.call(0x0005, 1, &[name.len() as u8])?); }
        let _ = writeln!(o, "Nom : {}", String::from_utf8_lossy(&name[..len]));
    }
    *o += "HID++ 2.0 : oui. Fonctions :\n";
    for f in d.features().iter().skip(1) {
        let (what, used) = FEATURES.iter().find(|k| k.0 == *f).map_or(("?", false), |k| (k.1, k.2));
        let _ = writeln!(o, "  {f:04X}  {what}{}", if used { "  [géré par logilite]" } else { "" });
    }
    if d.has(DPI) {
        let r = d.call(DPI, 1, &[0])?;
        let v: Vec<u16> = r[1..15].chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).take_while(|v| *v != 0).collect();
        let list: Vec<String> = v.iter().map(|v| if *v > 0xE000 { format!("(par pas de {})", v - 0xE000) } else { v.to_string() }).collect();
        let _ = writeln!(o, "DPI possibles : {} ; actuel : {}", list.join(" "), get_dpi(d)?);
    }
    if d.has(SPY) { let _ = writeln!(o, "Boutons : {}", d.call(SPY, 0, &[])?[0]); }
    if d.has(LEDS) {
        *o += "Zones lumineuses (effets : 0 éteint, 1 fixe, 3 cycle, 10 respiration) :\n";
        for zone in 0..d.call(LEDS, 0, &[])?[0] {
            let r = d.call(LEDS, 1, &[zone])?;
            let mut effects = vec![];
            for e in 0..r[3] {
                let r = d.call(LEDS, 2, &[zone, e])?;
                effects.push(u16::from_be_bytes([r[2], r[3]]).to_string());
            }
            let _ = writeln!(o, "  zone {zone}, emplacement {}, effets {}", u16::from_be_bytes([r[1], r[2]]), effects.join(" "));
        }
    }
    Ok(())
}

/// Affiche pendant 30 s le numéro de chaque bouton pressé, pris en charge ou non.
pub fn buttons() -> io::Result<()> {
    for pid in hid::pids() {
        let Ok(Some(d)) = Device::open(pid) else { continue };
        if !d.has(SPY) { continue; }
        println!("Souris 046D:{pid:04X} : appuie sur chaque bouton (30 secondes).");
        if d.has(ONBOARD) { d.call(ONBOARD, 1, &[2])?; }
        let result = spy_buttons(&d).and_then(|_| listen(&d));
        let _ = d.call(SPY, 2, &[]);
        if d.has(ONBOARD) { let _ = d.call(ONBOARD, 1, &[1]); }
        println!("Terminé.");
        return result;
    }
    println!("Aucune souris compatible (il faut la fonction HID++ 8110).");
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
            if now & !held & 1 << b != 0 { println!("  bouton {}", b + 1); }
        }
        held = now;
    }
}
