//! The other scripts: Gurmukhi, Bengali, Odia, Kannada, Telugu, Malayalam, Tamil and the Urdu
//! alphabet.
//!
//! The method is the parent module's; each script brings its own way of writing English sounds:
//!
//! * **Punjabi** writes clusters without a joining sign ("ਸਕੂਲ") and doubles a consonant with a
//!   sign that is not a sound;
//! * **Bengali and Odia** use the letter for bh as v and the one for ph as f, write the a of
//!   "bank" as a y sign and a long a, and w as o + y. Their unwritten vowel is the o of
//!   "doctor";
//! * **Kannada, Telugu, Malayalam and Tamil** say every unwritten vowel, so it may not be
//!   left out; a borrowed word often ends in an added u ("ಬಸ್ಸು"); doubled consonants are one
//!   sound. Malayalam has letters of its own for a final n, r, l;
//! * **Tamil** has one letter for k and g, one for t and d, one for p, b and f, one for ch and
//!   s. A single letter becomes a class symbol (`K 1 P C`) that is tried as each sound; a
//!   doubled one is the voiceless sound. With so many readings the limits are tighter;
//! * **Urdu** does not write short vowels. Its keys hold the consonants and the written vowels
//!   (`A` alif, `Y` ye, `W` waw, `@` an opening alif), and an English vowel that is not
//!   written costs a little by its kind ([`urdu_vowels`]).
//!
//! Endings written onto the noun are kept in their own letters, as in Gujarati. An ending that
//! opens with a vowel sign cannot follow a Latin letter, so its own letter is written
//! ("অফিসের" → "office-এর", "കാറിൽ" → "carൽ").
//!
//! These scripts leave more room for a native word to read as an English one, so a short key
//! is matched only to a common English word, and a key that does not fit exactly to a commoner
//! one still ([`Rules::accept`], [`Rules::loose`]). The limits were set per language from
//! 1,200 reviewed words each (docs/english-words.md).

use std::collections::HashMap;

use super::{
    ANUSVARA, Candidate, Cost, DERIVED, English, FULL, Hit, Lists, MARGIN, NUKTA, SLACK, TENTH,
    VIRAMA, better, consonant, consonant_cost, drop_english, drop_indic, glide, is_vowel, joiner,
    order, replaced, sub,
};
use crate::lang::Language;

/// What one language does differently from Hindi.
pub(super) struct Rules {
    /// Where the script's block starts (`None`: the Urdu alphabet).
    base: Option<u32>,
    /// Vowel costs of the language's own: (Indian vowel, English vowel, cost).
    sub: &'static [(u8, u8, Cost)],
    /// The same for the vowel that opens a word.
    first: &'static [(u8, u8, Cost)],
    /// The English consonants a letter also stands for.
    alts: &'static [(u8, &'static [(u8, Cost)])],
    /// A key with one of these letters must fit almost exactly: they fill native words.
    tight: &'static [u8],
    /// The u that ends a borrowed word is not counted (after a stop or s).
    final_u: bool,
    /// What leaving out the unwritten vowel costs, where it is always said.
    drop_a: Option<Cost>,
    /// Equal vowels are still looked up in `sub` (Bengali's unwritten vowel is not "a").
    same: bool,
    /// "America": a last unwritten vowel is the English final a.
    final_a: bool,
    /// Largest cost accepted for 3, 4 and 5 or more consonants.
    limits: [Cost; 3],
    /// Rarest English word looked at, for 3, 4 and 5 or more consonants.
    ranks: Option<[u32; 3]>,
    /// Rarest English word that is written, and the same for a word that does not fit exactly.
    /// A rarer word still stands in the way of a commoner one ("cruise" and "crews"). Both are
    /// set from the reviewed words: a cell of (consonants, rank, exact or not) in which more
    /// than about one word in seven was wrong is left out.
    accept: [u32; 3],
    loose: [u32; 3],
    /// Endings written onto the noun, longest first: as written, and as written after an
    /// English word.
    endings: &'static [(&'static str, &'static str)],
    /// With these endings the stem is looked at before the whole word ("corona-r" before
    /// "coroner"); it wins when it is the commoner English word.
    stem_first: &'static [&'static str],
    /// A word that ends so is not read whole by sound: the ending is the language's own.
    not_whole: &'static [&'static str],
    /// A word that ends so is read whole by sound only when it fits exactly: "civil", and not
    /// "kAr-il" (in the car).
    exact_whole: &'static [&'static str],
    /// Bengali and Odia: the genitive -r. It is looked at first only after a vowel
    /// ("corona-r"; after a consonant an English word in -er is as likely: "driver"), and a
    /// word of three consonants that ends in it is not read whole by sound: "loka-r" (of
    /// people) is not "locker".
    genitive: Option<&'static str>,
    /// Endings that follow a vowel only.
    after_vowel: &'static [&'static str],
    /// Kannada joins an ending to a consonant with this vowel sign ("bank-i-ge"): the stem is
    /// tried with it ("party-ge"), then without it, where it must fit exactly.
    link: Option<char>,
    /// A stem written with its closing sign and a non-joiner before the genitive
    /// ("ବ୍ୟାଙ୍କ୍‌ର") is that stem and its ending, never a word in -er ("banker").
    marked: bool,
}

const LIMITS: [Cost; 3] = [5, 10, 15];
const PLAIN: Rules = Rules {
    base: None,
    sub: &[],
    first: &[],
    alts: &[],
    tight: b"X",
    final_u: false,
    drop_a: None,
    same: false,
    final_a: false,
    limits: LIMITS,
    ranks: None,
    accept: [u32::MAX; 3],
    loose: [u32::MAX; 3],
    endings: &[],
    stem_first: &[],
    not_whole: &[],
    exact_whole: &[],
    genitive: None,
    after_vowel: &[],
    link: None,
    marked: false,
};

const SUB_BN: &[(u8, u8, Cost)] = &[
    (b'a', b'O', 0),
    (b'a', b'o', 4),
    (b'a', b'a', 5),
    (b'a', b'E', FULL),
    (b'a', b'A', 10),
    (b'A', b'a', 0),
    (b'A', b'x', 2),
    (b'i', b'I', 0),
    (b'I', b'i', 2),
    (b'u', b'U', 0),
    (b'U', b'u', 2),
    (b'o', b'O', 2),
];
const SUB_OR: &[(u8, u8, Cost)] = &[
    (b'a', b'O', 0),
    (b'a', b'o', 4),
    (b'a', b'a', 0),
    (b'a', b'E', FULL),
    (b'a', b'A', 10),
    (b'A', b'a', 4),
    (b'A', b'x', 4),
    (b'i', b'I', 0),
    (b'I', b'i', 2),
    (b'u', b'U', 0),
    (b'U', b'u', 2),
    (b'o', b'O', 2),
];
const SUB_KT: &[(u8, u8, Cost)] = &[(b'A', b'O', 0), (b'o', b'O', 0)];
const SUB_ML: &[(u8, u8, Cost)] = &[(b'A', b'E', 0), (b'o', b'O', 0), (b'e', b'a', 4)];
const SUB_TA: &[(u8, u8, Cost)] = &[
    (b'A', b'O', 0),
    (b'o', b'O', 0),
    (b'e', b'E', 0),
    (b'A', b'E', 2),
];

