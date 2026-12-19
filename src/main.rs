//! logilite: a lightweight G HUB replacement for Logitech gear.
#![windows_subsystem = "windows"]
#[macro_use]
mod lang;
mod config;
mod devices;
mod hid;
mod ui;
mod win;

use config::{Action, Config, Light};
use hid::{wide, Device, Handle};
use lang::tr;
use std::{
    io,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst},
        Mutex,
    },
};
use win::*;

static CONFIG: Mutex<Option<Config>> = Mutex::new(None);
static DPI: AtomicU32 = AtomicU32::new(0);
static READER: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static RETRIES: AtomicU32 = AtomicU32::new(0);
static TASKBAR: AtomicU32 = AtomicU32::new(0);
static STATUS: Mutex<String> = Mutex::new(String::new());

const WM_DEVICECHANGE: u32 = 0x219;
const WM_POWERBROADCAST: u32 = 0x218;
const WM_TIMER: u32 = 0x113;
const WM_TRAY: u32 = 0x8001;
const WM_REFRESH: u32 = 0x8002;
const WM_SETTINGS: u32 = 0x8003;
const SYNC_TIMER: usize = 1;

fn config() -> Config {
    CONFIG.lock().unwrap().clone().expect("settings loaded at startup")
}

fn dpi() -> u16 {
    DPI.load(SeqCst) as u16
}

/// Applies all settings. True if no connected device failed.
fn apply() -> bool {
    let c = config();
    let results: Vec<_> = devices::connected().into_iter().map(|m| (m.name, m.apply(&c, dpi()))).collect();
    let lines: Vec<String> = results
        .iter()
        .filter_map(|(name, r)| match r {
            Ok(true) => Some(format!("{name}: OK")),
            Ok(false) => None,
            Err(e) => Some(format!("{name}: {e}")),
        })
        .collect();
    *STATUS.lock().unwrap() = lines.join("\n");
    results.iter().all(|(_, r)| r.is_ok())
}

fn change_dpi(d: &Device, value: u16) {
    if devices::set_dpi(d, &config(), value).is_ok() {
        DPI.store(value as u32, SeqCst);
        unsafe { PostMessageW(WINDOW.load(SeqCst) as Handle, WM_REFRESH, 0, 0); }
    }
}

/// Next DPI in the list; `cycle` wraps around after the last one.
fn step(list: &[u16], now: u16, up: bool, cycle: bool) -> u16 {
    let i = list.iter().position(|d| *d == now).unwrap_or(0);
    list[match (cycle, up) {
        (true, _) => (i + 1) % list.len(),
        (_, true) => (i + 1).min(list.len() - 1),
        _ => i.saturating_sub(1),
    }]
}

/// Listens to the mouse buttons until it is unplugged.
fn read_buttons(d: &Device) {
    let Some(spy) = d.index(devices::SPY) else { return };
    let mut held = 0u16;
    let mut active = [const { Action::None }; 16];
    loop {
        let scroll = active.iter().find_map(|a| match a {
            Action::ScrollLeft => Some(-120),
            Action::ScrollRight => Some(120),
            _ => None,
        });
        let Ok(event) = d.event(if scroll.is_some() { 90 } else { hid::INFINITE }) else { break };
        let Some(e) = event else {
            if let Some(s) = scroll { hscroll(s); }
            continue;
        };
        if e[2] != spy || e[3] != 0 { continue; }
        let now = u16::from_be_bytes([e[4], e[5]]);
        for b in 5..16 {
            let is = now >> b & 1;
            if is == held >> b & 1 { continue; }
            if is == 1 {
                let c = config();
                match &c.buttons[b] {
                    Action::DpiUp => change_dpi(d, step(&c.dpi, dpi(), true, false)),
                    Action::DpiDown => change_dpi(d, step(&c.dpi, dpi(), false, false)),
                    Action::DpiCycle => change_dpi(d, step(&c.dpi, dpi(), true, true)),
                    Action::Precision => drop(devices::set_dpi(d, &c, c.dpi_precision)),
                    Action::ScrollLeft => hscroll(-120),
                    Action::ScrollRight => hscroll(120),
                    Action::Keys(k) => keys(k, true),
                    Action::None => {}
                }
                active[b] = c.buttons[b].clone();
            } else {
                // Use the action stored on press, even if settings changed since.
                match std::mem::replace(&mut active[b], Action::None) {
                    Action::Precision => drop(devices::set_dpi(d, &config(), dpi())),
                    Action::Keys(k) => keys(&k, false),
                    _ => {}
                }
            }
        }
        held = now;
    }
    for a in active {
        if let Action::Keys(k) = a { keys(&k, false); }
    }
}

