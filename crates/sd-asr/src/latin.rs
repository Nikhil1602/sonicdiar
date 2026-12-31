//! English words written in Indian letters, written back in English ("बेसिकली" → "basically").
//!
//! IndicConformer writes everything it hears in the script of the sentence's language, so the
//! English words of a Hindi or a Tamil sentence come out in Devanagari or Tamil letters. This
//! module recognises them by sound, in the eleven Indian languages ([`SUPPORTED`]):
//!
//! * a word in Indian letters becomes a **sound key** ([`indic_key`]): its consonants and
//!   vowels in a small alphabet. Letters that English words are never written with (aspirates,
//!   the dental t, retroflex n and l, nasal vowels, a nasal ending) end the attempt at once,
//!   which is what keeps most native words out;
//! * every English word has the same kind of key, precomputed from its dictionary
//!   pronunciation the way the word is said and spelled in India (`data/latin/english.tsv`,
//!   built by `tools/testdata/build_english_words.py`);
//! * the keys must agree consonant for consonant; vowels are compared with a small cost table
//!   ([`vowel_cost`]), and the longer the word, the more vowel difference is accepted
//!   ([`limit`]). Words of one or two consonants are never matched by sound: "की" is not "key";
//! * when two English words fit almost equally, one closer in sound and the other more common,
//!   the word is left alone ([`MARGIN`]);
//! * names ("Texas", "Gordon": `data/latin/names.tsv`) are found the same way and take part as
//!   rivals, and a word that reads as a name is left as it is: "टेक्सास" is not "taxes";
//! * each language has a reviewed list (`data/latin/<code>.tsv`) of native words and names
//!   that sound like an English word ("बनाना", "परिवार") and are never changed, and of
//!   spellings that are always written as one English word (short words such as "टाइम", and
//!   words the sound alone gets wrong, such as "लेटर": letter, not later);
//! * languages that write case endings onto the noun keep the ending in its own letters
//!   ("મીટિંગમાં" → "meetingમાં").
//!
//! Hindi, Gujarati and Marathi are handled here. The other eight scripts, each with its own
//! way of writing English sounds and stricter limits on short and rare words, are in
//! [`more`].
//!
//! How well this works, and what it leaves alone, is measured in docs/english-words.md.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use unicode_normalization::UnicodeNormalization;

use crate::lang::Language;

const ENGLISH: &str = include_str!("../data/latin/english.tsv");
const NAMES: &str = include_str!("../data/latin/names.tsv");
const HINDI: &str = include_str!("../data/latin/hi.tsv");
const GUJARATI: &str = include_str!("../data/latin/gu.tsv");
const MARATHI: &str = include_str!("../data/latin/mr.tsv");
const PUNJABI: &str = include_str!("../data/latin/pa.tsv");
const BENGALI: &str = include_str!("../data/latin/bn.tsv");
const ODIA: &str = include_str!("../data/latin/or.tsv");
const KANNADA: &str = include_str!("../data/latin/kn.tsv");
const TELUGU: &str = include_str!("../data/latin/te.tsv");
const MALAYALAM: &str = include_str!("../data/latin/ml.tsv");
const TAMIL: &str = include_str!("../data/latin/ta.tsv");
const URDU: &str = include_str!("../data/latin/ur.tsv");

mod more;

/// Languages with a reviewed word list. Other languages are returned unchanged.
pub const SUPPORTED: [Language; 11] = [
    Language::Hindi,
    Language::Gujarati,
    Language::Marathi,
    Language::Punjabi,
    Language::Bengali,
    Language::Odia,
    Language::Kannada,
    Language::Telugu,
    Language::Malayalam,
    Language::Tamil,
    Language::Urdu,
];

/// Costs are counted in twentieths, so that sums compare exactly.
type Cost = u32;
const TENTH: Cost = 2;
const FULL: Cost = 20;

/// Two English words this close in score, one fitting the sound better and the other more
/// common: the word is left as it is.
const MARGIN: f64 = 0.08;
/// How far past the limit a rival is still looked at.
const SLACK: Cost = 3;
/// "based", "masses": added to the score of a word with an inflecting ending, so the plain
/// word ("best") is preferred.
const DERIVED: f64 = 0.15;

const VIRAMA: u32 = 0x4D;
const NUKTA: u32 = 0x3C;
const ANUSVARA: u32 = 0x02;
const CANDRABINDU: u32 = 0x01;

fn base(language: Language) -> Option<u32> {
    match language {
        Language::Hindi | Language::Marathi => Some(0x0900),
        Language::Gujarati => Some(0x0A80),
        _ => None,
    }
}

fn joiner(ch: char) -> bool {
    ch == '\u{200c}' || ch == '\u{200d}'
}

/// A letter or sign of the language's script.
fn letter(ch: char, language: Language) -> bool {
    base(language).is_some_and(|b| (b..b + 0x80).contains(&(ch as u32)))
        || more::rules(language).is_some_and(|r| more::letter(ch, r))
        || joiner(ch)
}

fn consonant(o: u32) -> Option<u8> {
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
        0x36 => b'S',
        0x38 => b's',
        0x39 => b'h',
        _ => return None,
    })
}

/// The vowel of an independent vowel letter or of a vowel sign.
fn vowel(o: u32) -> Option<u8> {
    Some(match o {
        0x06 | 0x3E => b'A',
        0x07 | 0x3F => b'i',
        0x08 | 0x40 => b'I',
        0x09 | 0x41 => b'u',
        0x0A | 0x42 => b'U',
        0x0D | 0x10 | 0x45 | 0x48 => b'E',
        0x0F | 0x47 => b'e',
        0x11 | 0x14 | 0x49 | 0x4C => b'O',
        0x13 | 0x4B => b'o',
        _ => return None,
    })
}

fn sign(o: u32) -> bool {
    (0x3E..=0x4C).contains(&o) && vowel(o).is_some()
}

fn is_vowel(c: u8) -> bool {
    b"aAiIuUeEoOxq".contains(&c)
}

