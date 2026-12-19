//! Déclarations Win32 utilisées par l'icône et l'envoi de touches.
#![allow(non_snake_case)]
use crate::hid::{wide, Guid, Handle};
use std::{ffi::c_void, mem::size_of, ptr::null_mut};

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc_: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    pub cls: i32,
    pub wnd: i32,
    pub inst: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub brush: Handle,
    pub menu: *const u16,
    pub name: *const u16,
}
#[repr(C)]
pub struct Msg { pub hwnd: Handle, pub msg: u32, pub w: usize, pub l: isize, pub time: u32, pub x: i32, pub y: i32, pub private: u32 }
#[repr(C)]
pub struct NotifyIcon {
    pub size: u32,
    pub hwnd: Handle,
    pub id: u32,
    pub flags: u32,
    pub msg: u32,
    pub icon: Handle,
    pub tip: [u16; 128],
    pub state: u32,
    pub mask: u32,
    pub info: [u16; 256],
    pub version: u32,
    pub title: [u16; 64],
    pub info_flags: u32,
    pub guid: Guid,
    pub balloon: Handle,
}
#[repr(C)]
pub struct DevNotify { pub size: u32, pub kind: u32, pub reserved: u32, pub guid: Guid, pub name: [u16; 2] }
#[repr(C)]
struct ChooseColor {
    size: u32,
    owner: Handle,
    inst: Handle,
    rgb: u32,
    custom: *mut u32,
    flags: u32,
    data: isize,
    hook: *const c_void,
    template: *const u16,
}
/// DRAWITEMSTRUCT
#[repr(C)]
pub struct DrawItem { kind: u32, pub id: u32, item: u32, action: u32, pub state: u32, hwnd: Handle, pub dc: Handle, pub rect: [i32; 4], data: usize }
#[repr(C)]
struct ActCtx { size: u32, flags: u32, source: *const u16, arch: u16, lang: u16, dir: *const u16, resource: usize, app: *const u16, module: Handle }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Key { vk: u16, scan: u16, flags: u32, time: u32, extra: usize }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mouse { dx: i32, dy: i32, data: i32, flags: u32, time: u32, extra: usize }
#[repr(C)]
#[derive(Clone, Copy)]
pub union InputData { key: Key, mouse: Mouse }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Input { kind: u32, data: InputData }
#[repr(C)]
pub struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    prio: i32,
    flags: u32,
    exe: [u16; 260],
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WndClass) -> u16;
    pub fn CreateWindowExW(ex: u32, cls: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, inst: Handle, p: Handle) -> Handle;
    pub fn DefWindowProcW(h: Handle, m: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(m: *mut Msg, h: Handle, a: u32, b: u32) -> i32;
    pub fn DispatchMessageW(m: *const Msg) -> isize;
    pub fn PostMessageW(h: Handle, m: u32, w: usize, l: isize) -> i32;
    pub fn PostQuitMessage(c: i32);
    pub fn RegisterWindowMessageW(n: *const u16) -> u32;
    pub fn SetTimer(h: Handle, id: usize, ms: u32, f: *const c_void) -> usize;
    pub fn KillTimer(h: Handle, id: usize) -> i32;
    pub fn CreatePopupMenu() -> Handle;
    pub fn AppendMenuW(m: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(m: Handle, flags: u32, x: i32, y: i32, r: i32, h: Handle, rect: *const c_void) -> i32;
    pub fn DestroyMenu(m: Handle) -> i32;
    pub fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    pub fn SetForegroundWindow(h: Handle) -> i32;
    pub fn MessageBoxW(h: Handle, text: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn CreateIcon(inst: Handle, w: i32, h: i32, planes: u8, bpp: u8, and: *const u8, xor: *const u8) -> Handle;
    pub fn DestroyIcon(h: Handle) -> i32;
    pub fn TranslateMessage(m: *const Msg) -> i32;
    pub fn IsDialogMessageW(h: Handle, m: *const Msg) -> i32;
    pub fn SendMessageW(h: Handle, m: u32, w: usize, l: isize) -> isize;
    pub fn GetDlgItem(h: Handle, id: i32) -> Handle;
    pub fn GetWindowTextW(h: Handle, s: *mut u16, n: i32) -> i32;
    pub fn SetWindowTextW(h: Handle, s: *const u16) -> i32;
    pub fn ShowWindow(h: Handle, cmd: i32) -> i32;
    pub fn DestroyWindow(h: Handle) -> i32;
    pub fn FindWindowW(cls: *const u16, name: *const u16) -> Handle;
    pub fn AllowSetForegroundWindow(pid: u32) -> i32;
    pub fn LoadCursorW(inst: Handle, id: usize) -> Handle;
    pub fn AdjustWindowRectEx(r: *mut [i32; 4], style: u32, menu: i32, ex: u32) -> i32;
    pub fn InvalidateRect(h: Handle, r: *const [i32; 4], erase: i32) -> i32;
    pub fn SetWindowLongPtrW(h: Handle, i: i32, v: isize) -> isize;
    pub fn GetWindowLongPtrW(h: Handle, i: i32) -> isize;
    pub fn FillRect(dc: Handle, r: *const [i32; 4], b: Handle) -> i32;
    pub fn FrameRect(dc: Handle, r: *const [i32; 4], b: Handle) -> i32;
    pub fn DrawFocusRect(dc: Handle, r: *const [i32; 4]) -> i32;
    pub fn GetSysColorBrush(i: i32) -> Handle;
    fn SendInput(n: u32, i: *const Input, size: i32) -> u32;
    pub fn RegisterDeviceNotificationW(h: Handle, f: *const DevNotify, flags: u32) -> Handle;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn CreateMutexW(sec: *const c_void, own: i32, name: *const u16) -> Handle;
    pub fn AttachConsole(pid: u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Process32FirstW(h: Handle, e: *mut ProcessEntry) -> i32;
    fn Process32NextW(h: Handle, e: *mut ProcessEntry) -> i32;
    fn CloseHandle(h: Handle) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(op: u32, d: *const NotifyIcon) -> i32;
    pub fn ShellExecuteW(h: Handle, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> Handle;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, it: u32, ul: u32, so: u32, cs: u32, op: u32, clip: u32, q: u32, pitch: u32, face: *const u16) -> Handle;
    pub fn CreateSolidBrush(c: u32) -> Handle;
    pub fn DeleteObject(o: Handle) -> i32;
}
#[link(name = "comdlg32")]
extern "system" {
    fn ChooseColorW(c: *mut ChooseColor) -> i32;
}

crate::dynamic! { "advapi32.dll":
    fn RegSetKeyValueW(k: isize, sub: *const u16, name: *const u16, kind: u32, data: *const u16, n: u32) -> u32;
    fn RegDeleteKeyValueW(k: isize, sub: *const u16, name: *const u16) -> u32;
    fn RegGetValueW(k: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, n: *mut u32) -> u32;
}

crate::dynamic! { "user32.dll":
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn GetDpiForSystem() -> u32;
}
crate::dynamic! { "kernel32.dll":
    fn CreateActCtxW(c: *const ActCtx) -> Handle;
    fn ActivateActCtx(c: Handle, cookie: *mut usize) -> i32;
}
crate::dynamic! { "comctl32.dll":
    fn InitCommonControls() -> ();
}

/// Affichage net sur les écrans mis à l'échelle. À appeler avant toute fenêtre.
pub fn dpi_aware() { unsafe { SetProcessDpiAwarenessContext(-2); } }

pub fn system_dpi() -> u32 { unsafe { GetDpiForSystem() } }

/// Active le style actuel des contrôles pour ce fil. L'exécutable n'a pas de
/// manifeste (pas de compilateur de ressources) : on emprunte celui de shell32.
pub fn modern_controls() {
    let dir = format!("{}\\System32", std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()));
    let (source, dir) = (wide(&format!("{dir}\\shell32.dll")), wide(&dir));
    let c = ActCtx {
        size: size_of::<ActCtx>() as u32, flags: 0x0C, source: source.as_ptr(), arch: 0, lang: 0,
        dir: dir.as_ptr(), resource: 124, app: null_mut(), module: null_mut(),
    };
    unsafe {
        let h = CreateActCtxW(&c);
        let mut cookie = 0;
        if h as isize != -1 { ActivateActCtx(h, &mut cookie); }
        InitCommonControls();
    }
}

pub fn warn(owner: Handle, text: &str) {
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide("logilite").as_ptr(), 0x30); }
}