const ENDINGS_BN: &[(&str, &str)] = &[
    ("গুলোতে", "গুলোতে"),
    ("গুলোর", "গুলোর"),
    ("গুলির", "গুলির"),
    ("গুলো", "গুলো"),
    ("গুলি", "গুলি"),
    ("টিকে", "টিকে"),
    ("টাকে", "টাকে"),
    ("টিতে", "টিতে"),
    ("টাতে", "টাতে"),
    ("টির", "টির"),
    ("টার", "টার"),
    ("দের", "দের"),
    ("ের", "-এর"),
    ("তে", "তে"),
    ("কে", "কে"),
    ("টি", "টি"),
    ("টা", "টা"),
    ("রা", "রা"),
    ("ে", "-এ"),
    ("র", "র"),
];
const ENDINGS_OR: &[(&str, &str)] = &[
    ("ଗୁଡ଼ିକ", "ଗୁଡ଼ିକ"),
    ("ମାନଙ୍କ", "ମାନଙ୍କ"),
    ("ଗୁଡିକ", "ଗୁଡିକ"),
    ("ମାନେ", "ମାନେ"),
    ("ଠାରୁ", "ଠାରୁ"),
    ("ଠାରେ", "ଠାରେ"),
    ("ଙ୍କୁ", "ଙ୍କୁ"),
    ("ଙ୍କ", "ଙ୍କ"),
    ("ରେ", "ରେ"),
    ("ରୁ", "ରୁ"),
    ("କୁ", "କୁ"),
    ("ଟି", "ଟି"),
    ("ର", "ର"),
];
const ENDINGS_TE: &[(&str, &str)] = &[
    ("లోని", "లోని"),
    ("లోకి", "లోకి"),
    ("లోనే", "లోనే"),
    ("లలో", "లలో"),
    ("లకు", "లకు"),
    ("లను", "లను"),
    ("లతో", "లతో"),
    ("లు", "లు"),
    ("లో", "లో"),
    ("కు", "కు"),
    ("కి", "కి"),
    ("ను", "ను"),
    ("ని", "ని"),
    ("తో", "తో"),
    ("పై", "పై"),
    ("గా", "గా"),
];
const ENDINGS_KN: &[(&str, &str)] = &[
    ("ಗಳಲ್ಲಿ", "ಗಳಲ್ಲಿ"),
    ("ಗಳನ್ನು", "ಗಳನ್ನು"),
    ("ಗಳಿಗೆ", "ಗಳಿಗೆ"),
    ("ಗಳಿಂದ", "ಗಳಿಂದ"),
    ("ನಲ್ಲಿ", "ನಲ್ಲಿ"),
    ("ನಿಂದ", "ನಿಂದ"),
    ("ನ್ನು", "ನ್ನು"),
    ("ಗಳು", "ಗಳು"),
    ("ಗಳ", "ಗಳ"),
    ("ಗೆ", "ಗೆ"),
    ("ನ", "ನ"),
];
const ENDINGS_ML: &[(&str, &str)] = &[
    ("ിലേക്ക്", "ലേക്ക്"),
    ("ുകളുടെ", "കളുടെ"),
    ("ിൻ്റെ", "ൻ്റെ"),
    ("യുടെ", "യുടെ"),
    ("യിലെ", "യിലെ"),
    ("ിലും", "ലും"),
    ("ുകൾ", "കൾ"),
    ("യിൽ", "യിൽ"),
    ("ിലെ", "ലെ"),
    ("ിനെ", "നെ"),
    ("ിന്", "ന്"),
    ("ിൽ", "ൽ"),
    ("കൾ", "കൾ"),
    ("യെ", "യെ"),
];
const ENDINGS_TA: &[(&str, &str)] = &[
    ("ிலிருந்து", "இலிருந்து"),
    ("களுக்கு", "களுக்கு"),
    ("களில்", "களில்"),
    ("களின்", "களின்"),
    ("ுக்கு", "க்கு"),
    ("க்கு", "க்கு"),
    ("களை", "களை"),
    ("கள்", "கள்"),
    ("ில்", "இல்"),
    ("ின்", "இன்"),
    ("ை", "ஐ"),
];

static PUNJABI: Rules = Rules {
    accept: [5_000, 20_000, 60_000],
    loose: [5_000, 20_000, 20_000],
    base: Some(0x0A00),
    ..PLAIN
};
static BENGALI: Rules = Rules {
    accept: [2_000, 20_000, 60_000],
    loose: [2_000, 2_000, 10_000],
    base: Some(0x0980),
    sub: SUB_BN,
    same: true,
    endings: ENDINGS_BN,
    stem_first: &["র"],
    not_whole: &["ের"],
    genitive: Some("র"),
    after_vowel: &["র"],
    ..PLAIN
};
static ODIA: Rules = Rules {
    accept: [2_000, 20_000, 60_000],
    loose: [2_000, 10_000, 10_000],
    base: Some(0x0B00),
    sub: SUB_OR,
    first: &[(b'A', b'E', 0)],
    alts: &[(b's', &[(b'S', 1)])],
    endings: ENDINGS_OR,
    stem_first: &["ର"],
    genitive: Some("ର"),
    marked: true,
    ..PLAIN
};
static KANNADA: Rules = Rules {
    accept: [10_000, 60_000, 60_000],
    loose: [2_000, 5_000, 20_000],
    base: Some(0x0C80),
    sub: SUB_KT,
    final_u: true,
    drop_a: Some(10),
    final_a: true,
    endings: ENDINGS_KN,
    link: Some('\u{cbf}'),
    ..PLAIN
};
static TELUGU: Rules = Rules {
    accept: [20_000, 60_000, 60_000],
    loose: [10_000, 20_000, 20_000],
    base: Some(0x0C00),
    sub: SUB_KT,
    final_u: true,
    drop_a: Some(10),
    final_a: true,
    endings: ENDINGS_TE,
    stem_first: &["లు"],
    ..PLAIN
};
static MALAYALAM: Rules = Rules {
    accept: [5_000, 10_000, 60_000],
    loose: [5_000, 10_000, 20_000],
    base: Some(0x0D00),
    sub: SUB_ML,
    tight: b"XQ",
    drop_a: Some(10),
    final_a: true,
    endings: ENDINGS_ML,
    stem_first: &["കൾ", "ിൽ"],
    not_whole: &[
        "കൾ",
        "ുകളുടെ",
        "ിലേക്ക്",
        "ിൻ്റെ",
        "യുടെ",
        "യിലെ",
        "യിൽ",
        "ിലും",
        "ിലെ",
        "ിനെ",
        "ിന്",
    ],
    exact_whole: &["ിൽ"],
    ..PLAIN
};
static TAMIL: Rules = Rules {
    base: Some(0x0B80),
    sub: SUB_TA,
    alts: &[
        (b'K', &[(b'k', 0), (b'g', 0)]),
        (b'1', &[(b'T', 0), (b'D', 0)]),
        (b'P', &[(b'p', 0), (b'b', 0), (b'f', 1)]),
        (b'C', &[(b'c', 0), (b's', 0)]),
        (b'Q', &[(b'X', 0)]),
    ],
    tight: b"Q",
    final_u: true,
    drop_a: Some(10),
    final_a: true,
    limits: [2, 5, 10],
    ranks: Some([5_000, 15_000, 40_000]),
    accept: [0, 15_000, 40_000],
    loose: [0, 0, 20_000],
    endings: ENDINGS_TA,
    stem_first: &["கள்", "ில்"],
    not_whole: &["கள்", "களை", "களில்", "களின்", "களுக்கு", "ுக்கு", "ிலிருந்து"],
    exact_whole: &["ில்", "ின்"],
    ..PLAIN
};
static URDU: Rules = Rules {
    tight: b"Q",
    limits: [4, 7, 12],
    ranks: Some([5_000, 20_000, 60_000]),
    accept: [5_000, 20_000, 60_000],
    loose: [0, 5_000, 60_000],
    ..PLAIN
};