/// The sound key of a word in Devanagari or Gujarati letters, or `None` when it has a letter
/// English words are not written with.
///
/// Consonants: `k g c j T D Q` (th of "three") `X` (th of "mother") `n p f b m y r l v S`
/// (sh) `s h z`. Vowels: `a` (the unwritten vowel) `A i I u U e E` (a of "bank") `o O` (o of
/// "doctor"). English keys add `x` (a weak vowel), `q` (a weak i) and `Z` (the s of "vision").
pub fn indic_key(word: &str, language: Language) -> Option<String> {
    if let Some(rules) = more::rules(language) {
        return more::key(word, language, rules);
    }
    let base = base(language)?;
    let deva = base == 0x0900;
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
    let labial = |c: Option<u8>| matches!(c, Some(b'p' | b'b' | b'f' | b'm'));
    let n = offs.len();
    let mut out: Vec<u8> = Vec::with_capacity(n + 2);
    let mut i = 0;
    while i < n {
        let o = offs[i];
        let mut c = consonant(o);
        if (!deva && o == 0x1D) || (deva && o == 0x5B) {
            c = Some(b'z');
        }
        if deva && o == 0x5E {
            c = Some(b'f');
        }
        if let Some(mut c) = c {
            if i + 1 < n && offs[i + 1] == NUKTA {
                match c {
                    b'j' => c = b'z',
                    b'f' => {}
                    _ => return None,
                }
                i += 1;
            }
            out.push(c);
            if i + 1 < n && offs[i + 1] != VIRAMA && !sign(offs[i + 1]) {
                out.push(b'a');
            }
        } else if o == 0x05 {
            // a + candra sign is how some write the vowels of "apple" and "office"
            if !(i + 1 < n && (offs[i + 1] == 0x45 || offs[i + 1] == 0x49)) {
                out.push(b'a');
            }
        } else if deva && o == 0x72 {
            out.push(b'E');
        } else if let Some(v) = vowel(o) {
            out.push(v);
        } else if o == ANUSVARA || (o == CANDRABINDU && language == Language::Marathi) {
            if i + 1 >= n {
                return None; // a nasal ending is native inflection
            }
            if o == CANDRABINDU {
                // Marathi writes the vowel of "bank" this way
                match out.last_mut() {
                    Some(last) if *last == b'a' => *last = b'E',
                    _ => return None,
                }
            }
            out.push(if labial(consonant(offs[i + 1])) {
                b'm'
            } else {
                b'n'
            });
        } else if o != VIRAMA {
            return None;
        }
        i += 1;
    }
    let key = String::from_utf8(out).ok()?;
    Some(key.replace("vh", "v"))
}

