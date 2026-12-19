//! Supported devices. One device = one file in this folder, plus one line in
//! `MODELS`. See docs/ADDING_A_DEVICE.md.
//!
//! Nothing is written to permanent memory: unplugging a device undoes everything.
pub mod diagnostic;
mod g213;
mod g29;
mod g502_hero;

use crate::{
    config::{Config, Light},
    hid::{self, Device},
    lang::{tr, Text},
};
use std::io;

/// All known models. The first of each kind is the one shown in the settings
/// window when no device of that kind is connected.
pub const MODELS: &[&Model] = &[&g502_hero::MODEL, &g213::MODEL, &g29::MODEL];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Mouse, Keyboard, Wheel }

pub struct Model {
    /// USB product ID (the vendor is always 046D).
    pub pid: u16,
    pub name: &'static str,
    pub kind: Kind,
    /// Configurable mouse buttons. Buttons 1 to 5 keep their normal role.
    pub buttons: &'static [Button],
    pub lights: &'static [Zone],
    /// Replaces the standard code, for a device that does not speak HID++ 2.0.
    /// Returns false if the device is missing.
    pub custom: Option<fn(&Config) -> io::Result<bool>>,
}

pub struct Button {
    /// Number printed by `logilite --buttons`, 6 to 16. Key: button<number>.
    pub number: u8,
    /// English, then French.
    pub label: Text,
}

/// Light zone (HID++ feature 8070).
pub struct Zone {
    /// Key in the settings file. Models may share the same one.
    pub key: &'static str,
    /// English, then French.
    pub label: Text,
    /// Value when the key is not in the file.
    pub default: &'static str,
    /// Zone number in the device.
    pub id: u8,
    /// The 5 zones of the "5 zones" mode, or empty if the device has none.
    pub parts: &'static [u8],
}

const INDICATOR: u16 = 0x1300;
const DPI: u16 = 0x2201;
const RATE: u16 = 0x8060;
const LEDS: u16 = 0x8070;
const ONBOARD: u16 = 0x8100;
pub const SPY: u16 = 0x8110;

/// Connected models, one per kind.
pub fn connected() -> Vec<&'static Model> {
    let pids = hid::pids();
    let mut found: Vec<&Model> = vec![];
    for m in MODELS {
        if pids.contains(&m.pid) && !found.iter().any(|f| f.kind == m.kind) { found.push(m); }
    }
    found
}

/// Connected model of this kind, or the first one in the list.
pub fn model(kind: Kind) -> &'static Model {
    connected().into_iter().find(|m| m.kind == kind).unwrap_or_else(|| MODELS.iter().find(|m| m.kind == kind).unwrap())
}

pub fn open_mouse() -> io::Result<Option<Device>> {
    match connected().iter().find(|m| m.kind == Kind::Mouse) {
        Some(m) => Device::open(m.pid),
        None => Ok(None),
    }
}

/// All known light zones, once per key.
pub fn all_lights() -> Vec<&'static Zone> {
    let mut all: Vec<&Zone> = vec![];
    for z in MODELS.iter().flat_map(|m| m.lights) {
        if !all.iter().any(|a| a.key == z.key) { all.push(z); }
    }
    all
}

/// Sets the DPI and shows it on the mouse indicator lights, if any.
pub fn set_dpi(d: &Device, c: &Config, dpi: u16) -> io::Result<()> {
    let [h, l] = dpi.to_be_bytes();
    d.call(DPI, 3, &[0, h, l])?;
    // A failing indicator must not prevent the DPI change.
    if let (true, Some(level)) = (d.has(INDICATOR), dpi_level(&c.dpi, dpi)) { let _ = show_level(d, level); }
    Ok(())
}

/// Level to show, 1 to 5; None if this DPI is not in the list.
fn dpi_level(list: &[u16], dpi: u16) -> Option<u8> {
    list.iter().position(|d| *d == dpi).map(|i| (i + 1).min(5) as u8)
}

/// Commands documented by libratbag (MIT); a G502 HERO accepts levels 1 to 5.
fn show_level(d: &Device, level: u8) -> io::Result<()> {
    for led in 0..d.call(INDICATOR, 0, &[])?[0] {
        if d.call(INDICATOR, 1, &[led])?[1] != 2 { continue; } // 2: DPI indicator
        d.call(INDICATOR, 3, &[1])?; // controlled by the PC
        d.call(INDICATOR, 5, &[led, 0, 2, 0, level])?; // 2: on
    }
    Ok(())
}

pub fn get_dpi(d: &Device) -> io::Result<u16> {
    d.call(DPI, 2, &[0]).map(|r| u16::from_be_bytes([r[1], r[2]]))
}

