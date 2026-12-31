//! Writes spoken numbers as digits ("दो हज़ार सात" → "2007", "இரண்டாயிரத்து ஐந்து" → "2005").
//!
//! Tables (`data/numbers/<code>.tsv`, built by tools/testdata/build_number_tables.py from
//! AI4Bharat indic-numtowords, CLDR, NeMo-text-processing and Wikidata; provenance is in
//! each file) list number phrases of two kinds:
//! * complete numbers (0–999 with their colloquial variants, and round thousands, lakhs and
//!   crores);
//! * combining forms that must be followed by a smaller number: Tamil "இரண்டாயிரத்து"
//!   (2000 + …), Hindi "उन्नीस सौ" (1900 + …), "तीन लाख" (300000 + …).
//!
//! A number is the longest chain of combining forms with decreasing units, ending in a
//! complete number. It is written as digits only when it is clearly a number: two or more
//! words, or a value of at least [`ItnConfig::min_value`]. A lone "एक" (also "a") stays a
//! word. A number word can carry an ending of its language ("સાડત્રીસમાં" is "37માં"), and
//! complete numbers side by side are written one by one. Words are matched after [`crate::metrics::normalize_lenient`], so spelling variants
//! (nukta, chandrabindu, zero-width joiners) match.
//!
//! Which languages it runs on is decided by measurement ([`ENABLED`]).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::lang::Language;
use crate::metrics::normalize_lenient;

/// Languages whose table lowered WER and CER on both FLEURS dev and test, and whose written
/// numbers were rarely wrong (docs/m3-report.md, docs/error-rate.md). Kannada's generated
/// table lists the "thousand-of" form ("ಎರಡು ಸಾವಿರದ") as a round thousand; the table build
/// corrects that ([`NumberWords::parse_for`]), and with it Kannada lowers the error rate on
/// both splits like the others.
pub const ENABLED: [Language; 11] = [
    Language::Hindi,
    Language::Bengali,
    Language::Gujarati,
    Language::Marathi,
    Language::Punjabi,
    Language::Tamil,
    Language::Telugu,
    Language::Kannada,
    Language::Malayalam,
    Language::Odia,
    Language::Urdu,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItnConfig {
    /// A single number word is written as digits only from this value up.
    pub min_value: u64,
}

impl Default for ItnConfig {
    fn default() -> Self {
        Self { min_value: 10 }
    }
}

/// How a language writes number words that the tables do not list form by form.
struct Rules {
    /// Endings a number word can carry: as written onto the word, and as written after the
    /// digits. Gujarati "સાડત્રીસમાં" is 37 + "માં"; Tamil "பதினேழில்" is 17 + "இல்".
    suffixes: &'static [(&'static str, &'static str)],
    /// The ending is written onto the digits ("2002లో") or as a word of its own
    /// ("2017 இல்"): whichever the language's written text does more often.
    attached: bool,
    /// What a number word loses before an ending that starts with a vowel sign: Tamil
    /// "பதினேழு" + "இல்" is "பதினேழில்".
    restore: &'static [&'static str],
    /// A word that may stand between the hundreds and the rest of a number, alone or written
    /// onto the hundreds: Gujarati "ઓગણીસો ને સડસઠ", "ઓગણીસોને સડસઠ" (1967).
    connector: Option<&'static str>,
    /// Starts of words that begin like a number word and are not one: Bengali "দশক"
    /// (decade) begins with "দশ" (ten), and "আঠারোশো দশক" is "1800 দশক".
    not_numbers: &'static [&'static str],
}

const NO_RULES: Rules = Rules {
    suffixes: &[],
    attached: true,
    restore: &[],
    connector: None,
    not_numbers: &[],
};

