//! Fichier de réglages : %APPDATA%\logilite\logilite.conf
use crate::devices;
use std::{collections::BTreeMap, fs, io, path::PathBuf};

pub const DEFAULT: &str = include_str!("../logilite.conf");

#[derive(Clone, Debug, PartialEq)]
pub enum Light { Off, Fixed([u8; 3]), Zones([[u8; 3]; 5]), Cycle(u16), Breathe([u8; 3], u16) }

#[derive(Clone, Debug, PartialEq)]
pub enum Action { None, DpiUp, DpiDown, DpiCycle, Precision, ScrollLeft, ScrollRight, Keys(Vec<u16>) }

#[derive(Clone, Debug)]
pub struct Config {
    pub dpi: Vec<u16>,
    pub dpi_default: u16,
    pub dpi_precision: u16,
    pub rate: u16,
    /// Éclairage de chaque zone connue, par clé.
    pub lights: Vec<(&'static str, Light)>,
    pub buttons: [Action; 16],
    pub wheel: u16,
}

impl Config {
    pub fn light(&self, key: &str) -> &Light {
        self.lights.iter().find(|l| l.0 == key).map_or(&Light::Off, |l| &l.1)
    }
}

pub fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("logilite").join("logilite.conf")
}

/// Charge les réglages, en créant le fichier au premier lancement.
pub fn load() -> Result<Config, String> {
    let p = path();
    let text = match fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(p.parent().unwrap())
                .and_then(|_| fs::write(&p, DEFAULT))
                .map_err(|e| format!("{} : {e}", p.display()))?;
            DEFAULT.into()
        }
        Err(e) => return Err(format!("{} : {e}", p.display())),
    };
    parse(&text)
}

/// Remplace des valeurs dans le fichier, sans toucher au reste.
/// Rien n'est écrit si le résultat n'est pas valide.
pub fn save(edits: &[(String, String)]) -> Result<(), String> {
    let p = path();
    let old = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let new = edits.iter().fold(old.clone(), |t, (k, v)| replace(&t, k, v));
    parse(&new)?;
    if new == old { return Ok(()); }
    fs::write(&p, new).map_err(|e| e.to_string())
}

fn replace(text: &str, key: &str, value: &str) -> String {
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            let (body, note) = l.split_at(l.find('#').unwrap_or(l.len()));
            match body.split_once('=') {
                Some((k, v)) if k.trim_start_matches('\u{feff}').trim().to_lowercase() == key => {
                    found = true;
                    if v.trim().to_lowercase() == value.to_lowercase() { return l.into(); }
                    format!("{key} = {value}{}{note}", if note.is_empty() { "" } else { "  " })
                }
                _ => l.into(),
            }
        })
        .collect();
    if !found { out.push(format!("{key} = {value}")); }
    out.join("\n") + "\n"
}

fn num(s: &str, lo: u16, hi: u16) -> Result<u16, String> {
    s.trim().parse().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("« {s} » : nombre entre {lo} et {hi} attendu"))
}

fn dpi_value(s: &str) -> Result<u16, String> {
    let n = num(s, 100, 25600)?;
    if n % 50 == 0 { Ok(n) } else { Err(format!("DPI {n} : multiple de 50 attendu")) }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let mut map = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}').split('#').next().unwrap().trim();
        if line.is_empty() { continue; }
        let (k, v) = line.split_once('=').ok_or(format!("ligne {} : « = » attendu", i + 1))?;
        map.insert(k.trim().to_lowercase(), v.trim().to_lowercase());
    }
    let mut take = |k: &str, d: &str| map.remove(k).unwrap_or(d.into());

    let dpi = take("dpi", "1300").split(',').map(dpi_value).collect::<Result<Vec<_>, _>>()?;
    let first = dpi[0].to_string();
    let dpi_default = dpi_value(&take("dpi_defaut", &first))?;
    if !dpi.contains(&dpi_default) { return Err(format!("dpi_defaut {dpi_default} n'est pas dans la liste dpi")); }
    let rate = num(&take("frequence", "1000"), 125, 1000)?;
    if ![125, 250, 500, 1000].contains(&rate) { return Err("frequence : 125, 250, 500 ou 1000".into()); }
    let mut buttons = [const { Action::None }; 16];
    for n in 6..=16 { buttons[n - 1] = action(&take(&format!("bouton{n}"), "rien"))?; }
    let mut lights = vec![];
    for z in devices::all_lights() {
        let zones = devices::MODELS.iter().flat_map(|m| m.lights).any(|o| o.key == z.key && !o.parts.is_empty());
        lights.push((z.key, light(&take(z.key, z.default), zones)?));
    }
    let c = Config {
        dpi,
        dpi_default,
        rate,
        buttons,
        dpi_precision: dpi_value(&take("dpi_precision", &first))?,
        lights,
        wheel: num(&take("volant_rotation", "900"), 40, 900)?,
    };
    match map.keys().next() {
        Some(k) => Err(format!("réglage inconnu : {k}")),
        None => Ok(c),
    }
}

fn color(s: &str) -> Result<[u8; 3], String> {
    u32::from_str_radix(s, 16)
        .ok()
        .filter(|_| s.len() == 6)
        .map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
        .ok_or(format!("« {s} » : couleur RRVVBB attendue, sans #"))
}

