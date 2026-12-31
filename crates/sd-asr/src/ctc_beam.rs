//! CTC prefix beam search with optional word n-gram language-model fusion.
//!
//! Hypotheses are prefixes of collapsed token sequences, each with the probability of ending
//! in blank and in non-blank (the standard CTC prefix search). Tokens are SentencePiece
//! pieces; a piece starting with `▁` begins a new word, and when a word is complete it is
//! scored by the language model: `alpha · ln P(word | previous two words) + beta`, plus
//! `unk_penalty` if the word is not in the model's vocabulary. The final word and the end of
//! the sentence are scored when decoding ends.
//!
//! A letter model ([`crate::letters`]) can be fused as well. It scores every letter as its
//! piece is added, the space before a new word included:
//! `letters · (ln P(letter | previous letters) + letter_bonus)`. It gives words outside the
//! vocabulary a graded score where the word model has only a flat penalty.
//!
//! Because a word is scored only when it ends, a hypothesis that keeps a word open (gluing
//! the next word on) would postpone its cost and push correct hypotheses out of the beam.
//! The unknown-word penalty is therefore applied as soon as the open word can no longer
//! become a vocabulary word (prefix check), not when it ends.
//!
//! Words the application lists ([`crate::custom`]) count as vocabulary words. While the open
//! word is the beginning of a listed word the hypothesis holds `custom_bonus` for each of its
//! letters. When the word ends it keeps the bonus of the longest listed word it begins with
//! (the whole of it, if it is a listed word) and gives back the rest. A word that begins with
//! a listed word is not charged as unknown either, so an ending may follow a listed word.

use std::collections::HashMap;

use crate::custom::CustomWords;
use crate::letters::{LetterLm, LetterState};
use crate::lm::{EOS, LmState, NgramLm, UNK};
use crate::metrics::normalize;

const LN10: f32 = std::f32::consts::LN_10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamConfig {
    pub beam: usize,
    /// Per frame, tokens more than this many nats below the best are not expanded.
    pub token_prune: f32,
    /// At most this many tokens are expanded per frame.
    pub max_tokens: usize,
    /// Language-model weight.
    pub alpha: f32,
    /// Bonus per word (counters the LM's preference for fewer words).
    pub beta: f32,
    /// Added (nats) when a word is outside the LM vocabulary.
    pub unk_penalty: f32,
    /// Letter-model weight (0: the letter model is not used).
    pub letters: f32,
    /// Bonus per letter in nats, before the weight (counters the letter model's preference
    /// for shorter text).
    pub letter_bonus: f32,
    /// Bonus in nats for each letter of a word the application listed ([`crate::custom`]).
    /// Tuned on FLEURS dev with the letter-model setting: 1.0 writes 82% of the listed words
    /// that the word model does not know (52% without a list), and 1,000 listed words that
    /// nobody says cost 0.2 points of word error. 1.5 writes 86% of them and costs 0.7
    /// points (docs/custom-words.md).
    pub custom_bonus: f32,
}

/// Defaults for IndicConformer with a word model and a letter model per language, tuned as
/// one setting for all 11 languages on FLEURS dev (100 clips each): the best of the settings
/// tried, with its neighbours within 0.2 points. The letter model takes over part of the word
/// model's work, so the word model weighs half of what it does alone and an unknown word
/// costs less ([`BeamConfig::words_only`]). The test set was used only to report the result
/// (docs/error-rate.md).
impl Default for BeamConfig {
    fn default() -> Self {
        Self {
            beam: 32,
            token_prune: 8.0,
            max_tokens: 12,
            alpha: 0.1,
            beta: 0.25,
            unk_penalty: -2.0,
            letters: 0.2,
            letter_bonus: 1.0,
            custom_bonus: 1.0,
        }
    }
}

/// The models the search combines with the speech model's scores. Each is optional.
#[derive(Clone, Copy, Default)]
pub struct Fusion<'a> {
    pub words: Option<&'a NgramLm>,
    pub letters: Option<&'a LetterLm>,
    pub custom: Option<&'a CustomWords>,
}