fn rules(language: Option<Language>) -> &'static Rules {
    match language {
        Some(Language::Gujarati) => &Rules {
            suffixes: &[
                ("માંથી", "માંથી"),
                ("માં", "માં"),
                ("નાં", "નાં"),
                ("ના", "ના"),
                ("ની", "ની"),
                ("નું", "નું"),
                ("નો", "નો"),
                ("ને", "ને"),
                ("થી", "થી"),
                ("મી", "મી"),
                ("મો", "મો"),
                ("મું", "મું"),
                ("મા", "મા"),
            ],
            connector: Some("ને"),
            ..NO_RULES
        },
        Some(Language::Marathi) => &Rules {
            suffixes: &[
                ("पर्यंत", "पर्यंत"),
                ("पेक्षा", "पेक्षा"),
                ("पासून", "पासून"),
                ("मध्ये", "मध्ये"),
                ("पैकी", "पैकी"),
                ("नंतर", "नंतर"),
                ("च्या", "च्या"),
                ("चा", "चा"),
                ("ची", "ची"),
                ("चे", "चे"),
                ("ला", "ला"),
            ],
            attached: false,
            ..NO_RULES
        },
        Some(Language::Bengali) => &Rules {
            suffixes: &[("টি", "টি"), ("টা", "টা"), ("জন", "জন")],
            attached: false,
            not_numbers: &["দশক", "শতক", "শতাব্দী"],
            ..NO_RULES
        },
        Some(Language::Odia) => &Rules {
            suffixes: &[("ରେ", "ରେ"), ("ଟି", "ଟି"), ("ଟା", "ଟା")],
            not_numbers: &["ଦଶକ", "ଶତକ", "ଶତାବ୍ଦୀ"],
            ..NO_RULES
        },
        Some(Language::Telugu) => &Rules {
            suffixes: &[
                ("లో", "లో"),
                ("తో", "తో"),
                ("కు", "కు"),
                ("కి", "కి"),
                ("గా", "గా"),
                ("న", "న"),
            ],
            ..NO_RULES
        },
        Some(Language::Kannada) => &Rules {
            suffixes: &[
                ("ರಿಂದಲೂ", "ರಿಂದಲೂ"),
                ("ರಲ್ಲಿ", "ರಲ್ಲಿ"),
                ("ರಂದು", "ರಂದು"),
                ("ರಿಂದ", "ರಿಂದ"),
                ("ನೇ", "ನೇ"),
                ("ರ", "ರ"),
            ],
            restore: &["ು"],
            ..NO_RULES
        },
        Some(Language::Tamil) => &Rules {
            suffixes: &[("களில்", "களில்"), ("ாவது", "ஆவது"), ("ில்", "இல்"), ("ாம்", "ஆம்")],
            attached: false,
            restore: &["ு"],
            ..NO_RULES
        },
        Some(Language::Malayalam) => &Rules {
            suffixes: &[
                ("ുകളുടെ", "കളുടെ"),
                ("ുകളിൽ", "കളിൽ"),
                ("ിലെ", "ലെ"),
                ("ോളം", "ഓളം"),
                ("ിൽ", "ൽ"),
            ],
            attached: false,
            restore: &["്"],
            ..NO_RULES
        },
        _ => &NO_RULES,
    }
}

/// One spelling for the spellings of a number word that speech output mixes (the word is
/// already [`normalize_lenient`]). Applied to the table and to the text alike.
fn fold(language: Option<Language>, word: &str) -> String {
    match language {
        // Colloquial combining forms end in "-tti" for "-ttu" ("இரண்டாயிரத்தி", "நானூத்தி"),
        // and a few words have two spellings.
        Some(Language::Tamil) => {
            let mut w = word
                .replace("எழுவ", "எழுப")
                .replace("தொன்னூ", "தொண்ணூ")
                .replace("முன்னூ", "முந்நூ");
            for (from, to) in [("த்தி", "த்து"), ("ற்றி", "ற்று"), ("ன்னு", "ன்று")]
            {
                if let Some(stem) = w.strip_suffix(from) {
                    w = format!("{stem}{to}");
                    break;
                }
            }
            // Spoken "-ூத்து" for written "-ூற்று": "இருநூத்து" (200 + …), "தொண்ணூத்து" (90 + …).
            if let Some(stem) = w.strip_suffix("ூத்து") {
                w = format!("{stem}ூற்று");
            }
            if w == "மூனு" {
                w = "மூன்று".to_string();
            }
            w
        }
        // The half-u at the end of a word is written "്" or "ു"; fifty and forty have two
        // spellings; a unit joined to the tens takes a glide ("എഴുപത്തിയെട്ട്").
        Some(Language::Malayalam) => {
            let w = word
                .replace("ൻപ", "മ്പ")
                .replace("ൽപ്പ", "ല്പ")
                .replace("ൽപ", "ല്പ");
            let chars: Vec<char> = w.chars().collect();
            let mut out = String::with_capacity(w.len());
            let mut i = 0;
            while i < chars.len() {
                if chars[i] == 'യ' && i >= 1 && chars[i - 1] == 'ി' && i + 1 < chars.len() {
                    let vowel = match chars[i + 1] {
                        'െ' => Some('എ'),
                        'േ' => Some('ഏ'),
                        'ൊ' => Some('ഒ'),
                        'ോ' => Some('ഓ'),
                        'ാ' => Some('ആ'),
                        _ => None,
                    };
                    match vowel {
                        Some(v) => {
                            out.push(v);
                            i += 2;
                        }
                        None => {
                            out.push('അ');
                            i += 1;
                        }
                    }
                    continue;
                }
                out.push(chars[i]);
                i += 1;
            }
            match out.strip_suffix('ു') {
                Some(stem) => format!("{stem}്"),
                None => out,
            }
        }
        // The final nasal of "પંચાણું" (95) and the like is often left out.
        Some(Language::Gujarati) => match word.strip_suffix("ણું") {
            Some(stem) => format!("{stem}ણુ"),
            None => word.to_string(),
        },
        // "একশো" and "একশ".
        Some(Language::Bengali) => match word.strip_suffix("শো") {
            Some(stem) => format!("{stem}শ"),
            None => word.to_string(),
        },
        // Long and short i and u are written for each other ("ଊଣେଇଶ", "ଉଣେଇଶ").
        Some(Language::Odia) => word
            .chars()
            .map(|c| match c {
                'ଊ' => 'ଉ',
                'ୂ' => 'ୁ',
                'ୀ' => 'ି',
                c => c,
            })
            .collect(),
        _ => word.to_string(),
    }
}

