//! Language codes answered by the metadata providers.
//!
//! mybibli stores one code per language, the two-letter ISO 639-1 one,
//! whatever the source writes (#812): MARC / ISO 639-2 codes (`fre`, `dut`),
//! regional tags (`pt-BR`), English names (`French`).

/// Every ISO 639-1 language: its code, the other codes sources use for it (ISO
/// 639-2 bibliographic then terminological, Mandarin and Cantonese under
/// Chinese, TMDb's `cn`, former codes such as `iw` or MARC's `scr`), its English names.
type Language = (&'static str, &'static [&'static str], &'static [&'static str]);
const LANGUAGES: [Language; 183] = [
    ("aa", &["aar"], &["afar"]),
    ("ab", &["abk"], &["abkhazian"]),
    ("ae", &["ave"], &["avestan"]),
    ("af", &["afr"], &["afrikaans"]),
    ("ak", &["aka"], &["akan"]),
    ("am", &["amh"], &["amharic"]),
    ("an", &["arg"], &["aragonese"]),
    ("ar", &["ara"], &["arabic"]),
    ("as", &["asm"], &["assamese"]),
    ("av", &["ava"], &["avaric"]),
    ("ay", &["aym"], &["aymara"]),
    ("az", &["aze"], &["azerbaijani"]),
    ("ba", &["bak"], &["bashkir"]),
    ("be", &["bel"], &["belarusian"]),
    ("bg", &["bul"], &["bulgarian"]),
    ("bi", &["bis"], &["bislama"]),
    ("bm", &["bam"], &["bambara"]),
    ("bn", &["ben"], &["bengali"]),
    ("bo", &["tib", "bod"], &["tibetan"]),
    ("br", &["bre"], &["breton"]),
    ("bs", &["bos"], &["bosnian"]),
    ("ca", &["cat"], &["catalan", "valencian"]),
    ("ce", &["che"], &["chechen"]),
    ("ch", &["cha"], &["chamorro"]),
    ("co", &["cos"], &["corsican"]),
    ("cr", &["cre"], &["cree"]),
    ("cs", &["cze", "ces"], &["czech"]),
    ("cu", &["chu"], &["church slavic", "old slavonic", "church slavonic", "old bulgarian", "old church slavonic"]),
    ("cv", &["chv"], &["chuvash"]),
    ("cy", &["wel", "cym"], &["welsh"]),
    ("da", &["dan"], &["danish"]),
    ("de", &["ger", "deu"], &["german"]),
    ("dv", &["div"], &["divehi", "dhivehi", "maldivian"]),
    ("dz", &["dzo"], &["dzongkha"]),
    ("ee", &["ewe"], &["ewe"]),
    ("el", &["gre", "ell"], &["greek"]),
    ("en", &["eng"], &["english"]),
    ("eo", &["epo"], &["esperanto"]),
    ("es", &["spa"], &["spanish", "castilian"]),
    ("et", &["est"], &["estonian"]),
    ("eu", &["baq", "eus"], &["basque"]),
    ("fa", &["per", "fas"], &["persian", "farsi"]),
    ("ff", &["ful"], &["fulah"]),
    ("fi", &["fin"], &["finnish"]),
    ("fj", &["fij"], &["fijian"]),
    ("fo", &["fao"], &["faroese"]),
    ("fr", &["fre", "fra"], &["french"]),
    ("fy", &["fry"], &["western frisian"]),
    ("ga", &["gle"], &["irish"]),
    ("gd", &["gla"], &["gaelic", "scottish gaelic"]),
    ("gl", &["glg"], &["galician"]),
    ("gn", &["grn"], &["guarani"]),
    ("gu", &["guj"], &["gujarati"]),
    ("gv", &["glv"], &["manx"]),
    ("ha", &["hau"], &["hausa"]),
    ("he", &["heb", "iw"], &["hebrew"]),
    ("hi", &["hin"], &["hindi"]),
    ("ho", &["hmo"], &["hiri motu"]),
    ("hr", &["hrv", "scr"], &["croatian"]),
    ("ht", &["hat"], &["haitian", "haitian creole"]),
    ("hu", &["hun"], &["hungarian"]),
    ("hy", &["arm", "hye"], &["armenian"]),
    ("hz", &["her"], &["herero"]),
    ("ia", &["ina"], &["interlingua"]),
    ("id", &["ind", "in"], &["indonesian"]),
    ("ie", &["ile"], &["interlingue", "occidental"]),
    ("ig", &["ibo"], &["igbo"]),
    ("ii", &["iii"], &["sichuan yi", "nuosu"]),
    ("ik", &["ipk"], &["inupiaq"]),
    ("io", &["ido"], &["ido"]),
    ("is", &["ice", "isl"], &["icelandic"]),
    ("it", &["ita"], &["italian"]),
    ("iu", &["iku"], &["inuktitut"]),
    ("ja", &["jpn"], &["japanese"]),
    ("jv", &["jav", "jw"], &["javanese"]),
    ("ka", &["geo", "kat"], &["georgian"]),
    ("kg", &["kon"], &["kongo"]),
    ("ki", &["kik"], &["kikuyu", "gikuyu"]),
    ("kj", &["kua"], &["kuanyama", "kwanyama"]),
    ("kk", &["kaz"], &["kazakh"]),
    ("kl", &["kal"], &["kalaallisut", "greenlandic"]),
    ("km", &["khm"], &["central khmer", "khmer"]),
    ("kn", &["kan"], &["kannada"]),
    ("ko", &["kor"], &["korean"]),
    ("kr", &["kau"], &["kanuri"]),
    ("ks", &["kas"], &["kashmiri"]),
    ("ku", &["kur"], &["kurdish"]),
    ("kv", &["kom"], &["komi"]),
    ("kw", &["cor"], &["cornish"]),
    ("ky", &["kir"], &["kirghiz", "kyrgyz"]),
    ("la", &["lat"], &["latin"]),
    ("lb", &["ltz"], &["luxembourgish", "letzeburgesch"]),
    ("lg", &["lug"], &["ganda"]),
    ("li", &["lim"], &["limburgan", "limburger", "limburgish"]),
    ("ln", &["lin"], &["lingala"]),
    ("lo", &["lao"], &["lao"]),
    ("lt", &["lit"], &["lithuanian"]),
    ("lu", &["lub"], &["luba-katanga"]),
    ("lv", &["lav"], &["latvian"]),
    ("mg", &["mlg"], &["malagasy"]),
    ("mh", &["mah"], &["marshallese"]),
    ("mi", &["mao", "mri"], &["maori"]),
    ("mk", &["mac", "mkd"], &["macedonian"]),
    ("ml", &["mal"], &["malayalam"]),
    ("mn", &["mon"], &["mongolian"]),
    ("mr", &["mar"], &["marathi"]),
    ("ms", &["may", "msa"], &["malay"]),
    ("mt", &["mlt"], &["maltese"]),
    ("my", &["bur", "mya"], &["burmese"]),
    ("na", &["nau"], &["nauru"]),
    ("nb", &["nob"], &["norwegian bokmål"]),
    ("nd", &["nde"], &["north ndebele"]),
    ("ne", &["nep"], &["nepali"]),
    ("ng", &["ndo"], &["ndonga"]),
    ("nl", &["dut", "nld"], &["dutch", "flemish"]),
    ("nn", &["nno"], &["norwegian nynorsk"]),
    ("no", &["nor"], &["norwegian"]),
    ("nr", &["nbl"], &["south ndebele"]),
    ("nv", &["nav"], &["navajo", "navaho"]),
    ("ny", &["nya"], &["chichewa", "chewa", "nyanja"]),
    ("oc", &["oci"], &["occitan"]),
    ("oj", &["oji"], &["ojibwa"]),
    ("om", &["orm"], &["oromo"]),
    ("or", &["ori"], &["oriya"]),
    ("os", &["oss"], &["ossetian", "ossetic"]),
    ("pa", &["pan"], &["panjabi", "punjabi"]),
    ("pi", &["pli"], &["pali"]),
    ("pl", &["pol"], &["polish"]),
    ("ps", &["pus"], &["pushto", "pashto"]),
    ("pt", &["por"], &["portuguese"]),
    ("qu", &["que"], &["quechua"]),
    ("rm", &["roh"], &["romansh"]),
    ("rn", &["run"], &["rundi"]),
    ("ro", &["rum", "ron", "mo", "mol"], &["romanian", "moldavian", "moldovan"]),
    ("ru", &["rus"], &["russian"]),
    ("rw", &["kin"], &["kinyarwanda"]),
    ("sa", &["san"], &["sanskrit"]),
    ("sc", &["srd"], &["sardinian"]),
    ("sd", &["snd"], &["sindhi"]),
    ("se", &["sme"], &["northern sami"]),
    ("sg", &["sag"], &["sango"]),
    ("si", &["sin"], &["sinhala", "sinhalese"]),
    ("sk", &["slo", "slk"], &["slovak"]),
    ("sl", &["slv"], &["slovenian"]),
    ("sm", &["smo"], &["samoan"]),
    ("sn", &["sna"], &["shona"]),
    ("so", &["som"], &["somali"]),
    ("sq", &["alb", "sqi"], &["albanian"]),
    ("sr", &["srp", "scc"], &["serbian"]),
    ("ss", &["ssw"], &["swati"]),
    ("st", &["sot"], &["southern sotho"]),
    ("su", &["sun"], &["sundanese"]),
    ("sv", &["swe"], &["swedish"]),
    ("sw", &["swa"], &["swahili"]),
    ("ta", &["tam"], &["tamil"]),
    ("te", &["tel"], &["telugu"]),
    ("tg", &["tgk"], &["tajik"]),
    ("th", &["tha"], &["thai"]),
    ("ti", &["tir"], &["tigrinya"]),
    ("tk", &["tuk"], &["turkmen"]),
    ("tl", &["tgl", "fil"], &["tagalog", "filipino"]),
    ("tn", &["tsn"], &["tswana"]),
    ("to", &["ton"], &["tonga"]),
    ("tr", &["tur"], &["turkish"]),
    ("ts", &["tso"], &["tsonga"]),
    ("tt", &["tat"], &["tatar"]),
    ("tw", &["twi"], &["twi"]),
    ("ty", &["tah"], &["tahitian"]),
    ("ug", &["uig"], &["uighur", "uyghur"]),
    ("uk", &["ukr"], &["ukrainian"]),
    ("ur", &["urd"], &["urdu"]),
    ("uz", &["uzb"], &["uzbek"]),
    ("ve", &["ven"], &["venda"]),
    ("vi", &["vie"], &["vietnamese"]),
    ("vo", &["vol"], &["volapük"]),
    ("wa", &["wln"], &["walloon"]),
    ("wo", &["wol"], &["wolof"]),
    ("xh", &["xho"], &["xhosa"]),
    ("yi", &["yid", "ji"], &["yiddish"]),
    ("yo", &["yor"], &["yoruba"]),
    ("za", &["zha"], &["zhuang", "chuang"]),
    ("zh", &["chi", "zho", "cmn", "yue", "cn"], &["chinese", "mandarin", "cantonese"]),
    ("zu", &["zul"], &["zulu"]),
];

/// Codes that name no language: undetermined, several, no linguistic content,
/// and TMDb's "no language".
const NO_LANGUAGE: [&str; 4] = ["und", "mul", "zxx", "xx"];

/// The code to store for a provider's language code. A code mybibli does not
/// map is kept as it is, so that it stays visible; the title edit form lets
/// the librarian change it. `None` when it names no language, or is not a code.
pub(crate) fn language_code(value: &str) -> Option<String> {
    let lower = value.trim().to_ascii_lowercase();
    let code = match lower.split_once('-') {
        Some((language, _region)) => language,
        None => &lower,
    };
    let is_code = matches!(code.len(), 2 | 3) && code.bytes().all(|b| b.is_ascii_lowercase());
    if !is_code || NO_LANGUAGE.contains(&code) {
        return None;
    }
    Some(listed_language_code(code).unwrap_or(code).to_string())
}

/// The two-letter code of a listed `code`; `None` when it is not listed.
pub(crate) fn listed_language_code(code: &str) -> Option<&'static str> {
    let lower = code.to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|(short, long, _)| *short == lower || long.contains(&lower.as_str()))
        .map(|(short, _, _)| *short)
}

/// The code of a language given by its English name; `None` for a name that is
/// not mapped, as it could not be stored as a code.
pub(crate) fn language_code_of_name(name: &str) -> Option<String> {
    let lower = name.trim().to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|(_, _, names)| names.contains(&lower.as_str()))
        .map(|(short, _, _)| short.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_code_per_language_whatever_the_source() {
        for (raw, code) in [
            ("fre", "fr"),
            ("fra", "fr"),
            ("fr", "fr"),
            ("FRE", "fr"),
            ("fr-CH", "fr"),
            ("pt-BR", "pt"),
            ("eng", "en"),
            ("ger", "de"),
            ("deu", "de"),
            ("spa", "es"),
            ("ita", "it"),
            ("dut", "nl"),
            ("nld", "nl"),
            ("jpn", "ja"),
            ("roh", "rm"),
            ("slv", "sl"),
            ("cmn", "zh"),
            ("cn", "zh"),
            ("iw", "he"),
            // Not mapped: kept visible.
            ("frm", "frm"),
            ("gsw", "gsw"),
        ] {
            assert_eq!(language_code(raw).as_deref(), Some(code), "{raw}");
        }
        for none in ["", "und", "mul", "zxx", "xx", "french", "fr en", "12", "-"] {
            assert_eq!(language_code(none), None, "{none}");
        }
    }

    #[test]
    fn a_name_is_mapped_or_left_out() {
        assert_eq!(language_code_of_name("French").as_deref(), Some("fr"));
        assert_eq!(language_code_of_name(" german ").as_deref(), Some("de"));
        assert_eq!(language_code_of_name("Mandarin").as_deref(), Some("zh"));
        assert_eq!(language_code_of_name("Greek").as_deref(), Some("el"));
        for none in ["", "N/A", "None", "Klingon", "fr"] {
            assert_eq!(language_code_of_name(none), None, "{none}");
        }
    }

    #[test]
    fn no_code_is_listed_twice() {
        let mut seen = std::collections::HashSet::new();
        let mut names_seen = std::collections::HashSet::new();
        for (short, long, names) in LANGUAGES {
            assert!(seen.insert(short), "{short}");
            for code in long {
                assert!(seen.insert(code), "{code}");
            }
            for name in names {
                assert!(names_seen.insert(name), "{name}");
            }
        }
    }
}
