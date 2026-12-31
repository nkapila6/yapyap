//! A small floating window with the live words, for `yapyap toggle` from a hotkey. It never takes the keyboard focus,
//! so the words can be typed into the field you were in when you stop.
//!
//! Each system's own window API, called directly: AppKit on macOS, Win32 on Windows, Xlib on Linux (loaded when it
//! is there, so a system without X11 still runs yapyap). No crate. Wayland has no standard way to float a window that
//! takes no focus, so there is no overlay there; the toggle's sounds and notifications still say what it does.

/// The words to show: the last `lines` lines of `text` at `cols` characters a line, with "…" when some are cut.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux", test)), allow(dead_code))]
fn tail(text: &str, cols: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let n = cur.chars().count();
        if n > 0 && n + 1 + word.chars().count() > cols {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.len() > lines {
        out.drain(..out.len() - lines);
        out[0].insert_str(0, "… ");
    }
    out
}

/// The most lines of words the card grows to; after that the oldest lines scroll off.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
const MAX_LINES: usize = 6;

/// The top line: the name, then what it is doing.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
fn heading(status: &str) -> String {
    format!("yapyap   {status}")
}

pub use imp::Overlay;

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CString, c_char, c_void};

    type Id = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Id;
        fn objc_msgSend();
    }
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSDefaultRunLoopMode: Id;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayBounds(display: u32) -> Rect;
    }

    fn cls(name: &str) -> Id {
        let c = CString::new(name).unwrap();
        unsafe { objc_getClass(c.as_ptr()) }
    }

    fn sel(name: &str) -> Id {
        let c = CString::new(name).unwrap();
        unsafe { sel_registerName(c.as_ptr()) }
    }

    /// `[obj sel args...]`, with the argument and return types written out, as objc_msgSend needs.
    macro_rules! msg {
        ($obj:expr, $sel:expr $(, $a:expr => $t:ty)* ; $r:ty) => {{
            let f: unsafe extern "C" fn(Id, Id $(, $t)*) -> $r =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            f($obj, sel($sel) $(, $a)*)
        }};
    }

    unsafe fn nsstring(s: &str) -> Id {
        unsafe {
            let a: Id = msg!(cls("NSString"), "alloc"; Id);
            let s: Id = msg!(a, "initWithBytes:length:encoding:", s.as_ptr() as *const c_void => *const c_void,
                s.len() => usize, 4usize => usize; Id); // NSUTF8StringEncoding
            msg!(s, "autorelease"; Id)
        }
    }

    /// Runs `f` inside an autorelease pool, as AppKit expects of code outside its own run loop.
    fn pooled<T>(f: impl FnOnce() -> T) -> T {
        unsafe {
            let pool: Id = msg!(cls("NSAutoreleasePool"), "new"; Id);
            let r = f();
            let _: () = msg!(pool, "drain"; ());
            r
        }
    }

    pub struct Overlay {
        app: Id,
        panel: Id,
        status: Id,
        text: Id,
    }

    const W: f64 = 560.0;
    const H: f64 = 72.0; // with one line of words; each more line adds LINE
    const LINE: f64 = 20.0;
    const BOTTOM: f64 = 96.0;

    impl Overlay {
        pub fn open() -> Option<Overlay> {
            pooled(|| unsafe {
                let app: Id = msg!(cls("NSApplication"), "sharedApplication"; Id);
                if app.is_null() {
                    return None;
                }
                // An accessory app: no Dock icon, and it never becomes the active app.
                let _: bool = msg!(app, "setActivationPolicy:", 1isize => isize; bool);
                let _: () = msg!(app, "finishLaunching"; ());

                let screen = CGDisplayBounds(CGMainDisplayID());
                let frame = Rect { x: (screen.w - W) / 2.0, y: BOTTOM, w: W, h: H };
                let panel: Id = msg!(cls("NSPanel"), "alloc"; Id);
                // Borderless (0) and non-activating (1 << 7): clicks and showing it never take the focus.
                let panel: Id = msg!(panel, "initWithContentRect:styleMask:backing:defer:", frame => Rect,
                    128usize => usize, 2usize => usize, false => bool; Id);
                if panel.is_null() {
                    return None;
                }
                let _: () = msg!(panel, "setLevel:", 25isize => isize; ()); // the status-bar level: above windows
                let _: () = msg!(panel, "setFloatingPanel:", true => bool; ());
                let _: () = msg!(panel, "setHidesOnDeactivate:", false => bool; ());
                let _: () = msg!(panel, "setIgnoresMouseEvents:", true => bool; ());
                let _: () = msg!(panel, "setHasShadow:", true => bool; ());
                let _: () = msg!(panel, "setOpaque:", false => bool; ());
                // On every Space, and over full-screen apps.
                let _: () = msg!(panel, "setCollectionBehavior:", (1usize | 16 | 256) => usize; ());
                let clear: Id = msg!(cls("NSColor"), "clearColor"; Id);
                let _: () = msg!(panel, "setBackgroundColor:", clear => Id; ());

                // A dark rounded card.
                let content: Id = msg!(panel, "contentView"; Id);
                let _: () = msg!(content, "setWantsLayer:", true => bool; ());
                let layer: Id = msg!(content, "layer"; Id);
                let (br, bgg, bb) = crate::theme::BG;
                let bg: Id = msg!(cls("NSColor"), "colorWithCalibratedRed:green:blue:alpha:", br as f64 / 255.0 => f64,
                    bgg as f64 / 255.0 => f64, bb as f64 / 255.0 => f64, 0.96f64 => f64; Id);
                let cg: Id = msg!(bg, "CGColor"; Id);
                let _: () = msg!(layer, "setBackgroundColor:", cg => Id; ());
                let _: () = msg!(layer, "setCornerRadius:", 14.0f64 => f64; ());

                let status: Id = msg!(cls("NSTextField"), "labelWithString:", nsstring("● listening") => Id; Id);
                let (ar, ag, ab) = crate::theme::accent();
                let coral: Id = msg!(cls("NSColor"), "colorWithCalibratedRed:green:blue:alpha:", ar as f64 / 255.0 => f64,
                    ag as f64 / 255.0 => f64, ab as f64 / 255.0 => f64, 1.0f64 => f64; Id);
                let bold: Id = msg!(cls("NSFont"), "boldSystemFontOfSize:", 13.0f64 => f64; Id);
                let _: () = msg!(status, "setTextColor:", coral => Id; ());
                let _: () = msg!(status, "setFont:", bold => Id; ());
                let _: () = msg!(status, "setFrame:", Rect { x: 18.0, y: H - 32.0, w: W - 36.0, h: 18.0 } => Rect; ());

                let text: Id = msg!(cls("NSTextField"), "wrappingLabelWithString:", nsstring("") => Id; Id);
                let white: Id = msg!(cls("NSColor"), "whiteColor"; Id);
                let font: Id = msg!(cls("NSFont"), "systemFontOfSize:", 15.0f64 => f64; Id);
                let _: () = msg!(text, "setTextColor:", white => Id; ());
                let _: () = msg!(text, "setFont:", font => Id; ());
                let _: () = msg!(text, "setFrame:", Rect { x: 18.0, y: 10.0, w: W - 36.0, h: H - 46.0 } => Rect; ());

                let _: () = msg!(content, "addSubview:", status => Id; ());
                let _: () = msg!(content, "addSubview:", text => Id; ());
                let _: () = msg!(panel, "orderFrontRegardless"; ());
                Some(Overlay { app, panel, status, text })
            })
        }

        pub fn set(&mut self, status: &str, text: &str) {
            let lines = super::tail(text, 60, super::MAX_LINES);
            let n = lines.len().max(1) as f64;
            let lines = lines.join("\n");
            let h = H + (n - 1.0) * LINE;
            pooled(|| unsafe {
                // Grow upwards: the bottom edge stays where it is.
                let f: Rect = msg!(self.panel, "frame"; Rect);
                if f.h != h {
                    let _: () = msg!(self.panel, "setFrame:display:", Rect { h, ..f } => Rect, true => bool; ());
                    let _: () = msg!(self.status, "setFrame:", Rect { x: 18.0, y: h - 32.0, w: W - 36.0, h: 18.0 } => Rect; ());
                    let _: () = msg!(self.text, "setFrame:", Rect { x: 18.0, y: 10.0, w: W - 36.0, h: h - 46.0 } => Rect; ());
                }
                let status = super::heading(status);
                let status = status.as_str();
                let _: () = msg!(self.status, "setStringValue:", nsstring(status) => Id; ());
                let _: () = msg!(self.text, "setStringValue:", nsstring(&lines) => Id; ());
                let _: () = msg!(self.panel, "display"; ());
            });
        }

        /// Lets AppKit handle its events. Call it often (every few tens of milliseconds).
        pub fn pump(&mut self) {
            pooled(|| unsafe {
                let past: Id = msg!(cls("NSDate"), "distantPast"; Id);
                loop {
                    let e: Id = msg!(self.app, "nextEventMatchingMask:untilDate:inMode:dequeue:", u64::MAX => u64,
                        past => Id, NSDefaultRunLoopMode => Id, true => bool; Id);
                    if e.is_null() {
                        break;
                    }
                    let _: () = msg!(self.app, "sendEvent:", e => Id; ());
                }
            });
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            pooled(|| unsafe {
                let _: () = msg!(self.panel, "orderOut:", std::ptr::null_mut::<c_void>() => Id; ());
                let _: () = msg!(self.panel, "close"; ());
            });
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};

    type Hwnd = isize;

    #[repr(C)]
    struct WndClassExW {
        size: u32,
        style: u32,
        proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
        cls_extra: i32,
        wnd_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
        icon_sm: isize,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(c: *const WndClassExW) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
            parent: Hwnd, menu: isize, instance: isize, param: *mut c_void) -> Hwnd;
        fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
        fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        fn SetLayeredWindowAttributes(h: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
        fn SetWindowTextW(h: Hwnd, text: *const u16) -> i32;
        fn SendMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
        fn PeekMessageW(msg: *mut Msg, h: Hwnd, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn DestroyWindow(h: Hwnd) -> i32;
        fn GetDlgCtrlID(h: Hwnd) -> i32;
        fn SetWindowPos(h: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, cy: i32, flags: u32) -> i32;
        fn MoveWindow(h: Hwnd, x: i32, y: i32, w: i32, cy: i32, repaint: i32) -> i32;
        fn GetDC(h: Hwnd) -> isize;
        fn ReleaseDC(h: Hwnd, dc: isize) -> i32;
        fn DrawTextW(dc: isize, text: *const u16, n: i32, rect: *mut [i32; 4], format: u32) -> i32;
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, ini: u32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
        fn SetTextColor(dc: isize, color: u32) -> u32;
        fn SetBkColor(dc: isize, color: u32) -> u32;
        fn SelectObject(dc: isize, obj: isize) -> isize;
        #[allow(clippy::too_many_arguments)]
        fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32,
            charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn LoadLibraryW(name: *const u16) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
    }

    /// Rounded corners on Windows 11 (dwmapi, loaded when it is there).
    fn round_corners(h: Hwnd) {
        unsafe {
            let dwm = LoadLibraryW(wide("dwmapi.dll").as_ptr());
            let f = if dwm == 0 { std::ptr::null_mut() } else { GetProcAddress(dwm, c"DwmSetWindowAttribute".as_ptr().cast()) };
            if !f.is_null() {
                let set: unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32 = std::mem::transmute(f);
                let round: u32 = 2; // DWMWCP_ROUND
                set(h, 33, (&round as *const u32).cast(), 4); // DWMWA_WINDOW_CORNER_PREFERENCE
            }
        }
    }

    // COLORREF is 0x00BBGGRR.
    fn colorref((r, g, b): (u8, u8, u8)) -> u32 {
        (b as u32) << 16 | (g as u32) << 8 | r as u32
    }
    const BG: u32 = 0x001D_1818;
    const WHITE: u32 = 0x00FF_FFFF;
    const STATUS_ID: isize = 1;
    const TEXT_ID: isize = 2;
    static BRUSH: AtomicIsize = AtomicIsize::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    unsafe extern "system" fn proc_(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
        const WM_CTLCOLORSTATIC: u32 = 0x0138;
        const WM_NCHITTEST: u32 = 0x0084;
        unsafe {
            match m {
                WM_CTLCOLORSTATIC => {
                    let color = if GetDlgCtrlID(l) as isize == STATUS_ID { colorref(crate::theme::accent()) } else { WHITE };
                    SetTextColor(w as isize, color);
                    SetBkColor(w as isize, BG);
                    BRUSH.load(Ordering::Relaxed)
                }
                WM_NCHITTEST => -1, // HTTRANSPARENT: clicks go to the window under it
                _ => DefWindowProcW(h, m, w, l),
            }
        }
    }

    pub struct Overlay {
        hwnd: Hwnd,
        status: Hwnd,
        text: Hwnd,
        font: isize,
        x: i32,
        bottom: i32,
        h: i32,
    }

    const W: i32 = 600;
    const H: i32 = 76; // with one line of words
    const LINE: i32 = 25;

    impl Overlay {
        pub fn open() -> Option<Overlay> {
            unsafe {
                let inst = GetModuleHandleW(std::ptr::null());
                if BRUSH.load(Ordering::Relaxed) == 0 {
                    BRUSH.store(CreateSolidBrush(BG), Ordering::Relaxed);
                }
                let class = wide("yapyap-overlay");
                let wc = WndClassExW {
                    size: std::mem::size_of::<WndClassExW>() as u32,
                    style: 0,
                    proc_,
                    cls_extra: 0,
                    wnd_extra: 0,
                    instance: inst,
                    icon: 0,
                    cursor: 0,
                    background: BRUSH.load(Ordering::Relaxed),
                    menu_name: std::ptr::null(),
                    class_name: class.as_ptr(),
                    icon_sm: 0,
                };
                RegisterClassExW(&wc); // fails harmlessly when it is already registered

                // The bottom of the work area (above the taskbar), centred.
                let mut work = [0i32; 4];
                SystemParametersInfoW(0x0030, 0, work.as_mut_ptr().cast(), 0); // SPI_GETWORKAREA
                let (x, bottom) = ((work[0] + work[2] - W) / 2, work[3] - 48);
                let y = bottom - H;

                // Topmost, no taskbar button, never activated, see-through to clicks, translucent.
                let ex = 0x0000_0008 | 0x0000_0080 | 0x0800_0000 | 0x0000_0020 | 0x0008_0000;
                let title = wide("yapyap");
                let hwnd = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), 0x8000_0000, x, y, W, H, 0, 0, inst,
                    std::ptr::null_mut());
                if hwnd == 0 {
                    return None;
                }
                SetLayeredWindowAttributes(hwnd, 0, 240, 2); // LWA_ALPHA
                round_corners(hwnd);

                let stat = wide("STATIC");
                let empty = wide("");
                let child = 0x4000_0000 | 0x1000_0000 | 0x80; // WS_CHILD | WS_VISIBLE | SS_NOPREFIX (show "&")
                let status = CreateWindowExW(0, stat.as_ptr(), empty.as_ptr(), child, 18, 12, W - 36, 20, hwnd,
                    STATUS_ID, inst, std::ptr::null_mut());
                let text = CreateWindowExW(0, stat.as_ptr(), empty.as_ptr(), child, 18, 40, W - 36, H - 48, hwnd,
                    TEXT_ID, inst, std::ptr::null_mut());
                let face = wide("Segoe UI");
                let bold = CreateFontW(-15, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
                let normal = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
                SendMessageW(status, 0x0030, bold as usize, 0); // WM_SETFONT
                SendMessageW(text, 0x0030, normal as usize, 0);
                ShowWindow(hwnd, 4); // SW_SHOWNOACTIVATE
                Some(Overlay { hwnd, status, text, font: normal, x, bottom, h: H })
            }
        }

        pub fn set(&mut self, status: &str, text: &str) {
            let lines = super::tail(text, 56, super::MAX_LINES).join(" ");
            let words = wide(&lines);
            unsafe {
                // How tall the words are when wrapped at the label's width, at most MAX_LINES lines.
                let dc = GetDC(self.text);
                let old = SelectObject(dc, self.font);
                let mut r = [0, 0, W - 36, 0];
                DrawTextW(dc, words.as_ptr(), -1, &mut r, 0x400 | 0x10 | 0x800); // CALCRECT | WORDBREAK | NOPREFIX
                SelectObject(dc, old);
                ReleaseDC(self.text, dc);
                let text_h = r[3].clamp(LINE, LINE * super::MAX_LINES as i32);
                let h = H - LINE + text_h;
                if h != self.h {
                    // Grow upwards: the bottom edge stays above the taskbar.
                    self.h = h;
                    SetWindowPos(self.hwnd, -1, self.x, self.bottom - h, W, h, 0x10); // topmost, SWP_NOACTIVATE
                    MoveWindow(self.text, 18, 40, W - 36, text_h + 4, 1);
                }
                SetWindowTextW(self.status, wide(&super::heading(status)).as_ptr());
                SetWindowTextW(self.text, words.as_ptr());
            }
        }

        pub fn pump(&mut self) {
            unsafe {
                let mut m: Msg = std::mem::zeroed();
                while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::{CString, c_char, c_int, c_ulong, c_void};

    type Display = c_void;
    type Window = c_ulong;

    #[repr(C)]
    struct SetWindowAttributes {
        background_pixmap: c_ulong,
        background_pixel: c_ulong,
        border_pixmap: c_ulong,
        border_pixel: c_ulong,
        bit_gravity: c_int,
        win_gravity: c_int,
        backing_store: c_int,
        backing_planes: c_ulong,
        backing_pixel: c_ulong,
        save_under: c_int,
        event_mask: std::ffi::c_long,
        do_not_propagate_mask: std::ffi::c_long,
        override_redirect: c_int,
        colormap: c_ulong,
        cursor: c_ulong,
    }

    unsafe extern "C" {
        fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
    }

    /// The Xlib functions yapyap uses, found in libX11 at run time.
    struct X {
        open_display: unsafe extern "C" fn(*const c_char) -> *mut Display,
        default_screen: unsafe extern "C" fn(*mut Display) -> c_int,
        root_window: unsafe extern "C" fn(*mut Display, c_int) -> Window,
        display_width: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
        display_height: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
        move_resize_window: unsafe extern "C" fn(*mut Display, Window, c_int, c_int, u32, u32) -> c_int,
        create_simple_window:
            unsafe extern "C" fn(*mut Display, Window, c_int, c_int, u32, u32, u32, c_ulong, c_ulong) -> Window,
        change_window_attributes: unsafe extern "C" fn(*mut Display, Window, c_ulong, *mut SetWindowAttributes) -> c_int,
        map_raised: unsafe extern "C" fn(*mut Display, Window) -> c_int,
        create_gc: unsafe extern "C" fn(*mut Display, Window, c_ulong, *mut c_void) -> *mut c_void,
        set_foreground: unsafe extern "C" fn(*mut Display, *mut c_void, c_ulong) -> c_int,
        clear_window: unsafe extern "C" fn(*mut Display, Window) -> c_int,
        create_font_set: unsafe extern "C" fn(
            *mut Display,
            *const c_char,
            *mut *mut *mut c_char,
            *mut c_int,
            *mut *mut c_char,
        ) -> *mut c_void,
        utf8_draw_string:
            unsafe extern "C" fn(*mut Display, Window, *mut c_void, *mut c_void, c_int, c_int, *const c_char, c_int),
        draw_string: unsafe extern "C" fn(*mut Display, Window, *mut c_void, c_int, c_int, *const c_char, c_int) -> c_int,
        pending: unsafe extern "C" fn(*mut Display) -> c_int,
        next_event: unsafe extern "C" fn(*mut Display, *mut [i64; 24]) -> c_int,
        flush: unsafe extern "C" fn(*mut Display) -> c_int,
        destroy_window: unsafe extern "C" fn(*mut Display, Window) -> c_int,
        close_display: unsafe extern "C" fn(*mut Display) -> c_int,
    }

    impl X {
        fn load() -> Option<X> {
            unsafe {
                let lib = dlopen(c"libX11.so.6".as_ptr(), 2); // RTLD_NOW
                if lib.is_null() {
                    return None;
                }
                macro_rules! f {
                    ($name:literal) => {{
                        let p = dlsym(lib, CString::new($name).ok()?.as_ptr());
                        if p.is_null() {
                            return None;
                        }
                        std::mem::transmute(p)
                    }};
                }
                Some(X {
                    open_display: f!("XOpenDisplay"),
                    default_screen: f!("XDefaultScreen"),
                    root_window: f!("XRootWindow"),
                    display_width: f!("XDisplayWidth"),
                    display_height: f!("XDisplayHeight"),
                    move_resize_window: f!("XMoveResizeWindow"),
                    create_simple_window: f!("XCreateSimpleWindow"),
                    change_window_attributes: f!("XChangeWindowAttributes"),
                    map_raised: f!("XMapRaised"),
                    create_gc: f!("XCreateGC"),
                    set_foreground: f!("XSetForeground"),
                    clear_window: f!("XClearWindow"),
                    create_font_set: f!("XCreateFontSet"),
                    utf8_draw_string: f!("Xutf8DrawString"),
                    draw_string: f!("XDrawString"),
                    pending: f!("XPending"),
                    next_event: f!("XNextEvent"),
                    flush: f!("XFlush"),
                    destroy_window: f!("XDestroyWindow"),
                    close_display: f!("XCloseDisplay"),
                })
            }
        }
    }

    pub struct Overlay {
        x: X,
        dpy: *mut Display,
        win: Window,
        gc: *mut c_void,
        fonts: *mut c_void,
        status: String,
        text: String,
        px: c_int,
        bottom: c_int,
        h: u32,
    }

    const W: u32 = 560;
    const H: u32 = 80; // with one line of words
    const LINE: u32 = 24;
    const BG: c_ulong = 0x18181D;
    fn accent() -> c_ulong {
        let (r, g, b) = crate::theme::accent();
        (r as c_ulong) << 16 | (g as c_ulong) << 8 | b as c_ulong
    }
    const WHITE: c_ulong = 0xFFFFFF;

    impl Overlay {
        pub fn open() -> Option<Overlay> {
            std::env::var_os("DISPLAY")?; // X11, or XWayland
            let x = X::load()?;
            unsafe {
                setlocale(6, c"".as_ptr()); // LC_ALL from the environment, for UTF-8 text
                let dpy = (x.open_display)(std::ptr::null());
                if dpy.is_null() {
                    return None;
                }
                let scr = (x.default_screen)(dpy);
                let root = (x.root_window)(dpy, scr);
                let (sw, sh) = ((x.display_width)(dpy, scr), (x.display_height)(dpy, scr));
                let (px, bottom) = ((sw - W as c_int) / 2, sh - 96);
                let py = bottom - H as c_int;
                let win = (x.create_simple_window)(dpy, root, px, py, W, H, 0, 0, BG);
                // Override-redirect: the window manager leaves it alone, so it floats and never takes the focus.
                let mut attrs: SetWindowAttributes = std::mem::zeroed();
                attrs.override_redirect = 1;
                (x.change_window_attributes)(dpy, win, 1 << 9, &mut attrs); // CWOverrideRedirect
                (x.map_raised)(dpy, win);
                let gc = (x.create_gc)(dpy, win, 0, std::ptr::null_mut());
                let (mut missing, mut n, mut def) = (std::ptr::null_mut(), 0, std::ptr::null_mut());
                let fonts = (x.create_font_set)(dpy, c"-*-*-medium-r-normal--18-*-*-*-*-*-*-*,*".as_ptr(),
                    &mut missing, &mut n, &mut def);
                (x.flush)(dpy);
                Some(Overlay { x, dpy, win, gc, fonts, status: String::new(), text: String::new(), px, bottom, h: H })
            }
        }

        fn line(&self, s: &str, y: c_int, color: c_ulong) {
            let Ok(c) = CString::new(s) else { return };
            unsafe {
                (self.x.set_foreground)(self.dpy, self.gc, color);
                if self.fonts.is_null() {
                    (self.x.draw_string)(self.dpy, self.win, self.gc, 18, y, c.as_ptr(), s.len() as c_int);
                } else {
                    (self.x.utf8_draw_string)(self.dpy, self.win, self.fonts, self.gc, 18, y, c.as_ptr(), s.len() as c_int);
                }
            }
        }

        fn draw(&mut self) {
            let lines = super::tail(&self.text, 56, super::MAX_LINES);
            let h = H + (lines.len().max(1) as u32 - 1) * LINE;
            if h != self.h {
                // Grow upwards: the bottom edge stays where it is.
                self.h = h;
                unsafe { (self.x.move_resize_window)(self.dpy, self.win, self.px, self.bottom - h as c_int, W, h) };
            }
            unsafe { (self.x.clear_window)(self.dpy, self.win) };
            self.line(&super::heading(&self.status), 28, accent());
            for (i, l) in lines.iter().enumerate() {
                self.line(l, 56 + 24 * i as c_int, WHITE);
            }
            unsafe { (self.x.flush)(self.dpy) };
        }

        pub fn set(&mut self, status: &str, text: &str) {
            if self.status != status || self.text != text {
                self.status = status.to_string();
                self.text = text.to_string();
                self.draw();
            }
        }

        pub fn pump(&mut self) {
            let mut redraw = false;
            unsafe {
                while (self.x.pending)(self.dpy) > 0 {
                    let mut ev = [0i64; 24];
                    (self.x.next_event)(self.dpy, &mut ev);
                    redraw |= ev[0] as i32 == 12; // Expose
                }
            }
            if redraw {
                self.draw();
            }
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            unsafe {
                (self.x.destroy_window)(self.dpy, self.win);
                (self.x.close_display)(self.dpy);
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod imp {
    pub struct Overlay;
    impl Overlay {
        pub fn open() -> Option<Overlay> {
            None
        }
        pub fn set(&mut self, _status: &str, _text: &str) {}
        pub fn pump(&mut self) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail("one two three four", 10, 1), ["… three four"]);
        assert_eq!(tail("one two", 9, 3), ["one two"]);
        assert!(tail("", 9, 3).is_empty());
    }
}
