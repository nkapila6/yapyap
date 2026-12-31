//! The yapyap keyboard's recogniser: TinyASR behind a few JNI functions for `io.github.nkapila6.yapyap.Engine`.
//!
//! Java loads a pack once (`load`), then for each dictation calls `start`, feeds 16 kHz mono floats to `push` (which
//! answers the words so far) and ends with `finish` (which answers the final words). The JNI calls are made through
//! the function table by hand, so the crate needs nothing besides TinyASR.

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Mutex;
use std::time::Instant;
use tinyasr::{Models, Options, Session, Word};
use yapyap_core::transcript::{Transcript, join};

// ---- the few JNI calls we need, by their index in JNINativeInterface ----

type Env = *mut *const *const c_void;
type JString = *mut c_void;
type JArray = *mut c_void;

const NEW_STRING_UTF: usize = 167;
const GET_STRING_UTF_CHARS: usize = 169;
const RELEASE_STRING_UTF_CHARS: usize = 170;
const GET_ARRAY_LENGTH: usize = 171;
const GET_FLOAT_ARRAY_REGION: usize = 205;

unsafe fn func(env: Env, i: usize) -> *const c_void {
    unsafe { *(*env).add(i) }
}

unsafe fn rust_string(env: Env, s: JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        let get: extern "system" fn(Env, JString, *mut u8) -> *const c_char = std::mem::transmute(func(env, GET_STRING_UTF_CHARS));
        let release: extern "system" fn(Env, JString, *const c_char) = std::mem::transmute(func(env, RELEASE_STRING_UTF_CHARS));
        let p = get(env, s, std::ptr::null_mut());
        if p.is_null() {
            return None;
        }
        let out = CStr::from_ptr(p).to_string_lossy().into_owned();
        release(env, s, p);
        Some(out)
    }
}

/// A Java string. JNI wants "modified UTF-8", which matches UTF-8 for everything but NUL and characters outside the
/// basic plane; those are rare in dictation, so NULs are dropped and the rest is passed through.
unsafe fn java_string(env: Env, s: &str) -> JString {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe {
        let new: extern "system" fn(Env, *const c_char) -> JString = std::mem::transmute(func(env, NEW_STRING_UTF));
        new(env, c.as_ptr())
    }
}

unsafe fn floats(env: Env, a: JArray, n: i32) -> Vec<f32> {
    if a.is_null() {
        return Vec::new();
    }
    unsafe {
        let len: extern "system" fn(Env, JArray) -> i32 = std::mem::transmute(func(env, GET_ARRAY_LENGTH));
        let region: extern "system" fn(Env, JArray, i32, i32, *mut f32) = std::mem::transmute(func(env, GET_FLOAT_ARRAY_REGION));
        let n = n.clamp(0, len(env, a)) as usize;
        let mut v = vec![0f32; n];
        region(env, a, 0, n as i32, v.as_mut_ptr());
        v
    }
}

// ---- the engine ----

static ERROR: Mutex<String> = Mutex::new(String::new());

fn fail(e: impl Into<String>) {
    *ERROR.lock().unwrap_or_else(|p| p.into_inner()) = e.into();
}

/// The words so far, with the ones that may still change (`open`) or without them.
fn text(t: &Transcript, with_open: bool) -> String {
    if with_open {
        let all: Vec<Word> = t.done.iter().chain(&t.open).cloned().collect();
        join(&all)
    } else {
        join(&t.done)
    }
}

/// A loaded pack and the dictation running on it. `session` borrows `models`, so it is declared first (fields drop
/// in order) and `models` sits in a Box that never moves.
struct Engine {
    session: Option<Session<'static>>,
    transcript: Transcript,
    /// Words to prefer, such as names: the typed side of your own spellings.
    phrases: Vec<String>,
    models: Box<Models>,
}

impl Engine {
    fn start(&mut self, lang: &str) -> Result<(), String> {
        self.session = None;
        self.transcript = Transcript::default();
        // Safety: the Box keeps the models at one address for as long as the Engine lives, and the session is dropped
        // before them (field order, and `free` below).
        let m: &'static Models = unsafe { &*(self.models.as_ref() as *const Models) };
        let t0 = Instant::now();
        let opt = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), low_cpu: true, ..Default::default() };
        let mut s = Session::new(m, lang, opt)?;
        if !self.phrases.is_empty() {
            let p: Vec<&str> = self.phrases.iter().map(String::as_str).collect();
            s.set_context_phrases(&p, 0.0);
        }
        self.session = Some(s);
        Ok(())
    }
}

unsafe fn engine<'a>(h: i64) -> Option<&'a mut Engine> {
    if h == 0 { None } else { Some(unsafe { &mut *(h as *mut Engine) }) }
}