/// The rules of a language handled here (`None`: Hindi, Gujarati, Marathi, or not supported).
pub(super) fn rules(language: Language) -> Option<&'static Rules> {
    Some(match language {
        Language::Punjabi => &PUNJABI,
        Language::Bengali => &BENGALI,
        Language::Odia => &ODIA,
        Language::Kannada => &KANNADA,
        Language::Telugu => &TELUGU,
        Language::Malayalam => &MALAYALAM,
        Language::Tamil => &TAMIL,
        Language::Urdu => &URDU,
        _ => return None,
    })
}

/// A letter or sign of the language's script. For Urdu: the Arabic block without its comma,
/// question mark, full stop and digits.
pub(super) fn letter(ch: char, rules: &Rules) -> bool {
    let c = ch as u32;
    match rules.base {
        Some(b) => (b..b + 0x80).contains(&c),
        None => {
            (0x0600..0x0700).contains(&c)
                && !matches!(c, 0x060C | 0x061B | 0x061F | 0x06D4)
                && !(0x0660..=0x066D).contains(&c)
                && !(0x06F0..=0x06F9).contains(&c)
        }
    }
}

/// The classes of Tamil letters: no English sound of their own.
const CLASSES: &[u8] = b"K1PC";
/// A borrowed word's added u follows one of these.
const AFTER_STOP: &[u8] = b"kgTDpbcjsSfK1PC";

fn labial(c: u8) -> bool {
    matches!(c, b'p' | b'b' | b'f' | b'm')
}

/// A vowel of a key, the written vowels of Urdu included.
fn vowel_sound(c: u8) -> bool {
    is_vowel(c) || matches!(c, b'Y' | b'W' | b'@')
}

fn skeleton(key: &str) -> Vec<u8> {
    key.bytes().filter(|c| !vowel_sound(*c)).collect()
}

fn split(key: &str) -> (Vec<u8>, Vec<&[u8]>) {
    let k = key.as_bytes();
    let mut cons = Vec::new();
    let mut segs = Vec::new();
    let mut start = 0;
    for (i, &ch) in k.iter().enumerate() {
        if !vowel_sound(ch) {
            cons.push(ch);
            segs.push(&k[start..i]);
            start = i + 1;
        }
    }
    segs.push(&k[start..]);
    (cons, segs)
}

/// Doubled consonants are one sound.
fn collapse(key: Vec<u8>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(key.len());
    for ch in key {
        if out.last() == Some(&ch) && !is_vowel(ch) {
            continue;
        }
        out.push(ch);
    }
    out
}

/// The sound key of a word in one of these scripts, or `None` when it has a letter English
/// words are not written with.
pub(super) fn key(word: &str, language: Language, rules: &Rules) -> Option<String> {
    let Some(base) = rules.base else {
        return String::from_utf8(key_urdu(word)?).ok();
    };
    let mut offs: Vec<u32> = Vec::with_capacity(word.len() / 3);
    for ch in word.chars() {
        if joiner(ch) {
            continue;
        }
        let c = ch as u32;
        if !(base..base + 0x80).contains(&c) {
            return None;
        }
        offs.push(c - base);
    }
    if offs.is_empty() {
        return None;
    }
    let out = match language {
        Language::Punjabi => key_punjabi(&offs)?,
        Language::Bengali => key_bengali(&offs, false)?,
        Language::Odia => key_bengali(&offs, true)?,
        Language::Tamil => collapse(key_tamil(&offs)?),
        _ => collapse(key_southern(&offs, language == Language::Malayalam)?),
    };
    String::from_utf8(out).ok()
}

fn punjabi_vowel(o: u32) -> Option<u8> {
    Some(match o {
        0x06 | 0x3E => b'A',
        0x07 | 0x3F => b'i',
        0x08 | 0x40 => b'I',
        0x09 | 0x41 => b'u',
        0x0A | 0x42 => b'U',
        0x0F | 0x47 => b'e',
        0x10 | 0x48 => b'E',
        0x13 | 0x4B => b'o',
        0x14 | 0x4C => b'O',
        _ => return None,
    })
}

fn key_punjabi(offs: &[u32]) -> Option<Vec<u8>> {
    let n = offs.len();
    let at = |j: usize| offs.get(j).copied();
    let mut out: Vec<u8> = Vec::with_capacity(n + 2);
    let mut i = 0;
    while i < n {
        let o = offs[i];
        let c = match o {
            0x5B => Some(b'z'),
            0x5E => Some(b'f'),
            _ => consonant(o),
        };
        if let Some(mut c) = c {
            if at(i + 1) == Some(NUKTA) {
                c = match c {
                    b'j' => b'z',
                    b's' => b'S',
                    b'f' => b'f',
                    _ => return None,
                };
                i += 1;
            }
            out.push(c);
            if at(i + 1).is_some_and(|x| x != VIRAMA && !(x >= 0x3E && punjabi_vowel(x).is_some()))
            {
                out.push(b'a');
            }
        } else if o == 0x05 {
            out.push(b'a');
        } else if let Some(v) = punjabi_vowel(o) {
            out.push(v);
        } else if o == 0x02 || o == 0x70 {
            // the nasal signs: a nasal before a consonant; at the end, native
            let c2 = consonant(at(i + 1)?)?;
            out.push(if labial(c2) { b'm' } else { b'n' });
        } else if o != 0x71 && o != VIRAMA {
            // 0x71 doubles the next consonant
            return None;
        }
        i += 1;
    }
    Some(out)
}

const YA: u32 = 0x2F;

fn bengali_consonant(o: u32, odia: bool) -> Option<u8> {
    Some(match o {
        0x15 => b'k',
        0x17 => b'g',
        0x1A => b'c',
        0x1C => b'j',
        0x1F => b'T',
        0x21 => b'D',
        0x25 => b'Q',
        0x26 => b'X',
        0x28 => b'n',
        0x2A => b'p',
        0x2B => b'f',
        0x2C => b'b',
        0x2D => b'v',
        0x2E => b'm',
        0x30 => b'r',
        0x32 => b'l',
        0x36 => b'S',
        0x38 => b's',
        0x39 => b'h',
        0x5F => b'y',
        0x37 if odia => b's', // "st" is written with this letter
        0x71 if odia => b'v',
        _ => return None,
    })
}

fn bengali_vowel(o: u32) -> Option<&'static [u8]> {
    Some(match o {
        0x06 | 0x3E => b"A",
        0x07 | 0x3F => b"i",
        0x08 | 0x40 => b"I",
        0x09 | 0x41 => b"u",
        0x0A | 0x42 => b"U",
        0x0F | 0x47 => b"e",
        0x10 | 0x48 => b"Oi",
        0x13 | 0x4B => b"o",
        0x14 | 0x4C => b"Ou",
        _ => return None,
    })
}

fn bengali_sign(o: u32) -> bool {
    o >= 0x3E && bengali_vowel(o).is_some()
}