/// One language's number phrases.
#[derive(Debug, Default)]
pub struct NumberWords {
    language: Option<Language>,
    full: HashMap<String, u64>,
    /// Combining form -> (value, unit): must be followed by a number smaller than unit.
    prefix: HashMap<String, (u64, u64)>,
    max_words: usize,
    /// Every single word that occurs in a phrase (to recognise runs of number words).
    vocab: std::collections::HashSet<String>,
}

/// A number found in a run of words.
#[derive(Debug, Clone, Copy)]
struct Parsed {
    value: u64,
    /// Words it takes.
    used: usize,
    /// The ending its last word carries (index into the language's endings), and how many
    /// letters that word has without it.
    suffix: Option<(usize, usize)>,
}

/// Matching form of a word or phrase: [`normalize_lenient`], plus Urdu noon ghunna (ں) read
/// as noon (ن), the two spellings of the nasal in "پانچ" / "پاںچ", and the language's own
/// spelling variants ([`fold`]).
fn key(text: &str, language: Option<Language>) -> String {
    normalize_lenient(text)
        .replace('\u{06BA}', "\u{0646}")
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| fold(language, w))
        .collect::<Vec<_>>()
        .join(" ")
}

fn table(language: Language) -> Option<&'static str> {
    Some(match language {
        Language::Hindi => include_str!("../data/numbers/hi.tsv"),
        Language::Bengali => include_str!("../data/numbers/bn.tsv"),
        Language::Gujarati => include_str!("../data/numbers/gu.tsv"),
        Language::Marathi => include_str!("../data/numbers/mr.tsv"),
        Language::Punjabi => include_str!("../data/numbers/pa.tsv"),
        Language::Tamil => include_str!("../data/numbers/ta.tsv"),
        Language::Telugu => include_str!("../data/numbers/te.tsv"),
        Language::Kannada => include_str!("../data/numbers/kn.tsv"),
        Language::Malayalam => include_str!("../data/numbers/ml.tsv"),
        Language::Odia => include_str!("../data/numbers/or.tsv"),
        Language::Urdu => include_str!("../data/numbers/ur.tsv"),
        _ => return None,
    })
}

/// Hand-written additions to the generated tables: `code<TAB>phrase<TAB>value<TAB>kind<TAB>unit`.
const EXTRA: &str = include_str!("../data/numbers/extra.tsv");

impl NumberWords {
    /// Parses a table: "phrase<TAB>value<TAB>kind<TAB>unit", kind `n` (complete number) or
    /// `p` (combining form); `#` lines are comments.
    pub fn parse(tsv: &str) -> Self {
        Self::parse_for(tsv, None)
    }

