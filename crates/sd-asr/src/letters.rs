//! Letter n-gram language model for the CTC beam search.
//!
//! The word model ([`crate::lm`]) knows 200,000 words per language. In languages that build
//! long words many running words are outside that list (one in five in Malayalam, one in nine
//! in Kannada and Tamil on FLEURS), and the word model can say nothing about such a word
//! except that it is unknown. This model scores the letters instead: `P(letter | previous letters)`, the space between words
//! included, so it tells a plausible word form from an implausible one and has an opinion on
//! where words end.
//!
//! Probabilities are Witten–Bell interpolated over all context lengths:
//! `P_n(c | h) = (count(h c) + types(h) · P_{n-1}(c | h')) / (count(h ·) + types(h))`,
//! where `types(h)` is the number of different letters seen after `h`, and `P_0` is uniform.
//!
//! Text is cut into runs of the language's letters and single spaces. Anything else (digits,
//! punctuation, Latin letters) ends a run, and a run's first letter is predicted from "start
//! of run".

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::Path;

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

use crate::lm::LmError;

/// Symbol of a run boundary.
const BREAK: u8 = 0;
/// Symbol of the space between words.
const SPACE: u8 = 1;
/// Bits per symbol: up to 126 letters, the space and the break.
const BITS: u32 = 7;
const MAX_LETTERS: usize = (1 << BITS) - 2;
/// Longest n-gram: eight symbols of seven bits; the top byte of a key holds the length.
pub const MAX_ORDER: usize = 8;
const MAGIC: &[u8; 8] = b"SDLETTR1";

/// The letters before the next one: up to `order - 1` symbols, the latest in the low bits,
/// and how many there are in the top byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LetterState(u64);

impl LetterState {
    /// Start of a run.
    pub const START: LetterState = LetterState((1 << 56) | BREAK as u64);

    fn len(self) -> usize {
        (self.0 >> 56) as usize
    }

    fn symbols(self) -> u64 {
        self.0 & ((1 << 56) - 1)
    }
}

fn low(symbols: u64, n: usize) -> u64 {
    symbols & ((1u64 << (BITS * n as u32)) - 1)
}

fn key(len: usize, symbols: u64) -> u64 {
    ((len as u64) << 56) | symbols
}

/// n-grams of one length, sorted by key.
#[derive(Debug, Default, Clone)]
struct Level {
    keys: Vec<u64>,
    counts: Vec<u32>,
    /// For the n-gram as a context: the summed count and the number of its continuations.
    /// Empty for the longest n-grams, which are never a context.
    total: Vec<u32>,
    types: Vec<u32>,
}

impl Level {
    fn find(&self, k: u64) -> Option<usize> {
        self.keys.binary_search(&k).ok()
    }
}

#[derive(Debug, Clone)]
pub struct LetterLm {
    order: usize,
    letters: Vec<char>,
    ids: HashMap<char, u8>,
    /// levels[n]: n-grams of n symbols; levels[0] is the empty context.
    levels: Vec<Level>,
    uniform: f32,
}

/// Model-building options.
#[derive(Debug, Clone)]
pub struct LetterBuildConfig {
    /// Letters per n-gram, 2 to [`MAX_ORDER`].
    pub order: usize,
    /// n-grams of four letters and more seen fewer times than this are dropped.
    pub min_count: u32,
    /// Read at most this many bytes of the corpus (0: all of it).
    pub max_bytes: u64,
}

/// Six letters and a minimum count of three give a model of 20 to 45 MB from 400 MB of text.
/// On FLEURS it lowers the word error rate as much as eight letters do at four times the
/// size (dev 14.35% against 14.29%, test 15.43% against 15.41%, mean of 11 languages), and
/// four times more text did not help (docs/error-rate.md).
impl Default for LetterBuildConfig {
    fn default() -> Self {
        Self {
            order: 6,
            min_count: 3,
            max_bytes: 0,
        }
    }
}

/// Summary of a built model.
#[derive(Debug, Clone)]
pub struct LetterBuildReport {
    pub letters: usize,
    pub symbols: u64,
    pub sizes: Vec<usize>,
}

