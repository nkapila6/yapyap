//! The languages TinyASR knows, and which packs to download for the ones you speak.
//!
//! A pack's file name lists its language codes (`hi-mr-ur.tzf`: Hindi, Marathi, Urdu). Some languages are in more
//! than one pack; for those, [`PREFER`] says which to download when nothing else decides.

use crate::models;

/// Every code in a pack name, with its English name.
pub const NAMES: &[(&str, &str)] = &[
    ("af", "Afrikaans"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("as", "Assamese"),
    ("az", "Azerbaijani"),
    ("ba", "Bashkir"),
    ("be", "Belarusian"),
    ("bg", "Bulgarian"),
    ("bn", "Bengali"),
    ("bs", "Bosnian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en", "English"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("gu", "Gujarati"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("hy", "Armenian"),
    ("id", "Indonesian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ka", "Georgian"),
    ("kk", "Kazakh"),
    ("km", "Khmer"),
    ("kn", "Kannada"),
    ("ko", "Korean"),
    ("ku", "Kurdish"),
    ("ky", "Kyrgyz"),
    ("lo", "Lao"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("mk", "Macedonian"),
    ("ml", "Malayalam"),
    ("mn", "Mongolian"),
    ("mr", "Marathi"),
    ("ms", "Malay"),
    ("my", "Burmese"),
    ("nl", "Dutch"),
    ("no", "Norwegian"),
    ("or", "Odia"),
    ("pa", "Punjabi"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("tg", "Tajik"),
    ("th", "Thai"),
    ("tk", "Turkmen"),
    ("tr", "Turkish"),
    ("tt", "Tatar"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("uz", "Uzbek"),
    ("vi", "Vietnamese"),
    ("yue", "Cantonese"),
    ("zh", "Mandarin"),
];

/// For a language in several packs, the pack to use when no other chosen language decides.
const PREFER: &[&str] = &["en-es-it-pt", "bn", "fa"];

pub fn name(code: &str) -> Option<&'static str> {
    NAMES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// The codes a pack holds, from its name.
pub fn pack_langs(pack: &str) -> impl Iterator<Item = &str> {
    pack.split('-')
}

/// The packs that hold `code`, preferred first.
pub fn packs_with(code: &str) -> Vec<&'static str> {
    let mut v: Vec<&str> = models::packs().map(|(p, _)| p).filter(|p| pack_langs(p).any(|c| c == code)).collect();
    v.sort_by_key(|p| PREFER.iter().position(|q| q == p).unwrap_or(PREFER.len()));
    v
}

/// The fewest packs that cover every language in `langs`: each step takes the pack that covers the most
/// languages still missing, and among equals the preferred one.
pub fn packs_for(langs: &[String]) -> Result<Vec<&'static str>, String> {
    if langs.is_empty() {
        return Err("no languages chosen; `yapyap languages` lists them".into());
    }
    for l in langs {
        if packs_with(l).is_empty() {
            return Err(format!("unknown language {l:?}; `yapyap languages` lists the codes"));
        }
    }
    let mut missing: Vec<&str> = langs.iter().map(String::as_str).collect();
    let mut chosen = Vec::new();
    while !missing.is_empty() {
        let mut best: Option<(&str, usize, usize)> = None; // pack, languages it covers, preference
        for (p, _) in models::packs() {
            let covers = missing.iter().filter(|l| pack_langs(p).any(|c| c == **l)).count();
            if covers == 0 {
                continue;
            }
            let pref = PREFER.iter().position(|q| *q == p).unwrap_or(PREFER.len());
            if best.is_none_or(|(_, n, bp)| covers > n || (covers == n && pref < bp)) {
                best = Some((p, covers, pref));
            }
        }
        let (p, _, _) = best.expect("every language is in some pack");
        missing.retain(|l| !pack_langs(p).any(|c| c == *l));
        chosen.push(p);
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn every_pack_code_has_a_name() {
        for (p, _) in models::packs() {
            for c in pack_langs(p) {
                assert!(name(c).is_some(), "{c} in {p} has no name");
            }
        }
    }

    #[test]
    fn picks_the_fewest_packs() {
        assert_eq!(packs_for(&langs(&["en"])).unwrap(), ["en-es-it-pt"]);
        assert_eq!(packs_for(&langs(&["hi", "en"])).unwrap(), ["en-es-it-pt", "hi-mr-ur"]);
        assert_eq!(packs_for(&langs(&["en", "ru"])).unwrap(), ["en-ru-uk"]);
        assert_eq!(packs_for(&langs(&["bn"])).unwrap(), ["bn"]);
        assert_eq!(packs_for(&langs(&["bn", "gu"])).unwrap(), ["gu-bn-pa-si-or-as"]);
        assert!(packs_for(&langs(&["xx"])).is_err());
        assert!(packs_for(&[]).is_err());
    }
}
