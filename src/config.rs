//! Settings file: %APPDATA%\logilite\logilite.conf
use crate::{
    devices,
    lang::{french, tr},
};
use std::{collections::BTreeMap, fs, io, path::PathBuf};

/// Default file, with comments in the user's language.
pub fn default_text() -> &'static str {
    tr((include_str!("../logilite.conf"), include_str!("../logilite.fr.conf")))
}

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
    /// Lighting of every known zone, by key.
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

/// Loads the settings, creating the file on first launch.
pub fn load() -> Result<Config, String> {
    let p = path();
    let text = match fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(p.parent().unwrap())
                .and_then(|_| fs::write(&p, default_text()))
                .map_err(|e| format!("{}: {e}", p.display()))?;
            default_text().into()
        }
        Err(e) => return Err(format!("{}: {e}", p.display())),
    };
    parse(&text)
}

/// Replaces values in the file and leaves the rest alone.
/// Nothing is written if the result is not valid.
pub fn save(edits: &[(String, String)]) -> Result<(), String> {
    let p = path();
    let old = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let new = edits.iter().fold(old.clone(), |t, (k, v)| replace(&t, k, v));
    parse(&new)?;
    if new == old { return Ok(()); }
    fs::write(&p, new).map_err(|e| e.to_string())
}

/// English name of a key. The French names come from version 0.1.
fn canonical(key: &str) -> String {
    let k = key.trim_start_matches('\u{feff}').trim().to_lowercase();
    if let Some(n) = k.strip_prefix("bouton") { return format!("button{n}"); }
    let name = match k.as_str() {
        "dpi_defaut" => "dpi_default",
        "frequence" => "polling_rate",
        "souris_dpi" => "mouse_dpi",
        "souris_logo" => "mouse_logo",
        "clavier" => "keyboard",
        "volant_rotation" => "wheel_rotation",
        other => other,
    };
    name.into()
}

fn replace(text: &str, key: &str, value: &str) -> String {
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            let (body, note) = l.split_at(l.find('#').unwrap_or(l.len()));
            match body.split_once('=') {
                Some((k, v)) if canonical(k) == key => {
                    found = true;
                    if k.trim().to_lowercase() == key && v.trim().to_lowercase() == value.to_lowercase() { return l.into(); }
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
    s.trim().parse().ok().filter(|n| (lo..=hi).contains(n)).ok_or_else(|| t!("\"{s}\": expected a number from {lo} to {hi}", "« {s} » : nombre entre {lo} et {hi} attendu"))
}

fn dpi_value(s: &str) -> Result<u16, String> {
    let n = num(s, 100, 25600)?;
    if n % 50 == 0 { Ok(n) } else { Err(t!("DPI {n}: must be a multiple of 50", "DPI {n} : multiple de 50 attendu")) }
}

pub fn parse(text: &str) -> Result<Config, String> {
    let mut map = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}').split('#').next().unwrap().trim();
        if line.is_empty() { continue; }
        let (k, v) = line.split_once('=').ok_or_else(|| t!("line {}: expected \"=\"", "ligne {} : « = » attendu", i + 1))?;
        map.insert(canonical(k), v.trim().to_lowercase());
    }
    let mut take = |k: &str, d: &str| map.remove(k).unwrap_or(d.into());

    let dpi = take("dpi", "1300").split(',').map(dpi_value).collect::<Result<Vec<_>, _>>()?;
    let first = dpi[0].to_string();
    let dpi_default = dpi_value(&take("dpi_default", &first))?;
    if !dpi.contains(&dpi_default) { return Err(t!("startup DPI {dpi_default} is not in the DPI list", "le DPI au démarrage ({dpi_default}) n'est pas dans la liste des DPI")); }
    let rate = num(&take("polling_rate", "1000"), 125, 1000)?;
    if ![125, 250, 500, 1000].contains(&rate) { return Err(tr(("polling_rate: 125, 250, 500 or 1000", "polling_rate : 125, 250, 500 ou 1000")).into()); }
    let mut buttons = [const { Action::None }; 16];
    for n in 6..=16 { buttons[n - 1] = action(&take(&format!("button{n}"), "none"))?; }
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
        wheel: num(&take("wheel_rotation", "900"), 40, 900)?,
    };
    match map.keys().next() {
        Some(k) => Err(t!("unknown setting: {k}", "réglage inconnu : {k}")),
        None => Ok(c),
    }
}