/// Corpus text in the letters the speech models write. Text mixes encodings the models never
/// produce, and letter statistics learned from one say nothing about the other:
///
/// * zero-width joiners, non-joiners and spaces (inside Telugu, Kannada and Odia loanwords)
///   are dropped;
/// * Malayalam chillu letters written the old way, as consonant + virama + joiner ("അവര്‍"),
///   become the chillu letter ("അവർ"): six chillus in ten are written the old way in news
///   text, and the speech model writes none of them so;
/// * Bengali khanda ta and Marathi eyelash ra written with a joiner become "ৎ" and "ऱ्".
pub fn model_letters(text: &str) -> String {
    const VIRAMA_ML: char = '\u{0D4D}';
    let zero_width = |c: char| {
        matches!(
            c,
            '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}'
        )
    };
    let chars: Vec<char> = text.nfc().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = |k: usize| chars.get(i + k).copied().unwrap_or('\0');
        if next(2) == '\u{200D}' {
            let joined: Option<&str> = match (c, next(1)) {
                ('ണ', VIRAMA_ML) => Some("ൺ"),
                ('ന', VIRAMA_ML) => Some("ൻ"),
                ('ര', VIRAMA_ML) => Some("ർ"),
                ('ല', VIRAMA_ML) => Some("ൽ"),
                ('ള', VIRAMA_ML) => Some("ൾ"),
                ('ക', VIRAMA_ML) => Some("ൿ"),
                ('ত', '\u{09CD}') => Some("ৎ"),
                ('र', '\u{094D}') => Some("ऱ\u{094D}"),
                _ => None,
            };
            if let Some(j) = joined {
                out.push_str(j);
                i += 3;
                continue;
            }
        }
        if !zero_width(c) {
            out.push(c);
        }
        i += 1;
    }
    out
}

fn is_letter(c: char) -> bool {
    !c.is_ascii()
        && matches!(
            get_general_category(c),
            GeneralCategory::OtherLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::NonspacingMark
                | GeneralCategory::SpacingMark
        )
}

impl LetterLm {
    pub fn order(&self) -> usize {
        self.order
    }

    /// The letters the model knows.
    pub fn letters(&self) -> &[char] {
        &self.letters
    }

    /// n-grams stored per length.
    pub fn sizes(&self) -> Vec<usize> {
        self.levels.iter().skip(1).map(|l| l.keys.len()).collect()
    }

    /// The symbol of a letter; `None` for a character that ends a run.
    fn id(&self, c: char) -> Option<u8> {
        if c == ' ' || c == '▁' {
            return Some(SPACE);
        }
        self.ids.get(&c).copied()
    }

    fn step(&self, state: LetterState, id: u8) -> LetterState {
        if id == BREAK {
            return LetterState::START;
        }
        let keep = self.order - 1;
        let symbols = low((state.symbols() << BITS) | id as u64, keep);
        LetterState(key((state.len() + 1).min(keep), symbols))
    }

    fn ln_p(&self, state: LetterState, id: u8) -> f32 {
        let mut p = self.uniform;
        for k in 0..=state.len() {
            let context = low(state.symbols(), k);
            let Some(i) = self.levels[k].find(key(k, context)) else {
                break;
            };
            let (total, types) = (self.levels[k].total[i], self.levels[k].types[i]);
            if total == 0 {
                break;
            }
            let count = self.levels[k + 1]
                .find(key(k + 1, (context << BITS) | id as u64))
                .map_or(0, |j| self.levels[k + 1].counts[j]);
            p = (count as f32 + types as f32 * p) / (total as f32 + types as f32);
        }
        p.ln()
    }

    /// What `c` is after `state`: a symbol to score, or nothing to score and the state to go
    /// on from (a space at the start of a run or after a space; a character that is not one
    /// of the model's letters, which starts a new run).
    fn symbol(&self, state: LetterState, c: char) -> Result<u8, LetterState> {
        match self.id(c) {
            Some(SPACE) if state == LetterState::START => Err(state),
            Some(SPACE) if low(state.symbols(), 1) == SPACE as u64 => Err(state),
            Some(id) => Ok(id),
            None => Err(LetterState::START),
        }
    }