impl BeamConfig {
    /// Defaults for a word model without a letter model: weight 0.2, bonus 0.5 and penalty −5
    /// were at or near the best setting for almost every language on FLEURS dev
    /// (docs/m3-report.md). The default weights above, used without a letter model, are 0.5
    /// points worse than these.
    pub fn words_only() -> Self {
        Self {
            alpha: 0.2,
            beta: 0.5,
            unk_penalty: -5.0,
            letters: 0.0,
            letter_bonus: 0.0,
            ..Self::default()
        }
    }
}

#[derive(Clone)]
struct Beam {
    tokens: Vec<(u16, u32)>,
    hash: u64,
    last: Option<u16>,
    pb: f32,
    pnb: f32,
    lm: f32,
    /// The parts of `lm`: summed log10 probability, words scored and unknown words.
    raw: LmRaw,
    state: LmState,
    partial: String,
    /// The open word is already known not to be a vocabulary word (penalty applied).
    oov: bool,
    letters: LetterState,
    /// The bonus held for the open word while it is the beginning of a listed word.
    credit: f32,
    /// The part of `credit` that the open word keeps whatever follows: the bonus of a listed
    /// word it begins with.
    earned: f32,
}

/// What the language model said about a hypothesis, before weighting.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LmRaw {
    /// Sum of log10 P(word | previous two), the end of the sentence included.
    pub logp: f32,
    pub words: u32,
    /// Words outside the model's vocabulary.
    pub unknown: u32,
    /// Sum of ln P(letter | previous letters) from the letter model, and the letters scored.
    pub letter_logp: f32,
    pub letters: u32,
}

/// One hypothesis of [`decode_nbest`].
#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis {
    /// (token, frame, frame + 1)
    pub path: Vec<(usize, usize, usize)>,
    /// ln P(tokens | audio), summed over the alignments the search kept.
    pub acoustic: f32,
    /// The language-model part of the score as the search weighted it.
    pub lm: f32,
    pub raw: LmRaw,
}

fn lse(a: f32, b: f32) -> f32 {
    if a == f32::NEG_INFINITY {
        return b;
    }
    if b == f32::NEG_INFINITY {
        return a;
    }
    let m = a.max(b);
    m + ((a - m).exp() + (b - m).exp()).ln()
}

fn extend_hash(h: u64, tok: u16) -> u64 {
    (h ^ (tok as u64 + 1)).wrapping_mul(0x0000_0100_0000_01b3)
}

/// Scores completed words of `text` (normalized like the LM's training text).
fn score_words(
    fusion: &Fusion,
    cfg: &BeamConfig,
    state: LmState,
    text: &str,
    unk_already_penalized: bool,
    raw: &mut LmRaw,
) -> (f32, LmState) {
    let Some(lm) = fusion.words else {
        let n = normalize(text).split(' ').filter(|w| !w.is_empty()).count();
        raw.words += n as u32;
        return (cfg.beta * n as f32, state);
    };
    let mut st = state;
    let mut total = 0.0;
    for w in normalize(text).split(' ').filter(|w| !w.is_empty()) {
        let id = lm.id(w);
        let (p, s) = lm.score(st, id);
        total += cfg.alpha * p * LN10 + cfg.beta;
        raw.logp += p;
        raw.words += 1;
        if id == UNK {
            raw.unknown += 1;
            if !unk_already_penalized && !fusion.custom.is_some_and(|c| c.contains(w)) {
                total += cfg.unk_penalty;
            }
        }
        st = s;
    }
    (total, st)
}

/// The bonus a hypothesis held for the word `text` and has not earned: all of it, unless the
/// word is a listed word.
fn unearned(custom: Option<&CustomWords>, text: &str, credit: f32) -> f32 {
    match custom {
        Some(c) if credit != 0.0 && !c.contains(&normalize(text)) => credit,
        _ => 0.0,
    }
}