fn start_reader() {
    if READER.swap(true, SeqCst) { return; }
    std::thread::spawn(|| {
        if let Ok(Some(d)) = devices::open_mouse() { read_buttons(&d); }
        READER.store(false, SeqCst);
    });
}

fn sync(hwnd: Handle) {
    start_reader();
    if apply() {
        RETRIES.store(0, SeqCst);
    } else if RETRIES.fetch_add(1, SeqCst) < 5 {
        unsafe { SetTimer(hwnd, SYNC_TIMER, 2000, null()); }
    }
    tray(hwnd, 1);
}

fn sync_later(hwnd: Handle, ms: u32) {
    RETRIES.store(0, SeqCst);
    unsafe { SetTimer(hwnd, SYNC_TIMER, ms, null()); }
}

fn accent() -> [u8; 3] {
    match *config().light("keyboard") {
        Light::Fixed(c) | Light::Breathe(c, _) => c,
        Light::Zones(z) => z[2],
        _ => [0, 0xDC, 0xFF],
    }
}

/// Dot in the keyboard color; free it with DestroyIcon.
fn icon() -> Handle {
    let [r, g, b] = accent();
    let mut px = Vec::with_capacity(4096);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let d = (((2 * x - 31).pow(2) + (2 * y - 31).pow(2)) as f32).sqrt() / 2.0;
            let a = ((15.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            px.extend(if d < 9.0 { [b, g, r, a] } else { [40, 34, 30, a] });
        }
    }
    unsafe { CreateIcon(null_mut(), 32, 32, 1, 32, [0u8; 128].as_ptr(), px.as_ptr()) }
}

/// Adds (0), updates (1) or removes (2) the tray icon.
fn tray(hwnd: Handle, op: u32) {
    let icon = icon();
    unsafe {
        let mut n: NotifyIcon = std::mem::zeroed();
        n.size = std::mem::size_of::<NotifyIcon>() as u32;
        n.hwnd = hwnd;
        n.id = 1;
        n.flags = 7; // message, icon, tooltip
        n.msg = WM_TRAY;
        n.icon = icon;
        let tip = format!("logilite – {} DPI\n{}", dpi(), STATUS.lock().unwrap());
        for (d, s) in n.tip[..127].iter_mut().zip(tip.encode_utf16()) { *d = s; }
        Shell_NotifyIconW(op, &n);
        DestroyIcon(icon);
    }
}

fn message(text: &str) {
    warn(null_mut(), text);
}

fn reload(hwnd: Handle) {
    match config::load() {
        Ok(c) => {
            if !c.dpi.contains(&dpi()) || c.dpi_default != config().dpi_default { DPI.store(c.dpi_default as u32, SeqCst); }
            ui::refresh(&c);
            *CONFIG.lock().unwrap() = Some(c);
            RETRIES.store(0, SeqCst);
            sync(hwnd);
        }
        Err(e) => message(&t!("Settings not applied:\n{e}", "Réglages non appliqués :\n{e}")),
    }
}

fn pick_color(hwnd: Handle) {
    let Some([r, g, b]) = choose_color(hwnd, accent()) else { return };
    match config::save(&[("keyboard".into(), format!("{r:02X}{g:02X}{b:02X}"))]) {
        Ok(()) => reload(hwnd),
        Err(e) => message(&e),
    }
}