/// Bengali and Odia.
fn key_bengali(offs: &[u32], odia: bool) -> Option<Vec<u8>> {
    let n = offs.len();
    let at = |j: usize| offs.get(j).copied();
    // Odia writes the y sign with its second ya
    let ya = if odia { 0x5F } else { YA };
    // the y sign at j (joining sign + ya): what it adds and how many letters it takes
    let phala = |j: usize| -> Option<(&'static [u8], usize)> {
        if at(j) != Some(VIRAMA) || at(j + 1) != Some(ya) || at(j + 2) == Some(NUKTA) {
            return None;
        }
        match at(j + 2) {
            Some(0x3E) => Some((b"E", 3)),
            Some(0x47) => Some((b"e", 3)),
            Some(0x41 | 0x42) => Some((b"yU", 3)),
            _ => None,
        }
    };
    let bare = |j: usize| at(j).is_some_and(|x| x != VIRAMA && !bengali_sign(x));
    let mut out: Vec<u8> = Vec::with_capacity(n + 2);
    let mut i = 0;
    while i < n {
        let o = offs[i];
        let mut c = bengali_consonant(o, odia);
        if o == YA && at(i + 1) == Some(NUKTA) {
            c = Some(b'y'); // ya with a dot: the letter for y
            i += 1;
        } else if o == 0x1C && at(i + 1) == Some(NUKTA) {
            c = Some(b'z');
            i += 1;
        } else if c.is_some() && at(i + 1) == Some(NUKTA) {
            return None;
        }
        // the letter o + y: how w is written ("web", "software")
        let y_dotted = at(i + 1) == Some(YA) && at(i + 2) == Some(NUKTA);
        if o == 0x13 && (at(i + 1) == Some(0x5F) || y_dotted) {
            let j = i + if y_dotted { 3 } else { 2 };
            out.push(b'v');
            if let Some((add, took)) = phala(j) {
                out.extend_from_slice(add);
                i = j + took;
                continue;
            }
            if bare(j) {
                out.push(b'a');
            }
            i = j;
            continue;
        }
        if let Some(c) = c {
            out.push(c);
            if let Some((add, took)) = phala(i + 1) {
                out.extend_from_slice(add);
                i += 1 + took;
                continue;
            }
            if bare(i + 1) {
                out.push(b'a');
            }
        } else if (o == 0x05 || o == 0x0F) && phala(i + 1).is_some_and(|p| p.0 == b"E") {
            out.push(b'E'); // the opening a of "app", "action"
            i += 4;
            continue;
        } else if o == 0x05 {
            out.push(b'a');
        } else if let Some(v) = bengali_vowel(o) {
            out.extend_from_slice(v);
        } else if o == ANUSVARA || o == 0x19 {
            // the nasal sign and the letter nga: ng, or n before k and g
            let mut j = i + 1;
            if o == 0x19 && at(j) == Some(VIRAMA) {
                j += 1;
            } else if o == 0x19 && at(j).is_some_and(|x| !bengali_sign(x)) {
                out.extend_from_slice(b"nga");
                i += 1;
                continue;
            }
            out.push(b'n');
            let next = at(j).and_then(|x| bengali_consonant(x, odia));
            if !matches!(next, Some(b'k' | b'g')) {
                out.push(b'g');
            }
            i = j;
            continue;
        } else if o == 0x1E {
            // nya: only before ch and j ("lunch", "range")
            if !(at(i + 1) == Some(VIRAMA) && matches!(at(i + 2), Some(0x1A | 0x1C))) {
                return None;
            }
            out.push(b'n');
        } else if o != VIRAMA {
            return None;
        }
        i += 1;
    }
    // i + u is how the sound of "new", "music", "computer" is written
    let mut key: Vec<u8> = Vec::with_capacity(out.len());
    let mut i = 0;
    while i < out.len() {
        if matches!(out[i], b'i' | b'I') && matches!(out.get(i + 1), Some(b'u' | b'U')) {
            key.extend_from_slice(b"yU");
            i += 2;
        } else {
            key.push(out[i]);
            i += 1;
        }
    }
    Some(key)
}

fn southern_consonant(o: u32, malayalam: bool) -> Option<u8> {
    Some(match o {
        0x15 => b'k',
        0x17 => b'g',
        0x1A => b'c',
        0x1C => b'j',
        0x1F => b'T',
        0x21 => b'D',
        0x25 => b'Q',
        0x26 => b'X',
        0x28 => b'n',
        0x2A => b'p',
        0x2B => b'f',
        0x2C => b'b',
        0x2E => b'm',
        0x2F => b'y',
        0x30 => b'r',
        0x32 => b'l',
        0x35 => b'v',
        0x36 | 0x37 => b'S',
        0x38 => b's',
        0x39 => b'h',
        0x23 if malayalam => b'n',
        0x24 if malayalam => b'Q',
        0x31 if malayalam => b'r',
        0x33 if malayalam => b'l',
        _ => return None,
    })
}

/// The vowels of Kannada, Telugu, Malayalam and Tamil (short and long e and o are one sound
/// here).
fn southern_vowel(o: u32) -> Option<&'static [u8]> {
    Some(match o {
        0x06 | 0x3E => b"A",
        0x07 | 0x3F => b"i",
        0x08 | 0x40 => b"I",
        0x09 | 0x41 => b"u",
        0x0A | 0x42 => b"U",
        0x0E | 0x0F | 0x46 | 0x47 => b"e",
        0x10 | 0x48 => b"Ai",
        0x12 | 0x13 | 0x4A | 0x4B => b"o",
        0x14 | 0x4C | 0x57 => b"Au",
        _ => return None,
    })
}

fn southern_sign(o: u32) -> bool {
    o >= 0x3E && southern_vowel(o).is_some()
}

/// Malayalam's letters for a final consonant.
fn chillu(o: u32) -> Option<u8> {
    Some(match o {
        0x7A | 0x7B => b'n',
        0x7C => b'r',
        0x7D | 0x7E => b'l',
        0x7F => b'k',
        _ => return None,
    })
}