/// Decodes `frames` frames of per-token log-probabilities (natural log, one row of
/// `pieces.len()` values per frame, from `logp(t)`). Returns the path as (token, frame,
/// frame + 1).
pub fn decode<'a>(
    frames: usize,
    logp: impl Fn(usize) -> &'a [f32],
    blank: usize,
    pieces: &[String],
    fusion: &Fusion,
    cfg: &BeamConfig,
) -> Vec<(usize, usize, usize)> {
    decode_nbest(frames, logp, blank, pieces, fusion, cfg)
        .into_iter()
        .next()
        .map(|h| h.path)
        .unwrap_or_default()
}

/// As [`decode`], but every hypothesis the search ends with (at most `cfg.beam`), best
/// first, each with its acoustic and language-model scores (for rescoring with a second
/// model).
pub fn decode_nbest<'a>(
    frames: usize,
    logp: impl Fn(usize) -> &'a [f32],
    blank: usize,
    pieces: &[String],
    fusion: &Fusion,
    cfg: &BeamConfig,
) -> Vec<Hypothesis> {
    let lm = fusion.words;
    let letters = fusion.letters.filter(|_| cfg.letters != 0.0);
    let custom = fusion
        .custom
        .filter(|c| !c.is_empty() && cfg.custom_bonus != 0.0);
    let fusion = &Fusion {
        words: lm,
        letters,
        custom,
    };
    // Hypotheses share most of their text: each (letters so far, next letter) is scored once.
    let mut letter_scores: HashMap<(LetterState, char), (f32, LetterState)> = HashMap::new();
    let mut beams = vec![Beam {
        tokens: Vec::new(),
        hash: 0xcbf2_9ce4_8422_2325,
        last: None,
        pb: 0.0,
        pnb: f32::NEG_INFINITY,
        lm: 0.0,
        raw: LmRaw::default(),
        state: LmState::START,
        partial: String::new(),
        oov: false,
        letters: LetterState::START,
        credit: 0.0,
        earned: 0.0,
    }];
    let mut cands: Vec<(usize, f32)> = Vec::with_capacity(pieces.len());
    for t in 0..frames {
        let lp = logp(t);
        let best = lp.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        cands.clear();
        cands.extend(
            lp.iter()
                .enumerate()
                .filter(|&(i, &v)| i != blank && v >= best - cfg.token_prune)
                .map(|(i, &v)| (i, v)),
        );
        cands.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        cands.truncate(cfg.max_tokens);

        let mut next: HashMap<u64, Beam> = HashMap::with_capacity(beams.len() * 4);
        let same = |b: &Beam| Beam {
            pb: f32::NEG_INFINITY,
            pnb: f32::NEG_INFINITY,
            ..b.clone()
        };
        for b in &beams {
            let total = lse(b.pb, b.pnb);
            let e = next.entry(b.hash).or_insert_with(|| same(b));
            e.pb = lse(e.pb, total + lp[blank]);
            for &(c, lpc) in &cands {
                let c16 = c as u16;
                let from = if b.last == Some(c16) {
                    // A repeated token without a blank in between collapses into the prefix.
                    let e = next.entry(b.hash).or_insert_with(|| same(b));
                    e.pnb = lse(e.pnb, b.pnb + lpc);
                    b.pb
                } else {
                    total
                };
                if from == f32::NEG_INFINITY {
                    continue;
                }
                let score = from + lpc;
                let h = extend_hash(b.hash, c16);
                if let Some(e) = next.get_mut(&h) {
                    e.pnb = lse(e.pnb, score);
                    continue;
                }
                let piece = &pieces[c];
                let mut nb = Beam {
                    tokens: b.tokens.clone(),
                    hash: h,
                    last: Some(c16),
                    pb: f32::NEG_INFINITY,
                    pnb: score,
                    lm: b.lm,
                    raw: b.raw,
                    state: b.state,
                    partial: b.partial.clone(),
                    oov: b.oov,
                    letters: b.letters,
                    credit: b.credit,
                    earned: b.earned,
                };
                nb.tokens.push((c16, t as u32));
                if piece == "<unk>" {
                    // Kept in the path for alignment, never in the text.
                } else {
                    if let Some(rest) = piece.strip_prefix('▁') {
                        if !nb.partial.is_empty() {
                            let (s, st) = score_words(
                                fusion,
                                cfg,
                                nb.state,
                                &nb.partial,
                                nb.oov || nb.earned != 0.0,
                                &mut nb.raw,
                            );
                            nb.lm += s - unearned(custom, &nb.partial, nb.credit - nb.earned);
                            nb.state = st;
                        }
                        nb.credit = 0.0;
                        nb.earned = 0.0;
                        nb.partial = rest.to_string();
                        nb.oov = false;
                    } else {
                        nb.partial.push_str(piece);
                    }
                    let open = match (lm, custom) {
                        _ if nb.partial.is_empty() => None,
                        (None, None) => None,
                        (Some(_), None) if nb.oov => None,
                        _ => Some(normalize(&nb.partial)),
                    };
                    if let Some(open) = &open {
                        let listed = custom.is_some_and(|c| c.is_prefix(open));
                        if let Some(c) = custom {
                            // What the word keeps whatever follows: the bonus of the longest
                            // listed word it begins with.
                            nb.earned = cfg.custom_bonus * c.base_letters(open) as f32;
                            let held = match listed {
                                true => cfg.custom_bonus * open.chars().count() as f32,
                                false => nb.earned,
                            };
                            nb.lm += held - nb.credit;
                            nb.credit = held;
                        }
                        if let Some(lm) = lm
                            && !nb.oov
                            && !listed
                            && nb.earned == 0.0
                            && !lm.is_prefix(open)
                        {
                            nb.lm += cfg.unk_penalty;
                            nb.oov = true;
                        }
                    }
                    if let Some(model) = letters {
                        for ch in piece.chars() {
                            let (p, state) = *letter_scores
                                .entry((nb.letters, ch))
                                .or_insert_with(|| model.score(nb.letters, ch));
                            nb.letters = state;
                            // A scored letter never has probability one.
                            if p != 0.0 {
                                nb.lm += cfg.letters * (p + cfg.letter_bonus);
                                nb.raw.letter_logp += p;
                                nb.raw.letters += 1;
                            }
                        }
                    }
                }
                next.insert(h, nb);
            }
        }
        let mut v: Vec<Beam> = next.into_values().collect();
        v.sort_unstable_by(|a, b| (lse(b.pb, b.pnb) + b.lm).total_cmp(&(lse(a.pb, a.pnb) + a.lm)));
        v.truncate(cfg.beam);
        beams = v;
    }
    // Score the last word and the end of the sentence.
    let mut done: Vec<(f32, Hypothesis)> = beams
        .iter()
        .map(|b| {
            let mut raw = b.raw;
            let known = b.oov || b.earned != 0.0;
            let (s, st) = score_words(fusion, cfg, b.state, &b.partial, known, &mut raw);
            let eos = lm.map_or(0.0, |lm| lm.score(st, EOS).0);
            raw.logp += eos;
            let acoustic = lse(b.pb, b.pnb);
            let lm_score = b.lm + s + cfg.alpha * eos * LN10
                - unearned(custom, &b.partial, b.credit - b.earned);
            (
                acoustic + lm_score,
                Hypothesis {
                    path: b
                        .tokens
                        .iter()
                        .map(|&(tok, f)| (tok as usize, f as usize, f as usize + 1))
                        .collect(),
                    acoustic,
                    lm: lm_score,
                    raw,
                },
            )
        })
        .collect();
    done.sort_by(|a, b| b.0.total_cmp(&a.0));
    done.into_iter().map(|d| d.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces() -> Vec<String> {
        ["▁a", "b", "▁c", "<blank>"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    /// Frames as probabilities over [▁a, b, ▁c, blank].
    fn run(frames: &[[f32; 4]], cfg: &BeamConfig) -> Vec<usize> {
        let rows: Vec<Vec<f32>> = frames
            .iter()
            .map(|f| f.iter().map(|p| p.max(1e-9).ln()).collect())
            .collect();
        decode(
            rows.len(),
            |t| &rows[t],
            3,
            &pieces(),
            &Fusion::default(),
            cfg,
        )
        .into_iter()
        .map(|p| p.0)
        .collect()
    }

    #[test]
    fn collapses_repeats_and_keeps_tokens_separated_by_blank() {
        let cfg = BeamConfig {
            beta: 0.0,
            ..Default::default()
        };
        // a a blank a -> "a a"
        let f = [
            [0.9, 0.0, 0.0, 0.1],
            [0.9, 0.0, 0.0, 0.1],
            [0.0, 0.0, 0.0, 1.0],
            [0.9, 0.0, 0.0, 0.1],
        ];
        assert_eq!(run(&f, &cfg), vec![0, 0]);
        // a a -> "a"
        assert_eq!(run(&f[..2], &cfg), vec![0]);
    }

    /// Probabilities over [▁क, म, ल, blank]: "क", then twice a near tie that leans to "कलम".
    fn kalam() -> Vec<Vec<f32>> {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.45, 0.55, 0.0],
            [0.0, 0.55, 0.45, 0.0],
        ]
        .iter()
        .map(|f| f.iter().map(|p: &f32| p.max(1e-9).ln()).collect())
        .collect()
    }

    fn text(path: &[(usize, usize, usize)], pieces: &[String]) -> String {
        path.iter().map(|p| pieces[p.0].as_str()).collect()
    }

    #[test]
    fn the_letter_model_decides_a_near_tie() {
        let pieces: Vec<String> = ["▁क", "म", "ल", "<blank>"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let corpus = std::env::temp_dir().join(format!("sd-beam-{}.txt", std::process::id()));
        std::fs::write(&corpus, "कमल का फूल\nकमल कमल\nवह कमल है\n").expect("write corpus");
        let build = crate::letters::LetterBuildConfig {
            order: 4,
            min_count: 1,
            max_bytes: 0,
        };
        let (letters, _) = LetterLm::build(&corpus, &build).expect("build");
        let _ = std::fs::remove_file(&corpus);
        let rows = kalam();
        let run = |cfg: &BeamConfig| {
            let fusion = Fusion {
                letters: Some(&letters),
                ..Default::default()
            };
            let path = decode(rows.len(), |t| &rows[t], 3, &pieces, &fusion, cfg);
            text(&path, &pieces)
        };
        let without = BeamConfig {
            letters: 0.0,
            ..Default::default()
        };
        assert_eq!(run(&without), "▁कलम");
        let with = BeamConfig {
            letters: 1.0,
            ..Default::default()
        };
        assert_eq!(run(&with), "▁कमल");
    }

    /// The best text of `rows` over `pieces` (blank last) with `list` given to the search and
    /// `bonus` for each letter of a listed word.
    fn with_list(
        rows: &[Vec<f32>],
        pieces: &[&str],
        list: &[&str],
        lm: Option<&NgramLm>,
        bonus: f32,
    ) -> String {
        let pieces: Vec<String> = pieces.iter().map(|s| s.to_string()).collect();
        let custom = CustomWords::new(list);
        let fusion = Fusion {
            words: lm,
            custom: Some(&custom),
            ..Default::default()
        };
        let cfg = BeamConfig {
            alpha: 0.0,
            beta: 0.0,
            letters: 0.0,
            custom_bonus: bonus,
            ..Default::default()
        };
        let path = decode(
            rows.len(),
            |t| &rows[t],
            pieces.len() - 1,
            &pieces,
            &fusion,
            &cfg,
        );
        text(&path, &pieces)
    }

    #[test]
    fn a_listed_word_wins_a_near_tie_and_a_word_that_only_begins_like_one_does_not() {
        let pieces = ["▁क", "म", "ल", "<blank>"];
        let rows = kalam();
        assert_eq!(with_list(&rows, &pieces, &[], None, 1.0), "▁कलम");
        assert_eq!(with_list(&rows, &pieces, &["कमल"], None, 1.0), "▁कमल");
        // "कमल" begins like the listed word and is not it: the bonus it held is given back.
        assert_eq!(with_list(&rows, &pieces, &["कमला"], None, 1.0), "▁कलम");
        // A word in another script changes nothing.
        assert_eq!(with_list(&rows, &pieces, &["કમલ"], None, 1.0), "▁कलम");
    }

    #[test]
    fn an_ending_may_follow_a_listed_word() {
        let pieces = ["▁राम", "ने", "<blank>"];
        let rows: Vec<Vec<f32>> = [[1.0f32, 0.0, 0.0], [0.0, 0.6, 0.4]]
            .iter()
            .map(|f| f.iter().map(|p| p.max(1e-9).ln()).collect())
            .collect();
        assert_eq!(with_list(&rows, &pieces, &[], None, 1.0), "▁रामने");
        // The listed word must not cut the spoken word short.
        assert_eq!(with_list(&rows, &pieces, &["राम"], None, 1.0), "▁रामने");
        assert_eq!(with_list(&rows, &pieces, &["रामने"], None, 1.0), "▁रामने");
    }

    #[test]
    fn a_listed_word_is_not_charged_as_unknown() {
        let corpus = std::env::temp_dir().join(format!("sd-beam-words-{}.txt", std::process::id()));
        std::fs::write(&corpus, "कलम है\nकलम कलम है\n").expect("write corpus");
        let build = crate::lm::BuildConfig {
            order: 3,
            vocab: 10,
            min_count: 1,
        };
        let (lm, _) = crate::lm::build(&corpus, &build).expect("build");
        let _ = std::fs::remove_file(&corpus);
        // The sound favours "कमल", which the word model does not know. The bonus is too small
        // to pay for an unknown word.
        let pieces = ["▁क", "म", "ल", "<blank>"];
        let rows: Vec<Vec<f32>> = [
            [1.0f32, 0.0, 0.0, 0.0],
            [0.0, 0.55, 0.45, 0.0],
            [0.0, 0.45, 0.55, 0.0],
        ]
        .iter()
        .map(|f| f.iter().map(|p| p.max(1e-9).ln()).collect())
        .collect();
        assert_eq!(with_list(&rows, &pieces, &[], None, 1.0), "▁कमल");
        assert_eq!(with_list(&rows, &pieces, &[], Some(&lm), 0.1), "▁कलम");
        assert_eq!(with_list(&rows, &pieces, &["कमल"], Some(&lm), 0.1), "▁कमल");
        assert_eq!(with_list(&rows, &pieces, &["कमला"], Some(&lm), 0.1), "▁कलम");
    }

    #[test]
    fn nbest_is_sorted_and_begins_with_the_best() {
        let pieces: Vec<String> = ["▁क", "म", "ल", "<blank>"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows = kalam();
        let cfg = BeamConfig::words_only();
        let all = decode_nbest(
            rows.len(),
            |t| &rows[t],
            3,
            &pieces,
            &Fusion::default(),
            &cfg,
        );
        let texts: Vec<String> = all.iter().map(|h| text(&h.path, &pieces)).collect();
        // 0.55·0.55; then "कम" and "कल" (the repeat collapsed) at 0.45·0.55 each; then
        // 0.45·0.45. Whatever follows goes through a token of probability 1e-9.
        assert_eq!(texts[0], "▁कलम");
        assert_eq!(texts[3], "▁कमल", "{texts:?}");
        assert!(texts.len() <= cfg.beam, "{texts:?}");
        for pair in all.windows(2) {
            assert!(pair[0].acoustic + pair[0].lm >= pair[1].acoustic + pair[1].lm);
        }
        let best = decode(
            rows.len(),
            |t| &rows[t],
            3,
            &pieces,
            &Fusion::default(),
            &cfg,
        );
        assert_eq!(best, all[0].path);
    }

    #[test]
    fn sums_paths_that_greedy_decoding_misses() {
        // Greedy picks blank in every frame (0.4 > 0.3), but "b" via its three paths
        // (b-, -b, bb) has probability 0.3*0.4 + 0.4*0.3 + 0.3*0.3 = 0.33 > blank-blank 0.16.
        let cfg = BeamConfig {
            beta: 0.0,
            ..Default::default()
        };
        let f = [[0.0, 0.3, 0.3, 0.4], [0.0, 0.3, 0.3, 0.4]];
        let out = run(&f, &cfg);
        assert_eq!(out.len(), 1, "{out:?}");
    }
}