    /// ln P(`c` | the letters before it) and the state after it. Characters that are not
    /// scored cost nothing.
    pub fn score(&self, state: LetterState, c: char) -> (f32, LetterState) {
        match self.symbol(state, c) {
            Ok(id) => (self.ln_p(state, id), self.step(state, id)),
            Err(next) => (0.0, next),
        }
    }

    /// ln P of the letters of `text` and how many were scored.
    pub fn text_logp(&self, text: &str) -> (f32, u32) {
        let mut state = LetterState::START;
        let (mut total, mut n) = (0.0, 0);
        for c in text.chars() {
            n += u32::from(self.symbol(state, c).is_ok());
            let (p, next) = self.score(state, c);
            total += p;
            state = next;
        }
        (total, n)
    }

    pub fn save(&self, path: &Path) -> Result<(), LmError> {
        let io = |e| LmError::Io(path.display().to_string(), e);
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).map_err(io)?);
        let mut put = |b: &[u8]| f.write_all(b);
        put(MAGIC).map_err(io)?;
        put(&(self.order as u32).to_le_bytes()).map_err(io)?;
        let letters: String = self.letters.iter().collect();
        put(&(letters.len() as u32).to_le_bytes()).map_err(io)?;
        put(letters.as_bytes()).map_err(io)?;
        for level in &self.levels[1..] {
            put(&(level.keys.len() as u64).to_le_bytes()).map_err(io)?;
            for k in &level.keys {
                put(&k.to_le_bytes()).map_err(io)?;
            }
            for c in &level.counts {
                put(&c.to_le_bytes()).map_err(io)?;
            }
        }
        f.flush().map_err(io)
    }

    pub fn load(path: &Path) -> Result<Self, LmError> {
        let io = |e| LmError::Io(path.display().to_string(), e);
        let bad = |what: &str| LmError::Format(path.display().to_string(), what.to_string());
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|mut f| f.read_to_end(&mut bytes))
            .map_err(io)?;
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], LmError> {
            let s = bytes
                .get(at..at + n)
                .ok_or_else(|| bad("file is cut short"))?;
            at += n;
            Ok(s)
        };
        if take(8)? != MAGIC {
            return Err(bad("not a letter model"));
        }
        let u32_of = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let order = u32_of(take(4)?) as usize;
        if !(2..=MAX_ORDER).contains(&order) {
            return Err(bad("unsupported n-gram length"));
        }
        let n = u32_of(take(4)?) as usize;
        let letters: Vec<char> = std::str::from_utf8(take(n)?)
            .map_err(|_| bad("letters are not UTF-8"))?
            .chars()
            .collect();
        let mut levels = vec![Level::default()];
        for _ in 0..order {
            let b = take(8)?;
            let n = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as usize;
            let keys = take(8 * n)?
                .chunks_exact(8)
                .map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
                .collect();
            let counts = take(4 * n)?.chunks_exact(4).map(u32_of).collect();
            levels.push(Level {
                keys,
                counts,
                ..Default::default()
            });
        }
        Ok(Self::assemble(order, letters, levels))
    }

    /// Fills in what is derived: the letter index and each context's continuation statistics.
    fn assemble(order: usize, letters: Vec<char>, mut levels: Vec<Level>) -> Self {
        levels[0] = Level {
            keys: vec![key(0, 0)],
            counts: vec![0],
            ..Default::default()
        };
        for n in 0..order {
            let (head, tail) = levels.split_at_mut(n + 1);
            let (context, next) = (&mut head[n], &tail[0]);
            context.total = vec![0; context.keys.len()];
            context.types = vec![0; context.keys.len()];
            // Both are sorted, and dropping the last symbol of a key keeps the order.
            let mut i = 0;
            for (k, &c) in next.keys.iter().zip(&next.counts) {
                let parent = key(n, low(*k, n + 1) >> BITS);
                while i < context.keys.len() && context.keys[i] < parent {
                    i += 1;
                }
                if i < context.keys.len() && context.keys[i] == parent {
                    context.total[i] = context.total[i].saturating_add(c);
                    context.types[i] += 1;
                }
            }
        }
        let ids = letters
            .iter()
            .enumerate()
            .map(|(i, &c)| (c, i as u8 + 2))
            .collect();
        // The letters, the space and the break.
        let uniform = 1.0 / (letters.len() as f32 + 2.0);
        Self {
            order,
            letters,
            ids,
            levels,
            uniform,
        }
    }

    /// Builds a model from a text corpus, one sentence per line.
    pub fn build(
        corpus: &Path,
        cfg: &LetterBuildConfig,
    ) -> Result<(Self, LetterBuildReport), LmError> {
        let io = |e| LmError::Io(corpus.display().to_string(), e);
        let order = cfg.order.clamp(2, MAX_ORDER);
        // Pass 1: the text as characters, runs separated by '\0'.
        let file =
            std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(corpus).map_err(io)?);
        let mut text: Vec<char> = Vec::new();
        let mut freq: HashMap<char, u64> = HashMap::new();
        let mut read = 0u64;
        for line in file.lines() {
            let line = line.map_err(io)?;
            read += line.len() as u64 + 1;
            for c in model_letters(&line).chars() {
                let c = if c.is_whitespace() {
                    ' '
                } else if is_letter(c) {
                    *freq.entry(c).or_insert(0) += 1;
                    c
                } else {
                    '\0'
                };
                text.push(c);
            }
            text.push('\0');
            if cfg.max_bytes > 0 && read >= cfg.max_bytes {
                break;
            }
        }
        // The alphabet: letters that make up at least two in a million, the most frequent
        // first if there are too many.
        let all: u64 = freq.values().sum();
        let mut letters: Vec<(char, u64)> = freq
            .into_iter()
            .filter(|&(_, n)| n as f64 >= 2e-6 * all as f64)
            .collect();
        letters.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        letters.truncate(MAX_LETTERS);
        let mut letters: Vec<char> = letters.into_iter().map(|l| l.0).collect();
        letters.sort_unstable();
        let ids: HashMap<char, u8> = letters
            .iter()
            .enumerate()
            .map(|(i, &c)| (c, i as u8 + 2))
            .collect();
        // Symbols: a break first, no space after a break, no repeated space or break.
        let mut symbols: Vec<u8> = Vec::with_capacity(text.len() + 1);
        symbols.push(BREAK);
        for c in text {
            let id = if c == ' ' {
                SPACE
            } else {
                ids.get(&c).copied().unwrap_or(BREAK)
            };
            let last = *symbols.last().expect("starts with a break");
            if (id == SPACE && (last == BREAK || last == SPACE)) || (id == BREAK && last == BREAK) {
                continue;
            }
            symbols.push(id);
        }
        // Pass 2: count n-grams of each length (a break only in first place).
        let mut levels = vec![Level::default()];
        for n in 1..=order {
            let mut keys: Vec<u64> = Vec::with_capacity(symbols.len());
            let mut packed = 0u64;
            // Symbols since the last break, the break itself counted.
            let mut run = 0usize;
            for &s in &symbols {
                if s == BREAK {
                    run = 1;
                    packed = 0;
                } else {
                    run += 1;
                    packed = low((packed << BITS) | s as u64, n);
                }
                // The break is counted alone (it is the context of a run's first letter) and
                // in first place of longer n-grams, nowhere else.
                if run >= n && (s != BREAK || n == 1) {
                    keys.push(key(n, packed));
                }
            }
            keys.sort_unstable();
            let floor = if n >= 4 { cfg.min_count.max(1) } else { 1 };
            let mut level = Level::default();
            let mut i = 0;
            while i < keys.len() {
                let mut j = i + 1;
                while j < keys.len() && keys[j] == keys[i] {
                    j += 1;
                }
                let count = (j - i).min(u32::MAX as usize) as u32;
                if count >= floor {
                    level.keys.push(keys[i]);
                    level.counts.push(count);
                }
                i = j;
            }
            levels.push(level);
        }
        let model = Self::assemble(order, letters, levels);
        let report = LetterBuildReport {
            letters: model.letters.len(),
            symbols: symbols.len() as u64,
            sizes: model.sizes(),
        };
        Ok((model, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus(lines: &[&str]) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "sd-letters-{}-{}.txt",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::write(&p, lines.join("\n")).expect("write corpus");
        p
    }

    fn model(lines: &[&str], order: usize) -> LetterLm {
        let p = corpus(lines);
        let cfg = LetterBuildConfig {
            order,
            min_count: 1,
            max_bytes: 0,
        };
        let (m, _) = LetterLm::build(&p, &cfg).expect("build");
        let _ = std::fs::remove_file(&p);
        m
    }

    #[test]
    fn probabilities_of_the_next_letter_sum_to_one() {
        let m = model(&["कमल कम है", "कल कमल आया, कब?", "नमक कम"], 4);
        let mut state = LetterState::START;
        for c in "कम".chars() {
            state = m.score(state, c).1;
        }
        // Over the letters, the space and the end of the run.
        let mut sum = m.ln_p(state, BREAK).exp();
        for &c in m.letters().iter().chain(std::iter::once(&' ')) {
            sum += m.score(state, c).0.exp();
        }
        assert!((sum - 1.0).abs() < 1e-4, "{sum}");
    }

    #[test]
    fn the_longest_context_is_used() {
        // Sixteen different letters: after any of them the next one is certain, so every
        // longer context halves what is left to certainty. Four more letters of context
        // (4-grams against 8-grams, the longest there is) leave a sixteenth.
        let line = "अबकदइफगहजलमनपरसट";
        let (short, long) = (model(&[line], 4), model(&[line], MAX_ORDER));
        let p_after_nine = |m: &LetterLm| {
            let mut state = LetterState::START;
            for c in line.chars().take(9) {
                state = m.score(state, c).1;
            }
            m.score(state, line.chars().nth(9).expect("sixteen letters"))
                .0
                .exp()
        };
        let (p4, p8) = (p_after_nine(&short), p_after_nine(&long));
        assert!(((1.0 - p8) - (1.0 - p4) / 16.0).abs() < 1e-5, "{p4} {p8}");
    }

    #[test]
    fn seen_spellings_and_word_breaks_score_higher() {
        let m = model(
            &[
                "यह कमल का फूल है",
                "कमल का फूल लाल है",
                "वह फूल कमल का है",
                "कमल का रंग लाल है",
            ],
            5,
        );
        let score = |t: &str| m.text_logp(t).0;
        assert!(score("कमल का फूल") > score("कलम का फूल"));
        // The space is a symbol like any other: a missing one costs.
        assert!(score("कमल का फूल") > score("कमलका फूल"));
        // Punctuation and digits end a run and cost nothing themselves.
        assert_eq!(m.text_logp("कमल").1, 3);
        assert_eq!(m.text_logp("कमल 12, कमल").1, 7);
    }

    #[test]
    fn roundtrips_through_a_file() {
        let m = model(&["കേരളം മലയാളം", "മലയാളം കേരളം ആണ്"], 4);
        let p = std::env::temp_dir().join(format!("sd-letters-{}.bin", std::process::id()));
        m.save(&p).expect("save");
        let back = LetterLm::load(&p).expect("load");
        let _ = std::fs::remove_file(&p);
        assert_eq!(back.order(), 4);
        assert_eq!(back.sizes(), m.sizes());
        let t = "മലയാളം കേരളം";
        assert_eq!(back.text_logp(t), m.text_logp(t));
    }

    #[test]
    fn corpus_text_is_rewritten_into_the_letters_the_models_write() {
        // Zero-width non-joiner inside a Telugu loanword.
        assert_eq!(model_letters("సాఫ్ట్\u{200C}వేర్"), "సాఫ్ట్వేర్");
        // Malayalam chillu written as consonant + virama + joiner.
        assert_eq!(model_letters("അവര\u{0D4D}\u{200D}"), "അവർ");
        assert_eq!(model_letters("ഗൂഗിള\u{0D4D}\u{200D}"), "ഗൂഗിൾ");
        // Bengali khanda ta and Marathi eyelash ra written with a joiner.
        assert_eq!(model_letters("হঠাত\u{09CD}\u{200D}"), "হঠাৎ");
        assert_eq!(model_letters("दुसर\u{094D}\u{200D}या"), "दुसऱ\u{094D}या");
    }
}