/// Palette de couleurs de Windows ; None si on annule.
pub fn choose_color(owner: Handle, [r, g, b]: [u8; 3]) -> Option<[u8; 3]> {
    let mut custom = [0xFFFFFFu32; 16];
    let mut c: ChooseColor = unsafe { std::mem::zeroed() };
    c.size = size_of::<ChooseColor>() as u32;
    c.owner = owner;
    c.rgb = u32::from_le_bytes([r, g, b, 0]);
    c.custom = custom.as_mut_ptr();
    c.flags = 3; // couleur initiale, palette complète
    if unsafe { ChooseColorW(&mut c) } == 0 { return None; }
    let [r, g, b, _] = c.rgb.to_le_bytes();
    Some([r, g, b])
}

const HKCU: isize = 0x8000_0001u32 as i32 as isize;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart_value() -> Vec<u16> {
    wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()))
}

/// Vrai si Windows lance cet exécutable à l'ouverture de session.
pub fn autostart() -> bool {
    let mut b = [0u16; 1024];
    let mut n = size_of::<[u16; 1024]>() as u32;
    let r = unsafe { RegGetValueW(HKCU, wide(RUN).as_ptr(), wide("logilite").as_ptr(), 2, null_mut(), b.as_mut_ptr(), &mut n) };
    r == 0 && b[..n as usize / 2] == autostart_value()[..]
}