    /// As [`NumberWords::parse`], with the spelling and ending rules of `language`, its
    /// lines of the hand-written additions, and the forms the generators leave out:
    ///
    /// * every phrase also written as one word ("પાંચ સો" as "પાંચસો", "ଦୁଇ ହଜାର" as
    ///   "ଦୁଇହଜାର");
    /// * Bengali and Marathi hundreds counted in tens, as years are said ("উনিশশো",
    ///   "एकोणीसशे": 1900).
    pub fn parse_for(tsv: &str, language: Option<Language>) -> Self {
        let mut t = NumberWords {
            language,
            ..Default::default()
        };
        let code = language.map(|l| l.code());
        let extra = EXTRA.lines().filter_map(|l| {
            let (c, rest) = l.split_once('\t')?;
            (Some(c) == code).then_some(rest)
        });
        for line in tsv
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .chain(extra)
        {
            let cols: Vec<&str> = line.split('\t').collect();
            let (Some(phrase), Some(Ok(value))) =
                (cols.first(), cols.get(1).map(|v| v.trim().parse::<u64>()))
            else {
                continue;
            };
            let key = key(phrase, language);
            if key.is_empty() {
                continue;
            }
            t.max_words = t.max_words.max(key.split(' ').count());
            t.vocab.extend(key.split(' ').map(str::to_string));
            match (
                cols.get(2).copied(),
                cols.get(3).map(|u| u.trim().parse::<u64>()),
            ) {
                (Some("p"), Some(Ok(unit))) if unit > 0 => {
                    t.prefix.entry(key).or_insert((value, unit));
                }
                _ => {
                    t.full.entry(key).or_insert(value);
                }
            }
        }
        // Kannada: the generator lists the "thousand-of" form ("ಎರಡು ಸಾವಿರದ") as the round
        // number. The round number is the bare form ("ಎರಡು ಸಾವಿರ"); both forms combine. The
        // hundreds combine as "-ನೂರ" and "-ನೂರಾ" ("ಒಂಬೈನೂರ ನಲವತ್ತು", 940).
        if language == Some(Language::Kannada) {
            let oblique: Vec<(String, u64)> = t
                .full
                .iter()
                .filter(|(k, _)| k.ends_with("ಸಾವಿರದ") || k.ends_with("ಲಕ್ಷದ"))
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            for (k, value) in oblique {
                t.full.remove(&k);
                let bare = k.strip_suffix('ದ').unwrap_or(&k).to_string();
                t.vocab.extend(bare.split(' ').map(str::to_string));
                if let Some(form) = t.prefix.get(&k).copied() {
                    t.prefix.entry(bare.clone()).or_insert(form);
                }
                t.full.entry(bare).or_insert(value);
            }
            let hundreds: Vec<(String, u64)> = t
                .full
                .iter()
                .filter(|(k, v)| **v < 1000 && **v % 100 == 0 && k.ends_with("ನೂರು"))
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            for (k, value) in hundreds {
                let stem = k.strip_suffix('ು').unwrap_or(&k);
                for form in [stem.to_string(), format!("{stem}ಾ")] {
                    t.vocab.extend(form.split(' ').map(str::to_string));
                    t.prefix.entry(form).or_insert((value, 100));
                }
            }
        }
        // Hundreds counted in tens.
        let hundred = match language {
            Some(Language::Bengali) => Some("শ"),
            Some(Language::Marathi) => Some("शे"),
            _ => None,
        };
        if let Some(hundred) = hundred {
            let teens: Vec<(String, u64)> = t
                .full
                .iter()
                .filter(|(k, v)| (11..=19).contains(*v) && !k.contains(' '))
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            for (word, value) in teens {
                // Bengali also drops the teen's final vowel: "তেরো", "তেরশো".
                let short = word.strip_suffix('ো').map(str::to_string);
                for stem in std::iter::once(word).chain(short) {
                    let key = format!("{stem}{hundred}");
                    t.vocab.insert(key.clone());
                    t.full.entry(key.clone()).or_insert(value * 100);
                    t.prefix.entry(key).or_insert((value * 100, 100));
                }
            }
        }
        // Phrases written as one word, where that spelling is not taken.
        let joined = |k: &String| k.contains(' ').then(|| k.replace(' ', ""));
        let full: Vec<(String, u64)> = t
            .full
            .iter()
            .filter_map(|(k, v)| Some((joined(k)?, *v)))
            .collect();
        for (k, v) in full {
            t.full.entry(k).or_insert(v);
        }
        let prefix: Vec<(String, (u64, u64))> = t
            .prefix
            .iter()
            .filter_map(|(k, v)| Some((joined(k)?, *v)))
            .collect();
        for (k, v) in prefix {
            t.prefix.entry(k).or_insert(v);
        }
        t
    }