fn open_settings(hwnd: Handle) {
    ui::open(hwnd, |h| {
        reload(h);
        STATUS.lock().unwrap().clone()
    });
}

fn menu(hwnd: Handle) {
    let c = config();
    let cmd = unsafe {
        let m = CreatePopupMenu();
        let add = |id: usize, t: &str, on: bool| AppendMenuW(m, if on { 8 } else { 0 }, id, wide(t).as_ptr());
        let line = || AppendMenuW(m, 0x800, 0, null());
        for (i, d) in c.dpi.iter().enumerate() { add(100 + i, &format!("{d} DPI"), *d == dpi()); }
        line();
        add(6, tr(("Settings…", "Réglages…")), false);
        add(1, tr(("Keyboard color…", "Couleur du clavier…")), false);
        add(2, tr(("Open settings file", "Ouvrir le fichier de réglages")), false);
        add(3, tr(("Reload", "Recharger")), false);
        add(7, tr(("Hardware diagnostic", "Diagnostic du matériel")), false);
        add(4, tr(("Start with Windows", "Lancer avec Windows")), autostart());
        line();
        add(5, tr(("Quit", "Quitter")), false);
        let mut p = [0; 2];
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let r = TrackPopupMenu(m, 0x102, p[0], p[1], 0, hwnd, null());
        DestroyMenu(m);
        r as usize
    };
    match cmd {
        1 => pick_color(hwnd),
        2 => notepad(hwnd, &config::path()),
        7 => open_diagnostic(hwnd),
        3 => reload(hwnd),
        4 => {
            if !set_autostart(!autostart()) { message(tr(("Could not change automatic startup.", "Impossible de modifier le démarrage automatique."))); }
        }
        6 => open_settings(hwnd),
        5 => {
            tray(hwnd, 2);
            devices::release();
            unsafe { PostQuitMessage(0) }
        }
        100.. => {
            if let (Some(v), Ok(Some(d))) = (c.dpi.get(cmd - 100), devices::open_mouse()) { change_dpi(&d, *v); }
        }
        _ => {}
    }
}

/// True if the notification announces a new Logitech interface.
unsafe fn logitech_arrival(w: usize, l: isize) -> bool {
    if w != 0x8000 || l == 0 || *(l as *const u32).add(1) != 5 { return false; }
    let len = (*(l as *const u32) as usize).saturating_sub(28) / 2;
    let name = std::slice::from_raw_parts((l as *const u8).add(28) as *const u16, len);
    String::from_utf16_lossy(name).to_lowercase().contains("vid_046d")
}

