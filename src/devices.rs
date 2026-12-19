//! Traduction des réglages en commandes pour chaque appareil. Rien n'est écrit
//! dans la mémoire permanente : débrancher l'appareil annule tout.
use crate::{
    config::{Config, Light},
    hid::{self, Device},
};
use std::io;

pub const MOUSE: u16 = 0xC08B;
pub const KEYBOARD: u16 = 0xC336;
pub const WHEEL: u16 = 0xC24F;

const DPI: u16 = 0x2201;
const RATE: u16 = 0x8060;
const LEDS: u16 = 0x8070;
const ONBOARD: u16 = 0x8100;
pub const SPY: u16 = 0x8110;

pub fn set_dpi(d: &Device, dpi: u16) -> io::Result<()> {
    let [h, l] = dpi.to_be_bytes();
    d.call(DPI, 3, &[0, h, l]).map(drop)
}

pub fn get_dpi(d: &Device) -> io::Result<u16> {
    d.call(DPI, 2, &[0]).map(|r| u16::from_be_bytes([r[1], r[2]]))
}

fn set_light(d: &Device, zone: u8, light: &Light) -> io::Result<()> {
    let (id, params): (u16, Vec<u8>) = match light {
        Light::Off | Light::Zones(_) => (0, vec![]),
        Light::Fixed([r, g, b]) => (1, vec![*r, *g, *b]),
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
            let mut a = [0u8; 13]; // zone, effet, 10 paramètres, persistance (0 = volatile)
            a[0] = zone;
            a[1] = effect;
            a[2..2 + params.len()].copy_from_slice(&params);
            return d.call(LEDS, 3, &a).map(drop);
        }
    }
    Err(io::Error::other("effet lumineux non pris en charge"))
}

pub fn apply_mouse(d: &Device, c: &Config, dpi: u16) -> io::Result<()> {
    d.call(ONBOARD, 1, &[2])?; // mode piloté par le PC
    // Boutons 1 à 5 normaux ; les autres ne font que nous prévenir.
    let mut map = [0u8; 16];
    map[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
    d.call(SPY, 4, &map)?;
    d.call(SPY, 1, &[])?;
    d.call(RATE, 2, &[(1000 / c.rate) as u8])?;
    set_dpi(d, dpi)?;
    d.call(LEDS, 8, &[1, 1])?;
    set_light(d, 0, &c.mouse_dpi)?;
    set_light(d, 1, &c.mouse_logo)
}

pub fn apply_keyboard(d: &Device, c: &Config) -> io::Result<()> {
    d.call(LEDS, 8, &[1, 1])?;
    match &c.keyboard {
        Light::Zones(z) => (1u8..).zip(z).try_for_each(|(i, rgb)| set_light(d, i, &Light::Fixed(*rgb))),
        l => set_light(d, 0, l),
    }
}

/// Angle de rotation du volant ; false s'il est débranché.
pub fn apply_wheel(c: &Config) -> io::Result<bool> {
    let [l, h] = c.wheel.to_le_bytes();
    hid::write_raw(WHEEL, &[0, 0xF8, 0x81, l, h, 0, 0, 0])
}

/// Rend la main à la mémoire interne des appareils.
pub fn release() {
    if let Ok(Some(d)) = Device::open(MOUSE) {
        let _ = d.call(SPY, 2, &[]);
        let _ = d.call(LEDS, 8, &[0, 0]);
        let _ = d.call(ONBOARD, 1, &[1]);
    }
    if let Ok(Some(d)) = Device::open(KEYBOARD) {
        let _ = d.call(LEDS, 8, &[0, 0]);
    }
}
