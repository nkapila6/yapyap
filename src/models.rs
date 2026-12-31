//! The TinyASR model files: which exist, where they come from, and fetching them.
//!
//! Each file is checked against the SHA-256 that Hugging Face lists for it, then unpacked next to the plugin's state.
//! A file already there is used as it is, so you can also put a `.tzf` in the folder by hand and work offline.

use crate::util;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Files in `TelegramMessenger/TinyASR` `models/`: name without `.gz`, size of the `.gz` in bytes, its SHA-256.
pub const FILES: &[(&str, u64, &str)] = &[
    ("silero_vad.onnx", 1936861, "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13"),
    ("tinylid.bin", 3877996, "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876"),
    ("tinypar.tpar", 714826, "cc84c450dd4e4fd84932e09f1e4154cced22ce2026a2e949d26ceeca072a4d50"),
    ("am.tzf", 36730123, "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827"),
    ("ar.tzf", 31288180, "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3"),
    ("be.tzf", 36771925, "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744"),
    ("bg-sr-hr-bs-sl-mk.tzf", 36792910, "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189"),
    ("bn.tzf", 35834382, "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791"),
    ("el.tzf", 35845004, "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361"),
    ("en-es-it-pt.tzf", 32201841, "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20"),
    ("en-fa.tzf", 30111631, "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411"),
    ("en-km.tzf", 30127841, "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590"),
    ("en-ru-uk.tzf", 33400935, "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53"),
    ("fa.tzf", 35815690, "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f"),
    ("fr-de.tzf", 32274593, "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226"),
    ("gu-bn-pa-si-or-as.tzf", 38290793, "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d"),
    ("he.tzf", 37799563, "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365"),
    ("hi-mr-ur.tzf", 31845582, "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed"),
    ("hu-fi-et.tzf", 37774766, "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353"),
    ("id-ms.tzf", 31307736, "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac"),
    ("ja.tzf", 38764152, "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7"),
    ("ka-hy.tzf", 36813389, "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b"),
    ("kk-ky.tzf", 37766858, "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12"),
    ("ko.tzf", 37771646, "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0"),
    ("ku.tzf", 36787158, "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8"),
    ("lt-lv.tzf", 36807639, "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991"),
    ("mn.tzf", 36715471, "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295"),
    ("my.tzf", 35838550, "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce"),
    ("nl-sv-no-da-is-af.tzf", 38278216, "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234"),
    ("pl-cs-sk.tzf", 31813763, "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd"),
    ("ro-sq.tzf", 36809390, "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91"),
    ("ta-te-kn-ml.tzf", 38749394, "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853"),
    ("tg.tzf", 36742394, "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69"),
    ("th-lo.tzf", 36804870, "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8"),
    ("tk.tzf", 36778359, "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967"),
    ("tr-az.tzf", 31313496, "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78"),
    ("tt-ba.tzf", 37754681, "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052"),
    ("uz.tzf", 34192838, "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546"),
    ("vi.tzf", 36794068, "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe"),
    ("yue.tzf", 39728127, "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e"),
    ("zh.tzf", 37248428, "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59"),
];

pub fn packs() -> impl Iterator<Item = (&'static str, u64)> {
    FILES.iter().filter_map(|(n, size, _)| n.strip_suffix(".tzf").map(|p| (p, *size)))
}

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
