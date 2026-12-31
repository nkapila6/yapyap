//! The TinyASR model files: which exist, where they come from, and fetching them.
//!
//! Each file is checked against the SHA-256 that Hugging Face lists for it, then unpacked next to the plugin's state.
//! A file already there is used as it is, so you can also put a `.tzf` in the folder by hand and work offline.

use crate::util;
pub use yapyap_core::models::{FILES, packs};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn dir() -> PathBuf {
    crate::config::state_dir().join("models")
}

/// The path of `name` (such as `en-es-it-pt.tzf`), fetching it first if it is not there.
/// `progress` gets the percentage while it downloads.
pub fn ensure(name: &str, base_url: &str, progress: &mut dyn FnMut(u32)) -> Result<PathBuf, String> {
    let dir = dir();
    let path = dir.join(name);
    if path.is_file() {
        return Ok(path);
    }
    let Some(&(_, size, sha)) = FILES.iter().find(|(n, _, _)| *n == name) else {
        let known: Vec<_> = packs().map(|(p, _)| p).collect();
        return Err(format!("no model file {name} (and none at {}). Packs: {}", path.display(), known.join(", ")));
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let url = format!("{}/{name}.gz", base_url.trim_end_matches('/'));
    let part = dir.join(format!("{name}.gz.part"));
    download(&url, &part, size, progress)?;
    let gz = std::fs::read(&part).map_err(|e| format!("{}: {e}", part.display()));
    let _ = std::fs::remove_file(&part);
    let gz = gz?;
    let got = util::sha256_hex(&gz);
    if got != sha {
        return Err(format!("{url}: SHA-256 is {got}, expected {sha}. Nothing was saved."));
    }
    let raw = util::gunzip(&gz).map_err(|e| format!("{name}.gz: {e}"))?;
    write_atomic(&path, &raw)?;
    Ok(path)
}

/// Fetches `url` into `to` with the system's curl (macOS, Linux, and Windows 10 and later ship it), reporting
/// progress from the file's growing size.
fn download(url: &str, to: &Path, size: u64, progress: &mut dyn FnMut(u32)) -> Result<(), String> {
    let mut child = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error", "--retry", "3", "--output"])
        .arg(to)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl: {e}. yapyap downloads models with curl; install it, or put the file in {} yourself.", dir().display()))?;
    let mut last = u32::MAX;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if status.success() {
                progress(100);
                return Ok(());
            }
            let mut err = String::new();
            if let Some(s) = child.stderr.take() {
                for l in BufReader::new(s).lines().map_while(Result::ok) {
                    err.push_str(&l);
                }
            }
            return Err(format!("{url}: {}", err.trim()));
        }
        let got = std::fs::metadata(to).map(|m| m.len()).unwrap_or(0);
        let pct = (got * 100 / size.max(1)).min(99) as u32;
        if pct != last {
            last = pct;
            progress(pct);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("part");
    let mut f = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}