/// Kannada, Telugu and Malayalam. A bare last consonant is said with its vowel; a nasal sign
/// at the end is m.
fn key_southern(offs: &[u32], malayalam: bool) -> Option<Vec<u8>> {
    let n = offs.len();
    let at = |j: usize| offs.get(j).copied();
    let cons = |j: usize| at(j).and_then(|x| southern_consonant(x, malayalam));
    let voiced = |j: usize| at(j).is_none_or(|x| x != VIRAMA && !southern_sign(x));
    let mut out: Vec<u8> = Vec::with_capacity(n + 2);
    let mut i = 0;
    while i < n {
        let o = offs[i];
        let mut c = southern_consonant(o, malayalam);
        if malayalam {
            if let Some(ch) = chillu(o) {
                out.push(ch);
                if o == 0x7B && at(i + 1) == Some(VIRAMA) && at(i + 2) == Some(0x31) {
                    out.push(b'T'); // n + the alveolar t: "centre"
                    i += 3;
                    if at(i).is_some_and(|x| x != VIRAMA && !southern_sign(x)) {
                        out.push(b'a');
                    }
                    continue;
                }
                i += 1;
                continue;
            }
            let rra_next = at(i + 1) == Some(VIRAMA) && at(i + 2) == Some(0x31);
            if o == 0x31 && rra_next {
                c = Some(b'T'); // the doubled letter: the t of "meeting"
                i += 2;
            } else if o == 0x28 && rra_next {
                out.push(b'n');
                c = Some(b'T');
                i += 2;
            } else if o == 0x34 {
                // the r of "nurse", "course"
                if !(at(i + 1) == Some(VIRAMA) && matches!(at(i + 2), Some(0x36..=0x38))) {
                    return None;
                }
                c = Some(b'r');
            }
        }
        if o == 0x19 {
            // nga: before k and g, or "-ing" at the end
            if at(i + 1) != Some(VIRAMA) {
                return None;
            }
            if matches!(cons(i + 2), Some(b'k' | b'g')) {
                out.push(b'n');
            } else if at(i + 2).is_none() {
                out.extend_from_slice(b"ng");
            } else {
                return None;
            }
            i += 2;
            continue;
        }
        if o == 0x1E {
            // nya: only before ch and j
            if !(at(i + 1) == Some(VIRAMA) && matches!(at(i + 2), Some(0x1A | 0x1C))) {
                return None;
            }
            out.push(b'n');
            i += 2;
            continue;
        }
        if let Some(mut c) = c {
            if at(i + 1) == Some(NUKTA) {
                c = match c {
                    b'j' => b'z',
                    b'f' => b'f',
                    _ => return None,
                };
                i += 1;
            }
            out.push(c);
            if at(i + 1) == Some(VIRAMA) && at(i + 2) == Some(YA) && at(i + 3) == Some(0x3E) {
                out.push(b'E'); // y sign + long a: the a of "bank"
                i += 4;
                continue;
            }
            if voiced(i + 1) {
                out.push(b'a');
            }
        } else if o == 0x06 && at(i + 1) == Some(VIRAMA) && at(i + 2) == Some(YA) {
            out.push(b'E'); // Kannada: the a of "app"
            i += 3;
            if at(i) == Some(0x3E) {
                i += 1;
            }
            continue;
        } else if o == 0x05 {
            out.push(b'a');
        } else if let Some(v) = southern_vowel(o) {
            out.extend_from_slice(v);
        } else if o == ANUSVARA {
            match at(i + 1) {
                None => out.push(b'm'),
                Some(_) => out.push(if labial(cons(i + 1)?) { b'm' } else { b'n' }),
            }
        } else if o != VIRAMA {
            return None;
        }
        i += 1;
    }
    Some(out)
}

fn key_tamil(offs: &[u32]) -> Option<Vec<u8>> {
    let n = offs.len();
    let at = |j: usize| offs.get(j).copied();
    let joined = |j: usize| at(j) == Some(VIRAMA);
    let mut out: Vec<u8> = Vec::with_capacity(n + 2);
    let mut i = 0;
    while i < n {
        let o = offs[i];
        // (doubled, single) for the letters that stand for several sounds
        let stop = match o {
            0x15 => Some((b'k', b'K')),
            0x1A => Some((b'c', b'C')),
            0x1F => Some((b'T', b'1')),
            0x2A => Some((b'p', b'P')),
            _ => None,
        };
        let c = if let Some((doubled, single)) = stop {
            if joined(i + 1) && at(i + 2) == Some(o) {
                i += 2;
                Some(doubled)
            } else {
                Some(single)
            }
        } else {
            match o {
                0x1C => Some(b'j'),
                0x24 => Some(b'Q'),
                0x29 => Some(b'n'),
                0x2E => Some(b'm'),
                0x2F => Some(b'y'),
                0x30 => Some(b'r'),
                0x32 | 0x33 => Some(b'l'),
                0x35 => Some(b'v'),
                0x36 | 0x37 => Some(b'S'),
                0x38 => Some(b's'),
                0x39 => Some(b'h'),
                // the sign that makes p an f
                0x03 => {
                    if at(i + 1) != Some(0x2A) {
                        return None;
                    }
                    i += 1;
                    Some(b'f')
                }
                // the n that opens a word
                0x28 => {
                    if i != 0 {
                        return None;
                    }
                    Some(b'n')
                }
                // retroflex n: only before t and d ("round", "control")
                0x23 => {
                    if !(joined(i + 1) && at(i + 2) == Some(0x1F)) {
                        return None;
                    }
                    Some(b'n')
                }
                // nya: only before ch and j
                0x1E => {
                    if !(joined(i + 1) && matches!(at(i + 2), Some(0x1A | 0x1C))) {
                        return None;
                    }
                    Some(b'n')
                }
                // nga: before k and g, or "-ing" at the end
                0x19 => {
                    if !joined(i + 1) {
                        return None;
                    }
                    match at(i + 2) {
                        None => {
                            out.extend_from_slice(b"ng");
                            i += 2;
                            continue;
                        }
                        Some(0x15) => Some(b'n'),
                        Some(_) => return None,
                    }
                }
                _ => None,
            }
        };
        if let Some(c) = c {
            out.push(c);
            if at(i + 1).is_none_or(|x| x != VIRAMA && !southern_sign(x)) {
                out.push(b'a');
            }
        } else if o == 0x05 {
            out.push(b'a');
        } else if let Some(v) = southern_vowel(o) {
            out.extend_from_slice(v);
        } else if o != VIRAMA {
            return None;
        }
        i += 1;
    }
    Some(out)
}

fn urdu_consonant(ch: char) -> Option<u8> {
    Some(match ch {
        '\u{628}' => b'b',
        '\u{67e}' => b'p',
        '\u{679}' => b'T',
        '\u{62c}' => b'j',
        '\u{686}' => b'c',
        '\u{688}' => b'D',
        '\u{631}' => b'r',
        '\u{632}' | '\u{698}' => b'z',
        '\u{633}' => b's',
        '\u{634}' => b'S',
        '\u{641}' => b'f',
        '\u{6a9}' | '\u{643}' => b'k',
        '\u{6af}' => b'g',
        '\u{644}' => b'l',
        '\u{645}' => b'm',
        '\u{646}' => b'n',
        _ => return None,
    })
}