pub fn set_autostart(on: bool) -> bool {
    let (k, name) = (wide(RUN), wide("logilite"));
    unsafe {
        if on {
            let v = autostart_value();
            RegSetKeyValueW(HKCU, k.as_ptr(), name.as_ptr(), 1, v.as_ptr(), v.len() as u32 * 2) == 0
        } else {
            RegDeleteKeyValueW(HKCU, k.as_ptr(), name.as_ptr()) == 0
        }
    }
}

pub fn process_running(name: &str) -> bool {
    unsafe {
        let h = CreateToolhelp32Snapshot(2, 0);
        if h as isize == -1 { return false; }
        let mut e: ProcessEntry = std::mem::zeroed();
        e.size = size_of::<ProcessEntry>() as u32;
        let mut more = Process32FirstW(h, &mut e);
        let mut found = false;
        while more != 0 && !found {
            let n = e.exe.iter().position(|c| *c == 0).unwrap_or(260);
            found = String::from_utf16_lossy(&e.exe[..n]).eq_ignore_ascii_case(name);
            more = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
        found
    }
}

fn send(i: &[Input]) {
    unsafe { SendInput(i.len() as u32, i.as_ptr(), size_of::<Input>() as i32); }
}

/// Appuie sur les touches dans l'ordre, ou les relâche dans l'ordre inverse.
pub fn keys(vks: &[u16], down: bool) {
    let mut v: Vec<Input> = vks
        .iter()
        .map(|&vk| {
            let extended = matches!(vk, 0x21..=0x28 | 0x2C..=0x2E | 0x5B | 0xAD..=0xB3) as u32;
            let flags = extended | if down { 0 } else { 2 };
            Input { kind: 1, data: InputData { key: Key { vk, scan: 0, flags, time: 0, extra: 0 } } }
        })
        .collect();
    if !down { v.reverse(); }
    send(&v);
}

pub fn hscroll(data: i32) {
    send(&[Input { kind: 0, data: InputData { mouse: Mouse { dx: 0, dy: 0, data, flags: 0x1000, time: 0, extra: 0 } } }]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_layouts() {
        assert_eq!(size_of::<Input>(), 40);
        assert_eq!(size_of::<NotifyIcon>(), 976);
        assert_eq!(size_of::<ProcessEntry>(), 568);
        assert_eq!(size_of::<ChooseColor>(), 72);
        assert_eq!(size_of::<DevNotify>(), 32);
        assert_eq!(size_of::<DrawItem>(), 64);
        assert_eq!(size_of::<ActCtx>(), 56);
    }
}