fn set_light(d: &Device, zone: u8, light: &Light) -> io::Result<()> {
    let (id, params): (u16, Vec<u8>) = match light {
        Light::Off => (0, vec![]),
        Light::Fixed([r, g, b]) | Light::Zones([[r, g, b], ..]) => (1, vec![*r, *g, *b]),
        Light::Cycle(p) => {
            let [h, l] = p.to_be_bytes();
            (3, vec![0, 0, 0, 0, 0, h, l, 100])
        }
        Light::Breathe([r, g, b], p) => {
            let [h, l] = p.to_be_bytes();
            (10, vec![*r, *g, *b, h, l, 0, 100])
        }
    };
    let count = d.call(LEDS, 1, &[zone])?[3];
    for effect in 0..count {
        let r = d.call(LEDS, 2, &[zone, effect])?;
        if u16::from_be_bytes([r[2], r[3]]) == id {
            let mut a = [0u8; 13]; // zone, effect, 10 parameters, persistence (0 = volatile)
            a[0] = zone;
            a[1] = effect;
            a[2..2 + params.len()].copy_from_slice(&params);
            return d.call(LEDS, 3, &a).map(drop);
        }
    }
    Err(io::Error::other(tr(("lighting effect not supported", "effet lumineux non pris en charge"))))
}

/// Buttons 1 to 5 stay normal; the others only notify us.
fn spy_buttons(d: &Device) -> io::Result<()> {
    let mut map = [0u8; 16];
    map[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
    d.call(SPY, 4, &map)?;
    d.call(SPY, 1, &[]).map(drop)
}

impl Model {
    /// Applies the settings; false if the device is missing.
    pub fn apply(&self, c: &Config, dpi: u16) -> io::Result<bool> {
        if let Some(f) = self.custom { return f(c); }
        let Some(d) = Device::open(self.pid)? else { return Ok(false) };
        if self.kind == Kind::Mouse {
            if d.has(ONBOARD) { d.call(ONBOARD, 1, &[2])?; } // PC-controlled mode
            if !self.buttons.is_empty() { spy_buttons(&d)?; }
            if d.has(RATE) { d.call(RATE, 2, &[(1000 / c.rate) as u8])?; }
            set_dpi(&d, c, dpi)?;
        }
        if !self.lights.is_empty() { d.call(LEDS, 8, &[1, 1])?; }
        for z in self.lights {
            match c.light(z.key) {
                Light::Zones(colors) if !z.parts.is_empty() => {
                    for (part, rgb) in z.parts.iter().zip(colors) { set_light(&d, *part, &Light::Fixed(*rgb))?; }
                }
                l => set_light(&d, z.id, l)?,
            }
        }
        Ok(true)
    }
}

/// Hands control back to the devices' onboard memory.
pub fn release() {
    for m in connected() {
        if m.custom.is_some() { continue; }
        let Ok(Some(d)) = Device::open(m.pid) else { continue };
        if !m.buttons.is_empty() { let _ = d.call(SPY, 2, &[]); }
        if !m.lights.is_empty() { let _ = d.call(LEDS, 8, &[0, 0]); }
        if d.has(INDICATOR) { let _ = d.call(INDICATOR, 3, &[0]); }
        if m.kind == Kind::Mouse && d.has(ONBOARD) { let _ = d.call(ONBOARD, 1, &[1]); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_levels() {
        let l = [1300, 2400, 3200, 6400];
        assert_eq!(l.map(|d| dpi_level(&l, d)), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!(dpi_level(&l, 800), None);
        assert_eq!(dpi_level(&[1, 2, 3, 4, 5, 6], 6), Some(5));
    }

    /// Checks every model: a failure here says what to fix.
    #[test]
    fn models_are_valid() {
        for (i, m) in MODELS.iter().enumerate() {
            let n = m.name;
            assert!(MODELS[..i].iter().all(|o| o.pid != m.pid), "{n}: pid already used");
            assert!(m.buttons.is_empty() || m.kind == Kind::Mouse, "{n}: only mice have buttons");
            for (j, b) in m.buttons.iter().enumerate() {
                assert!((6..=16).contains(&b.number), "{n}: button {} is not between 6 and 16", b.number);
                assert!(m.buttons[..j].iter().all(|o| o.number != b.number), "{n}: duplicate button {}", b.number);
            }
            assert!(m.lights.len() <= 4, "{n}: the window shows at most 4 lights per device");
            for (j, z) in m.lights.iter().enumerate() {
                assert!(z.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{n}: invalid key {:?}", z.key);
                assert!(m.lights[..j].iter().all(|o| o.key != z.key), "{n}: duplicate key {}", z.key);
                assert!(matches!(z.parts.len(), 0 | 5), "{n}: parts must have 0 or 5 zones");
                assert!(crate::config::parse(&format!("{} = {}", z.key, z.default)).is_ok(), "{n}: invalid default for {}", z.key);
                let first = all_lights().into_iter().find(|o| o.key == z.key).unwrap();
                assert_eq!(first.default, z.default, "{n}: {} has another default elsewhere", z.key);
            }
        }
        for k in [Kind::Mouse, Kind::Keyboard, Kind::Wheel] { assert!(MODELS.iter().any(|m| m.kind == k)); }
    }
}