fn color(s: &str) -> Result<[u8; 3], String> {
    u32::from_str_radix(s, 16)
        .ok()
        .filter(|_| s.len() == 6)
        .map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
        .ok_or_else(|| t!("\"{s}\": expected an RRGGBB color, without #", "« {s} » : couleur RRVVBB attendue, sans #"))
}

fn light(s: &str, zones: bool) -> Result<Light, String> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let ms = |s: &str| num(s, 1000, u16::MAX);
    match w[..] {
        ["off" | "eteint"] => Ok(Light::Off),
        ["cycle", p] => Ok(Light::Cycle(ms(p)?)),
        ["breathing" | "respiration", c, p] => Ok(Light::Breathe(color(c)?, ms(p)?)),
        ["zones", a, b, c, d, e] if zones => Ok(Light::Zones([color(a)?, color(b)?, color(c)?, color(d)?, color(e)?])),
        [c] => Ok(Light::Fixed(color(c)?)),
        _ => Err(t!("unknown lighting: \"{s}\"", "éclairage non compris : « {s} »")),
    }
}

pub fn action(s: &str) -> Result<Action, String> {
    Ok(match s {
        "none" | "rien" => Action::None,
        "dpi+" => Action::DpiUp,
        "dpi-" => Action::DpiDown,
        "dpi_cycle" => Action::DpiCycle,
        "precision" => Action::Precision,
        "scroll_left" | "defile_gauche" => Action::ScrollLeft,
        "scroll_right" | "defile_droite" => Action::ScrollRight,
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
    KEYS.iter().find(|k| k.0 == s || k.1 == s).map(|k| k.2).ok_or_else(|| t!("unknown action or key: \"{s}\"", "action ou touche inconnue : « {s} »"))
}

/// English name, French name, virtual key.
const KEYS: [(&str, &str, u16); 26] = [
    ("ctrl", "ctrl", 0xA2), ("shift", "maj", 0xA0), ("alt", "alt", 0xA4), ("win", "win", 0x5B),
    ("enter", "entree", 0x0D), ("esc", "echap", 0x1B), ("tab", "tab", 0x09), ("space", "espace", 0x20),
    ("delete", "suppr", 0x2E), ("backspace", "retour", 0x08), ("insert", "inser", 0x2D), ("printscreen", "impr", 0x2C),
    ("home", "debut", 0x24), ("end", "fin", 0x23), ("page_up", "page_haut", 0x21), ("page_down", "page_bas", 0x22),
    ("left", "gauche", 0x25), ("up", "haut", 0x26), ("right", "droite", 0x27), ("down", "bas", 0x28),
    ("mute", "muet", 0xAD), ("volume_down", "volume_bas", 0xAE), ("volume_up", "volume_haut", 0xAF),
    ("play", "lecture", 0xB3), ("next_track", "piste_suivante", 0xB0), ("previous_track", "piste_precedente", 0xB1),
];

impl Action {
    /// The action as written in the settings file.
    pub fn text(&self) -> String {
        match self {
            Action::None => "none".into(),
            Action::DpiUp => "dpi+".into(),
            Action::DpiDown => "dpi-".into(),
            Action::DpiCycle => "dpi_cycle".into(),
            Action::Precision => "precision".into(),
            Action::ScrollLeft => "scroll_left".into(),
            Action::ScrollRight => "scroll_right".into(),
            Action::Keys(k) => key_names(k, false),
        }
    }

    /// The action in the user's language.
    pub fn label(&self) -> String {
        match self {
            Action::Keys(k) => key_names(k, french()),
            a => a.text(),
        }
    }
}

fn key_names(vks: &[u16], french: bool) -> String {
    vks.iter().map(|&k| key_name(k, french)).collect::<Vec<_>>().join("+")
}

fn key_name(vk: u16, french: bool) -> String {
    match KEYS.iter().find(|k| k.2 == vk) {
        Some(k) => (if french { k.1 } else { k.0 }).into(),
        None if (0x70..=0x87).contains(&vk) => format!("f{}", vk - 0x6F),
        None => (vk as u8 as char).to_lowercase().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: [&str; 2] = [include_str!("../logilite.conf"), include_str!("../logilite.fr.conf")];

    #[test]
    fn default_files_are_valid() {
        for f in FILES {
            let c = parse(f).unwrap();
            assert_eq!(c.dpi, [1300, 2400, 3200, 6400]);
            assert_eq!((c.dpi_default, c.rate, c.wheel), (1300, 1000, 360));
            assert_eq!(c.buttons[7], Action::DpiUp);
        }
        assert_eq!(format!("{:?}", parse(FILES[0])), format!("{:?}", parse(FILES[1])));
    }

    #[test]
    fn rejects_bad_values() {
        for s in [
            "dpi = 1310", "dpi = 99999", "dpi", "dpi_default = 800", "polling_rate = 300", "unknown = 1",
            "keyboard = red", "keyboard = ééé", "button6 = ctrl+zz", "mouse_logo = zones 0 0 0 0 0",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn parses_lights_and_keys() {
        let c = parse("keyboard = zones FF0000 00ff00 0000ff 000000 ffffff\nbutton9 = ctrl+shift+f13 # note").unwrap();
        assert_eq!(*c.light("keyboard"), Light::Zones([[255, 0, 0], [0, 255, 0], [0, 0, 255], [0; 3], [255; 3]]));
        assert_eq!(c.buttons[8], Action::Keys(vec![0xA2, 0xA0, 0x7C]));
    }

    /// Settings files written by version 0.1 must keep working.
    #[test]
    fn reads_french_files() {
        let old = "dpi = 800, 1600\ndpi_defaut = 1600\nfrequence = 500\nbouton6 = rien\nbouton7 = ctrl+maj+haut\nbouton8 = defile_gauche\n\
            souris_dpi = eteint\nsouris_logo = respiration FF0000 2000\nclavier = 008080\nvolant_rotation = 540\n";
        let new = "dpi = 800, 1600\ndpi_default = 1600\npolling_rate = 500\nbutton6 = none\nbutton7 = ctrl+shift+up\nbutton8 = scroll_left\n\
            mouse_dpi = off\nmouse_logo = breathing FF0000 2000\nkeyboard = 008080\nwheel_rotation = 540\n";
        assert_eq!(format!("{:?}", parse(old).unwrap()), format!("{:?}", parse(new).unwrap()));
        assert_eq!(replace("clavier = 008080 # x\n", "keyboard", "008080"), "keyboard = 008080  # x\n");
    }

    #[test]
    fn actions_round_trip() {
        for s in ["none", "dpi+", "dpi-", "dpi_cycle", "precision", "scroll_left", "scroll_right", "ctrl+shift+a", "win+7", "f1", "f24"] {
            assert_eq!(action(s).unwrap().text(), s);
        }
        for (en, fr, vk) in KEYS {
            assert_eq!(action(fr).unwrap().text(), en);
            assert_eq!((key_name(vk, false).as_str(), key_name(vk, true).as_str()), (en, fr));
        }
    }

    #[test]
    fn replaces_only_the_key() {
        assert_eq!(replace("# keyboard = x\nkeyboard = a # b\ndpi = 800\n", "keyboard", "c"), "# keyboard = x\nkeyboard = c  # b\ndpi = 800\n");
        assert_eq!(replace("keyboard = AB  # b\n", "keyboard", "ab"), "keyboard = AB  # b\n");
        assert_eq!(replace("dpi = 800\n", "keyboard", "c"), "dpi = 800\nkeyboard = c\n");
    }
}
