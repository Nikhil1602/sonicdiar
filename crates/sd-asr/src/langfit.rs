//! Which language a multilingual CTC model heard, from its frame probabilities.
//!
//! IndicConformer has one output per (language, token) pair and a shared blank. It was trained
//! with each utterance's own language selected, so nothing taught it to push the other
//! languages' tokens down: a language's plain share of the probability mass is a weak signal
//! (on Gujarati speech, Gujarati holds about 0.26 of it and the other ten languages 0.07 each),
//! and on a 1 to 2 second sentence it picks the wrong language four times in ten.
//!
//! Five measurements per language say much more, and all of them come from the frames the
//! encoder has already produced:
//!
//! * `share`: the language's share of the non-blank mass (the old signal);
//! * `vote`: frame by frame, how the language's best token compares with every language's best
//!   token, in the log domain, so that many weak frames add up;
//! * `joint`: the probability the model gives, among all languages, to the tokens this
//!   language's own decoding emits;
//! * `confidence` and `path`: how sure the language's own decoding is, at the emitted tokens
//!   and over all frames. A language that does not fit the sounds hesitates.
//!
//! [`WEIGHTS`] combines them. They were fitted on 760 windows of 1.3, 2 and 3 seconds cut from
//! FLEURS (24 clips for each of the 11 languages), Hindi and Urdu counted as one spoken
//! language. Cross-validated by clip, the right language among the eleven went from 58 % to
//! 72 % at 1.3 s, 78 % to 93 % at 2 s, 81 % to 93 % at 3 s and 98.5 % to 99.6 % on whole
//! clips (docs/language-identification.md).

/// One language's fit to an utterance.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LanguageFit {
    /// Share of the non-blank probability mass, among the scored languages.
    pub share: f32,
    /// Mean over the frames, weighted by their non-blank mass, of
    /// ln(best token of this language / sum of every language's best token).
    pub vote: f32,
    /// Mean probability, over the whole vocabulary, of the tokens this language's greedy
    /// decoding emits; 0 when it emits none.
    pub joint: f32,
    /// Mean probability, within this language's own tokens and the blank, of the emitted
    /// tokens; 0 when none is emitted.
    pub confidence: f32,
    /// Mean over all frames of ln(probability of the best token or blank) within this
    /// language's own tokens and the blank.
    pub path: f32,
}

/// Weights of [`LanguageFit::score`], in the order ln share, vote, ln joint, confidence, path.
pub const WEIGHTS: [f32; 5] = [0.93, 1.06, 0.53, 6.0, 8.66];

const SHARE_FLOOR: f32 = 1e-4;
const TOKEN_FLOOR: f32 = 1e-3;

impl LanguageFit {
    /// The larger, the better the language explains the utterance. Comparable between the
    /// languages of one utterance only.
    pub fn score(&self) -> f32 {
        WEIGHTS[0] * (self.share + SHARE_FLOOR).ln()
            + WEIGHTS[1] * self.vote
            + WEIGHTS[2] * (self.joint + TOKEN_FLOOR).ln()
            + WEIGHTS[3] * self.confidence
            + WEIGHTS[4] * self.path
    }
}

/// Fits of several languages to one utterance.
///
/// `data` holds `vocab` log-probabilities (or logits) per frame over the model's whole output;
/// `blank` is the shared blank's position; `tokens[i]` lists language i's positions, blank
/// excluded. The shares and votes are relative to the languages given, so pass every language
/// the model knows and choose among the candidates afterwards.
pub fn language_fits(
    data: &[f32],
    vocab: usize,
    blank: usize,
    tokens: &[&[usize]],
) -> Vec<LanguageFit> {
    let n = tokens.len();
    let frames = data.len().checked_div(vocab).unwrap_or(0);
    if frames == 0 || n == 0 {
        return vec![LanguageFit::default(); n];
    }
    const NONE: usize = usize::MAX;
    let mut mass = vec![0.0f64; n];
    let mut vote = vec![0.0f64; n];
    let mut joint = vec![0.0f64; n];
    let mut confidence = vec![0.0f64; n];
    let mut path = vec![0.0f64; n];
    let mut emitted = vec![0usize; n];
    let mut previous = vec![NONE; n];
    let mut weight_sum = 0.0f64;
    let mut best = vec![0.0f64; n];
    let mut own = vec![0.0f64; n];
    for f in data.chunks_exact(vocab) {
        let max = f.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let total: f64 = f.iter().map(|&v| ((v - max) as f64).exp()).sum();
        let p = |k: usize| ((f[k] - max) as f64).exp() / total;
        let p_blank = p(blank);
        let mut frame_mass = 0.0f64;
        for (i, toks) in tokens.iter().enumerate() {
            let (mut sum, mut top, mut arg) = (0.0f64, 0.0f64, NONE);
            for &k in toks.iter() {
                let v = p(k);
                sum += v;
                if v > top {
                    top = v;
                    arg = k;
                }
            }
            own[i] = sum;
            best[i] = top;
            frame_mass += sum;
            // This language's own greedy decoding of the frame: its tokens and the blank.
            let within = sum + p_blank;
            let (choice, p_choice) = if arg != NONE && top >= p_blank {
                (arg, top)
            } else {
                (NONE, p_blank)
            };
            let sure = if within > 0.0 { p_choice / within } else { 1.0 };
            path[i] += sure.max(f64::MIN_POSITIVE).ln();
            if choice != NONE && choice != previous[i] {
                emitted[i] += 1;
                confidence[i] += sure;
                joint[i] += top;
            }
            previous[i] = choice;
        }
        let floor = TOKEN_FLOOR as f64;
        let all: f64 = best.iter().map(|b| b + floor).sum();
        for i in 0..n {
            mass[i] += own[i];
            vote[i] += frame_mass * ((best[i] + floor) / all).ln();
        }
        weight_sum += frame_mass;
    }
    let total_mass: f64 = mass.iter().sum();
    (0..n)
        .map(|i| {
            let per_token = |sum: f64| {
                if emitted[i] > 0 {
                    (sum / emitted[i] as f64) as f32
                } else {
                    0.0
                }
            };
            LanguageFit {
                share: if total_mass > 0.0 {
                    (mass[i] / total_mass) as f32
                } else {
                    1.0 / n as f32
                },
                vote: if weight_sum > 0.0 {
                    (vote[i] / weight_sum) as f32
                } else {
                    (1.0 / n as f32).ln()
                },
                joint: per_token(joint[i]),
                confidence: per_token(confidence[i]),
                path: (path[i] / frames as f64) as f32,
            }
        })
        .collect()
}

