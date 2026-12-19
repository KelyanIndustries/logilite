//! Appareils pris en charge. Un appareil = un fichier dans ce dossier, plus
//! une ligne dans `MODELS`. Voir docs/AJOUTER_UN_APPAREIL.md.
//!
//! Rien n'est écrit dans la mémoire permanente : débrancher l'appareil annule tout.
pub mod diagnostic;
mod g213;
mod g29;
mod g502_hero;

use crate::{
    config::{Config, Light},
    hid::{self, Device},
};
use std::io;

/// Tous les modèles connus. Le premier de chaque type sert d'exemple dans la
/// fenêtre de réglages quand aucun appareil de ce type n'est branché.
pub const MODELS: &[&Model] = &[&g502_hero::MODEL, &g213::MODEL, &g29::MODEL];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Mouse, Keyboard, Wheel }

pub struct Model {
    /// Identifiant USB du produit (le fabricant est toujours 046D).
    pub pid: u16,
    pub name: &'static str,
    pub kind: Kind,
    /// Boutons réglables d'une souris. Les boutons 1 à 5 restent normaux.
    pub buttons: &'static [Button],
    pub lights: &'static [Zone],
    /// Remplace tout le réglage standard, pour un appareil qui ne parle pas
    /// HID++ 2.0. Renvoie false si l'appareil est absent.
    pub custom: Option<fn(&Config) -> io::Result<bool>>,
}

pub struct Button {
    /// Numéro donné par `logilite --boutons`, de 6 à 16. Clé : bouton<numéro>.
    pub number: u8,
    pub label: &'static str,
}

/// Zone lumineuse (fonction HID++ 8070).
pub struct Zone {
    /// Clé du fichier de réglages. Deux modèles peuvent partager la même.
    pub key: &'static str,
    pub label: &'static str,
    /// Valeur si la clé est absente du fichier.
    pub default: &'static str,
    /// Numéro de la zone dans l'appareil.
    pub id: u8,
    /// Les 5 zones du mode « 5 zones », ou vide si l'appareil n'en a pas.
    pub parts: &'static [u8],
}

const INDICATOR: u16 = 0x1300;
const DPI: u16 = 0x2201;
const RATE: u16 = 0x8060;
const LEDS: u16 = 0x8070;
const ONBOARD: u16 = 0x8100;
pub const SPY: u16 = 0x8110;

/// Modèles branchés, un seul par type.
pub fn connected() -> Vec<&'static Model> {
    let pids = hid::pids();
    let mut found: Vec<&Model> = vec![];
    for m in MODELS {
        if pids.contains(&m.pid) && !found.iter().any(|f| f.kind == m.kind) { found.push(m); }
    }
    found
}

/// Modèle branché de ce type, sinon le premier de la liste.
pub fn model(kind: Kind) -> &'static Model {
    connected().into_iter().find(|m| m.kind == kind).unwrap_or_else(|| MODELS.iter().find(|m| m.kind == kind).unwrap())
}

pub fn open_mouse() -> io::Result<Option<Device>> {
    match connected().iter().find(|m| m.kind == Kind::Mouse) {
        Some(m) => Device::open(m.pid),
        None => Ok(None),
    }
}

/// Toutes les zones lumineuses connues, une seule fois par clé.
pub fn all_lights() -> Vec<&'static Zone> {
    let mut all: Vec<&Zone> = vec![];
    for z in MODELS.iter().flat_map(|m| m.lights) {
        if !all.iter().any(|a| a.key == z.key) { all.push(z); }
    }
    all
}

/// Change le DPI et l'affiche sur les voyants de la souris, si elle en a.
pub fn set_dpi(d: &Device, c: &Config, dpi: u16) -> io::Result<()> {
    let [h, l] = dpi.to_be_bytes();
    d.call(DPI, 3, &[0, h, l])?;
    // Un voyant qui refuse ne doit pas empêcher de changer le DPI.
    if let (true, Some(level)) = (d.has(INDICATOR), dpi_level(&c.dpi, dpi)) { let _ = show_level(d, level); }
    Ok(())
}