/// Urdu: the consonants and the written vowels. `A`: alif. `Y`: ye, the vowels of "team",
/// "test" and "bank". `W`: waw, those of "school" and "phone". `@`: an opening alif, some
/// short vowel. `i`, `u`: the second half of the vowels of "time" and "town".
fn key_urdu(word: &str) -> Option<Vec<u8>> {
    // a word written with its vowel marks is Arabic, not a borrowed word
    let vowel_mark = |c: &char| matches!(c, '\u{64b}'..='\u{650}' | '\u{652}' | '\u{670}');
    if word.chars().filter(vowel_mark).count() >= 2 {
        return None;
    }
    let mark = |c: char| matches!(c, '\u{64b}'..='\u{652}' | '\u{670}' | '\u{640}');
    let w: Vec<char> = word.chars().filter(|c| !mark(*c) && !joiner(*c)).collect();
    let n = w.len();
    let ye = |c: char| c == '\u{6cc}' || c == '\u{64a}';
    let mut out: Vec<u8> = Vec::with_capacity(n + 1);
    let mut i = 0;
    while i < n {
        let ch = w[i];
        let next = w.get(i + 1).copied();
        let after_vowel = i > 0 && out.last().is_some_and(|c| vowel_sound(*c));
        if let Some(c) = urdu_consonant(ch) {
            out.push(c);
        } else if ch == '\u{62a}' {
            // t with the breath sign: the th of "theatre"
            if next != Some('\u{6be}') {
                return None;
            }
            out.push(b'Q');
            i += 1;
        } else if ch == '\u{622}' {
            out.push(b'A');
        } else if ch == '\u{627}' {
            if i > 0 {
                out.push(b'A');
            } else if next.is_some_and(ye) {
                out.push(b'Y'); // "agency", "app"
                i += 1;
            } else if next == Some('\u{648}') {
                out.push(b'W'); // "open", "over"
                i += 1;
            } else {
                out.push(b'@');
            }
        } else if ye(ch) || ch == '\u{6d2}' {
            if out.last() == Some(&b'i') {
                // after the hamza of "driver": one vowel
            } else if ch != '\u{6d2}'
                && (i == 0 || (after_vowel && next.is_some_and(|c| urdu_consonant(c).is_none())))
            {
                out.push(b'y');
            } else if next == Some('\u{648}')
                && w.get(i + 2).is_some_and(|c| urdu_consonant(*c).is_some())
            {
                out.extend_from_slice(b"yW"); // "computer", "music"
                i += 1;
            } else {
                out.push(b'Y');
            }
        } else if ch == '\u{648}' {
            if i == 0 || (after_vowel && out.last() != Some(&b'A')) {
                out.push(b'v');
            } else if out.last() == Some(&b'A') {
                out.push(b'u'); // "power", "town"
            } else {
                out.push(b'W');
            }
        } else if ch == '\u{624}' {
            out.push(b'u');
        } else if ch == '\u{626}' || ch == '\u{621}' {
            // hamza: "time", "science", "file"
            if !after_vowel {
                return None;
            }
            out.push(b'i');
        } else if ch == '\u{6c1}' || ch == '\u{647}' {
            if i + 1 < n {
                out.push(b'h');
            } else if out.last().is_some_and(|c| !vowel_sound(*c)) {
                out.push(b'A'); // "camera"
            } else {
                return None;
            }
        } else {
            return None;
        }
        i += 1;
    }
    Some(out)
}

/// Cost of reading Urdu's written vowels `a` as the English vowel string `b`. `first`, `last`:
/// the vowels before the first consonant and after the last, which are always written.
/// `before_s`: an opening alif before s and a consonant ("iskool") is not a sound of the word.
fn urdu_vowels(a: &[u8], b: &[u8], first: bool, last: bool, before_s: bool) -> Cost {
    // a written vowel the English word does not have
    let written = |i: usize| match a[i] {
        b'@' if before_s => 0,
        b'@' => 6,
        _ => FULL,
    };
    // an English vowel that is not written
    let unwritten = |j: usize| {
        if last || (first && j == 0) {
            return FULL;
        }
        match b[j] {
            b'x' | b'q' => 1,
            b'a' | b'i' => 2,
            b'u' => 3,
            b'e' => 6,
            b'E' | b'O' => 12,
            _ => FULL,
        }
    };
    let pair = |x: u8, y: u8| match (x, y) {
        (b'A', b'A' | b'O') | (b'Y', b'I' | b'e' | b'E') | (b'W', b'U' | b'o') => 0,
        (b'@', b'a' | b'i' | b'x' | b'q' | b'e') | (b'i', b'i' | b'q') | (b'u', b'u') => 0,
        (b'Y', b'i' | b'q') | (b'W', b'O' | b'u') | (b'@', b'E' | b'u') => 2,
        (b'@', b'O') | (b'i', b'I') | (b'u', b'U') => 4,
        (b'A', b'E' | b'a') => 5,
        (b'A', b'x') | (b'u', b'x') => 6,
        _ => FULL,
    };
    let (la, lb) = (a.len(), b.len());
    let mut d = vec![0 as Cost; (la + 1) * (lb + 1)];
    let at = |i: usize, j: usize| i * (lb + 1) + j;
    for i in 1..=la {
        d[at(i, 0)] = d[at(i - 1, 0)] + written(i - 1);
    }
    for j in 1..=lb {
        d[at(0, j)] = d[at(0, j - 1)] + unwritten(j - 1);
    }
    for i in 1..=la {
        for j in 1..=lb {
            let skip_a = d[at(i - 1, j)] + written(i - 1);
            let skip_b = d[at(i, j - 1)] + unwritten(j - 1);
            let both = d[at(i - 1, j - 1)] + pair(a[i - 1], b[j - 1]);
            d[at(i, j)] = skip_a.min(skip_b).min(both);
        }
    }
    d[at(la, lb)]
}

fn vowel_pair(a: u8, b: u8, language: Language, first: bool, rules: &Rules) -> Cost {
    let find = |table: &[(u8, u8, Cost)]| {
        table
            .iter()
            .find(|(x, y, _)| *x == a && *y == b)
            .map(|t| t.2)
    };
    if first && let Some(c) = find(rules.first) {
        return c;
    }
    find(rules.sub).unwrap_or_else(|| sub(a, b, language, first))
}

fn vowels(a: &[u8], b: &[u8], edge: bool, language: Language, first: bool, rules: &Rules) -> Cost {
    if a == b && !rules.same {
        return 0;
    }
    let dropped = |i: usize| match rules.drop_a {
        Some(c) if a[i] == b'a' && (!edge || i > 0) => c,
        _ => drop_indic(a, i, edge),
    };
    let (la, lb) = (a.len(), b.len());
    let mut d = vec![0 as Cost; (la + 1) * (lb + 1)];
    let at = |i: usize, j: usize| i * (lb + 1) + j;
    for i in 1..=la {
        d[at(i, 0)] = d[at(i - 1, 0)] + dropped(i - 1);
    }
    for j in 1..=lb {
        d[at(0, j)] = d[at(0, j - 1)] + drop_english(b, j - 1, edge);
    }
    for i in 1..=la {
        for j in 1..=lb {
            let skip_a = d[at(i - 1, j)] + dropped(i - 1);
            let skip_b = d[at(i, j - 1)] + drop_english(b, j - 1, edge);
            let both = d[at(i - 1, j - 1)]
                + vowel_pair(
                    a[i - 1],
                    b[j - 1],
                    language,
                    first && i == 1 && j == 1,
                    rules,
                );
            d[at(i, j)] = skip_a.min(skip_b).min(both);
        }
    }
    d[at(la, lb)]
}

fn consonants(indic: u8, english: u8, plural: bool, first: bool, rules: &Rules) -> Option<Cost> {
    consonant_cost(indic, english, plural, first).or_else(|| {
        let (_, alts) = rules.alts.iter().find(|(c, _)| *c == indic)?;
        alts.iter().find(|(e, _)| *e == english).map(|t| t.1)
    })
}

/// Cost of reading the Indian key as the English key, or `None` when their consonants differ.
fn cost(
    indic: &str,
    english: &str,
    language: Language,
    derived: bool,
    rules: &Rules,
) -> Option<Cost> {
    let (ic, iv) = split(indic);
    let (ec, ev) = super::split(english);
    if ic.len() != ec.len() {
        return None;
    }
    let last = iv.len() - 1;
    let mut total = 0;
    for (i, (&a, &b)) in ic.iter().zip(&ec).enumerate() {
        let plural = derived && i + 1 == ic.len() && iv[last].is_empty() && ev[last].is_empty();
        total += consonants(a, b, plural, i == 0, rules)?;
    }
    if language == Language::Urdu {
        for (i, (a, b)) in iv.iter().zip(&ev).enumerate() {
            let before_s = i == 0 && ic.len() > 1 && ic[0] == b's' && iv[1].is_empty();
            total += urdu_vowels(a, b, i == 0, i == last, before_s);
        }
        return Some(total);
    }
    // Tamil: n + k at the end is not "-ing", which is written with the letter nga alone
    if language == Language::Tamil
        && ic.ends_with(b"nK")
        && ec.last() == Some(&b'g')
        && ev[last].is_empty()
    {
        return None;
    }
    for (i, (a, b)) in iv.iter().zip(&ev).enumerate() {
        if rules.final_a && i == last && *a == b"a" && *b == b"A" {
            total += TENTH;
            continue;
        }
        total += vowels(a, b, i == 0 || i == last, language, i == 0, rules);
    }
    Some(total)
}