fn light(s: &str, zones: bool) -> Result<Light, String> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let ms = |s: &str| num(s, 1000, u16::MAX);
    match w[..] {
        ["eteint"] => Ok(Light::Off),
        ["cycle", p] => Ok(Light::Cycle(ms(p)?)),
        ["respiration", c, p] => Ok(Light::Breathe(color(c)?, ms(p)?)),
        ["zones", a, b, c, d, e] if zones => Ok(Light::Zones([color(a)?, color(b)?, color(c)?, color(d)?, color(e)?])),
        [c] => Ok(Light::Fixed(color(c)?)),
        _ => Err(format!("éclairage non compris : « {s} »")),
    }
}

fn action(s: &str) -> Result<Action, String> {
    Ok(match s {
        "rien" => Action::None,
        "dpi+" => Action::DpiUp,
        "dpi-" => Action::DpiDown,
        "dpi_cycle" => Action::DpiCycle,
        "precision" => Action::Precision,
        "defile_gauche" => Action::ScrollLeft,
        "defile_droite" => Action::ScrollRight,
        _ => Action::Keys(s.split('+').map(|k| key(k.trim())).collect::<Result<_, _>>()?),
    })
}

fn key(s: &str) -> Result<u16, String> {
    if let Some(n) = s.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Ok(0x6F + n);
    }
    if let [c] = s.as_bytes() {
        if c.is_ascii_alphanumeric() { return Ok(c.to_ascii_uppercase() as u16); }
    }
    KEYS.iter().find(|k| k.0 == s).map(|k| k.1).ok_or(format!("action ou touche inconnue : « {s} »"))
}

const KEYS: [(&str, u16); 26] = [
    ("ctrl", 0xA2), ("maj", 0xA0), ("alt", 0xA4), ("win", 0x5B),
    ("entree", 0x0D), ("echap", 0x1B), ("tab", 0x09), ("espace", 0x20),
    ("suppr", 0x2E), ("retour", 0x08), ("inser", 0x2D), ("impr", 0x2C),
    ("debut", 0x24), ("fin", 0x23), ("page_haut", 0x21), ("page_bas", 0x22),
    ("gauche", 0x25), ("haut", 0x26), ("droite", 0x27), ("bas", 0x28),
    ("muet", 0xAD), ("volume_bas", 0xAE), ("volume_haut", 0xAF),
    ("lecture", 0xB3), ("piste_suivante", 0xB0), ("piste_precedente", 0xB1),
];

impl Action {
    /// Écriture de l'action dans le fichier de réglages.
    pub fn text(&self) -> String {
        match self {
            Action::None => "rien".into(),
            Action::DpiUp => "dpi+".into(),
            Action::DpiDown => "dpi-".into(),
            Action::DpiCycle => "dpi_cycle".into(),
            Action::Precision => "precision".into(),
            Action::ScrollLeft => "defile_gauche".into(),
            Action::ScrollRight => "defile_droite".into(),
            Action::Keys(k) => k.iter().map(|&k| key_name(k)).collect::<Vec<_>>().join("+"),
        }
    }
}

fn key_name(vk: u16) -> String {
    match KEYS.iter().find(|k| k.1 == vk) {
        Some(k) => k.0.into(),
        None if (0x70..=0x87).contains(&vk) => format!("f{}", vk - 0x6F),
        None => (vk as u8 as char).to_lowercase().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_is_valid() {
        let c = parse(DEFAULT).unwrap();
        assert_eq!(c.dpi, [1300, 2400, 3200, 6400]);
        assert_eq!((c.dpi_default, c.rate, c.wheel), (1300, 1000, 360));
        assert_eq!(c.buttons[7], Action::DpiUp);
    }

    #[test]
    fn rejects_bad_values() {
        for s in [
            "dpi = 1310", "dpi = 99999", "dpi", "dpi_defaut = 800", "frequence = 300", "inconnu = 1",
            "clavier = rouge", "clavier = ééé", "bouton6 = ctrl+zz", "souris_logo = zones 0 0 0 0 0",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn parses_lights_and_keys() {
        let c = parse("clavier = zones FF0000 00ff00 0000ff 000000 ffffff\nbouton9 = ctrl+maj+f13 # note").unwrap();
        assert_eq!(*c.light("clavier"), Light::Zones([[255, 0, 0], [0, 255, 0], [0, 0, 255], [0; 3], [255; 3]]));
        assert_eq!(c.buttons[8], Action::Keys(vec![0xA2, 0xA0, 0x7C]));
    }

    #[test]
    fn actions_round_trip() {
        for s in ["rien", "dpi+", "dpi-", "dpi_cycle", "precision", "defile_gauche", "defile_droite", "ctrl+maj+a", "win+7", "f1", "f24"] {
            assert_eq!(action(s).unwrap().text(), s);
        }
        for (name, _) in KEYS { assert_eq!(action(name).unwrap().text(), name); }
    }

    #[test]
    fn replaces_only_the_key() {
        assert_eq!(replace("# clavier = x\nclavier = a # b\ndpi = 800\n", "clavier", "c"), "# clavier = x\nclavier = c  # b\ndpi = 800\n");
        assert_eq!(replace("clavier = AB  # b\n", "clavier", "ab"), "clavier = AB  # b\n");
        assert_eq!(replace("dpi = 800\n", "clavier", "c"), "dpi = 800\nclavier = c\n");
    }
}