/// The same key with y and v read as the second half of a vowel, as in `fAyar` (fire),
/// `pAvar` (power), `riyal` (real).
fn glide(key: &str) -> String {
    let k = key.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(k.len());
    for (i, &ch) in k.iter().enumerate() {
        let prev = out.last().copied();
        let next = k.get(i + 1).copied();
        let before_a = next.is_none() || next == Some(b'a');
        match (ch, prev) {
            (b'y', Some(b'A' | b'O')) if before_a => out.push(b'i'),
            (b'y', Some(b'e')) if next == Some(b'a') => {}
            (b'y', Some(b'i' | b'I')) if next.is_some_and(is_vowel) => {}
            (b'v', Some(b'A')) if k[i + 1..].starts_with(b"ar") => out.push(b'u'),
            _ => out.push(ch),
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// The consonants of a key and the vowel strings around them (one more than the consonants).
fn split(key: &str) -> (Vec<u8>, Vec<&[u8]>) {
    let k = key.as_bytes();
    let mut cons = Vec::new();
    let mut segs = Vec::new();
    let mut start = 0;
    for (i, &ch) in k.iter().enumerate() {
        if !is_vowel(ch) {
            cons.push(ch);
            segs.push(&k[start..i]);
            start = i + 1;
        }
    }
    segs.push(&k[start..]);
    (cons, segs)
}

fn skeleton(key: &str) -> Vec<u8> {
    key.bytes().filter(|c| !is_vowel(*c)).collect()
}

/// Cost of writing the English vowel `b` with the Indian vowel `a` (`first`: the opening vowel
/// of the word).
fn sub(a: u8, b: u8, language: Language, first: bool) -> Cost {
    if a == b {
        return 0;
    }
    // Gujarati writes "bank" and "bench", "doctor" and "motor", with the same vowel signs
    if language == Language::Gujarati && matches!((a, b), (b'e', b'E') | (b'o', b'O')) {
        return 0;
    }
    // "actor", "admission": an opening a is written with the plain e letter
    if first && a == b'e' && b == b'E' {
        return TENTH;
    }
    // Marathi keeps its sign for the a of "bank" for that sound only
    if language == Language::Marathi && a == b'E' && b == b'e' {
        return 6;
    }
    match (a, b) {
        (b'a', b'x') | (b'i', b'q') => 0,
        (b'E', b'e') | (b'I', b'q') => 2,
        (b'e', b'E') | (b'i', b'I') | (b'I', b'i') | (b'u', b'U') | (b'U', b'u') => 4,
        (b'a', b'q') | (b'A', b'E') | (b'e', b'x' | b'q') | (b'i', b'x') => 5,
        (b'o', b'O') | (b'O', b'o' | b'A') => 5,
        (b'A', b'O') => 6,
        (b'I', b'x') => 8,
        (b'a', b'A' | b'E') | (b'A', b'x' | b'a') | (b'E', b'x' | b'A') => 10,
        (b'o', b'x') | (b'O', b'x' | b'a') | (b'u', b'x') => 10,
        _ => FULL,
    }
}

/// Cost of an Indian vowel that the English word does not have: the unwritten vowel is often
/// silent (not when it is all there is at the start or end of the word).
fn drop_indic(a: &[u8], i: usize, edge: bool) -> Cost {
    if a[i] == b'a' && (!edge || i > 0) {
        TENTH
    } else {
        FULL
    }
}

/// Cost of an English vowel that was not written: weak vowels often are not, least of all
/// after another vowel.
fn drop_english(b: &[u8], j: usize, edge: bool) -> Cost {
    if edge && j == 0 && b.len() == 1 {
        return FULL;
    }
    match b[j] {
        b'x' if j > 0 => TENTH,
        b'x' => 6,
        b'q' => 10,
        _ => FULL,
    }
}

/// Cost of reading the Indian vowel string `a` as the English vowel string `b` (`edge`: at
/// the start or end of the word; `first`: at the start).
fn vowel_cost(a: &[u8], b: &[u8], edge: bool, language: Language, first: bool) -> Cost {
    if a == b {
        return 0;
    }
    let (la, lb) = (a.len(), b.len());
    let mut d = vec![0 as Cost; (la + 1) * (lb + 1)];
    let at = |i: usize, j: usize| i * (lb + 1) + j;
    for i in 1..=la {
        d[at(i, 0)] = d[at(i - 1, 0)] + drop_indic(a, i - 1, edge);
    }
    for j in 1..=lb {
        d[at(0, j)] = d[at(0, j - 1)] + drop_english(b, j - 1, edge);
    }
    for i in 1..=la {
        for j in 1..=lb {
            let skip_a = d[at(i - 1, j)] + drop_indic(a, i - 1, edge);
            let skip_b = d[at(i, j - 1)] + drop_english(b, j - 1, edge);
            let both =
                d[at(i - 1, j - 1)] + sub(a[i - 1], b[j - 1], language, first && i == 1 && j == 1);
            d[at(i, j)] = skip_a.min(skip_b).min(both);
        }
    }
    d[at(la, lb)]
}

/// Cost of writing the English consonant with the Indian one, or `None` when they differ.
/// `plural`: the s that ends an English plural; `first`: the word's first consonant.
fn consonant_cost(indic: u8, english: u8, plural: bool, first: bool) -> Option<Cost> {
    if indic == english {
        return Some(0);
    }
    match (english, indic) {
        // z is written with the letter for j or s; the s of a plural always
        (b'z', b's') if plural => Some(0),
        (b'z', b'j' | b's') => Some(TENTH),
        // the sound in "vision": written with the j or the z letter
        (b'Z', b'j' | b'z') => Some(0),
        // "basic" said and written with a z
        (b's', b'z') if !first => Some(TENTH),
        _ => None,
    }
}

/// Cost of reading the Indian key as the English key, or `None` when their consonants differ.
/// `derived`: the English word has an inflecting ending.
fn cost(indic: &str, english: &str, language: Language, derived: bool) -> Option<Cost> {
    let (ic, iv) = split(indic);
    let (ec, ev) = split(english);
    if ic.len() != ec.len() {
        return None;
    }
    let last = iv.len() - 1;
    let mut total = 0;
    for (i, (&a, &b)) in ic.iter().zip(&ec).enumerate() {
        let plural = derived && i + 1 == ic.len() && iv[last].is_empty() && ev[last].is_empty();
        total += consonant_cost(a, b, plural, i == 0)?;
    }
    for (i, (a, b)) in iv.iter().zip(&ev).enumerate() {
        total += vowel_cost(a, b, i == 0 || i == last, language, i == 0);
    }
    Some(total)
}

/// Largest cost accepted for a word of `n` consonants, or `None`: short words are not matched
/// by sound. (Two consonants are enough once a y or v has been read as part of a vowel:
/// `fAyar`, `pAvar`.)
fn limit(n: usize, key: &str, glided: bool) -> Option<Cost> {
    let lim = match n {
        0 | 1 => return None,
        2 if glided => return Some(TENTH),
        2 => return None,
        3 => 5,
        4 => 10,
        _ => 15,
    };
    // the letter for the th of "mother" is everywhere in native words
    Some(if key.contains('X') {
        lim.min(TENTH)
    } else {
        lim
    })
}

/// English words rarer than this rank are not considered for a word of `n` consonants.
fn max_rank(n: usize) -> u32 {
    match n {
        2 => 5_000,
        3 => 20_000,
        _ => 60_000,
    }
}

struct EnglishWord {
    word: &'static str,
    rank: u32,
    derived: bool,
    /// A name: found like any word, and the word that reads as one is left as it is.
    name: bool,
}

/// A word read by sound.
#[derive(Clone, Copy)]
struct Hit {
    word: &'static str,
    rank: u32,
    cost: Cost,
    name: bool,
}

/// The English words and names and their sound keys, indexed by consonants.
struct English {
    words: Vec<EnglishWord>,
    index: HashMap<Vec<u8>, Vec<(&'static str, u32)>>,
}

struct Candidate {
    score: f64,
    cost: Cost,
    word: u32,
    key: &'static str,
}

fn replaced(sk: &[u8], from: u8, to: u8) -> Vec<u8> {
    sk.iter().map(|&c| if c == from { to } else { c }).collect()
}

impl English {
    /// `table`: word, rank, 1 for a form with an ending, keys. `names`: name, rank, keys.
    fn parse(table: &'static str, names: &'static str) -> Self {
        let mut english = Self {
            words: Vec::new(),
            index: HashMap::new(),
        };
        for line in table.lines() {
            let mut cols = line.split('\t');
            if let (Some(word), Some(rank), Some(derived), Some(keys)) =
                (cols.next(), cols.next(), cols.next(), cols.next())
            {
                english.add(word, rank, derived == "1", false, keys);
            }
        }
        for line in names.lines() {
            let mut cols = line.split('\t');
            if let (Some(word), Some(rank), Some(keys)) = (cols.next(), cols.next(), cols.next()) {
                english.add(word, rank, false, true, keys);
            }
        }
        english
    }

    fn add(
        &mut self,
        word: &'static str,
        rank: &str,
        derived: bool,
        name: bool,
        keys: &'static str,
    ) {
        let Ok(rank) = rank.parse::<u32>() else {
            return;
        };
        let wi = self.words.len() as u32;
        self.words.push(EnglishWord {
            word,
            rank,
            derived,
            name,
        });
        for key in keys.split(',') {
            let sk = replaced(&skeleton(key), b'Z', b'j');
            if sk.contains(&b'z') {
                self.index
                    .entry(replaced(&sk, b'z', b's'))
                    .or_default()
                    .push((key, wi));
            }
            self.index
                .entry(replaced(&sk, b'z', b'j'))
                .or_default()
                .push((key, wi));
        }
    }

    fn get() -> &'static English {
        static TABLE: OnceLock<English> = OnceLock::new();
        TABLE.get_or_init(|| English::parse(ENGLISH, NAMES))
    }

    /// The English words within reach of this key (the limit plus [`SLACK`]), best first.
    fn candidates(&self, key: &str, glided: bool, language: Language) -> Vec<Candidate> {
        let sk = skeleton(key);
        let n = sk.len();
        let Some(lim) = limit(n, key, glided) else {
            return Vec::new();
        };
        let mut best: HashMap<u32, Candidate> = HashMap::new();
        let mut look = |rows: Option<&Vec<(&'static str, u32)>>| {
            for &(ek, wi) in rows.into_iter().flatten() {
                let w = &self.words[wi as usize];
                let Some(c) = cost(key, ek, language, w.derived) else {
                    continue;
                };
                if c > lim + SLACK || w.rank > max_rank(n) {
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
                    Some(old) if !better(&cand, old, &self.words) => {}
                    _ => {
                        best.insert(wi, cand);
                    }
                }
            }
        };
        look(self.index.get(&replaced(&sk, b'z', b'j')));
        if sk.contains(&b'z') {
            look(self.index.get(&replaced(&sk, b'z', b's')));
        }
        let mut out: Vec<Candidate> = best.into_values().collect();
        out.sort_by(|a, b| order(a, b, &self.words));
        out
    }

    /// The English word or name this key spells, or `None`: no word, or two that cannot be told
    /// apart.
    fn best(&self, key: &str, language: Language) -> Option<Hit> {
        if skeleton(key).len() < 3 {
            return None;
        }
        let glided = glide(key);
        let keys: &[&str] = if glided == key {
            &[key]
        } else {
            &[key, &glided]
        };
        for (i, k) in keys.iter().enumerate() {
            let found = self.candidates(k, i == 1, language);
            let Some(top) = found.first() else {
                continue;
            };
            if top.cost > limit(skeleton(k).len(), k, i == 1)? {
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
            let w = &self.words[top.word as usize];
            return Some(Hit {
                word: w.word,
                rank: w.rank,
                cost: top.cost,
                name: w.name,
            });
        }
        None
    }
}

fn order(a: &Candidate, b: &Candidate, words: &[EnglishWord]) -> std::cmp::Ordering {
    let (wa, wb) = (&words[a.word as usize], &words[b.word as usize]);
    a.score
        .total_cmp(&b.score)
        .then(a.cost.cmp(&b.cost))
        .then(wa.rank.cmp(&wb.rank))
        .then(wa.word.cmp(wb.word))
        .then(a.key.cmp(b.key))
}

fn better(a: &Candidate, b: &Candidate, words: &[EnglishWord]) -> bool {
    order(a, b, words) == std::cmp::Ordering::Less
}

/// One language's reviewed words.
struct Lists {
    /// Native words and names that sound like an English word: never changed.
    native: HashSet<String>,
    /// Spellings always written as this English word.
    fixed: HashMap<String, &'static str>,
    /// Endings written onto the noun, longest first.
    endings: &'static [&'static str],
}

/// Gujarati "meeting-māṁ" (in the meeting), Marathi "phone-var" (on the phone). Marathi "-lā"
/// is left out: it also ends past-tense verbs ("जिंकला", won).
const GUJARATI_ENDINGS: [&str; 19] = [
    "ઓમાંથી",
    "માંથી",
    "ઓમાં",
    "ઓની",
    "ઓનો",
    "ઓનું",
    "ઓના",
    "ઓને",
    "ઓથી",
    "માં",
    "નાં",
    "ની",
    "નો",
    "નું",
    "ના",
    "ને",
    "થી",
    "ઓ",
    "એ",
];
const MARATHI_ENDINGS: [&str; 12] = [
    "मध्ये",
    "मधील",
    "मधून",
    "साठी",
    "च्या",
    "तून",
    "चा",
    "ची",
    "चे",
    "ने",
    "वर",
    "शी",
];

/// Malayalam's letter for this consonant at the end of a syllable.
fn malayalam_final(c: char) -> Option<char> {
    Some(match c {
        '\u{d23}' => '\u{d7a}',
        '\u{d28}' => '\u{d7b}',
        '\u{d30}' => '\u{d7c}',
        '\u{d32}' => '\u{d7d}',
        '\u{d33}' => '\u{d7e}',
        _ => return None,
    })
}

/// The spelling used for look-ups: no zero-width joiners, nukta letters in one form, and one
/// encoding of Malayalam's final consonants and of its "nt".
fn clean(word: &str, language: Language) -> String {
    if language != Language::Malayalam {
        return word.chars().filter(|c| !joiner(*c)).nfc().collect();
    }
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::with_capacity(word.len());
    let mut i = 0;
    while i < chars.len() {
        // a consonant, the vowel-less sign and a joiner: the old spelling of a final consonant
        let old = chars.get(i + 1) == Some(&'\u{d4d}') && chars.get(i + 2) == Some(&'\u{200d}');
        match malayalam_final(chars[i]).filter(|_| old) {
            Some(f) => {
                out.push(f);
                i += 3;
            }
            None => {
                if !joiner(chars[i]) {
                    out.push(chars[i]);
                }
                i += 1;
            }
        }
    }
    out.replace("\u{d28}\u{d4d}\u{d31}", "\u{d7b}\u{d4d}\u{d31}")
        .replace("\u{d7b}\u{d31}", "\u{d7b}\u{d4d}\u{d31}")
        .nfc()
        .collect()
}

impl Lists {
    fn parse(table: &'static str, endings: &'static [&'static str], language: Language) -> Self {
        let mut native = HashSet::new();
        let mut fixed = HashMap::new();
        for line in table.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.split_once('\t') {
                Some((word, english)) => {
                    fixed.insert(clean(word, language), english);
                }
                None => {
                    native.insert(clean(line, language));
                }
            }
        }
        Self {
            native,
            fixed,
            endings,
        }
    }

    fn get(language: Language) -> Option<&'static Lists> {
        static TABLES: [OnceLock<Lists>; 11] = [const { OnceLock::new() }; 11];
        let (slot, table, endings): (usize, &'static str, &'static [&'static str]) = match language
        {
            Language::Hindi => (0, HINDI, &[]),
            Language::Gujarati => (1, GUJARATI, &GUJARATI_ENDINGS),
            Language::Marathi => (2, MARATHI, &MARATHI_ENDINGS),
            Language::Punjabi => (3, PUNJABI, &[]),
            Language::Bengali => (4, BENGALI, &[]),
            Language::Odia => (5, ODIA, &[]),
            Language::Kannada => (6, KANNADA, &[]),
            Language::Telugu => (7, TELUGU, &[]),
            Language::Malayalam => (8, MALAYALAM, &[]),
            Language::Tamil => (9, TAMIL, &[]),
            Language::Urdu => (10, URDU, &[]),
            _ => return None,
        };
        Some(TABLES[slot].get_or_init(|| Lists::parse(table, endings, language)))
    }
}

enum Whole {
    /// A native word: stays, and so does the word it is the stem of.
    Keep,
    /// An English word and its rank (0 for a word of the list).
    Write(&'static str, u32),
    /// A name and its rank: stays.
    Name(u32),
    Unknown,
}

/// A whole word (no ending taken off).
fn whole(w: &str, language: Language, lists: &Lists) -> Whole {
    if lists.native.contains(w) {
        return Whole::Keep;
    }
    if let Some(e) = lists.fixed.get(w) {
        return Whole::Write(e, 0);
    }
    match indic_key(w, language).and_then(|key| English::get().best(&key, language)) {
        Some(hit) if hit.name => Whole::Name(hit.rank),
        Some(hit) => Whole::Write(hit.word, hit.rank),
        None => Whole::Unknown,
    }
}

/// Loads the word tables now (once) instead of at the first word.
pub fn warm() {
    English::get();
    for l in SUPPORTED {
        Lists::get(l);
    }
}

/// What to write for one word in the language's letters: its English spelling (with any case
/// ending kept in its own letters), or `None` to leave it.
pub fn word(word: &str, language: Language) -> Option<String> {
    let lists = Lists::get(language)?;
    let w = clean(word, language);
    if let Some(rules) = more::rules(language) {
        return more::word(&w, language, rules, lists, more::marked(word, rules));
    }
    let name = match whole(&w, language, lists) {
        Whole::Keep => return None,
        Whole::Write(e, _) => return Some(e.to_string()),
        Whole::Name(rank) => Some(rank),
        Whole::Unknown => None,
    };
    // no word, or a name: the stem before an ending is written when it is the commoner word
    // ("car-nī", of the car, is not "Carney")
    for end in lists.endings {
        let Some(stem) = w.strip_suffix(end).filter(|s| !s.is_empty()) else {
            continue;
        };
        match whole(stem, language, lists) {
            Whole::Keep | Whole::Name(_) => return None,
            Whole::Write(e, rank) if name.is_none_or(|n| rank < n) => {
                return Some(format!("{e}{end}"));
            }
            _ => {}
        }
    }
    None
}

/// `text` with the English words of a sentence in an Indian language written in English
/// letters. Words keep their place and count; punctuation around a word stays; a word joined
/// to digits or to letters of another script is left alone. Other languages: unchanged.
pub fn rewrite(text: &str, language: Language) -> String {
    if Lists::get(language).is_none() {
        return text.to_string();
    }
    let mark = |c: char| !letter(c, language) && !c.is_alphanumeric();
    let outside = |c: char| mark(c) || c == '\u{964}' || c == '\u{965}'; // the danda too
    let mut out = String::with_capacity(text.len());
    for (n, token) in text.split(' ').enumerate() {
        if n > 0 {
            out.push(' ');
        }
        let core = token.trim_start_matches(mark);
        let lead = &token[..token.len() - core.len()];
        let core = core.trim_end_matches(outside);
        let tail = &token[lead.len() + core.len()..];
        let converted = if !core.is_empty() && core.chars().all(|c| letter(c, language)) {
            word(core, language)
        } else {
            None
        };
        match converted {
            Some(e) => {
                out.push_str(lead);
                out.push_str(&e);
                out.push_str(tail);
            }
            None => out.push_str(token),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{
        Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Odia, Punjabi, Tamil, Telugu, Urdu,
    };

    fn key(w: &str, l: Language) -> Option<String> {
        indic_key(&clean(w, l), l)
    }

    /// Values from the reference implementation the rules were developed with
    /// (target/eval/lid-lab/latin).
    #[test]
    fn sound_keys() {
        assert_eq!(key("बेसिकली", Hindi).as_deref(), Some("besikalI"));
        assert_eq!(key("एक्सप्लेन", Hindi).as_deref(), Some("eksaplen"));
        assert_eq!(key("ऑफिस", Hindi).as_deref(), Some("Ofis"));
        assert_eq!(key("મીટિંગ", Gujarati).as_deref(), Some("mITing"));
        assert_eq!(key("ઝોન", Gujarati).as_deref(), Some("zon"));
        // nukta letters, in either spelling
        assert_eq!(key("फ़ोन", Hindi).as_deref(), Some("fon"));
        assert_eq!(key("बिज़नेस", Hindi).as_deref(), Some("bizanes"));
        assert_eq!(key("बि\u{95b}नेस", Hindi).as_deref(), Some("bizanes"));
        // "wh" is written v + h
        assert_eq!(key("व्हाइट", Hindi).as_deref(), Some("vAiT"));
        // Marathi spellings of the a in "bank" and "app"
        assert_eq!(key("बँक", Marathi).as_deref(), Some("bEnk"));
        assert_eq!(key("ॲप", Marathi).as_deref(), Some("Ep"));
        assert_eq!(key("अॅक्शन", Marathi).as_deref(), Some("EkSan"));
        assert_eq!(key("करेंगे", Hindi).as_deref(), Some("karenge"));
    }

    #[test]
    fn letters_english_is_not_written_with_end_the_attempt() {
        for (w, l) in [
            ("में", Hindi),          // a nasal ending
            ("पढ़ाई", Hindi),       // an aspirate, a flapped r
            ("बँक", Hindi),         // a nasal vowel (the Marathi reading is not used for Hindi)
            ("तीन", Hindi),        // the dental t
            ("अઠવાડિયું", Gujarati), // two scripts
            ("અઠવાડિયું", Gujarati),
            ("किरण", Hindi), // the retroflex n
            ("meeting", Hindi),
            ("", Hindi),
        ] {
            assert_eq!(key(w, l), None, "{w}");
        }
        assert_eq!(key("बेसिकली", Tamil), None);
    }

    #[test]
    fn glides_are_read_as_vowels() {
        for (k, g) in [
            ("fAyar", "fAiar"),
            ("pAvar", "pAuar"),
            ("riyal", "rial"),
            ("mIDiyA", "mIDiA"),
            ("pleyar", "plear"),
            ("bOy", "bOi"),
            ("kiyA", "kiA"),
            ("besikalI", "besikalI"),
        ] {
            assert_eq!(glide(k), g);
        }
    }

    #[test]
    fn costs_match_the_reference() {
        // (Indian key, English key, language, English word has an ending, cost in twentieths)
        let cases: [(&str, &str, Language, bool, Option<Cost>); 18] = [
            ("besikalI", "besqklI", Hindi, false, Some(2)),
            ("bijanes", "biznqs", Hindi, false, Some(9)),
            ("imporTenT", "imporTxnT", Hindi, false, Some(5)),
            ("mEsej", "mesej", Hindi, false, Some(2)),
            ("mEsej", "mesej", Marathi, false, Some(6)),
            ("ekTar", "EkTxr", Hindi, false, Some(2)),
            ("menejar", "mEnxjxr", Gujarati, false, Some(5)),
            ("fEns", "fEnz", Hindi, true, Some(0)),
            ("fEns", "fEnz", Hindi, false, Some(2)),
            ("karj", "karxj", Hindi, false, Some(6)),
            ("eyaraporT", "erporT", Hindi, false, None),
            ("earaporT", "erporT", Hindi, false, Some(4)),
            ("bezik", "besqk", Gujarati, false, Some(2)),
            ("zaTako", "sTako", Gujarati, false, None),
            ("vizan", "viZxn", Gujarati, false, Some(0)),
            ("klAs", "klEs", Hindi, false, Some(5)),
            ("sTIl", "sTil", Hindi, false, Some(4)),
            ("ApareSan", "OpxreSxn", Hindi, false, Some(6)),
        ];
        for (a, b, l, derived, want) in cases {
            assert_eq!(cost(a, b, l, derived), want, "{a} as {b}");
        }
    }

    /// The other eight languages (latin/more.rs); values from the reference implementation
    /// they were developed with (target/eval/latin2).
    #[test]
    fn sound_keys_of_the_other_scripts() {
        // Gurmukhi does not write clusters
        assert_eq!(key("ਸਕੂਲ", Punjabi).as_deref(), Some("sakUl"));
        assert_eq!(key("ਜ਼ੋਨ", Punjabi).as_deref(), Some("zon"));
        // ya-phala and aa: the a of "bank"; bh is written for v
        assert_eq!(key("ব্যাংক", Bengali).as_deref(), Some("bEnk"));
        assert_eq!(key("ড্রাইভার", Bengali).as_deref(), Some("DrAivAr"));
        assert_eq!(key("ବ୍ୟାଙ୍କ", Odia).as_deref(), Some("bEnk"));
        // a doubled letter is one sound; the u that ends a borrowed word is kept in the key
        assert_eq!(key("ಬಸ್ಸು", Kannada).as_deref(), Some("basu"));
        assert_eq!(key("పోలీసు", Telugu).as_deref(), Some("polIsu"));
        // both spellings of "nt"
        assert_eq!(key("സെൻ്റർ", Malayalam).as_deref(), Some("senTar"));
        assert_eq!(key("സെന്റർ", Malayalam).as_deref(), Some("senTar"));
        // one Tamil letter stands for k and g (K), t and d (1), p and b (P)
        assert_eq!(key("காங்கிரஸ்", Tamil).as_deref(), Some("KAnKiras"));
        // Urdu: short vowels are not written; W and Y are the letters waw and ye
        assert_eq!(key("کمپیوٹر", Urdu).as_deref(), Some("kmpyWTr"));
        assert_eq!(key("اسکول", Urdu).as_deref(), Some("@skWl"));
        // a word written with its vowel marks is Arabic
        assert_eq!(key("بَيْنَكَ", Urdu), None);
    }

    #[test]
    fn the_other_scripts() {
        for (w, l, want) in [
            ("ਪੁਲਿਸ", Punjabi, "police"),
            ("ਕੰਪਨੀ", Punjabi, "company"),
            ("ড্রাইভার", Bengali, "driver"),
            ("ଷ୍ଟେସନ", Odia, "station"),
            ("ಪೋಲಿಸ್", Kannada, "police"),
            ("ಬಸ್ಸು", Kannada, "bus"),
            ("పోలీసు", Telugu, "police"),
            ("സിവിൽ", Malayalam, "civil"),
            ("காங்கிரஸ்", Tamil, "congress"),
            ("کمپیوٹر", Urdu, "computer"),
            // endings stay in their own letters; one that opens with a vowel sign is written
            // with its own letter
            ("অফিসের", Bengali, "office-এর"),
            ("স্কুলে", Bengali, "school-এ"),
            ("পার্টির", Bengali, "partyর"),
            ("ସ୍କୁଲର", Odia, "schoolର"),
            ("ಬ್ಯಾಂಕಿಗೆ", Kannada, "bankಗೆ"),
            ("ಪಾರ್ಟಿಗೆ", Kannada, "partyಗೆ"),
            ("కార్లు", Telugu, "carలు"),
            ("ബാങ്കിൽ", Malayalam, "bankൽ"),
            ("കമ്മീഷനിലും", Malayalam, "commissionലും"),
            ("கார்களை", Tamil, "carகளை"),
            ("ஸ்டோரில்", Tamil, "storeஇல்"),
            // a word in -er, not a stem and the Odia genitive
            ("ଡ୍ରାଇଭର", Odia, "driver"),
            // unless the writer marked where the stem ends, or the list says so
            ("ଟ୍ୱିଟ୍\u{200c}ର", Odia, "tweetର"),
            ("ବ୍ୟାଙ୍କ୍\u{200c}ର", Odia, "bankର"),
            ("ପ୍ରୋଜେକ୍ଟର", Odia, "projectର"),
        ] {
            assert_eq!(word(w, l).as_deref(), Some(want), "{w}");
        }
        for (w, l) in [
            ("ਸਵੇਰ", Punjabi),
            ("সকাল", Bengali),
            ("সোনার", Bengali),   // "of gold", not "sonar"
            ("ব্যাংককে", Bengali), // "in Bangkok", not "bank" and an ending
            ("ଲୋକର", Odia),      // "of people", not "locker"
            ("ಬೆಂಕಿಗೆ", Kannada),   // "to the fire", not "bank" and an ending
            ("వరకు", Telugu),
            ("കാട്ടിൽ", Malayalam), // "in the forest", not "cattle"
            ("അതെനിക്ക്", Malayalam),
            ("பாடல்", Tamil),
            ("காலம்", Tamil),
            ("டவுன்", Tamil), // three consonants: Tamil letters leave too many readings
            ("برابری", Urdu),
            // a rarer word stands in the way of a commoner one
            ("ಕ್ರೂಸ್", Kannada), // "cruise" or "crews"
            ("ଭୋଟର", Odia),   // "voter" or "water"
        ] {
            assert_eq!(word(w, l), None, "{w}");
        }
        assert_eq!(
            rewrite("\"বুশের মুখপাত্র অফিসের ড্রাইভার।", Bengali),
            "\"বুশের মুখপাত্র office-এর driver।"
        );
        assert_eq!(
            rewrite("پولیس نے کمپیوٹر، بینک۔", Urdu),
            "police نے computer، bank۔"
        );
    }

    #[test]
    fn the_words_that_were_reported() {
        assert_eq!(word("बेसिकली", Hindi).as_deref(), Some("basically"));
        assert_eq!(word("एक्सप्लेन", Hindi).as_deref(), Some("explain"));
        assert_eq!(word("बिजनेस", Hindi).as_deref(), Some("business"));
        assert_eq!(word("कॉमप्रोमाइज", Hindi).as_deref(), Some("compromise"));
        assert_eq!(word("ટેકનિકલ", Gujarati).as_deref(), Some("technical"));
        assert_eq!(word("પ્રોપરલી", Gujarati).as_deref(), Some("properly"));
        assert_eq!(word("इंग्लिश", Hindi).as_deref(), Some("English"));
    }

    #[test]
    fn native_words_that_sound_english_stay() {
        // by the reviewed list
        for w in [
            "बनाना",
            "परिवार",
            "बल्कि",
            "जंगल",
            "करीब",
            "लायक",
            "सेवन",
            "पीपल",
        ] {
            assert_eq!(word(w, Hindi), None, "{w}");
        }
        for w in ["પરિવાર", "સમજ", "કરેલ", "સવારથી", "લવિંગ"]
        {
            assert_eq!(word(w, Gujarati), None, "{w}");
        }
        for w in ["सर्व", "गरज", "करेल", "वाटेवर", "जिंकला"]
        {
            assert_eq!(word(w, Marathi), None, "{w}");
        }
        // by the rules: short words, native letters, too far from any English word
        for w in [
            "की",
            "से",
            "और",
            "ही",
            "कर",
            "पर",
            "हम",
            "कम",
            "इस",
            "करना",
            "कमरा",
            "सामान",
            "कानून",
        ] {
            assert_eq!(word(w, Hindi), None, "{w}");
        }
        // every listed word really is left alone
        for l in SUPPORTED {
            for w in &Lists::get(l).unwrap().native {
                assert_eq!(word(w, l), None, "{w}");
            }
        }
    }

    #[test]
    fn a_word_that_reads_as_a_name_is_left() {
        // the name fits better than the everyday word it was written as
        for w in [
            "टेक्सास",  // Texas, not "taxes"
            "गॉर्डन",  // Gordon, not "garden"
            "ब्रॉक",   // Brock, not "broke"
            "क्लार्क",  // Clark, not "clerk"
            "स्टालिन", // Stalin, not "stallion"
            "बंगलौर",  // Bangalore, not "bungler"
            "लिनक्स",  // Linux, not "lynx"
            "हंगरी",   // Hungary, not "hungry"
        ] {
            assert_eq!(word(w, Hindi), None, "{w}");
        }
        // the everyday words are still written
        assert_eq!(word("गार्डन", Hindi).as_deref(), Some("garden"));
        assert_eq!(word("टैक्सेस", Hindi).as_deref(), Some("taxes"));
        assert_eq!(word("क्लर्क", Hindi).as_deref(), Some("clerk"));
        // a native word that the name stands in front of: "parijan" (kin) was "prison"
        assert_eq!(word("परिजन", Marathi), None);
        // names that are left out of the table, for the everyday word they sound like
        assert_eq!(word("बर्गर", Hindi).as_deref(), Some("burger")); // not Berger
        assert_eq!(word("क्रूज", Hindi).as_deref(), Some("cruise")); // not Cruz
        assert_eq!(word("हार्मोन", Hindi).as_deref(), Some("hormone")); // not Harmon
        assert_eq!(word("ఆక్సిడెంట్", Telugu).as_deref(), Some("accident"));
        assert_eq!(word("ஆக்சிடென்ட்", Tamil).as_deref(), Some("accident"));
        // the other scripts
        assert_eq!(word("ಮೇಜರ್ಕನ್", Kannada), None); // Majorcan
        assert_eq!(word("பிரான்சுக்கு", Tamil), None); // to France, not "branch"
        assert_eq!(word("মেকং", Bengali), None); // Mekong, not "making"
        assert_eq!(word("ਕੇਨਨ", Punjabi), None); // Canaan, not "canon"
        assert_eq!(word("لندن", Urdu), None); // London
    }

    #[test]
    fn a_name_with_an_ending_and_a_word_with_an_ending() {
        // the stem is a name: the whole word stays
        assert_eq!(word("ટેક્સાસમાં", Gujarati), None); // in Texas
        assert_eq!(word("ક્લાર્કને", Gujarati), None); // to Clark
        assert_eq!(word("ಜರ್ಮನಿಗೆ", Kannada), None); // to Germany
        assert_eq!(word("ব্লেকের", Bengali), None); // Blake's
        assert_eq!(word("പ്ലേറ്റോയുടെ", Malayalam), None); // Plato's
        assert_eq!(word("ଏଡିସନର", Odia), None); // Edison's
        // the whole word reads as a name, the stem is the commoner word
        assert_eq!(word("કારની", Gujarati).as_deref(), Some("carની")); // not Carney
        assert_eq!(word("રોડની", Gujarati).as_deref(), Some("roadની")); // not Rodney
        assert_eq!(word("ઇન્ડિયાના", Gujarati).as_deref(), Some("Indiaના")); // not Indiana
        assert_eq!(word("కార్లో", Telugu).as_deref(), Some("carలో")); // not Carlo
        assert_eq!(word("ଫିଲ୍ମର", Odia).as_deref(), Some("filmର")); // not Fillmore
        assert_eq!(word("ଟିମର", Odia).as_deref(), Some("teamର")); // not Timor
        // a name in the way of a whole word gives the ending its turn: "to the plan"
        assert_eq!(word("ప్లాన్\u{200c}కు", Telugu).as_deref(), Some("planకు")); // not "plank"
        assert_eq!(rewrite("ટેક્સાસમાં મીટિંગ છે", Gujarati), "ટેક્સાસમાં meeting છે");
    }

    #[test]
    fn close_calls_are_left_alone_and_homophones_take_the_plain_word() {
        // "stock" (an old spelling) or "stack": neither is clearly nearer
        assert_eq!(word("स्टाक", Hindi), None);
        // same sound: the word without an ending, then the commoner
        assert_eq!(word("बेस्ट", Hindi).as_deref(), Some("best")); // not "based"
        assert_eq!(word("ट्रेंड", Hindi).as_deref(), Some("trend")); // not "trained"
        assert_eq!(word("स्टील", Hindi).as_deref(), Some("steel")); // long i: not "still"
        // fixed by the list where the commoner word is the wrong one
        assert_eq!(word("लेटर", Hindi).as_deref(), Some("letter")); // not "later"
        assert_eq!(word("जींस", Hindi).as_deref(), Some("jeans")); // not "genes"
    }

    #[test]
    fn endings_stay_in_their_own_letters() {
        assert_eq!(word("મીટિંગમાં", Gujarati).as_deref(), Some("meetingમાં"));
        assert_eq!(word("પ્રોજેક્ટની", Gujarati).as_deref(), Some("projectની"));
        assert_eq!(word("કંપનીઓને", Gujarati).as_deref(), Some("companyઓને"));
        assert_eq!(word("ઓફિસથી", Gujarati).as_deref(), Some("officeથી"));
        assert_eq!(word("फोनवर", Marathi).as_deref(), Some("phoneवर"));
        assert_eq!(word("ऑफिसमध्ये", Marathi).as_deref(), Some("officeमध्ये"));
        // the stem is a listed native word: the whole word stays
        assert_eq!(word("પરિવારની", Gujarati), None);
        // Hindi writes these as separate words; nothing is taken off
        assert_eq!(word("मीटिंगमें", Hindi), None);
    }

    #[test]
    fn sentences() {
        assert_eq!(
            rewrite(
                "बेसिकली ये एक ऐसी चीज है ना कि यू आर नॉट सपोज्ड टू डू एनीथिंग",
                Hindi
            ),
            "basically ये एक ऐसी चीज है ना कि you आर not supposed टू do anything"
        );
        assert_eq!(
            rewrite("आज की मीटिंग में प्रोजेक्ट की डेडलाइन डिस्कस करेंगे।", Hindi),
            "आज की meeting में project की deadline discuss करेंगे।"
        );
        assert_eq!(
            rewrite("આજે આપણે મીટિંગમાં પ્રોજેક્ટની ડેડલાઇન ડિસ્કસ કરીશું.", Gujarati),
            "આજે આપણે meetingમાં projectની deadline discuss કરીશું."
        );
        assert_eq!(
            rewrite("फोनवर ऑफिसमध्ये कंपनीने जिंकला", Marathi),
            "phoneवर officeमध्ये companyने जिंकला"
        );
        assert_eq!(
            rewrite("ओके एंड वॉट्स यर बिजनेस मॉडल", Hindi),
            "okay and what's यर business model"
        );
        // punctuation stays; a word joined to digits is not touched
        assert_eq!(
            rewrite("\"बिजनेस\", (मॉडल) 15मी मीटिंग2", Hindi),
            "\"business\", (model) 15मी मीटिंग2"
        );
        assert_eq!(
            rewrite("परिवार के साथ बनाना है", Hindi),
            "परिवार के साथ बनाना है"
        );
        // spaces are kept as they are; words already in English are not touched
        assert_eq!(rewrite(" मीटिंग  today ", Hindi), " meeting  today ");
        // another language's letters; languages without a list
        assert_eq!(rewrite("बेसिकली", Tamil), "बेसिकली");
        assert_eq!(rewrite("बेसिकली", Language::French), "बेसिकली");
        assert_eq!(rewrite("basically", Language::English), "basically");
    }

    /// Any text goes in and comes out with as many words; text without the language's letters
    /// comes out unchanged.
    #[test]
    fn arbitrary_text_keeps_its_words() {
        let pool: Vec<char> =
            "कखगटडतनपबमयरलवशसहज़ािीुूेैोौॉॅ्ंँःअआइईऑएकબિઝનેસમીટંગઓફ઼્ા\
             ਸਕੂਲਬੈਂਕੱਜ਼অফিসেরব্যাংকଷ୍ଟେସନରಬ್ಯಾಂಕಿಗೆకార్లుബാങ്കിൽൻ്റகார்களைاسکولبینکَ abcXYZ019.,!?\"()।॥-،۔\u{200c}\u{200d}  "
                .chars()
                .collect();
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..60_000 {
            let len = (next() % 24) as usize;
            let text: String = (0..len)
                .map(|_| pool[(next() % pool.len() as u64) as usize])
                .collect();
            let l = SUPPORTED[round % SUPPORTED.len()];
            let out = rewrite(&text, l);
            assert_eq!(
                out.split(' ').count(),
                text.split(' ').count(),
                "{text:?} -> {out:?}"
            );
            if !text.chars().any(|c| letter(c, l) && !joiner(c)) {
                assert_eq!(out, text);
            }
        }
    }

    /// About 4,200 words of the eleven languages (frequent words that change, words with
    /// endings, words that must not change, and the hand-written check lists) with the output
    /// of the reference implementation.
    #[test]
    fn agrees_with_the_reference_on_the_expected_words() {
        let mut n = 0;
        for line in include_str!("../data/latin/expected.tsv").lines() {
            let mut cols = line.split('\t');
            let (Some(code), Some(w), Some(want)) = (cols.next(), cols.next(), cols.next()) else {
                panic!("bad line: {line}");
            };
            let l = Language::from_code(code).unwrap();
            let got = word(w, l).unwrap_or_else(|| w.to_string());
            assert_eq!(got, want, "{code} {w}");
            n += 1;
        }
        assert!(n > 4200, "{n}");
    }

    /// The same on any list: `SD_LATIN_EXPECTED=<file> cargo test -p sd-asr latin -- --ignored`
    /// (lines of language code, word, expected output).
    #[test]
    #[ignore = "needs SD_LATIN_EXPECTED"]
    fn agrees_with_a_reference_file() {
        let path = std::env::var("SD_LATIN_EXPECTED").expect("SD_LATIN_EXPECTED");
        let text = std::fs::read_to_string(path).unwrap();
        let (mut n, mut changed, mut wrong) = (0, 0, Vec::new());
        for line in text.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            let l = Language::from_code(cols[0]).unwrap();
            let got = word(cols[1], l).unwrap_or_else(|| cols[1].to_string());
            n += 1;
            changed += usize::from(got != cols[1]);
            if got != cols[2] {
                wrong.push(format!(
                    "{} {} -> {got}, expected {}",
                    cols[0], cols[1], cols[2]
                ));
            }
        }
        println!("{n} words, {changed} changed, {} differ", wrong.len());
        assert!(wrong.is_empty(), "{:#?}", &wrong[..wrong.len().min(20)]);
    }

    /// Sentences: `SD_LATIN_SENTENCES=<file> cargo test -p sd-asr latin -- --ignored` (lines of
    /// language code, text, text as rewritten).
    #[test]
    #[ignore = "needs SD_LATIN_SENTENCES"]
    fn agrees_with_a_reference_file_of_sentences() {
        let path = std::env::var("SD_LATIN_SENTENCES").expect("SD_LATIN_SENTENCES");
        let text = std::fs::read_to_string(path).unwrap();
        let (mut n, mut differ) = (0, 0);
        // language -> (words, seconds), to print what a word costs
        let mut cost: Vec<(Language, usize, f64)> = Vec::new();
        for l in SUPPORTED {
            let _ = rewrite("क", l); // load the tables outside the timing
        }
        for line in text.lines() {
            let mut cols = line.split('\t');
            let (Some(code), Some(t), Some(want)) = (cols.next(), cols.next(), cols.next()) else {
                continue;
            };
            let l = Language::from_code(code).unwrap();
            let start = std::time::Instant::now();
            let got = rewrite(t, l);
            let took = start.elapsed().as_secs_f64();
            let words = t.split(' ').count();
            assert_eq!(got.split(' ').count(), words, "{t}");
            match cost.iter_mut().find(|c| c.0 == l) {
                Some(c) => (c.1, c.2) = (c.1 + words, c.2 + took),
                None => cost.push((l, words, took)),
            }
            n += 1;
            if got != want {
                differ += 1;
                if differ <= 20 {
                    println!("{code}\n  {t}\n  reference: {want}\n  here:      {got}");
                }
            }
        }
        for (l, words, seconds) in cost {
            println!(
                "{}: {words} words, {:.1} microseconds a word",
                l.code(),
                1e6 * seconds / words as f64
            );
        }
        println!("{n} sentences, {differ} differ");
        assert_eq!(differ, 0);
    }

    #[test]
    fn the_word_table_is_well_formed() {
        let en = English::get();
        let names = en.words.iter().filter(|w| w.name).count();
        assert!(en.words.len() - names > 40_000, "{}", en.words.len());
        assert!(names > 6_000, "{names}");
        assert_eq!(
            ENGLISH.lines().count() + NAMES.lines().count(),
            en.words.len()
        );
        let plain: HashSet<String> = en
            .words
            .iter()
            .filter(|w| !w.name)
            .map(|w| w.word.to_lowercase())
            .collect();
        for line in NAMES.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            assert_eq!(cols.len(), 3, "{line}");
            // written with a capital, and no everyday word as well
            assert!(
                cols[0].starts_with(|c: char| c.is_ascii_uppercase()),
                "{line}"
            );
            assert!(cols[0].chars().all(|c| c.is_ascii_alphabetic()), "{line}");
            assert!(!plain.contains(&cols[0].to_lowercase()), "{line}");
            assert!(cols[1].parse::<u32>().is_ok(), "{line}");
            for k in cols[2].split(',') {
                assert!(
                    k.bytes()
                        .all(|c| is_vowel(c) || b"kgcjTDQXnpfbmyrlvSshzZ".contains(&c)),
                    "{line}"
                );
            }
        }
        for line in ENGLISH.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            assert_eq!(cols.len(), 4, "{line}");
            assert!(!cols[0].contains(char::is_whitespace), "{line}");
            assert!(cols[2] == "0" || cols[2] == "1", "{line}");
            for k in cols[3].split(',') {
                assert!(
                    k.bytes()
                        .all(|c| is_vowel(c) || b"kgcjTDQXnpfbmyrlvSshzZ".contains(&c)),
                    "{line}"
                );
            }
        }
        for l in SUPPORTED {
            let lists = Lists::get(l).unwrap();
            assert!(lists.native.len() > 20 && lists.fixed.len() > 40);
            for (w, e) in &lists.fixed {
                assert!(!lists.native.contains(w), "{w} is in both lists");
                // an English word, and for some an ending in the language's letters
                assert!(e.starts_with(|c: char| c.is_ascii_alphabetic()), "{w}");
                assert!(e.chars().all(|c| c.is_ascii() || letter(c, l)), "{w}");
                // one written word stays one word: counts and timings do not change
                assert!(
                    !e.contains(char::is_whitespace),
                    "{w} is written as two words"
                );
                assert!(w.chars().all(|c| letter(c, l)), "{w}");
            }
            for w in &lists.native {
                assert!(w.chars().all(|c| letter(c, l)), "{w}");
            }
        }
    }
}