/// Scores to probabilities (softmax); empty in, empty out.
pub fn posterior(scores: &[f32]) -> Vec<f32> {
    let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let e: Vec<f64> = scores.iter().map(|&s| ((s - max) as f64).exp()).collect();
    let sum: f64 = e.iter().sum();
    e.iter().map(|v| (v / sum) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two languages with two tokens each (positions 0-1 and 2-3) and the blank at 4.
    const A: [usize; 2] = [0, 1];
    const B: [usize; 2] = [2, 3];

    fn frames(rows: &[[f32; 5]]) -> Vec<f32> {
        rows.iter().flat_map(|r| r.map(f32::ln)).collect()
    }

    /// The numbers below were computed with the Python reference used for the fit
    /// (target/eval/lid-lab): the two must agree, or the weights mean nothing here.
    #[test]
    fn matches_the_reference_implementation() {
        let data = frames(&[
            [0.50, 0.05, 0.20, 0.05, 0.20],
            [0.45, 0.05, 0.25, 0.05, 0.20],
            [0.02, 0.02, 0.02, 0.02, 0.92],
            [0.05, 0.40, 0.05, 0.30, 0.20],
            [0.01, 0.01, 0.01, 0.01, 0.96],
            [0.30, 0.10, 0.35, 0.05, 0.20],
        ]);
        let fits = language_fits(&data, 5, 4, &[&A, &B]);
        let want = [
            LanguageFit {
                share: 0.590_361,
                vote: -0.534_138,
                joint: 0.4,
                confidence: 0.594_017,
                path: -0.348_189,
            },
            LanguageFit {
                share: 0.409_639,
                vote: -0.927_509,
                joint: 0.283_333,
                confidence: 0.524_411,
                path: -0.452_065,
            },
        ];
        for (got, want) in fits.iter().zip(&want) {
            for (g, w) in [
                (got.share, want.share),
                (got.vote, want.vote),
                (got.joint, want.joint),
                (got.confidence, want.confidence),
                (got.path, want.path),
            ] {
                assert!((g - w).abs() < 2e-5, "{got:?} is not {want:?}");
            }
        }
        let scores: Vec<f32> = fits.iter().map(LanguageFit::score).collect();
        assert!((scores[0] - (-0.991_68)).abs() < 1e-3, "{scores:?}");
        assert!((scores[1] - (-3.247_89)).abs() < 1e-3, "{scores:?}");
        let p = posterior(&scores);
        assert!((p[0] - 0.905_18).abs() < 1e-3, "{p:?}");
    }

    #[test]
    fn repeated_tokens_are_emitted_once_and_blank_frames_never() {
        // A's first token on two frames in a row, then the blank, then the same token again.
        let data = frames(&[
            [0.6, 0.1, 0.05, 0.05, 0.2],
            [0.7, 0.1, 0.05, 0.05, 0.1],
            [0.02, 0.02, 0.02, 0.02, 0.92],
            [0.5, 0.1, 0.1, 0.1, 0.2],
        ]);
        let a = language_fits(&data, 5, 4, &[&A, &B])[0];
        // Emitted at frames 0 and 3: joint is the mean of 0.6 and 0.5.
        assert!((a.joint - 0.55).abs() < 1e-5, "{a:?}");
    }

    #[test]
    fn a_language_that_explains_the_sounds_wins_clearly() {
        // Language A is sure on every speech frame; B gets a smaller, spread share.
        let data = frames(&[
            [0.70, 0.02, 0.10, 0.08, 0.10],
            [0.02, 0.72, 0.08, 0.08, 0.10],
            [0.68, 0.02, 0.10, 0.10, 0.10],
            [0.01, 0.01, 0.01, 0.01, 0.96],
        ]);
        let fits = language_fits(&data, 5, 4, &[&A, &B]);
        let p = posterior(&[fits[0].score(), fits[1].score()]);
        assert!(fits[0].share < 0.85, "the plain share is modest: {fits:?}");
        assert!(p[0] > 0.99, "the combined score is not: {p:?}");
    }

    #[test]
    fn nothing_to_score_is_not_an_error() {
        assert!(
            language_fits(&[], 5, 4, &[&A, &B])
                .iter()
                .all(|f| *f == LanguageFit::default())
        );
        assert!(language_fits(&[0.0; 5], 5, 4, &[]).is_empty());
        assert!(posterior(&[]).is_empty());
        // Only blank: every language is equally (un)likely.
        let silent = frames(&[[1e-9, 1e-9, 1e-9, 1e-9, 1.0]]);
        let fits = language_fits(&silent, 5, 4, &[&A, &B]);
        assert_eq!(fits[0].score(), fits[1].score());
    }
}
