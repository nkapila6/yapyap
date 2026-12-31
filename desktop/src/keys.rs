//! Typing text into the focused app, as if on the keyboard: no clipboard, no paste shortcut.
//!
//! macOS and Windows: one system call per few characters (CoreGraphics, user32), so no crate is needed. Linux: the
//! `wtype` (Wayland) or `xdotool` (X11) tool.

/// Types `text` into whatever has the keyboard focus.
/// Whether this system lets yapyap type into other apps. With `ask`, macOS shows its permission prompt.
pub fn ready(ask: bool) -> Result<(), String> {
    imp::ready(ask)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub use imp::tool;

pub fn type_text(text: &str) -> Result<(), String> {
    let text = text.replace(['\r', '\n'], " ");
    if text.is_empty() {
        return Ok(());
    }
    imp::type_text(&text)
}

/// UTF-16 in pieces of at most `n` units, never splitting a surrogate pair.
#[cfg_attr(not(any(target_os = "macos", windows, test)), allow(dead_code))]
fn utf16_chunks(text: &str, n: usize) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = vec![Vec::new()];
    for ch in text.chars() {
        let mut buf = [0u16; 2];
        let units = ch.encode_utf16(&mut buf);
        if out.last().is_some_and(|c| c.len() + units.len() > n) {
            out.push(Vec::new());
        }
        out.last_mut().unwrap().extend_from_slice(units);
    }
    out
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;

    type Ref = *mut c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: Ref);
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
        fn CGEventKeyboardSetUnicodeString(event: Ref, len: usize, chars: *const u16);
        fn CGEventSetFlags(event: Ref, flags: u64);
        fn CGEventPost(tap: u32, event: Ref);
    }
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
        static kAXTrustedCheckOptionPrompt: Ref;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: Ref;
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        fn CFDictionaryCreate(alloc: Ref, keys: *const Ref, values: *const Ref, n: isize, kcb: *const u8, vcb: *const u8) -> Ref;
    }

    /// Shows macOS's own "allow Accessibility" prompt for this app.
    fn ask_for_accessibility() {
        unsafe {
            let (k, v) = (kAXTrustedCheckOptionPrompt, kCFBooleanTrue);
            let d = CFDictionaryCreate(std::ptr::null_mut(), &k, &v, 1, &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks);
            if !d.is_null() {
                AXIsProcessTrustedWithOptions(d);
                CFRelease(d);
            }
        }
    }

    /// Whether macOS lets this app type; with `ask`, shows its "allow Accessibility" prompt when it does not.
    pub fn ready(ask: bool) -> Result<(), String> {
        if unsafe { AXIsProcessTrusted() } {
            return Ok(());
        }
        if ask {
            ask_for_accessibility();
        }
        Err("Accessibility is not allowed".into())
    }

    pub fn type_text(text: &str) -> Result<(), String> {
        // Without Accessibility the events are dropped without an error, so ask first.
        if !unsafe { AXIsProcessTrusted() } {
            ask_for_accessibility();
            // Name what needs the permission: yapyap.app when it runs as the app, else the program that started it.
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            let who = match exe.find(".app/Contents/MacOS/") {
                Some(i) => format!("{} (remove it there and add it again after an update)", &exe[..i + 4]),
                None => "your terminal, or the app that runs yapyap,".to_string(),
            };
            return Err(format!("could not type: allow {who} in System Settings > Privacy & Security > Accessibility"));
        }
        // macOS takes at most 20 UTF-16 units per event.
        for chunk in super::utf16_chunks(text, 20) {
            for down in [true, false] {
                unsafe {
                    let e = CGEventCreateKeyboardEvent(std::ptr::null_mut(), 0, down);
                    if e.is_null() {
                        return Err("could not type: no keyboard event".into());
                    }
                    // No modifiers, even while the hotkey's Option or Control is still held.
                    CGEventSetFlags(e, 0);
                    CGEventKeyboardSetUnicodeString(e, chunk.len(), chunk.as_ptr());
                    CGEventPost(0, e); // kCGHIDEventTap
                    CFRelease(e);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    #[repr(C)]
    struct KeybdInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }

    /// `INPUT` with the keyboard member; the padding makes it as large as the mouse member, the union's largest.
    #[repr(C)]
    struct Input {
        kind: u32,
        ki: KeybdInput,
        _pad: [u8; 8],
    }

    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 2;
    const KEYEVENTF_UNICODE: u32 = 4;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendInput(n: u32, inputs: *const Input, size: i32) -> u32;
    }

    /// Windows needs no permission to type (only an admin window in front refuses the keystrokes).
    pub fn ready(_ask: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn type_text(text: &str) -> Result<(), String> {
        for chunk in super::utf16_chunks(text, 64) {
            let inputs: Vec<Input> = chunk
                .iter()
                .flat_map(|&u| {
                    [0, KEYEVENTF_KEYUP].map(|up| Input {
                        kind: INPUT_KEYBOARD,
                        ki: KeybdInput { vk: 0, scan: u, flags: KEYEVENTF_UNICODE | up, time: 0, extra: 0 },
                        _pad: [0; 8],
                    })
                })
                .collect();
            let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<Input>() as i32) };
            if sent as usize != inputs.len() {
                return Err("could not type: Windows blocked the keystrokes (is an admin window in front?)".into());
            }
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use std::process::Command;

    /// The tool that types for yapyap: wtype on Wayland, xdotool on X11.
    pub fn tool() -> &'static str {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() { "wtype" } else { "xdotool" }
    }

    /// Whether that tool is installed.
    pub fn ready(_ask: bool) -> Result<(), String> {
        let found = std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(tool()).is_file()));
        if found { Ok(()) } else { Err(format!("{} is not installed", tool())) }
    }

    pub fn type_text(text: &str) -> Result<(), String> {
        let ok = |c: &mut Command| c.status().map(|s| s.success()).unwrap_or(false);
        let done = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            ok(Command::new("wtype").args(["--", text]))
        } else {
            ok(Command::new("xdotool").args(["type", "--clearmodifiers", "--", text]))
        };
        if done { Ok(()) } else { Err("could not type: install wtype (Wayland) or xdotool (X11)".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_keep_surrogate_pairs() {
        let c = utf16_chunks("ab😀c", 3);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].len(), 2); // "ab": the emoji (2 units) does not fit beside them
        assert_eq!(String::from_utf16(&c[1]).unwrap(), "😀c");
        assert_eq!(utf16_chunks("नमस्ते", 20).len(), 1);
    }
}