unsafe extern "system" fn wndproc(h: Handle, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_TRAY if l == 0x205 || l == 0x202 => menu(h), // right or left click
        WM_REFRESH => tray(h, 1),
        WM_SETTINGS => open_settings(h),
        WM_TIMER if w == SYNC_TIMER => {
            KillTimer(h, SYNC_TIMER);
            sync(h);
        }
        // Give the device time to start.
        WM_DEVICECHANGE if logitech_arrival(w, l) => sync_later(h, 800),
        // Resume from sleep.
        WM_POWERBROADCAST if w == 0x12 => {
            sync_later(h, 2000);
            return 1;
        }
        _ if m != 0 && m == TASKBAR.load(SeqCst) => tray(h, 0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

fn resident() {
    unsafe {
        CreateMutexW(null(), 0, wide("Local\\logilite").as_ptr());
        if io::Error::last_os_error().raw_os_error() == Some(183) {
            // Already running: open the settings of that instance.
            AllowSetForegroundWindow(u32::MAX);
            PostMessageW(FindWindowW(wide("logilite").as_ptr(), null()), WM_SETTINGS, 0, 0);
            return;
        }
        dpi_aware();
        if process_running("lghub_agent.exe") {
            return message(tr((
                "G HUB is running and controls the same devices.\nQuit G HUB, then start logilite again.",
                "G HUB est ouvert et pilote les mêmes appareils.\nQuitte G HUB, puis relance logilite.",
            )));
        }
        TASKBAR.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), SeqCst);
        let name = wide("logilite");
        let class = WndClass {
            style: 0,
            proc_: wndproc,
            cls: 0,
            wnd: 0,
            inst: null_mut(),
            icon: null_mut(),
            cursor: null_mut(),
            brush: null_mut(),
            menu: null(),
            name: name.as_ptr(),
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null_mut());
        if h.is_null() { return message(tr(("Could not create the logilite window.", "Impossible de créer la fenêtre de logilite."))); }
        WINDOW.store(h as isize, SeqCst);
        let filter = DevNotify { size: 32, kind: 5, reserved: 0, guid: hid::HID_GUID, name: [0; 2] };
        RegisterDeviceNotificationW(h, &filter, 0);
        tray(h, 0);
        sync(h);
        let mut m: Msg = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if !ui::dialog_message(&m) {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

fn state() -> io::Result<()> {
    let found = devices::connected();
    if found.is_empty() { println!("{}", tr(("No supported device is connected.", "Aucun appareil pris en charge n'est branché."))); }
    for m in found { println!("{}", t!("{}: connected", "{} : connecté", m.name)); }
    if let Some(d) = devices::open_mouse()? { println!("DPI: {}", devices::get_dpi(&d)?); }
    println!("G HUB: {}", tr(if process_running("lghub_agent.exe") { ("running", "ouvert") } else { ("closed", "fermé") }));
    Ok(())
}

/// Writes the hardware diagnostic next to the settings and opens it.
fn open_diagnostic(hwnd: Handle) {
    let file = config::path().with_file_name("diagnostic.txt");
    match std::fs::write(&file, devices::diagnostic::report()) {
        Ok(()) => notepad(hwnd, &file),
        Err(e) => message(&format!("{}: {e}", file.display())),
    }
}

fn notepad(hwnd: Handle, file: &std::path::Path) {
    let file = wide(&format!("\"{}\"", file.display()));
    unsafe { ShellExecuteW(hwnd, null(), wide("notepad.exe").as_ptr(), file.as_ptr(), null(), 1); }
}

fn main() {
    let arg = std::env::args().nth(1);
    if arg.is_some() { unsafe { AttachConsole(u32::MAX); } }
    match config::load() {
        Ok(c) => {
            DPI.store(c.dpi_default as u32, SeqCst);
            *CONFIG.lock().unwrap() = Some(c);
        }
        Err(e) => return message(&t!("Invalid settings:\n{e}", "Réglages invalides :\n{e}")),
    }
    match arg.as_deref() {
        None => resident(),
        Some("--apply" | "--appliquer") => {
            apply();
            println!("{}", STATUS.lock().unwrap());
        }
        Some("--status" | "--etat") => {
            if let Err(e) = state() { println!("{}", t!("Error: {e}", "Erreur : {e}")); }
        }
        Some("--diagnostic") => print!("{}", devices::diagnostic::report()),
        Some("--buttons" | "--boutons") => {
            let running = unsafe { !FindWindowW(wide("logilite").as_ptr(), null()).is_null() };
            if running || process_running("lghub_agent.exe") {
                println!("{}", tr((
                    "Quit logilite and G HUB first, then run this command again.",
                    "Quitte d'abord logilite et G HUB, puis relance cette commande.",
                )));
            } else if let Err(e) = devices::diagnostic::buttons() {
                println!("{}", t!("Error: {e}", "Erreur : {e}"));
            }
        }
        Some(_) => println!("logilite [--apply | --status | --diagnostic | --buttons]"),
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn dpi_steps() {
        let l = [800, 1600, 3200];
        assert_eq!(step(&l, 800, true, false), 1600);
        assert_eq!(step(&l, 3200, true, false), 3200);
        assert_eq!(step(&l, 800, false, false), 800);
        assert_eq!(step(&l, 3200, true, true), 800);
    }
}
