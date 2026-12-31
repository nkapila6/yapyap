//! A small floating card with the voice orb and the live words, for `yapyap toggle` from a hotkey: the same card and
//! orb as the Android app's bubble. It never takes the keyboard focus, so the words can be typed into the field you
//! were in when you stop. The orb is drawn by [crate::ui::orb], the same pixels on every system.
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

pub use crate::ui::orb::Phase;
pub use imp::Overlay;

/// What the card shows, handed from the recorder to whatever draws the card.
#[cfg_attr(not(windows), allow(dead_code))]
struct Shared {
    alive: bool,
    /// The words or the status changed since the card was last laid out.
    changed: bool,
    phase: Phase,
    /// The loudest level heard since the last frame.
    level: f32,
    status: String,
    text: String,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Shared {
    fn new() -> Shared {
        Shared { alive: true, changed: true, phase: Phase::Loading, level: 0.0, status: String::new(), text: String::new() }
    }

    fn update(&mut self, phase: Phase, status: &str, text: &str, level: f32) {
        if self.status != status || self.text != text {
            self.status = status.to_string();
            self.text = text.to_string();
            self.changed = true;
        }
        self.phase = phase;
        self.level = self.level.max(level);
    }
}

/// The orb's square at the left of the card, and the orb's radius in it, in points.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
const ORB_BOX: f64 = 84.0;
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
const ORB_CORE: f32 = 20.0;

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
        fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
        fn CGColorSpaceRelease(space: *mut c_void);
        fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bits: usize, row: usize, space: *mut c_void,
            info: u32) -> *mut c_void;
        fn CGBitmapContextCreateImage(ctx: *mut c_void) -> *mut c_void;
        fn CGContextRelease(ctx: *mut c_void);
        fn CGImageRelease(img: *mut c_void);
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
        /// The orb's view: each frame its layer shows a new picture of the orb.
        orbv: Id,
        orb: Orb,
        last: Instant,
        shared: Shared,
    }

    use super::{ORB_BOX, ORB_CORE, Phase, Shared};
    use crate::ui::orb::{Canvas, Orb};
    use std::time::Instant;

    const W: f64 = 580.0;
    const H: f64 = 80.0; // with one line of words; each more line adds LINE
    const TX: f64 = ORB_BOX;
    const TW: f64 = W - ORB_BOX - 18.0;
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
                let _: () = msg!(layer, "setCornerRadius:", 16.0f64 => f64; ());

                let status: Id = msg!(cls("NSTextField"), "labelWithString:", nsstring("● listening") => Id; Id);
                let (ar, ag, ab) = crate::theme::accent();
                let coral: Id = msg!(cls("NSColor"), "colorWithCalibratedRed:green:blue:alpha:", ar as f64 / 255.0 => f64,
                    ag as f64 / 255.0 => f64, ab as f64 / 255.0 => f64, 1.0f64 => f64; Id);
                let bold: Id = msg!(cls("NSFont"), "boldSystemFontOfSize:", 13.0f64 => f64; Id);
                let _: () = msg!(status, "setTextColor:", coral => Id; ());
                let _: () = msg!(status, "setFont:", bold => Id; ());
                let _: () = msg!(status, "setFrame:", Rect { x: TX, y: H - 32.0, w: TW, h: 18.0 } => Rect; ());

                let text: Id = msg!(cls("NSTextField"), "wrappingLabelWithString:", nsstring("") => Id; Id);
                let white: Id = msg!(cls("NSColor"), "whiteColor"; Id);
                let font: Id = msg!(cls("NSFont"), "systemFontOfSize:", 15.0f64 => f64; Id);
                let _: () = msg!(text, "setTextColor:", white => Id; ());
                let _: () = msg!(text, "setFont:", font => Id; ());
                let _: () = msg!(text, "setFrame:", Rect { x: TX, y: 10.0, w: TW, h: H - 46.0 } => Rect; ());

                let orbv: Id = msg!(cls("NSView"), "alloc"; Id);
                let orbv: Id = msg!(orbv, "initWithFrame:", Rect { x: 2.0, y: H - ORB_BOX, w: ORB_BOX, h: ORB_BOX } => Rect; Id);
                let _: () = msg!(orbv, "setWantsLayer:", true => bool; ());
                let _: Id = msg!(orbv, "autorelease"; Id);

                let _: () = msg!(content, "addSubview:", orbv => Id; ());
                let _: () = msg!(content, "addSubview:", status => Id; ());
                let _: () = msg!(content, "addSubview:", text => Id; ());
                let _: () = msg!(panel, "orderFrontRegardless"; ());
                let orb = Orb::new(crate::theme::accent(), &crate::theme::orb_style());
                Some(Overlay { app, panel, status, text, orbv, orb, last: Instant::now(), shared: Shared::new() })
            })
        }

        pub fn set(&mut self, phase: Phase, status: &str, text: &str, level: f32) {
            self.shared.update(phase, status, text, level);
            self.orb.set_phase(phase);
            if level > 0.0 {
                self.orb.level(level);
            }
            if !std::mem::take(&mut self.shared.changed) {
                return;
            }
            let lines = super::tail(text, 60, super::MAX_LINES);
            let n = lines.len().max(1) as f64;
            let lines = lines.join("\n");
            let h = H + (n - 1.0) * LINE;
            pooled(|| unsafe {
                // Grow upwards: the bottom edge stays where it is.
                let f: Rect = msg!(self.panel, "frame"; Rect);
                if f.h != h {
                    let _: () = msg!(self.panel, "setFrame:display:", Rect { h, ..f } => Rect, true => bool; ());
                    let _: () = msg!(self.status, "setFrame:", Rect { x: TX, y: h - 32.0, w: TW, h: 18.0 } => Rect; ());
                    let _: () = msg!(self.orbv, "setFrame:", Rect { x: 2.0, y: h - ORB_BOX, w: ORB_BOX, h: ORB_BOX } => Rect; ());
                    let _: () = msg!(self.text, "setFrame:", Rect { x: TX, y: 10.0, w: TW, h: h - 46.0 } => Rect; ());
                }
                let _: () = msg!(self.status, "setStringValue:", nsstring(status) => Id; ());
                let _: () = msg!(self.text, "setStringValue:", nsstring(&lines) => Id; ());
                let _: () = msg!(self.panel, "display"; ());
            });
        }

        /// Draws the orb at twice the size, for sharp edges on Retina screens, and hands the picture to its layer.
        fn draw_orb(&mut self) {
            let now = Instant::now();
            self.orb.step((now - self.last).as_secs_f32());
            self.last = now;
            let n = (ORB_BOX * 2.0) as usize;
            let mut c = Canvas::new(n, n);
            self.orb.draw(&mut c, n as f32 / 2.0, n as f32 / 2.0, ORB_CORE * 2.0);
            pooled(|| unsafe {
                let space = CGColorSpaceCreateDeviceRGB();
                // Premultiplied, alpha first, little-endian: 0xAARRGGBB as the canvas keeps it.
                let ctx = CGBitmapContextCreate(c.px.as_mut_ptr().cast(), n, n, 8, n * 4, space, 2 | 8192);
                if !ctx.is_null() {
                    let img = CGBitmapContextCreateImage(ctx);
                    if !img.is_null() {
                        let layer: Id = msg!(self.orbv, "layer"; Id);
                        let _: () = msg!(layer, "setContents:", img => Id; ());
                        CGImageRelease(img);
                    }
                    CGContextRelease(ctx);
                }
                CGColorSpaceRelease(space);
            });
        }

        /// Lets AppKit handle its events and moves the orb on. Call it often (every few tens of milliseconds).
        pub fn pump(&mut self) {
            self.draw_orb();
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
    use super::{Phase, Shared};
    use crate::ui::orb::{Canvas, Orb};
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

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

    #[repr(C)]
    struct BitmapInfo {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_ppm: i32,
        y_ppm: i32,
        clr_used: u32,
        clr_important: u32,
        colors: [u32; 1],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(c: *const WndClassExW) -> u16;
        fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
            parent: Hwnd, menu: isize, instance: isize, param: *mut c_void) -> Hwnd;
        fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
        fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        fn PeekMessageW(msg: *mut Msg, h: Hwnd, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn DestroyWindow(h: Hwnd) -> i32;
        fn GetDC(h: Hwnd) -> isize;
        fn ReleaseDC(h: Hwnd, dc: isize) -> i32;
        fn DrawTextW(dc: isize, text: *const u16, n: i32, rect: *mut [i32; 4], format: u32) -> i32;
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut c_void, ini: u32) -> i32;
        fn UpdateLayeredWindow(h: Hwnd, dst: isize, pos: *const [i32; 2], size: *const [i32; 2], src: isize,
            src_pos: *const [i32; 2], key: u32, blend: *const u32, flags: u32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn CreateDIBSection(dc: isize, info: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: isize,
            offset: u32) -> isize;
        fn DeleteDC(dc: isize) -> i32;
        fn DeleteObject(obj: isize) -> i32;
        fn SetTextColor(dc: isize, color: u32) -> u32;
        fn SetBkMode(dc: isize, mode: i32) -> i32;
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
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn timeBeginPeriod(ms: u32) -> u32;
        fn timeEndPeriod(ms: u32) -> u32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    // COLORREF is 0x00BBGGRR.
    fn colorref((r, g, b): (u8, u8, u8)) -> u32 {
        (b as u32) << 16 | (g as u32) << 8 | r as u32
    }

    unsafe extern "system" fn proc_(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
        const WM_NCHITTEST: u32 = 0x0084;
        if m == WM_NCHITTEST {
            return -1; // HTTRANSPARENT: clicks go to the window under it
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    /// Sharp text and shapes on scaled displays: the window says it draws at the screen's real size, and gets its
    /// scale, 1 at 96 dots an inch. Both calls are looked up, so an older Windows draws at 1.
    fn dpi_scale() -> f32 {
        unsafe {
            let user = LoadLibraryW(wide("user32.dll").as_ptr());
            if user == 0 {
                return 1.0;
            }
            let aware = GetProcAddress(user, c"SetThreadDpiAwarenessContext".as_ptr().cast());
            if !aware.is_null() {
                let f: unsafe extern "system" fn(isize) -> isize = std::mem::transmute(aware);
                f(-4); // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
            }
            let dpi = GetProcAddress(user, c"GetDpiForSystem".as_ptr().cast());
            if dpi.is_null() {
                return 1.0;
            }
            let f: unsafe extern "system" fn() -> u32 = std::mem::transmute(dpi);
            (f() as f32 / 96.0).max(1.0)
        }
    }

    /// The card's window: its own thread draws it about 60 times a second, so the orb moves smoothly even while the
    /// recogniser is busy.
    pub struct Overlay {
        shared: Arc<Mutex<Shared>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Overlay {
        pub fn open() -> Option<Overlay> {
            let shared = Arc::new(Mutex::new(Shared::new()));
            let (tx, rx) = std::sync::mpsc::channel();
            let s = shared.clone();
            let thread = std::thread::spawn(move || {
                let card = Card::open();
                let _ = tx.send(card.is_some());
                if let Some(mut card) = card {
                    card.run(&s);
                }
            });
            if rx.recv().unwrap_or(false) {
                Some(Overlay { shared, thread: Some(thread) })
            } else {
                let _ = thread.join();
                None
            }
        }

        pub fn set(&mut self, phase: Phase, status: &str, text: &str, level: f32) {
            self.shared.lock().unwrap().update(phase, status, text, level);
        }

        pub fn pump(&mut self) {}
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            self.shared.lock().unwrap().alive = false;
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    struct Card {
        hwnd: Hwnd,
        dc: isize,
        bitmap: isize,
        bits: *mut u32,
        bold: isize,
        normal: isize,
        s: f32,
        /// The window's width, and the most it grows to, in pixels.
        w: i32,
        max_h: i32,
        h: i32,
        x: i32,
        bottom: i32,
        line: i32,
        /// The card and its words, drawn once per change; each frame adds the orb on top.
        base: Canvas,
        orb: Orb,
    }

    /// Room round the card for its shadow, the orb's square and the inner padding, at scale 1.
    const MARGIN: f32 = 16.0;
    const CARD_W: f32 = 600.0;
    const ORB_BOX: f32 = super::ORB_BOX as f32;
    const PAD: f32 = 16.0;

    impl Card {
        fn open() -> Option<Card> {
            let s = dpi_scale();
            unsafe {
                let inst = GetModuleHandleW(std::ptr::null());
                let class = wide("yapyap-card");
                let wc = WndClassExW {
                    size: std::mem::size_of::<WndClassExW>() as u32,
                    style: 0,
                    proc_,
                    cls_extra: 0,
                    wnd_extra: 0,
                    instance: inst,
                    icon: 0,
                    cursor: 0,
                    background: 0,
                    menu_name: std::ptr::null(),
                    class_name: class.as_ptr(),
                    icon_sm: 0,
                };
                RegisterClassExW(&wc); // fails harmlessly when it is already registered

                let face = wide("Segoe UI");
                let bold = CreateFontW(-(13.0 * s) as i32, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
                let normal = CreateFontW(-(17.0 * s) as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
                let screen = GetDC(0);
                let dc = CreateCompatibleDC(screen);
                ReleaseDC(0, screen);
                SelectObject(dc, normal);
                let mut r = [0, 0, 1000, 0];
                DrawTextW(dc, wide("Ag").as_ptr(), -1, &mut r, 0x400); // DT_CALCRECT
                let line = r[3].max(1);

                let w = ((CARD_W + 2.0 * MARGIN) * s) as i32;
                let top = (MARGIN + PAD + 22.0) * s;
                let max_h = (top + (line * super::MAX_LINES as i32) as f32 + (PAD + MARGIN) * s) as i32;
                let max_h = max_h.max(((ORB_BOX + 2.0 * MARGIN) * s) as i32);
                let info = BitmapInfo {
                    size: 40,
                    width: w,
                    height: -max_h, // top row first
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 0,
                    x_ppm: 0,
                    y_ppm: 0,
                    clr_used: 0,
                    clr_important: 0,
                    colors: [0],
                };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
                if bitmap == 0 || bits.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                SelectObject(dc, bitmap);

                // The bottom of the work area (above the taskbar), centred.
                let mut work = [0i32; 4];
                SystemParametersInfoW(0x0030, 0, work.as_mut_ptr().cast(), 0); // SPI_GETWORKAREA
                let x = (work[0] + work[2] - w) / 2;
                let bottom = work[3] - (32.0 * s) as i32;
                // Layered (drawn by us, with see-through edges), topmost, no taskbar button, never activated,
                // see-through to clicks.
                let ex = 0x0008_0000 | 0x0000_0008 | 0x0000_0080 | 0x0800_0000 | 0x0000_0020;
                let title = wide("yapyap");
                let h = ((ORB_BOX + 2.0 * MARGIN) * s) as i32;
                let hwnd = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), 0x8000_0000, x, bottom - h, w, h, 0, 0,
                    inst, std::ptr::null_mut());
                if hwnd == 0 {
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    return None;
                }
                let orb = Orb::new(crate::theme::accent(), &crate::theme::orb_style());
                Some(Card { hwnd, dc, bitmap, bits: bits.cast(), bold, normal, s, w, max_h, h, x, bottom, line,
                    base: Canvas::new(1, 1), orb })
            }
        }

        fn run(&mut self, shared: &Mutex<Shared>) {
            unsafe { timeBeginPeriod(1) };
            let mut last = Instant::now();
            let mut shown_once = false;
            loop {
                let (alive, changed, phase, level, status, text) = {
                    let mut sh = shared.lock().unwrap();
                    let changed = std::mem::take(&mut sh.changed);
                    let level = std::mem::take(&mut sh.level);
                    (sh.alive, changed, sh.phase, level, sh.status.clone(), sh.text.clone())
                };
                if !alive {
                    break;
                }
                if changed || !shown_once {
                    self.layout(&status, &text);
                }
                self.orb.set_phase(phase);
                if level > 0.0 {
                    self.orb.level(level);
                }
                let now = Instant::now();
                self.orb.step((now - last).as_secs_f32());
                last = now;
                self.frame();
                if !shown_once {
                    unsafe { ShowWindow(self.hwnd, 4) }; // SW_SHOWNOACTIVATE
                    shown_once = true;
                }
                unsafe {
                    let mut m: Msg = std::mem::zeroed();
                    while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
                        TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            unsafe { timeEndPeriod(1) };
        }

        /// Measures the words, sizes the card to them (growing upwards), and draws the card with its text.
        fn layout(&mut self, status: &str, text: &str) {
            let s = self.s;
            let tx = ((MARGIN + ORB_BOX) * s) as i32;
            let tw = self.w - tx - ((MARGIN + PAD) * s) as i32;
            let words = wide(&super::tail(text, 64, super::MAX_LINES).join(" "));
            unsafe {
                SelectObject(self.dc, self.normal);
                let mut r = [0, 0, tw, 0];
                DrawTextW(self.dc, words.as_ptr(), -1, &mut r, 0x400 | 0x10 | 0x800); // CALCRECT|WORDBREAK|NOPREFIX
                let text_h = if text.is_empty() { 0 } else { r[3].clamp(self.line, self.line * super::MAX_LINES as i32) };
                let top = ((MARGIN + PAD) * s) as i32;
                let words_y = top + (22.0 * s) as i32;
                let h = (words_y + text_h + ((PAD + MARGIN) * s) as i32)
                    .max(((ORB_BOX + 2.0 * MARGIN) * s) as i32)
                    .min(self.max_h);
                self.h = h;

                // The card on a soft shadow, in the app's near-black.
                let (w, hh) = (self.w as usize, h as usize);
                let mut c = Canvas::new(w, hh);
                let m = MARGIN * s;
                let (x0, y0, x1, y1) = (m, m, w as f32 - m, hh as f32 - m);
                for i in (1..=8).rev() {
                    let g = i as f32 * 1.4 * s;
                    c.rounded(x0 - g, y0 - g + 3.0 * s, x1 + g, y1 + g + 3.0 * s, 16.0 * s + g, (0, 0, 0), 0.028);
                }
                c.rounded(x0, y0, x1, y1, 16.0 * s, crate::theme::BG, 1.0);
                std::ptr::copy_nonoverlapping(c.px.as_ptr(), self.bits, w * hh);

                // The words, with Windows' own text drawing, into the same pixels.
                SetBkMode(self.dc, 1); // TRANSPARENT
                SelectObject(self.dc, self.bold);
                SetTextColor(self.dc, colorref(crate::theme::accent()));
                let mut r = [tx, top, tx + tw, words_y];
                DrawTextW(self.dc, wide(status).as_ptr(), -1, &mut r, 0x20 | 0x800 | 0x8000); // SINGLELINE|NOPREFIX|END_ELLIPSIS
                if !text.is_empty() {
                    SelectObject(self.dc, self.normal);
                    SetTextColor(self.dc, colorref(crate::theme::INK));
                    let mut r = [tx, words_y, tx + tw, words_y + text_h];
                    DrawTextW(self.dc, words.as_ptr(), -1, &mut r, 0x10 | 0x800);
                }
                // GDI leaves the pixels it wrote with no alpha; inside the solid card they are solid.
                let px = std::slice::from_raw_parts_mut(self.bits, w * hh);
                for (p, card) in px.iter_mut().zip(&c.px) {
                    if *p >> 24 == 0 && *card >> 24 == 255 {
                        *p |= 0xFF00_0000;
                    }
                }
                c.px.copy_from_slice(px);
                self.base = c;
            }
        }

        fn frame(&mut self) {
            let s = self.s;
            let mut c = Canvas { w: self.base.w, h: self.base.h, px: self.base.px.clone() };
            self.orb.draw(&mut c, (MARGIN + ORB_BOX / 2.0 + 2.0) * s, (MARGIN + ORB_BOX / 2.0) * s, super::ORB_CORE * s);
            unsafe {
                std::ptr::copy_nonoverlapping(c.px.as_ptr(), self.bits, c.px.len());
                let pos = [self.x, self.bottom - self.h];
                let size = [self.w, self.h];
                let blend: u32 = 0x01 << 24 | 255 << 16; // AC_SRC_OVER, opaque, AC_SRC_ALPHA
                UpdateLayeredWindow(self.hwnd, 0, &pos, &size, self.dc, &[0, 0], 0, &blend, 2); // ULW_ALPHA
            }
        }
    }

    impl Drop for Card {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.hwnd);
                DeleteDC(self.dc);
                DeleteObject(self.bitmap);
                DeleteObject(self.bold);
                DeleteObject(self.normal);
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
        default_visual: unsafe extern "C" fn(*mut Display, c_int) -> *mut c_void,
        default_depth: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
        create_image: unsafe extern "C" fn(*mut Display, *mut c_void, u32, c_int, c_int, *mut c_char, u32, u32, c_int,
            c_int) -> *mut c_void,
        put_image: unsafe extern "C" fn(*mut Display, Window, *mut c_void, *mut c_void, c_int, c_int, c_int, c_int, u32,
            u32) -> c_int,
        free: unsafe extern "C" fn(*mut c_void) -> c_int,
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
                    default_visual: f!("XDefaultVisual"),
                    default_depth: f!("XDefaultDepth"),
                    create_image: f!("XCreateImage"),
                    put_image: f!("XPutImage"),
                    free: f!("XFree"),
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
        /// The orb's pixels and the X image over them (null when the screen is not 24-bit colour).
        image: *mut c_void,
        buf: Vec<u32>,
        orb: Orb,
        last: Instant,
    }

    use super::{ORB_BOX, ORB_CORE, Phase};
    use crate::ui::orb::{Canvas, Orb};
    use std::time::Instant;

    const W: u32 = 580;
    const TX: c_int = ORB_BOX as c_int;
    const N: usize = ORB_BOX as usize;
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
                let mut buf = vec![0u32; N * N];
                let image = if (x.default_depth)(dpy, scr) == 24 {
                    (x.create_image)(dpy, (x.default_visual)(dpy, scr), 24, 2, 0, buf.as_mut_ptr().cast(), N as u32,
                        N as u32, 32, (N * 4) as c_int) // ZPixmap
                } else {
                    std::ptr::null_mut()
                };
                let orb = Orb::new(crate::theme::accent(), &crate::theme::orb_style());
                Some(Overlay { x, dpy, win, gc, fonts, status: String::new(), text: String::new(), px, bottom, h: H,
                    image, buf, orb, last: Instant::now() })
            }
        }

        fn line(&self, s: &str, y: c_int, color: c_ulong) {
            let Ok(c) = CString::new(s) else { return };
            unsafe {
                (self.x.set_foreground)(self.dpy, self.gc, color);
                if self.fonts.is_null() {
                    (self.x.draw_string)(self.dpy, self.win, self.gc, TX, y, c.as_ptr(), s.len() as c_int);
                } else {
                    (self.x.utf8_draw_string)(self.dpy, self.win, self.fonts, self.gc, TX, y, c.as_ptr(), s.len() as c_int);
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
            self.line(&self.status, 28, accent());
            for (i, l) in lines.iter().enumerate() {
                self.line(l, 56 + 24 * i as c_int, WHITE);
            }
            self.draw_orb();
        }

        /// The orb, drawn on the card's colour, in the square at the card's left.
        fn draw_orb(&mut self) {
            let now = Instant::now();
            self.orb.step((now - self.last).as_secs_f32());
            self.last = now;
            if self.image.is_null() {
                return;
            }
            let mut c = Canvas::new(N, N);
            let (r, g, b) = crate::theme::BG;
            c.fill(0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32);
            self.orb.draw(&mut c, N as f32 / 2.0 + 2.0, N as f32 / 2.0, ORB_CORE);
            self.buf.copy_from_slice(&c.px);
            unsafe {
                (self.x.put_image)(self.dpy, self.win, self.gc, self.image, 0, 0, 0, 0, N as u32, N as u32);
                (self.x.flush)(self.dpy);
            }
        }

        pub fn set(&mut self, phase: Phase, status: &str, text: &str, level: f32) {
            self.orb.set_phase(phase);
            if level > 0.0 {
                self.orb.level(level);
            }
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
            } else {
                self.draw_orb();
            }
        }
    }

    impl Drop for Overlay {
        fn drop(&mut self) {
            unsafe {
                if !self.image.is_null() {
                    (self.x.free)(self.image); // the struct only: the pixels are ours
                }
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
        pub fn set(&mut self, _phase: super::Phase, _status: &str, _text: &str, _level: f32) {}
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
