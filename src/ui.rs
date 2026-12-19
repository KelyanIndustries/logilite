//! Native settings window. It only exists while it is open.
use crate::{
    config::{self, Config, Light},
    devices::{self, Kind, Model, Zone},
    hid::{wide, Handle},
    lang::{tr, Text},
    win::*,
};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};

const APPLY: i32 = 1; // Enter
const CLOSE: i32 = 2; // Escape
const STATUS: i32 = 3;
const DPI: i32 = 10;
const DPI_DEFAULT: i32 = 11;
const DPI_PRECISION: i32 = 12;
const RATE: i32 = 13;
const WHEEL: i32 = 14;
const BUTTON: i32 = 20; // + button number
const LIGHT: i32 = 100; // + 20 per light, then the offsets below
const MODE: i32 = 0;
const PERIOD: i32 = 1;
const SWATCH: i32 = 2; // 5 colors
const PERIOD_LABEL: i32 = 7;

const RATES: [&str; 4] = ["125", "250", "500", "1000"];
const MODES: [Text; 5] = [
    ("Off", "Éteint"),
    ("Fixed color", "Couleur fixe"),
    ("Color cycle", "Cycle de couleurs"),
    ("Breathing", "Respiration"),
    ("5 zones", "5 zones"),
];
const ACTIONS: [(&str, Text); 7] = [
    ("none", ("Nothing", "Rien")),
    ("dpi+", ("Next DPI", "DPI suivant")),
    ("dpi-", ("Previous DPI", "DPI précédent")),
    ("dpi_cycle", ("Cycle DPI", "DPI en boucle")),
    ("precision", ("Precision (hold)", "Précision (maintenir)")),
    ("scroll_left", ("Scroll left", "Défiler à gauche")),
    ("scroll_right", ("Scroll right", "Défiler à droite")),
];

/// Applies the saved settings and returns the device status.
type Saved = fn(Handle) -> String;

const MAX_LIGHTS: usize = 8; // 4 per device
type Colors = [[u8; 3]; MAX_LIGHTS * 5];

thread_local! {
    static WINDOW: Cell<Handle> = const { Cell::new(null_mut()) };
    static OWNER: Cell<(Handle, Option<Saved>)> = const { Cell::new((null_mut(), None)) };
    static COLORS: Cell<Colors> = const { Cell::new([[255; 3]; MAX_LIGHTS * 5]) };
    /// Mouse and keyboard shown, chosen when the window opens.
    static MODELS: Cell<Option<(&'static Model, &'static Model)>> = const { Cell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

fn mouse() -> &'static Model { MODELS.get().expect("chosen on open").0 }

fn lights() -> Vec<&'static Zone> {
    let (mouse, keyboard) = MODELS.get().expect("chosen on open");
    keyboard.lights.iter().chain(mouse.lights).collect()
}

fn item(id: i32) -> Handle { unsafe { GetDlgItem(WINDOW.get(), id) } }

fn text(id: i32) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(item(id), b.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&b[..n as usize]).trim().to_string()
}

fn set_text(id: i32, s: &str) { unsafe { SetWindowTextW(item(id), wide(s).as_ptr()); } }

fn selected(id: i32) -> usize { unsafe { SendMessageW(item(id), 0x147, 0, 0) as usize } }

fn select(id: i32, i: usize) { unsafe { SendMessageW(item(id), 0x14E, i, 0); } }

/// Opens the window, or brings it to the front.
pub fn open(owner: Handle, saved: Saved) {
    unsafe {
        if WINDOW.get().is_null() {
            let c = match config::load() {
                Ok(c) => c,
                Err(e) => return warn(owner, &t!("The settings file contains an error:\n{e}", "Le fichier de réglages contient une erreur :\n{e}")),
            };
            if !READY.replace(true) {
                modern_controls();
                let mut class: WndClass = WndClass {
                    style: 0, proc_: wndproc, cls: 0, wnd: 0, inst: null_mut(), icon: null_mut(),
                    cursor: LoadCursorW(null_mut(), 32512), brush: 16 as Handle, menu: null(), name: null(),
                };
                let name = wide("logilite_settings");
                class.name = name.as_ptr();
                RegisterClassW(&class);
            }
            OWNER.set((owner, Some(saved)));
            MODELS.set(Some((devices::model(Kind::Mouse), devices::model(Kind::Keyboard))));
            build();
            if WINDOW.get().is_null() { return warn(owner, tr(("Could not open the settings window.", "Impossible d'ouvrir la fenêtre de réglages."))); }
            fill(&c);
        }
        let h = WINDOW.get();
        ShowWindow(h, 9);
        SetForegroundWindow(h);
    }
}

/// Refreshes the fields if the window is open.
pub fn refresh(c: &Config) {
    if !WINDOW.get().is_null() { fill(c); }
}