    /// The table for `language`, if one exists (whether or not it is [`ENABLED`]).
    pub fn for_language(language: Language) -> Option<&'static NumberWords> {
        static TABLES: OnceLock<HashMap<Language, NumberWords>> = OnceLock::new();
        TABLES
            .get_or_init(|| {
                Language::ALL
                    .into_iter()
                    .filter_map(|l| table(l).map(|t| (l, NumberWords::parse_for(t, Some(l)))))
                    .collect()
            })
            .get(&language)
    }

    /// The table for `language` if numbers are written as digits in that language.
    pub fn enabled(language: Language) -> Option<&'static NumberWords> {
        ENABLED
            .contains(&language)
            .then(|| Self::for_language(language))
            .flatten()
    }

    /// A complete number written as these words.
    fn complete(&self, words: &[String]) -> Option<u64> {
        self.full.get(&words.join(" ")).copied()
    }

    /// A combining form written as these words.
    fn combining(&self, words: &[String]) -> Option<(u64, u64)> {
        self.prefix.get(&words.join(" ")).copied()
    }

    /// A complete number whose last word carries one of the language's endings: the value,
    /// the ending, and the letters of that word without it.
    fn with_ending(&self, words: &[String]) -> Option<(u64, (usize, usize))> {
        let rules = rules(self.language);
        let (last, head) = words.split_last()?;
        // Longest ending first.
        let mut order: Vec<usize> = (0..rules.suffixes.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(rules.suffixes[i].0.len()));
        for i in order {
            let Some(stem) = last.strip_suffix(rules.suffixes[i].0) else {
                continue;
            };
            if stem.is_empty() {
                continue;
            }
            for restored in std::iter::once("").chain(rules.restore.iter().copied()) {
                let word = fold(self.language, &format!("{stem}{restored}"));
                let letters = word.chars().count();
                let mut candidate = head.to_vec();
                candidate.push(word);
                if let Some(value) = self.complete(&candidate) {
                    return Some((value, (i, letters)));
                }
            }
        }
        None
    }

    /// Longest number starting at `words[i]` with a value below `limit`.
    fn parse_at(&self, words: &[String], i: usize, limit: u64) -> Option<Parsed> {
        let rules = rules(self.language);
        let mut best: Option<Parsed> = None;
        let mut better = |c: Parsed| {
            if best.is_none_or(|b| c.used > b.used) {
                best = Some(c);
            }
        };
        let longest = self.max_words.min(words.len().saturating_sub(i));
        for len in 1..=longest {
            let window = &words[i..i + len];
            if window.iter().any(|w| w.is_empty()) {
                break;
            }
            // A combining form, then the rest; between them, perhaps the connector, as a
            // word or written onto the form.
            let mut form = self.combining(window);
            if form.is_none()
                && let Some(c) = rules.connector
                && let Some(stem) = window[len - 1].strip_suffix(c)
                && !stem.is_empty()
            {
                let mut stripped = window.to_vec();
                stripped[len - 1] = stem.to_string();
                form = self.combining(&stripped).filter(|f| f.1 == 100);
            }
            if let Some((value, unit)) = form
                && value < limit
            {
                let mut next = i + len;
                if unit == 100
                    && rules
                        .connector
                        .is_some_and(|c| words.get(next).is_some_and(|w| w == c))
                    && self.parse_at(words, next + 1, unit).is_some()
                {
                    next += 1;
                }
                if let Some(rest) = self.parse_at(words, next, unit) {
                    better(Parsed {
                        value: value + rest.value,
                        used: next - i + rest.used,
                        suffix: rest.suffix,
                    });
                }
            }
            if let Some(value) = self.complete(window) {
                if value < limit {
                    better(Parsed {
                        value,
                        used: len,
                        suffix: None,
                    });
                }
            } else if let Some((value, suffix)) = self.with_ending(window)
                && value < limit
            {
                better(Parsed {
                    value,
                    used: len,
                    suffix: Some(suffix),
                });
            }
        }
        best
    }

    /// A word that is, or starts with, a number word (inflected forms such as Telugu
    /// "తొమ్మిదిన", "on nine", count too).
    fn numeric_word(&self, w: &str, min_prefix_chars: usize) -> bool {
        if self.vocab.contains(w) {
            return true;
        }
        if rules(self.language)
            .not_numbers
            .iter()
            .any(|n| w.starts_with(n))
        {
            return false;
        }
        self.vocab
            .iter()
            .any(|v| v.chars().count() >= min_prefix_chars && w.starts_with(v.as_str()))
    }

    /// Rewrites the numbers in `text` (words separated by spaces) as digits.
    ///
    /// A run of adjacent number words is converted only if it reads as one number: when it
    /// would come out as several numbers, or as a number next to leftover number words
    /// ("17 100 55" for a year form the table lacks), the whole run stays as words.
    pub fn rewrite(&self, text: &str, cfg: &ItnConfig) -> String {
        let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
        self.rewrite_spans(&words, cfg)
            .into_iter()
            .map(|(t, _, _)| t)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// As [`NumberWords::rewrite`] over a word list: each output token with the range of
    /// input words it replaces (one word, or the words of a number; a number and its ending
    /// written apart are two tokens with the same range).
    pub fn rewrite_spans(&self, words: &[&str], cfg: &ItnConfig) -> Vec<(String, usize, usize)> {
        let rules = rules(self.language);
        let norm: Vec<String> = words.iter().map(|w| key(w, self.language)).collect();
        // Segments: (first word, word count, number if converted).
        let mut segs: Vec<(usize, usize, Option<Parsed>)> = Vec::new();
        let mut i = 0;
        while i < words.len() {
            match self.parse_at(&norm, i, u64::MAX) {
                // A lone word with an ending must be long enough not to be another word
                // (Gujarati "સોના" is gold, not 100 + "ના").
                Some(p)
                    if (p.used >= 2 || p.value >= cfg.min_value)
                        && p.suffix
                            .is_none_or(|(_, letters)| letters >= 3 || p.used >= 3) =>
                {
                    segs.push((i, p.used, Some(p)));
                    i += p.used;
                }
                _ => {
                    segs.push((i, 1, None));
                    i += 1;
                }
            }
        }
        // A number word counts toward a run; a word that only starts with one (an inflected
        // form the endings do not cover, Telugu "తొమ్మిదిన") counts right after a converted
        // number, which it would continue. After a round number shorter starts count too.
        let numeric_at = |k: usize| {
            let s = &segs[k];
            if s.2.is_some() {
                return true;
            }
            if s.1 != 1 {
                return false;
            }
            let word = norm[s.0].as_str();
            match k.checked_sub(1).and_then(|p| segs[p].2) {
                Some(before) => {
                    self.numeric_word(word, if before.value % 100 == 0 { 2 } else { 3 })
                }
                None => self.vocab.contains(word),
            }
        };
        let mut out: Vec<(String, usize, usize)> = Vec::with_capacity(words.len());
        let mut j = 0;
        while j < segs.len() {
            // A number that carries an ending closes its run: "એકસો પચાસથી બસ્સો" is
            // "150થી 200", two numbers.
            let closes = |k: usize| segs[k].2.is_some_and(|p| p.suffix.is_some());
            let mut end = j + 1;
            if numeric_at(j) {
                while end < segs.len() && !closes(end - 1) && numeric_at(end) {
                    end += 1;
                }
            }
            let run = &segs[j..end];
            // Several complete numbers side by side are written one by one ("अध्याय ग्यारह
            // बारह" is "11 12"). The run stays as spoken when a number word is left over, or
            // when a later number is a bare unit: "एक हज़ार तेरह सौ" was read as 1013 and a
            // hundred, and is 1000 and 1300.
            let unit =
                |p: Parsed| p.used == 1 && matches!(p.value, 100 | 1_000 | 100_000 | 10_000_000);
            let keep_words = run.len() > 1
                && run.iter().any(|s| s.2.is_some())
                && (run.iter().any(|s| s.2.is_none())
                    || run[1..].iter().any(|s| s.2.is_some_and(unit)));
            for &(start, len, number) in run {
                match number {
                    Some(p) if !keep_words => match p.suffix {
                        None => out.push((p.value.to_string(), start, start + len)),
                        Some((s, _)) if rules.attached => out.push((
                            format!("{}{}", p.value, rules.suffixes[s].1),
                            start,
                            start + len,
                        )),
                        Some((s, _)) => {
                            out.push((p.value.to_string(), start, start + len));
                            out.push((rules.suffixes[s].1.to_string(), start, start + len));
                        }
                    },
                    _ => out.extend((start..start + len).map(|k| (words[k].to_string(), k, k + 1))),
                }
            }
            j = end;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(l: Language) -> &'static NumberWords {
        NumberWords::for_language(l).expect("table")
    }

    #[test]
    fn writes_hindi_numbers_as_digits() {
        let c = ItnConfig::default();
        let hi = table(Language::Hindi);
        assert_eq!(hi.rewrite("दो हज़ार सात सालों में", &c), "2007 सालों में");
        assert_eq!(hi.rewrite("उन्नीस सौ अस्सी", &c), "1980");
        assert_eq!(hi.rewrite("सौ साल", &c), "100 साल");
        assert_eq!(hi.rewrite("तीन लाख पचास हज़ार लोग", &c), "350000 लोग");
        assert_eq!(hi.rewrite("एक करोड़ दो लाख", &c), "10200000");
        assert_eq!(hi.rewrite("दो सौ पचास", &c), "250");
        // Spelling variant without nukta.
        assert_eq!(hi.rewrite("दो हजार", &c), "2000");
    }

    #[test]
    fn keeps_words_that_are_not_clearly_numbers() {
        let c = ItnConfig::default();
        let hi = table(Language::Hindi);
        // "एक" alone is also the article "a".
        assert_eq!(hi.rewrite("एक दिन", &c), "एक दिन");
        // Two units in a row are not one number ("two-three days").
        assert_eq!(hi.rewrite("दो तीन दिन", &c), "दो तीन दिन");
        assert_eq!(hi.rewrite("पच्चीस साल", &c), "25 साल");
    }

    #[test]
    fn runs_that_are_not_one_number_stay_words() {
        let c = ItnConfig::default();
        let hi = table(Language::Hindi);
        // Two complete numbers side by side are two numbers ("chapters eleven, twelve").
        assert_eq!(hi.rewrite("दस बीस लोग", &c), "10 20 लोग");
        let bn = table(Language::Bengali);
        assert_eq!(bn.rewrite("এগারো বারো এক হাজার তেরোশো", &c), "11 12 1000 1300");
        // With a number word left over, or a bare unit after a number, the run is unclear
        // and stays as spoken.
        assert_eq!(hi.rewrite("दस बीस तीन लोग", &c), "दस बीस तीन लोग");
        assert_eq!(hi.rewrite("एक हज़ार तेरह सौ", &c), "एक हज़ार तेरह सौ");
        // An inflected last word the endings do not cover must not leave a wrong "2000".
        let mr = table(Language::Marathi);
        assert_eq!(mr.rewrite("दोन हजार आठलाच", &c), "दोन हजार आठलाच");
        assert_eq!(mr.rewrite("दोन हजार दहा मध्ये", &c), "2010 मध्ये");
        // Urdu year with the nasal spelled either way.
        let ur = table(Language::Urdu);
        assert_eq!(ur.rewrite("انیس سو پچانوے", &c), "1995");
        assert_eq!(ur.rewrite("انیس ہزار پانچ سو", &c), "19500");
    }

    #[test]
    fn combining_forms_in_dravidian_languages() {
        let c = ItnConfig::default();
        let ta = table(Language::Tamil);
        assert_eq!(ta.rewrite("இரண்டாயிரத்து ஐந்து", &c), "2005");
        assert_eq!(ta.rewrite("மூணு லட்சத்து அம்பதாயிரம்", &c), "350000");
        assert_eq!(ta.rewrite("இருபத்தைந்து பேர்", &c), "25 பேர்");
        // A generator error mapped Kannada "ಇನ್ನೂ" ("still") to several numbers; the
        // table build drops such entries.
        assert_eq!(table(Language::Kannada).rewrite("ಇನ್ನೂ", &c), "ಇನ್ನೂ");
    }

    #[test]
    fn every_indic_language_has_a_table_and_enabled_ones_are_measured() {
        for l in Language::ALL
            .into_iter()
            .filter(|l| l.indic_code().is_some())
        {
            assert!(NumberWords::for_language(l).is_some(), "{l}");
        }
        assert!(NumberWords::for_language(Language::English).is_none());
        assert!(NumberWords::enabled(Language::Hindi).is_some());
        assert!(NumberWords::enabled(Language::Kannada).is_some());
    }

    #[test]
    fn endings_on_number_words_are_kept_with_the_digits() {
        let c = ItnConfig::default();
        let gu = table(Language::Gujarati);
        assert_eq!(gu.rewrite("પંદરસો ને સાડત્રીસમાં", &c), "1537માં");
        assert_eq!(gu.rewrite("ઓગણીસોને સડસઠના", &c), "1967ના");
        // A number with an ending closes its run: a range is two numbers.
        assert_eq!(gu.rewrite("એકસો પચાસથી બસ્સો", &c), "150થી 200");
        // "સોના" is gold, not 100 with an ending.
        assert_eq!(gu.rewrite("સોના ભાવ", &c), "સોના ભાવ");
        let mr = table(Language::Marathi);
        assert_eq!(mr.rewrite("चाळीस हजारच्या आत", &c), "40000 च्या आत");
        assert_eq!(mr.rewrite("दोन हजार आठपासून", &c), "2008 पासून");
        assert_eq!(table(Language::Telugu).rewrite("రెండు వేల ఐదులో", &c), "2005లో");
        assert_eq!(table(Language::Odia).rewrite("ଦୁଇହଜାର ଏଗାରରେ", &c), "2011ରେ");
        // The word loses its last vowel before the ending.
        let ta = table(Language::Tamil);
        assert_eq!(ta.rewrite("இரண்டாயிரத்தி பதினேழில்", &c), "2017 இல்");
        let ml = table(Language::Malayalam);
        assert_eq!(ml.rewrite("രണ്ടായിരത്തി രണ്ടിൽ", &c), "2002 ൽ");
        // The ending keeps the timing of its number.
        let spans = ml.rewrite_spans(&["രണ്ടായിരത്തി", "രണ്ടിൽ", "ഗോമ"], &c);
        assert_eq!(
            spans,
            vec![
                ("2002".to_string(), 0, 2),
                ("ൽ".to_string(), 0, 2),
                ("ഗോമ".to_string(), 2, 3)
            ]
        );
    }

    #[test]
    fn spellings_the_generated_tables_lack() {
        let c = ItnConfig::default();
        // Hundreds counted in tens, written as one word.
        let bn = table(Language::Bengali);
        assert_eq!(bn.rewrite("উনিশশো তেষট্টি", &c), "1963");
        assert_eq!(bn.rewrite("তেরশো", &c), "1300");
        assert_eq!(bn.rewrite("দু হাজার সাত", &c), "2007");
        // "দশক" (decade) begins like ten and is not a number.
        assert_eq!(bn.rewrite("আঠারোশো দশক", &c), "1800 দশক");
        assert_eq!(
            table(Language::Marathi).rewrite("एकोणीसशे चाळीस रोजी", &c),
            "1940 रोजी"
        );
        // Colloquial Tamil and joined Malayalam forms.
        let ta = table(Language::Tamil);
        assert_eq!(ta.rewrite("ஆயிரத்தி தொள்ளாயிரத்தி எழுவத்தி ஆறு", &c), "1976");
        assert_eq!(ta.rewrite("தொன்னூத்தி ஐந்து பேர்", &c), "95 பேர்");
        assert_eq!(ta.rewrite("ஆயிரத்தி முன்னூறு", &c), "1300");
        let ml = table(Language::Malayalam);
        assert_eq!(ml.rewrite("അമ്പത്തിമൂന്ന് വയസ്സുകാരനായ", &c), "53 വയസ്സുകാരനായ");
        assert_eq!(ml.rewrite("രണ്ടായിരത്തി പതിനേഴ്", &c), "2017");
        // An ending made of two ("from among 116").
        let gu = table(Language::Gujarati);
        assert_eq!(gu.rewrite("એક સો સોળમાંથી છત્રીસ", &c), "116માંથી 36");
        // Phrases the tables write apart, written as one word.
        assert_eq!(table(Language::Gujarati).rewrite("એકસો આઠ", &c), "108");
        assert_eq!(table(Language::Odia).rewrite("ଚଉଦଶହ", &c), "1400");
    }

    #[test]
    fn kannada_round_thousands_and_combining_forms() {
        let c = ItnConfig::default();
        let kn = table(Language::Kannada);
        assert_eq!(kn.rewrite("ಏಳು ಸಾವಿರ", &c), "7000");
        assert_eq!(kn.rewrite("ಎರಡು ಸಾವಿರದ ಹತ್ತರ", &c), "2010ರ");
        assert_eq!(kn.rewrite("ಎರಡು ಸಾವಿರದ ಎಂಟರಿಂದಲೂ", &c), "2008ರಿಂದಲೂ");
        assert_eq!(kn.rewrite("ಮೂರು ಲಕ್ಷದ ಮೂವತ್ತು ಸಾವಿರ", &c), "330000");
        assert_eq!(kn.rewrite("ಸಾವಿರದ ಎಂಟು ನೂರರ", &c), "1800ರ");
        assert_eq!(kn.rewrite("ನೂರಾ ಹದಿನಾರರಲ್ಲಿ ಮೂವತ್ತಾರು", &c), "116ರಲ್ಲಿ 36");
        // "Thousand-of" with nothing after it is not a number.
        assert_eq!(kn.rewrite("ಎರಡು ಸಾವಿರದ ಜನ", &c), "ಎರಡು ಸಾವಿರದ ಜನ");
    }

    #[test]
    fn neighbouring_words_do_not_change_a_number() {
        let c = ItnConfig::default();
        let mr = table(Language::Marathi);
        // A word before the number that only starts like a number word.
        assert_eq!(
            mr.rewrite("छप्पन्नभोगच्या एकशे आठ थाळ्या", &c),
            "छप्पन्नभोगच्या 108 थाळ्या"
        );
        // Two words are not read together as one number word ("ते" + "वीस" is not "तेवीस").
        assert_eq!(mr.rewrite("एकवीस ते वीस", &c), "21 ते 20");
    }
}
