//! `yapyap listen`: waits in the background for one key, from any app, and dictates with it.
//!
//! Press it to start, press it again to stop and type the words where you were. With `--hold`, it is push-to-talk:
//! hold it while you talk and let go to finish. Each press runs `yapyap toggle`, so the floating card, the sounds and
//! the typing are the same as from any other key.
//!
//! The system's own hot-key call, with no crate: RegisterHotKey on Windows, Carbon's RegisterEventHotKey on macOS
//! (which needs no accessibility permission), XGrabKey on X11. Wayland has no global keys for apps: bind a key in
//! the compositor to `yapyap toggle` instead.

/// A key and the modifiers held with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Cmd on macOS, the Windows key on Windows, Super on Linux.
    pub meta: bool,
    /// a-z, 0-9, space, enter, tab, esc, f1-f12.
    pub key: String,
}

/// `ctrl+alt+y`, `cmd+shift+y`, `f9`: modifiers in any order, then one key.
pub fn parse(s: &str) -> Result<Hotkey, String> {
    let mut h = Hotkey { ctrl: false, alt: false, shift: false, meta: false, key: String::new() };
    let parts: Vec<String> = s.split('+').map(|p| p.trim().to_lowercase()).collect();
    let Some((key, mods)) = parts.split_last() else { return Err("hotkey is empty".into()) };
    for m in mods {
        match m.as_str() {
            "ctrl" | "control" => h.ctrl = true,
            "alt" | "option" | "opt" => h.alt = true,
            "shift" => h.shift = true,
            "cmd" | "command" | "super" | "win" | "meta" => h.meta = true,
            other => return Err(format!("hotkey: unknown modifier {other:?} (ctrl, alt, shift, cmd)")),
        }
    }
    let ok = match key.as_str() {
        k if k.chars().count() == 1 => k.chars().all(|c| c.is_ascii_alphanumeric()),
        "space" | "enter" | "return" | "tab" | "esc" | "escape" => true,
        k => k.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n)),
    };
    if !ok {
        return Err(format!("hotkey: unknown key {key:?} (a-z, 0-9, space, enter, tab, esc, f1-f12)"));
    }
    if mods.is_empty() && key.chars().count() == 1 {
        return Err("hotkey: a letter or number alone would stop it being typed; add ctrl, alt, shift or cmd".into());
    }
    h.key = match key.as_str() {
        "return" => "enter".into(),
        "escape" => "esc".into(),
        k => k.into(),
    };
    Ok(h)
}

/// What a key does: starts or stops a dictation by running this program again.
fn run(what: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(exe);
    c.arg(what).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let _ = c.spawn();
}

fn pressed(_hold: bool) {
    run("toggle");
}

fn released(hold: bool) {
    if hold {
        // Give the recording a moment to start if the key was only tapped.
        std::thread::sleep(std::time::Duration::from_millis(120));
        run("stop");
    }
}

pub fn listen(cfg: &crate::config::Config, hold: bool) -> Result<(), String> {
    let h = parse(&cfg.hotkey)?;
    eprintln!(
        "yapyap is listening for {}: {}. Ctrl-C to quit.",
        cfg.hotkey,
        if hold { "hold it while you talk" } else { "press it to start, again to stop" }
    );
    imp::listen(&h, hold)
}

#[cfg(windows)]
mod imp {
    use super::Hotkey;
    use std::ffi::c_void;