/// `static native long load(String asr, String vad, int threads)`: 0 when it fails (see `error`).
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_load(env: Env, _: *mut c_void, asr: JString, vad: JString, threads: i32) -> i64 {
    let (Some(asr), Some(vad)) = (unsafe { rust_string(env, asr) }, unsafe { rust_string(env, vad) }) else {
        fail("no model path");
        return 0;
    };
    match Models::load_file(&asr, &vad) {
        Ok(mut m) => {
            m.set_threads(threads.max(1) as usize);
            let e = Engine { session: None, transcript: Transcript::default(), phrases: Vec::new(), models: Box::new(m) };
            Box::into_raw(Box::new(e)) as i64
        }
        Err(e) => {
            fail(format!("{asr}: {e}"));
            0
        }
    }
}

/// `static native String error()`: why the last call failed.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_error(env: Env, _: *mut c_void) -> JString {
    let e = ERROR.lock().unwrap_or_else(|p| p.into_inner()).clone();
    unsafe { java_string(env, &e) }
}

/// `static native boolean start(long engine, String lang)`: a new dictation in `lang` (such as "en").
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_start(env: Env, _: *mut c_void, h: i64, lang: JString) -> u8 {
    let (Some(e), Some(lang)) = (unsafe { engine(h) }, unsafe { rust_string(env, lang) }) else {
        fail("no engine");
        return 0;
    };
    match e.start(&lang) {
        Ok(()) => 1,
        Err(err) => {
            fail(err);
            0
        }
    }
}

/// `static native String push(long engine, float[] pcm, int n)`: feeds `n` samples (16 kHz mono), answers the words so far.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_push(env: Env, _: *mut c_void, h: i64, pcm: JArray, n: i32) -> JString {
    let Some(e) = (unsafe { engine(h) }) else { return std::ptr::null_mut() };
    let x = unsafe { floats(env, pcm, n) };
    if let Some(s) = e.session.as_mut() {
        let ev = s.push(&x);
        e.transcript.apply(ev);
    }
    unsafe { java_string(env, &text(&e.transcript, true)) }
}

/// `static native String finish(long engine)`: ends the dictation, answers the final words.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_finish(env: Env, _: *mut c_void, h: i64) -> JString {
    let Some(e) = (unsafe { engine(h) }) else { return std::ptr::null_mut() };
    if let Some(mut s) = e.session.take() {
        let ev = s.finish();
        e.transcript.apply(ev);
    }
    unsafe { java_string(env, &text(&e.transcript, false)) }
}

/// `static native void phrases(long engine, String lines)`: words to prefer from the next dictation on, one a line.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_phrases(env: Env, _: *mut c_void, h: i64, lines: JString) {
    let (Some(e), Some(lines)) = (unsafe { engine(h) }, unsafe { rust_string(env, lines) }) else { return };
    e.phrases = lines.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
}

/// `static native String edit(String text, String words)`: the voice commands ("new line", "scratch that") and your
/// own spellings (`words`: "heard=typed" lines) applied to the final words. Starts with U+0001 when the dictation
/// was only "scratch that": take back the one before.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_edit(env: Env, _: *mut c_void, text: JString, words: JString) -> JString {
    let text = unsafe { rust_string(env, text) }.unwrap_or_default();
    let words = unsafe { rust_string(env, words) }.unwrap_or_default();
    let own: Vec<(String, String)> =
        words.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect();
    let e = yapyap_core::commands::apply(&text, &own);
    let out = if e.undo_previous { format!("\u{1}{}", e.text) } else { e.text };
    unsafe { java_string(env, &out) }
}

/// `static native void free(long engine)`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_nkapila6_yapyap_Engine_free(_: Env, _: *mut c_void, h: i64) {
    if h != 0 {
        let mut e = unsafe { Box::from_raw(h as *mut Engine) };
        e.session = None;
        drop(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tinyasr::Event;

    fn w(t: &str, join: bool) -> Word {
        Word { text: t.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn transcript_joins_final_and_open_words() {
        let mut t = Transcript::default();
        t.apply(vec![Event::Commit(vec![w("Hey", false), w("Sam,", false)])]);
        t.apply(vec![Event::Partial { open: vec![w("quick", false)], tail: vec![w("update", false)] }]);
        assert_eq!(text(&t, true), "Hey Sam, quick update");
        assert_eq!(text(&t, false), "Hey Sam,");
        t.apply(vec![Event::Replace(vec![w("Hey", false), w("Sam.", false)])]);
        assert_eq!(text(&t, false), "Hey Sam.");
    }
}