fn limit(n: usize, key: &str, glided: bool, rules: &Rules) -> Option<Cost> {
    let lim = match n {
        0 | 1 => return None,
        2 if glided => return Some(TENTH),
        2 => return None,
        _ => rules.limits[n.min(5) - 3],
    };
    // "rang", "sing": two consonants and a nasal ending
    if n == 3 && key.ends_with("ng") {
        return Some(TENTH);
    }
    Some(if key.bytes().any(|c| rules.tight.contains(&c)) {
        lim.min(TENTH)
    } else {
        lim
    })
}

fn max_rank(n: usize, rules: &Rules) -> u32 {
    match rules.ranks {
        Some(ranks) if n >= 3 => ranks[n.min(5) - 3],
        _ => super::max_rank(n),
    }
}

/// Tamil puts a vowel inside a cluster ("PiLAn": plan, "KAnKiras": congress): the key without
/// it.
fn without_cluster_vowels(key: &str) -> String {
    let k = key.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(k.len());
    let mut i = 0;
    while i < k.len() {
        if i + 3 < k.len()
            && b"kgTDpbfK1P".contains(&k[i])
            && matches!(k[i + 1], b'i' | b'u')
            && matches!(k[i + 2], b'r' | b'l')
            && b"aAiIuUeEoO".contains(&k[i + 3])
        {
            out.push(k[i]);
            out.push(k[i + 2]);
            i += 3;
        } else {
            out.push(k[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// The readings of a key that are tried, in order, and whether a y or v was read as part of a
/// vowel.
fn readings(key: &str, language: Language, rules: &Rules) -> Vec<(String, bool)> {
    let mut out = vec![(key.to_string(), false)];
    let glided = glide(key);
    if glided != key {
        out.push((glided, true));
    }
    if language == Language::Tamil {
        // "Tavun" (town), "meyil" (mail)
        let t = key.replace("avu", "Au").replace("eyi", "e");
        if t != key {
            out.push((t, true));
        }
        for i in 0..out.len() {
            let t = without_cluster_vowels(&out[i].0);
            if t != out[i].0 {
                out.push((t, out[i].1));
            }
        }
    }
    if rules.final_u {
        // "bassu", "polIsu"
        for i in 0..out.len() {
            let k = out[i].0.as_bytes();
            if k.len() > 2 && k[k.len() - 1] == b'u' && AFTER_STOP.contains(&k[k.len() - 2]) {
                let t = out[i].0[..k.len() - 1].to_string();
                out.push((t, out[i].1));
            }
        }
    }
    if matches!(language, Language::Kannada | Language::Telugu)
        && let Some(rest) = key.strip_prefix("yA")
    {
        out.push((format!("E{rest}"), false)); // "yAp" (app), "yAkSan" (action)
    }
    out
}

/// Every string of English consonants the key's consonants may stand for.
fn forms(sk: &[u8], rules: &Rules) -> Vec<Vec<u8>> {
    let mut forms: Vec<Vec<u8>> = vec![Vec::new()];
    for &ch in sk {
        let mut opts: Vec<u8> = Vec::new();
        if !CLASSES.contains(&ch) {
            opts.push(ch);
        }
        if let Some((_, alts)) = rules.alts.iter().find(|(c, _)| *c == ch) {
            opts.extend(alts.iter().map(|t| t.0));
        }
        forms = forms
            .iter()
            .flat_map(|f| {
                opts.iter().map(move |o| {
                    let mut v = f.clone();
                    v.push(*o);
                    v
                })
            })
            .collect();
        if forms.len() > 512 {
            return Vec::new();
        }
    }
    forms
}

/// `names` off: as if there were no table of names.
fn candidates(
    english: &English,
    key: &str,
    glided: bool,
    language: Language,
    rules: &Rules,
    names: bool,
) -> Vec<Candidate> {
    let sk = skeleton(key);
    let n = sk.len();
    let Some(lim) = limit(n, key, glided, rules) else {
        return Vec::new();
    };
    let rarest = max_rank(n, rules);
    let mut best: HashMap<u32, Candidate> = HashMap::new();
    let mut look = |rows: Option<&Vec<(&'static str, u32)>>| {
        for &(ek, wi) in rows.into_iter().flatten() {
            let w = &english.words[wi as usize];
            if w.name && !names {
                continue;
            }
            let Some(c) = cost(key, ek, language, w.derived, rules) else {
                continue;
            };
            if c > lim + SLACK || w.rank > rarest {
                continue;
            }
            let score = f64::from(c) * 0.05
                + 0.06 * f64::from(w.rank + 10).log10()
                + if w.derived { DERIVED } else { 0.0 };
            let cand = Candidate {
                score,
                cost: c,
                word: wi,
                key: ek,
            };
            match best.get(&wi) {
                Some(old) if !better(&cand, old, &english.words) => {}
                _ => {
                    best.insert(wi, cand);
                }
            }
        }
    };
    for form in forms(&sk, rules) {
        look(english.index.get(&replaced(&form, b'z', b'j')));
        if form.contains(&b'z') {
            look(english.index.get(&replaced(&form, b'z', b's')));
        }
    }
    let mut out: Vec<Candidate> = best.into_values().collect();
    out.sort_by(|a, b| order(a, b, &english.words));
    out
}

/// The English word or name this key spells, or `None`: no word, or two that cannot be told
/// apart. With `caps` off, also a word that is too rare to be written; with `names` off, as if
/// there were no table of names.
fn best(
    english: &English,
    key: &str,
    language: Language,
    rules: &Rules,
    caps: bool,
    names: bool,
) -> Option<Hit> {
    let n = skeleton(key).len();
    if n < 3 {
        return None;
    }
    // Urdu: three consonants and no written vowel could be any word at all
    if language == Language::Urdu && n < 4 && !key.bytes().any(vowel_sound) {
        return None;
    }
    for (k, glided) in readings(key, language, rules) {
        let found = candidates(english, &k, glided, language, rules, names);
        let Some(top) = found.first() else {
            continue;
        };
        if top.cost > limit(skeleton(&k).len(), &k, glided, rules)? {
            return None;
        }
        for other in &found[1..] {
            if other.score - top.score >= MARGIN {
                break;
            }
            // a nearer sound against a commoner word: not ours to choose
            if other.cost != top.cost {
                return None;
            }
        }
        let w = &english.words[top.word as usize];
        // too rare a word for a key this short
        let at = skeleton(&k).len().clamp(3, 5) - 3;
        if caps && (w.rank > rules.accept[at] || (top.cost > 0 && w.rank > rules.loose[at])) {
            return None;
        }
        return Some(Hit {
            word: w.word,
            rank: w.rank,
            cost: top.cost,
            name: w.name,
        });
    }
    None
}

fn sound(w: &str, language: Language, rules: &Rules) -> Option<Hit> {
    best(
        English::get(),
        &key(w, language, rules)?,
        language,
        rules,
        true,
        true,
    )
}

/// Whether the word reads as an English word (no name) that is too rare to be written.
fn rare(w: &str, language: Language, rules: &Rules) -> bool {
    key(w, language, rules).is_some_and(|k| {
        let english = English::get();
        best(english, &k, language, rules, true, false).is_none()
            && best(english, &k, language, rules, false, false).is_some()
    })
}

enum Stem {
    /// A native word: the word it is the stem of stays.
    Keep,
    /// An English word and its rank (0 for a word of the list).
    Write(&'static str, u32),
    /// A name and its rank: the word it is the stem of stays.
    Name(u32),
    Unknown,
}

fn stem(s: &str, exact: bool, language: Language, rules: &Rules, lists: &Lists) -> Stem {
    // the spellings the stem may have in the lists: as it is, without the vowel killer that
    // stands in for the ending's vowel sign, and in Malayalam with its last consonant in the
    // final form
    let bare = rules
        .base
        .and_then(|b| char::from_u32(b + VIRAMA))
        .and_then(|v| s.strip_suffix(v))
        .filter(|cut| !cut.is_empty());
    let final_form = bare
        .filter(|_| language == Language::Malayalam)
        .and_then(|cut| {
            let last = cut.chars().next_back()?;
            let form = super::malayalam_final(last)?;
            Some(format!("{}{form}", &cut[..cut.len() - last.len_utf8()]))
        });
    let forms = [Some(s), bare, final_form.as_deref()];
    if forms.iter().flatten().any(|f| lists.native.contains(*f)) {
        return Stem::Keep;
    }
    // a word of the list, unless it is listed with its ending
    let listed = forms
        .iter()
        .flatten()
        .find_map(|f| lists.fixed.get(*f).filter(|e| e.is_ascii()));
    if let Some(e) = listed {
        return Stem::Write(e, 0);
    }
    // Tamil: -ng before an ending is the plural of a noun in -m
    if language == Language::Tamil && s.ends_with("ங்") {
        return Stem::Unknown;
    }
    match sound(s, language, rules) {
        Some(hit) if exact && hit.cost > 0 => Stem::Unknown,
        Some(hit) if hit.name => Stem::Name(hit.rank),
        Some(hit) => Stem::Write(hit.word, hit.rank),
        None => Stem::Unknown,
    }
}

/// Whether the word ends in a vowel sign or a vowel letter.
fn ends_in_vowel(s: &str, base: u32) -> bool {
    s.chars().next_back().is_some_and(|c| {
        let o = (c as u32).wrapping_sub(base);
        (0x3E..=0x4C).contains(&o) || (0x05..=0x14).contains(&o)
    })
}

/// The stems of `w` before this ending, in the order they are tried, and whether each must
/// fit exactly. Empty when `w` does not end so.
fn stems(w: &str, end: &str, rules: &Rules) -> Vec<(String, bool)> {
    let (Some(stem), Some(base)) = (w.strip_suffix(end).filter(|s| !s.is_empty()), rules.base)
    else {
        return Vec::new();
    };
    if rules.after_vowel.contains(&end) && !ends_in_vowel(stem, base) {
        return Vec::new();
    }
    let sign = |c: char| (base + 0x3E..=base + 0x4C).contains(&(c as u32));
    let (Some(virama), Some(last)) = (char::from_u32(base + VIRAMA), stem.chars().next_back())
    else {
        return Vec::new();
    };
    if end.chars().next().is_some_and(sign) {
        // the ending's vowel sign sat on the stem's last consonant
        if sign(last) || last == virama {
            return Vec::new();
        }
        return vec![(format!("{stem}{virama}"), false)];
    }
    let mut out = vec![(stem.to_string(), false)];
    if rules.link == Some(last) {
        let cut = &stem[..stem.len() - last.len_utf8()];
        if !cut.is_empty() {
            out.push((format!("{cut}{virama}"), true));
        }
    }
    out
}

/// Whether the writer marked the end of the stem before the genitive (see [`Rules::marked`]).
/// `raw` is the word as written, with its joiners.
pub(super) fn marked(raw: &str, rules: &Rules) -> bool {
    let (true, Some(r), Some(virama)) = (
        rules.marked,
        rules.genitive,
        rules.base.and_then(|b| char::from_u32(b + VIRAMA)),
    ) else {
        return false;
    };
    raw.strip_suffix(r)
        .and_then(|s| s.strip_suffix('\u{200c}'))
        .is_some_and(|s| s.ends_with(virama))
}

/// What to write for one word (already in its look-up spelling), or `None` to leave it.
/// `split`: the end of the stem is marked before the genitive ([`marked`]).
pub(super) fn word(
    w: &str,
    language: Language,
    rules: &Rules,
    lists: &Lists,
    split: bool,
) -> Option<String> {
    if lists.native.contains(w) {
        return None;
    }
    if let Some(e) = lists.fixed.get(w) {
        return Some((*e).to_string());
    }
    let shown = |end: &str| {
        rules
            .endings
            .iter()
            .find(|(written, _)| *written == end)
            .map_or_else(|| end.to_string(), |t| t.1.to_string())
    };
    if split {
        let end = rules.genitive?;
        for (s, exact) in stems(w, end, rules) {
            match stem(&s, exact, language, rules, lists) {
                Stem::Keep | Stem::Name(_) => return None,
                Stem::Write(e, _) => return Some(format!("{e}{}", shown(end))),
                Stem::Unknown => {}
            }
        }
        return None;
    }
    let mut hit = if rules.not_whole.iter().any(|s| w.ends_with(s)) {
        None
    } else {
        sound(w, language, rules)
    };
    if hit.is_some() && rules.genitive.is_some_and(|r| w.ends_with(r)) {
        let short = key(w, language, rules).is_some_and(|k| skeleton(&k).len() <= 3);
        if short {
            hit = None;
        }
    }
    if hit.is_some_and(|h| h.cost > 0) && rules.exact_whole.iter().any(|s| w.ends_with(s)) {
        hit = None;
    }
    for end in rules.stem_first {
        for (s, exact) in stems(w, end, rules) {
            if rules.genitive == Some(*end) && !rules.base.is_some_and(|b| ends_in_vowel(&s, b)) {
                continue;
            }
            match stem(&s, exact, language, rules, lists) {
                Stem::Keep => return None,
                Stem::Write(e, rank) if hit.is_none_or(|h| rank < h.rank) => {
                    return Some(format!("{e}{}", shown(end)));
                }
                Stem::Name(rank) if hit.is_none_or(|h| rank < h.rank) => return None,
                _ => {}
            }
        }
    }
    if let Some(hit) = hit.filter(|h| !h.name) {
        return Some(hit.word.to_string());
    }
    // no word, or a name: the stem before an ending is written when it is the commoner word
    // ("car-lō", in the car, is not "Carlo")
    for (end, shown) in rules.endings {
        let tried = stems(w, end, rules);
        if tried.is_empty() {
            continue;
        }
        // "converter": a word in -er, not "convert" and the genitive
        if rules.genitive == Some(*end) && rare(w, language, rules) {
            return None;
        }
        for (s, exact) in tried {
            match stem(&s, exact, language, rules, lists) {
                Stem::Keep | Stem::Name(_) => return None,
                Stem::Write(e, rank) => {
                    return hit
                        .is_none_or(|name| rank < name.rank)
                        .then(|| format!("{e}{shown}"));
                }
                Stem::Unknown => {}
            }
        }
        return None; // only the longest ending is taken off
    }
    None
}