/// Handles Tab, Enter and Escape; true if the message was processed.
pub fn dialog_message(m: &Msg) -> bool {
    let h = WINDOW.get();
    !h.is_null() && unsafe { IsDialogMessageW(h, m) != 0 }
}

unsafe fn build() {
    const STYLE: u32 = 0x00CA_0000; // caption, system menu, minimize
    let dpi = system_dpi() as i32;
    let px = |v: i32| v * dpi / 96;
    let (mouse, lights) = (mouse(), lights());
    // Heights depend on the number of buttons and lights.
    let hint = 174 + 30 * mouse.buttons.len() as i32;
    let left = if mouse.buttons.is_empty() { 152 } else { hint + 46 };
    let light_group = 32 + 74 * lights.len() as i32;
    let wheel = if lights.is_empty() { 8 } else { light_group + 16 };
    let bottom = (left + 8).max(wheel + 138) + 12;
    let mut r = [0, 0, px(636), px(bottom + 42)];
    AdjustWindowRectEx(&mut r, STYLE, 0, 0);
    let h = CreateWindowExW(
        0, wide("logilite_settings").as_ptr(), wide(tr(("logilite settings", "Réglages de logilite"))).as_ptr(), STYLE,
        i32::MIN, i32::MIN, r[2] - r[0], r[3] - r[1], null_mut(), null_mut(), null_mut(), null_mut(),
    );
    WINDOW.set(h);
    if h.is_null() { return; }
    let font = CreateFontW(-px(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
    SetWindowLongPtrW(h, -21, font as isize); // freed on close
    SendMessageW(h, 0x80, 0, crate::icon() as isize);

    let add = |class: &str, t: &str, style: u32, ex: u32, id: i32, [x, y, w, hh]: [i32; 4]| {
        let c = CreateWindowExW(
            ex, wide(class).as_ptr(), wide(t).as_ptr(), 0x5000_0000 | style,
            px(x), px(y), px(w), px(hh), h, id as usize as Handle, null_mut(), null_mut(),
        );
        SendMessageW(c, 0x30, font as usize, 0);
        c
    };
    let label = |t: &str, id, x, y, w| { add("STATIC", t, 0x200, 0, id, [x, y, w, 24]); };
    let edit = |id, x, y, w| { add("EDIT", "", 0x1_0080, 0x200, id, [x, y, w, 24]); };
    let combo = |id, x, y, w, editable: bool, items: &[&str]| {
        let c = add("COMBOBOX", "", 0x21_0000 | if editable { 0x42 } else { 3 }, 0, id, [x, y, w, 240]);
        for i in items { SendMessageW(c, 0x143, 0, wide(i).as_ptr() as isize); }
    };
    let group = |t: &str, r| { add("BUTTON", t, 7, 0, -1, r); };

    group(&t!("{} mouse", "Souris {}", mouse.name), [12, 8, 300, left]);
    for (i, (t, id)) in [
        (("DPI list", "DPI disponibles"), DPI),
        (("Startup DPI", "DPI au démarrage"), DPI_DEFAULT),
        (("Precision DPI", "DPI de précision"), DPI_PRECISION),
    ].iter().enumerate() {
        let y = 32 + 30 * i as i32;
        label(tr(*t), -1, 24, y, 116);
        edit(*id, 144, y, 156);
    }
    label(tr(("Polling rate (Hz)", "Fréquence (Hz)")), -1, 24, 122, 116);
    combo(RATE, 144, 122, 156, false, &RATES);
    let actions = ACTIONS.map(|a| tr(a.1));
    let modes = MODES.map(tr);
    for (i, b) in mouse.buttons.iter().enumerate() {
        let y = 164 + 30 * i as i32;
        label(tr(b.label), -1, 24, y, 116);
        combo(BUTTON + b.number as i32, 144, y, 156, true, &actions);
    }
    if !mouse.buttons.is_empty() {
        add("STATIC", tr((
            "You can also type a shortcut in the box:\nctrl+c, f13, mute, play, volume_up…",
            "Tu peux aussi taper un raccourci dans la case :\nctrl+c, f13, muet, lecture, volume_haut…",
        )), 0, 0, -1, [24, hint, 276, 40]);
    }

    if !lights.is_empty() { group(tr(("Lighting", "Éclairage")), [324, 8, 300, light_group]); }
    for (i, z) in lights.iter().enumerate() {
        let zones = !z.parts.is_empty();
        let (y, id) = (32 + 74 * i as i32, LIGHT + 20 * i as i32);
        label(tr(z.label), -1, 336, y, 90);
        combo(id + MODE, 430, y, 182, false, if zones { &modes } else { &modes[..4] });
        for s in 0..if zones { 5 } else { 1 } {
            add("BUTTON", tr(("Color", "Couleur")), 0x1_000B, 0, id + SWATCH + s, [430 + 37 * s, y + 32, 34, 24]);
        }
        label(tr(("Period (ms)", "Durée (ms)")), id + PERIOD_LABEL, 478, y + 32, 68);
        edit(id + PERIOD, 550, y + 32, 62);
    }

    group(&t!("{} wheel", "Volant {}", devices::model(Kind::Wheel).name), [324, wheel, 300, 64]);
    label(tr(("Rotation (40 to 900°)", "Rotation (40 à 900°)")), -1, 336, wheel + 24, 130);
    edit(WHEEL, 550, wheel + 24, 62);

    add("STATIC", "", 0, 0, STATUS, [326, wheel + 76, 296, 60]);
    add("BUTTON", tr(("Apply", "Appliquer")), 0x1_0001, 0, APPLY, [412, bottom, 102, 30]);
    add("BUTTON", tr(("Close", "Fermer")), 0x1_0000, 0, CLOSE, [522, bottom, 102, 30]);
}

fn fill(c: &Config) {
    set_text(DPI, &c.dpi.iter().map(u16::to_string).collect::<Vec<_>>().join(", "));
    set_text(DPI_DEFAULT, &c.dpi_default.to_string());
    set_text(DPI_PRECISION, &c.dpi_precision.to_string());
    set_text(WHEEL, &c.wheel.to_string());
    select(RATE, RATES.iter().position(|r| *r == c.rate.to_string()).unwrap_or(3));
    for n in mouse().buttons.iter().map(|b| b.number as usize) {
        let a = &c.buttons[n - 1];
        let known = ACTIONS.iter().find(|k| k.0 == a.text());
        set_text(BUTTON + n as i32, &known.map_or_else(|| a.label(), |k| tr(k.1).into()));
    }
    let mut colors = COLORS.get();
    for (i, z) in lights().into_iter().enumerate() {
        let id = LIGHT + 20 * i as i32;
        let zones = &mut colors[i * 5..i * 5 + 5];
        let (mode, period) = match c.light(z.key) {
            Light::Off => (0, 8000),
            Light::Fixed(c) => { zones.fill(*c); (1, 8000) }
            Light::Cycle(p) => (2, *p),
            Light::Breathe(c, p) => { zones.fill(*c); (3, *p) }
            Light::Zones(all) => { zones.copy_from_slice(all); (if z.parts.is_empty() { 1 } else { 4 }, 8000) }
        };
        select(id + MODE, mode);
        set_text(id + PERIOD, &period.to_string());
        show_light(i as i32);
    }
    COLORS.set(colors);
    unsafe { InvalidateRect(WINDOW.get(), null(), 1); }
}

/// Only shows the fields used by the selected lighting mode.
fn show_light(i: i32) {
    let id = LIGHT + 20 * i;
    let mode = selected(id + MODE);
    let show = |id, on: bool| unsafe { ShowWindow(item(id), if on { 5 } else { 0 }); };
    for s in 0..5 { show(id + SWATCH + s, mode == 4 || (s == 0 && matches!(mode, 1 | 3))); }
    for x in [PERIOD, PERIOD_LABEL] { show(id + x, matches!(mode, 2 | 3)); }
}

fn light_text(i: i32) -> String {
    let id = LIGHT + 20 * i;
    let hex = |s: usize| {
        let [r, g, b] = COLORS.get()[i as usize * 5 + s];
        format!("{r:02X}{g:02X}{b:02X}")
    };
    match selected(id + MODE) {
        1 => hex(0),
        2 => format!("cycle {}", text(id + PERIOD)),
        3 => format!("breathing {} {}", hex(0), text(id + PERIOD)),
        4 => format!("zones {}", [0, 1, 2, 3, 4].map(hex).join(" ")),
        _ => "off".into(),
    }
}

fn apply() {
    let mut edits = vec![
        ("dpi".to_string(), text(DPI)),
        ("dpi_default".into(), text(DPI_DEFAULT)),
        ("dpi_precision".into(), text(DPI_PRECISION)),
        ("polling_rate".into(), RATES[selected(RATE).min(3)].into()),
        ("wheel_rotation".into(), text(WHEEL)),
    ];
    for n in mouse().buttons.iter().map(|b| b.number as i32) {
        let t = text(BUTTON + n);
        let t = match ACTIONS.iter().find(|a| tr(a.1).to_lowercase() == t.to_lowercase()) {
            Some(a) => a.0.into(),
            None if t.is_empty() => "none".into(),
            // Written in English; an invalid shortcut is reported by `save`.
            None => config::action(&t.to_lowercase()).map_or(t, |a| a.text()),
        };
        edits.push((format!("button{n}"), t));
    }
    for (i, z) in lights().iter().enumerate() { edits.push((z.key.into(), light_text(i as i32))); }
    match config::save(&edits) {
        Ok(()) => {
            let (owner, saved) = OWNER.get();
            let state = saved.map(|f| f(owner)).unwrap_or_default();
            set_text(STATUS, &t!("Settings saved.\n{state}", "Réglages enregistrés.\n{state}"));
        }
        Err(e) => {
            set_text(STATUS, tr(("Nothing was saved.", "Rien n'a été enregistré.")));
            warn(WINDOW.get(), &t!("Please fix this setting:\n{e}", "Réglage à corriger :\n{e}"));
        }
    }
}

/// Index in COLORS of a color button.
fn swatch(id: i32) -> Option<usize> {
    let (light, part) = ((id - LIGHT) / 20, (id - LIGHT) % 20);
    (id >= LIGHT && light < MAX_LIGHTS as i32 && (SWATCH..SWATCH + 5).contains(&part)).then(|| (light * 5 + part - SWATCH) as usize)
}

unsafe extern "system" fn wndproc(h: Handle, m: u32, w: usize, l: isize) -> isize {
    match m {
        0x111 => {
            let (id, code) = ((w & 0xFFFF) as i32, w >> 16 & 0xFFFF);
            match (id, code) {
                (APPLY, 0) => apply(),
                (CLOSE, 0) => drop(DestroyWindow(h)),
                (_, 1) if id >= LIGHT && (id - LIGHT) % 20 == MODE => show_light((id - LIGHT) / 20),
                (_, 0) => if let Some(i) = swatch(id) {
                    if let Some(c) = choose_color(h, COLORS.get()[i]) {
                        let mut all = COLORS.get();
                        all[i] = c;
                        COLORS.set(all);
                        InvalidateRect(item(id), null(), 1);
                    }
                },
                _ => {}
            }
        }
        0x2B => {
            let d = &*(l as *const DrawItem);
            let Some(i) = swatch(d.id as i32) else { return 0 };
            let [r, g, b] = COLORS.get()[i];
            let brush = CreateSolidBrush(u32::from_le_bytes([r, g, b, 0]));
            FillRect(d.dc, &d.rect, brush);
            DeleteObject(brush);
            FrameRect(d.dc, &d.rect, GetSysColorBrush(16));
            if d.state & 0x10 != 0 {
                let [x, y, r, b] = d.rect;
                DrawFocusRect(d.dc, &[x + 3, y + 3, r - 3, b - 3]);
            }
            return 1;
        }
        0x02 => {
            WINDOW.set(null_mut());
            DestroyIcon(SendMessageW(h, 0x7F, 0, 0) as Handle);
        }
        // The controls are gone: nothing uses the font anymore.
        0x82 => {
            DeleteObject(GetWindowLongPtrW(h, -21) as Handle);
            return DefWindowProcW(h, m, w, l);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Manual test; leaves devices and real settings alone:
    /// cargo test settings_window -- --ignored
    #[test]
    #[ignore = "opens a window"]
    fn settings_window() {
        let dir = std::env::temp_dir().join(format!("logilite-test-{}", std::process::id()));
        std::env::set_var("APPDATA", &dir);
        *crate::CONFIG.lock().unwrap() = Some(config::load().unwrap());
        dpi_aware();
        open(null_mut(), |_| "Test: OK".into());
        assert!(!WINDOW.get().is_null());

        // Nothing changed: the file must stay the same.
        apply();
        assert_eq!(std::fs::read_to_string(config::path()).unwrap(), config::default_text());

        set_text(DPI, "800, 1600");
        set_text(DPI_DEFAULT, "800");
        set_text(BUTTON + 9, "ctrl+maj+f13");
        set_text(BUTTON + 6, tr(ACTIONS[3].1));
        select(LIGHT + 20 + MODE, 3);
        show_light(1);
        apply();
        let c = config::load().unwrap();
        assert_eq!((c.dpi.as_slice(), c.dpi_default), (&[800, 1600][..], 800));
        assert_eq!(c.buttons[8].text(), "ctrl+shift+f13");
        assert_eq!(c.buttons[5], config::Action::DpiCycle);
        assert_eq!(*c.light("mouse_dpi"), Light::Breathe([255; 3], 8000));
        assert!(matches!(c.light("keyboard"), Light::Zones(_)));

        let mut m: Msg = unsafe { std::mem::zeroed() };
        while !WINDOW.get().is_null() && unsafe { GetMessageW(&mut m, null_mut(), 0, 0) } > 0 {
            if !dialog_message(&m) { unsafe { TranslateMessage(&m); DispatchMessageW(&m); } }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
