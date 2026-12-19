//! Raw HID access and the HID++ 2.0 protocol (20-byte long messages).
use crate::lang::tr;
use std::{cell::RefCell, collections::VecDeque, ffi::c_void, io, ptr, sync::Mutex};

pub type Handle = *mut c_void;
const INVALID: Handle = -1isize as Handle;
const IO_PENDING: i32 = 997;
const WAIT_TIMEOUT: u32 = 258;
pub const INFINITE: u32 = u32::MAX;
/// Software IDs in use (one bit each).
static SW_IDS: Mutex<u16> = Mutex::new(0);

/// Reserves the ID sent with every request of a connection. Windows delivers
/// replies to all open connections: with a shared ID, one could take another's
/// reply. Commands such as --status have their own range, because the tray app
/// may be running at the same time.
fn take_sw_id() -> io::Result<u8> {
    let range = if std::env::args_os().len() > 1 { 1..8 } else { 8..16 };
    let mut used = SW_IDS.lock().unwrap();
    let Some(id) = range.into_iter().find(|i| *used >> i & 1 == 0) else { return err(tr(("too many open connections", "trop de connexions ouvertes"))) };
    *used |= 1 << id;
    Ok(id)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);
pub const HID_GUID: Guid = Guid(0x4d1e55b2, 0xf16f, 0x11cf, [0x88, 0xcb, 0, 0x11, 0x11, 0, 0, 0x30]);

#[repr(C)]
struct Overlapped { internal: usize, high: usize, offset: u64, event: Handle }

/// Declares functions loaded at run time: the minimal GNU toolchain has no
/// import library for these DLLs.
#[macro_export]
macro_rules! dynamic {
    ($dll:literal: $(fn $name:ident($($a:ident: $t:ty),*) -> $r:ty;)*) => {$(
        #[allow(non_snake_case)]
        unsafe fn $name($($a: $t),*) -> $r {
            static ADDR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let f = *ADDR.get_or_init(|| $crate::hid::symbol($dll, concat!(stringify!($name), "\0")));
            let f: unsafe extern "system" fn($($t),*) -> $r = unsafe { std::mem::transmute(f) };
            unsafe { f($($a),*) }
        }
    )*};
}

/// Address of a function in a System32 DLL.
pub fn symbol(dll: &str, name: &str) -> usize {
    unsafe {
        let m = LoadLibraryExW(wide(dll).as_ptr(), ptr::null_mut(), 0x800);
        let p = if m.is_null() { 0 } else { GetProcAddress(m, name.as_ptr()) as usize };
        assert!(p != 0, "{name} not found in {dll}");
        p
    }
}