    #[repr(C)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(h: *mut c_void, id: i32, mods: u32, vk: u32) -> i32;
        fn GetMessageW(msg: *mut Msg, h: *mut c_void, min: u32, max: u32) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
    }

    fn vk(key: &str) -> u32 {
        match key {
            "space" => 0x20,
            "enter" => 0x0D,
            "tab" => 0x09,
            "esc" => 0x1B,
            k if k.starts_with('f') && k.len() > 1 => 0x6F + k[1..].parse::<u32>().unwrap_or(1),
            k => k.chars().next().unwrap_or('a').to_ascii_uppercase() as u32,
        }
    }

    pub fn listen(h: &Hotkey, hold: bool) -> Result<(), String> {
        let mods = (h.alt as u32) | (h.ctrl as u32) << 1 | (h.shift as u32) << 2 | (h.meta as u32) << 3 | 0x4000; // MOD_NOREPEAT
        let key = vk(&h.key);
        unsafe {
            if RegisterHotKey(std::ptr::null_mut(), 1, mods, key) == 0 {
                return Err("that hotkey is taken by another app; pick another, such as `yapyap hotkey f9`".into());
            }
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == 0x0312 {
                    // WM_HOTKEY
                    super::pressed(hold);
                    if hold {
                        while GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 {
                            std::thread::sleep(std::time::Duration::from_millis(15));
                        }
                        super::released(hold);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Hotkey;
    use std::ffi::c_void;

    #[repr(C)]
    struct EventTypeSpec {
        class: u32,
        kind: u32,
    }

    #[repr(C)]
    struct HotKeyId {
        signature: u32,
        id: u32,
    }

    type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn RegisterEventHotKey(code: u32, mods: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        fn InstallEventHandler(target: *mut c_void, handler: Handler, n: u32, types: *const EventTypeSpec, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn GetEventKind(event: *mut c_void) -> u32;
        fn RunApplicationEventLoop();
    }

    static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    extern "C" fn on_key(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
        let hold = HOLD.load(std::sync::atomic::Ordering::Relaxed);
        match unsafe { GetEventKind(event) } {
            5 => super::pressed(hold), // kEventHotKeyPressed
            6 => super::released(hold),
            _ => {}
        }
        0
    }

    /// Virtual key codes of the ANSI layout.
    fn code(key: &str) -> u32 {
        const LETTERS: &str = "asdfhgzxcv_bqweryt";
        match key {
            "space" => 49,
            "enter" => 36,
            "tab" => 48,
            "esc" => 53,
            "1" => 18, "2" => 19, "3" => 20, "4" => 21, "5" => 23, "6" => 22, "7" => 26, "8" => 28, "9" => 25, "0" => 29,
            "o" => 31, "u" => 32, "i" => 34, "p" => 35, "l" => 37, "j" => 38, "k" => 40, "n" => 45, "m" => 46,
            "f1" => 122, "f2" => 120, "f3" => 99, "f4" => 118, "f5" => 96, "f6" => 97,
            "f7" => 98, "f8" => 100, "f9" => 101, "f10" => 109, "f11" => 103, "f12" => 111,
            k => LETTERS.find(k).map_or(49, |i| i as u32),
        }
    }

    pub fn listen(h: &Hotkey, hold: bool) -> Result<(), String> {
        HOLD.store(hold, std::sync::atomic::Ordering::Relaxed);
        let mods = (h.meta as u32) << 8 | (h.shift as u32) << 9 | (h.alt as u32) << 11 | (h.ctrl as u32) << 12;
        let types = [EventTypeSpec { class: u32::from_be_bytes(*b"keyb"), kind: 5 }, EventTypeSpec { class: u32::from_be_bytes(*b"keyb"), kind: 6 }];
        unsafe {
            let target = GetApplicationEventTarget();
            let mut out = std::ptr::null_mut();
            InstallEventHandler(target, on_key, 2, types.as_ptr(), std::ptr::null_mut(), &mut out);
            let id = HotKeyId { signature: u32::from_be_bytes(*b"yapy"), id: 1 };
            let mut hk = std::ptr::null_mut();
            if RegisterEventHotKey(code(&h.key), mods, id, target, 0, &mut hk) != 0 {
                return Err("that hotkey is taken; pick another, such as `yapyap hotkey cmd+shift+y`".into());
            }
            RunApplicationEventLoop();
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Hotkey;
    use std::ffi::{CString, c_char, c_int, c_uint, c_ulong, c_void};

    unsafe extern "C" {
        fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    unsafe fn sym<T>(lib: *mut c_void, name: &str) -> Option<T> {
        let n = CString::new(name).ok()?;
        let p = unsafe { dlsym(lib, n.as_ptr()) };
        (!p.is_null()).then(|| unsafe { std::mem::transmute_copy(&p) })
    }

    pub fn listen(h: &Hotkey, hold: bool) -> Result<(), String> {
        if std::env::var_os("DISPLAY").is_none() {
            return Err("no X11 display: on Wayland, bind a key in your compositor to `yapyap toggle`".into());
        }
        type Open = unsafe extern "C" fn(*const c_char) -> *mut c_void;
        type Root = unsafe extern "C" fn(*mut c_void) -> c_ulong;
        type ToSym = unsafe extern "C" fn(*const c_char) -> c_ulong;
        type ToCode = unsafe extern "C" fn(*mut c_void, c_ulong) -> u8;
        type Grab = unsafe extern "C" fn(*mut c_void, c_int, c_uint, c_ulong, c_int, c_int, c_int) -> c_int;
        type Next = unsafe extern "C" fn(*mut c_void, *mut [c_ulong; 24]) -> c_int;
        type Repeat = unsafe extern "C" fn(*mut c_void, c_int, *mut c_int) -> c_int;
        type Select = unsafe extern "C" fn(*mut c_void, c_ulong, std::ffi::c_long) -> c_int;
        unsafe {
            let lib = dlopen(c"libX11.so.6".as_ptr(), 2);
            if lib.is_null() {
                return Err("libX11 is not installed".into());
            }
            let missing = || "libX11 is missing a function".to_string();
            let open: Open = sym(lib, "XOpenDisplay").ok_or_else(missing)?;
            let root: Root = sym(lib, "XDefaultRootWindow").ok_or_else(missing)?;
            let to_sym: ToSym = sym(lib, "XStringToKeysym").ok_or_else(missing)?;
            let to_code: ToCode = sym(lib, "XKeysymToKeycode").ok_or_else(missing)?;
            let grab: Grab = sym(lib, "XGrabKey").ok_or_else(missing)?;
            let next: Next = sym(lib, "XNextEvent").ok_or_else(missing)?;
            let select: Select = sym(lib, "XSelectInput").ok_or_else(missing)?;
            let repeat: Option<Repeat> = sym(lib, "XkbSetDetectableAutoRepeat");
            let dpy = open(std::ptr::null());
            if dpy.is_null() {
                return Err("could not open the X display".into());
            }
            let name = match h.key.as_str() {
                "enter" => "Return".to_string(),
                "esc" => "Escape".to_string(),
                "tab" => "Tab".to_string(),
                k if k.starts_with('f') && k.len() > 1 => k.to_uppercase(),
                k => k.to_string(),
            };
            let cname = CString::new(name).map_err(|e| e.to_string())?;
            let code = to_code(dpy, to_sym(cname.as_ptr()));
            if code == 0 {
                return Err("this keyboard has no such key".into());
            }
            let mods = (h.shift as c_uint) | (h.ctrl as c_uint) << 2 | (h.alt as c_uint) << 3 | (h.meta as c_uint) << 6;
            let r = root(dpy);
            // Also with Caps Lock (2) and Num Lock (16) on, or the key would not fire while they are.
            for extra in [0, 2, 16, 18] {
                grab(dpy, code as c_int, mods | extra, r, 1, 1, 1);
            }
            select(dpy, r, 1 | 2); // KeyPressMask | KeyReleaseMask
            if let Some(rep) = repeat {
                rep(dpy, 1, std::ptr::null_mut()); // a held key sends one press and one release
            }
            let mut ev = [0 as c_ulong; 24];
            loop {
                next(dpy, &mut ev);
                match ev[0] as u32 as c_int {
                    2 => super::pressed(hold),
                    3 => super::released(hold),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod imp {
    pub fn listen(_: &super::Hotkey, _: bool) -> Result<(), String> {
        Err("global keys are not supported on this system; bind a key to `yapyap toggle`".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keys() {
        let h = parse("Ctrl+Alt+Space").unwrap();
        assert!(h.ctrl && h.alt && !h.shift && !h.meta);
        assert_eq!(h.key, "space");
        assert_eq!(parse("cmd+shift+return").unwrap().key, "enter");
        assert!(parse("f9").is_ok());
        assert!(parse("y").is_err());
        assert!(parse("hyper+y").is_err());
        assert!(parse("ctrl+f13").is_err());
    }
}