/// Niveau à afficher, de 1 à 5 ; None si ce DPI n'est pas dans la liste.
fn dpi_level(list: &[u16], dpi: u16) -> Option<u8> {
    list.iter().position(|d| *d == dpi).map(|i| (i + 1).min(5) as u8)
}

/// Les commandes viennent de libratbag (MIT) ; niveaux vérifiés sur une G502 HERO.
fn show_level(d: &Device, level: u8) -> io::Result<()> {
    for led in 0..d.call(INDICATOR, 0, &[])?[0] {
        if d.call(INDICATOR, 1, &[led])?[1] != 2 { continue; } // 2 : voyant de DPI
        d.call(INDICATOR, 3, &[1])?; // piloté par le PC
        d.call(INDICATOR, 5, &[led, 0, 2, 0, level])?; // 2 : allumé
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
            let mut a = [0u8; 13]; // zone, effet, 10 paramètres, persistance (0 = volatile)
            a[0] = zone;
            a[1] = effect;
            a[2..2 + params.len()].copy_from_slice(&params);
            return d.call(LEDS, 3, &a).map(drop);
        }
    }
    Err(io::Error::other("effet lumineux non pris en charge"))
}

/// Les boutons 1 à 5 restent normaux ; les autres ne font que nous prévenir.
fn spy_buttons(d: &Device) -> io::Result<()> {
    let mut map = [0u8; 16];
    map[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
    d.call(SPY, 4, &map)?;
    d.call(SPY, 1, &[]).map(drop)
}

impl Model {
    /// Applique les réglages ; false si l'appareil est absent.
    pub fn apply(&self, c: &Config, dpi: u16) -> io::Result<bool> {
        if let Some(f) = self.custom { return f(c); }
        let Some(d) = Device::open(self.pid)? else { return Ok(false) };
        if self.kind == Kind::Mouse {
            if d.has(ONBOARD) { d.call(ONBOARD, 1, &[2])?; } // mode piloté par le PC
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

/// Rend la main à la mémoire interne des appareils.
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

    /// Vérifie chaque fiche : une erreur ici dit quoi corriger.
    #[test]
    fn models_are_valid() {
        for (i, m) in MODELS.iter().enumerate() {
            let n = m.name;
            assert!(MODELS[..i].iter().all(|o| o.pid != m.pid), "{n} : pid déjà utilisé");
            assert!(m.buttons.is_empty() || m.kind == Kind::Mouse, "{n} : boutons réservés aux souris");
            for (j, b) in m.buttons.iter().enumerate() {
                assert!((6..=16).contains(&b.number), "{n} : bouton {} hors de 6 à 16", b.number);
                assert!(m.buttons[..j].iter().all(|o| o.number != b.number), "{n} : bouton {} en double", b.number);
            }
            assert!(m.lights.len() <= 4, "{n} : la fenêtre affiche 4 zones au plus par appareil");
            for (j, z) in m.lights.iter().enumerate() {
                assert!(z.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{n} : clé « {} »", z.key);
                assert!(m.lights[..j].iter().all(|o| o.key != z.key), "{n} : clé {} en double", z.key);
                assert!(matches!(z.parts.len(), 0 | 5), "{n} : parts doit avoir 0 ou 5 zones");
                assert!(crate::config::parse(&format!("{} = {}", z.key, z.default)).is_ok(), "{n} : défaut de {} invalide", z.key);
                let first = all_lights().into_iter().find(|o| o.key == z.key).unwrap();
                assert_eq!(first.default, z.default, "{n} : {} a un autre défaut ailleurs", z.key);
            }
        }
        for k in [Kind::Mouse, Kind::Keyboard, Kind::Wheel] { assert!(MODELS.iter().any(|m| m.kind == k)); }
    }
}