dynamic! { "hid.dll":
    fn HidD_GetPreparsedData(h: Handle, p: *mut *mut c_void) -> u8;
    fn HidD_FreePreparsedData(p: *mut c_void) -> u8;
    fn HidP_GetCaps(p: *mut c_void, caps: *mut u16) -> i32;
}
dynamic! { "cfgmgr32.dll":
    fn CM_Get_Device_Interface_List_SizeW(len: *mut u32, g: *const Guid, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(g: *const Guid, id: *const u16, buf: *mut u16, len: u32, flags: u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(n: *const u16, f: Handle, flags: u32) -> Handle;
    fn GetProcAddress(m: Handle, n: *const u8) -> *const c_void;
    fn CreateFileW(n: *const u16, access: u32, share: u32, sec: *const c_void, disp: u32, flags: u32, t: Handle) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateEventW(sec: *const c_void, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn ReadFile(h: Handle, buf: *mut u8, n: u32, read: *mut u32, o: *mut Overlapped) -> i32;
    fn WriteFile(h: Handle, buf: *const u8, n: u32, written: *mut u32, o: *mut Overlapped) -> i32;
    fn GetOverlappedResult(h: Handle, o: *mut Overlapped, n: *mut u32, wait: i32) -> i32;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn CancelIoEx(h: Handle, o: *mut Overlapped) -> i32;
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

fn err<T>(m: impl Into<String>) -> io::Result<T> { Err(io::Error::other(m.into())) }

fn is_event(r: &[u8; 20]) -> bool { r[0] == 0x11 && r[2] != 0xFF && r[3] & 0x0F == 0 }

/// Writes a raw report (no HID++); false if the device is missing.
pub fn write_raw(pid: u16, data: &[u8]) -> io::Result<bool> {
    let tag = format!("vid_046d&pid_{pid:04x}");
    for path in interfaces().iter().filter(|p| p.to_lowercase().contains(&tag)) {
        unsafe {
            let h = CreateFileW(wide(path).as_ptr(), 0xC000_0000, 3, ptr::null(), 3, 0, ptr::null_mut());
            if h == INVALID { continue; }
            let mut n = 0;
            let ok = WriteFile(h, data.as_ptr(), data.len() as u32, &mut n, ptr::null_mut());
            let e = io::Error::last_os_error();
            CloseHandle(h);
            return if ok != 0 { Ok(true) } else { Err(e) };
        }
    }
    Ok(false)
}

fn interfaces() -> Vec<String> {
    unsafe {
        let mut len = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut len, &HID_GUID, ptr::null(), 0) != 0 { return vec![]; }
        let mut buf = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&HID_GUID, ptr::null(), buf.as_mut_ptr(), len, 0) != 0 { return vec![]; }
        buf.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// Product IDs of the Logitech devices connected over USB.
pub fn pids() -> Vec<u16> {
    let mut v: Vec<u16> = interfaces()
        .iter()
        .filter_map(|p| p.to_lowercase().split_once("vid_046d&pid_").and_then(|(_, r)| u16::from_str_radix(r.get(..4)?, 16).ok()))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Usage, page and report sizes (input, output, feature) of each interface.
pub fn capabilities(pid: u16) -> Vec<[u16; 5]> {
    let tag = format!("vid_046d&pid_{pid:04x}");
    let mut v = vec![];
    for path in interfaces().iter().filter(|p| p.to_lowercase().contains(&tag)) {
        unsafe {
            // Access 0: Windows keeps keyboards and mice for itself.
            let h = CreateFileW(wide(path).as_ptr(), 0, 3, ptr::null(), 3, 0, ptr::null_mut());
            if h == INVALID { continue; }
            let c = caps(h);
            CloseHandle(h);
            v.push([c[0], c[1], c[2], c[3], c[4]]);
        }
    }
    v
}

/// HIDP_CAPS: usage, page, input size, output size, feature size…
unsafe fn caps(h: Handle) -> [u16; 32] {
    let mut pp = ptr::null_mut();
    let mut caps = [0u16; 32];
    if HidD_GetPreparsedData(h, &mut pp) != 0 { HidP_GetCaps(pp, caps.as_mut_ptr()); HidD_FreePreparsedData(pp); }
    caps
}

pub struct Device {
    h: Handle,
    ev: Handle,
    sw_id: u8,
    features: Vec<u16>,
    /// Events received while waiting for a reply.
    pending: RefCell<VecDeque<[u8; 20]>>,
}
unsafe impl Send for Device {}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.h); CloseHandle(self.ev); }
        *SW_IDS.lock().unwrap() &= !(1 << self.sw_id);
    }
}

impl Device {
    /// Opens the HID++ interface of Logitech device `pid`; None if missing.
    pub fn open(pid: u16) -> io::Result<Option<Device>> {
        let tag = format!("vid_046d&pid_{pid:04x}");
        for path in interfaces() {
            if !path.to_lowercase().contains(&tag) { continue; }
            unsafe {
                let h = CreateFileW(wide(&path).as_ptr(), 0xC000_0000, 3, ptr::null(), 3, 0x4000_0000, ptr::null_mut());
                if h == INVALID { continue; }
                let caps = caps(h);
                if caps[1] < 0xFF00 || caps[2] != 20 || caps[3] != 20 { CloseHandle(h); continue; }
                let sw_id = match take_sw_id() {
                    Ok(id) => id,
                    Err(e) => { CloseHandle(h); return Err(e); }
                };
                let mut d = Device { h, sw_id, ev: CreateEventW(ptr::null(), 1, 0, ptr::null()), features: vec![0], pending: RefCell::default() };
                d.load_features()?;
                return Ok(Some(d));
            }
        }
        Ok(None)
    }

    fn load_features(&mut self) -> io::Result<()> {
        let set = self.call_index(0, 0, &[0, 1])?[0];
        if set == 0 { return err(tr(("HID++ 2.0 not supported", "HID++ 2.0 non pris en charge"))); }
        let n = self.call_index(set, 0, &[])?[0];
        for i in 1..=n {
            let r = self.call_index(set, 1, &[i])?;
            self.features.push(u16::from_be_bytes([r[0], r[1]]));
        }
        Ok(())
    }

    fn transfer(&self, buf: *mut u8, write: bool, ms: u32) -> io::Result<Option<usize>> {
        unsafe {
            let mut o = Overlapped { internal: 0, high: 0, offset: 0, event: self.ev };
            let mut n = 0;
            let ok = if write { WriteFile(self.h, buf, 20, ptr::null_mut(), &mut o) }
                     else { ReadFile(self.h, buf, 20, ptr::null_mut(), &mut o) };
            if ok == 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(IO_PENDING) { return Err(e); }
                if WaitForSingleObject(self.ev, ms) == WAIT_TIMEOUT {
                    CancelIoEx(self.h, &mut o);
                    // Wait for the actual end before freeing `o` and `buf`.
                    if GetOverlappedResult(self.h, &mut o, &mut n, 1) == 0 { return Ok(None); }
                    return Ok(Some(n as usize));
                }
            }
            if GetOverlappedResult(self.h, &mut o, &mut n, 1) == 0 { return Err(io::Error::last_os_error()); }
            Ok(Some(n as usize))
        }
    }

    /// Next event sent by the device; None on timeout or if the message
    /// received was a reply.
    pub fn event(&self, ms: u32) -> io::Result<Option<[u8; 20]>> {
        if let Some(e) = self.pending.borrow_mut().pop_front() { return Ok(Some(e)); }
        Ok(self.read(ms)?.filter(is_event))
    }

    fn read(&self, ms: u32) -> io::Result<Option<[u8; 20]>> {
        let mut b = [0u8; 20];
        Ok(self.transfer(b.as_mut_ptr(), false, ms)?.map(|_| b))
    }

    fn call_index(&self, idx: u8, func: u8, args: &[u8]) -> io::Result<[u8; 16]> {
        let mut m = [0u8; 20];
        m[..4].copy_from_slice(&[0x11, 0xFF, idx, func << 4 | self.sw_id]);
        m[4..4 + args.len()].copy_from_slice(args);
        if self.transfer(m.as_mut_ptr(), true, 1000)?.is_none() { return err(tr(("write timed out", "écriture expirée"))); }
        let end = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        loop {
            let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            let Some(r) = self.read(left)? else { return err(tr(("no reply", "pas de réponse"))) };
            if r[0] != 0x11 { continue; }
            if r[2] == 0xFF && r[3] == idx && r[4] == m[3] { return err(t!("HID++ error {}", "erreur HID++ {}", r[5])); }
            if r[2] == idx && r[3] == m[3] { return Ok(r[4..].try_into().unwrap()); }
            // Do not lose a button released while waiting.
            if is_event(&r) { self.pending.borrow_mut().push_back(r); }
        }
    }

    pub fn features(&self) -> &[u16] { &self.features }

    pub fn has(&self, feature: u16) -> bool { self.index(feature).is_some() }

    pub fn index(&self, feature: u16) -> Option<u8> {
        self.features.iter().position(|f| *f == feature && feature != 0).map(|i| i as u8)
    }

    pub fn call(&self, feature: u16, func: u8, args: &[u8]) -> io::Result<[u8; 16]> {
        match self.index(feature) {
            Some(i) => self.call_index(i, func, args),
            None => err(t!("feature {feature:04x} missing", "fonction {feature:04x} absente")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sw_ids_are_unique() {
        let ids: Vec<u8> = (0..7).map(|_| take_sw_id().unwrap()).collect();
        for (i, id) in ids.iter().enumerate() {
            assert!((1..16).contains(id) && !ids[..i].contains(id));
        }
        for id in ids { *SW_IDS.lock().unwrap() &= !(1 << id); }
    }
}
