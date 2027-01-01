//! Engines behind one interface, and the per-language routing between them.

use std::sync::Arc;

use crate::lang::Language;
use crate::{AsrError, Result, Transcript};

/// A speech recognizer for some set of languages.
pub trait Recognizer: Send + Sync {
    fn name(&self) -> &str;
    fn supports(&self, language: Language) -> bool;
    /// Transcribes 16 kHz mono audio in `language`.
    fn transcribe(&self, pcm: &[f32], language: Language) -> Result<Transcript>;
}

/// Spoken-language identification over a set of allowed languages.
pub trait LanguageDetector: Send + Sync {
    /// Probabilities over the allowed languages it can identify, highest first.
    fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>>;

    /// True when the utterance is unmistakably in one of this detector's own languages, so
    /// that a cascade need not ask its other stage. Default: never.
    fn unmistakable(&self, _pcm: &[f32]) -> Result<bool> {
        Ok(false)
    }

    /// A cheap guess for text that is about to be replaced (partial results): the likeliest
    /// allowed language among those this detector tells apart cheaply, and how sure it is of
    /// its best language overall. `None`: it has nothing cheaper than [`Self::detect`].
    fn glance(&self, _pcm: &[f32], _allowed: &[Language]) -> Result<Option<(Language, f32)>> {
        Ok(None)
    }

    /// The rule fitted to this detector as the first stage of a [`CascadeDetector`]. `None`:
    /// [`GroupRule::default`].
    fn group_rule(&self) -> Option<GroupRule> {
        None
    }
}

/// Chooses the engine for each language: the first engine in `preference` order that supports
/// it. The order is set from measured accuracy (docs/m3-report.md); for now Whisper only.
#[derive(Clone, Default)]
pub struct Router {
    engines: Vec<Arc<dyn Recognizer>>,
    /// Per-language override: engine names tried first for that language.
    overrides: Vec<(Language, Vec<String>)>,
}

impl Router {
    pub fn new(engines: Vec<Arc<dyn Recognizer>>) -> Self {
        Self {
            engines,
            overrides: Vec::new(),
        }
    }

    /// Tries `engines` (by name) first for `language`.
    pub fn prefer(mut self, language: Language, engines: &[&str]) -> Self {
        self.overrides
            .push((language, engines.iter().map(|s| s.to_string()).collect()));
        self
    }

    pub fn pick(&self, language: Language) -> Option<&Arc<dyn Recognizer>> {
        let preferred = self
            .overrides
            .iter()
            .filter(|(l, _)| *l == language)
            .flat_map(|(_, names)| names.iter())
            .filter_map(|n| self.engines.iter().find(|e| e.name() == n));
        preferred
            .chain(self.engines.iter())
            .find(|e| e.supports(language))
    }

    /// Languages at least one engine supports.
    pub fn supported(&self) -> Vec<Language> {
        Language::ALL
            .into_iter()
            .filter(|l| self.engines.iter().any(|e| e.supports(*l)))
            .collect()
    }

    pub fn transcribe(&self, pcm: &[f32], language: Language) -> Result<Transcript> {
        self.pick(language)
            .ok_or(AsrError::Unsupported(language))?
            .transcribe(pcm, language)
    }
}

#[cfg(feature = "whisper")]
impl Recognizer for crate::whisper::WhisperEngine {
    fn name(&self) -> &str {
        "whisper"
    }
    fn supports(&self, language: Language) -> bool {
        language.whisper_code().is_some()
    }
    fn transcribe(&self, pcm: &[f32], language: Language) -> Result<Transcript> {
        crate::whisper::WhisperEngine::transcribe(
            self,
            pcm,
            crate::lang::LanguageChoice::Fixed(language),
            &[language],
        )
    }
}

#[cfg(feature = "whisper")]
impl LanguageDetector for crate::whisper::WhisperEngine {
    fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
        self.detect_language(pcm, allowed)
    }

    /// `small` is less sure of a short sentence than the large model the default rule was
    /// fitted on, so it has its own.
    fn group_rule(&self) -> Option<GroupRule> {
        self.is_small().then_some(GroupRule::WHISPER_SMALL)
    }
}

#[cfg(feature = "indic")]
impl Recognizer for crate::indic::IndicConformer {
    fn name(&self) -> &str {
        "indicconformer"
    }
    fn supports(&self, language: Language) -> bool {
        self.languages().contains(&language)
    }
    fn transcribe(&self, pcm: &[f32], language: Language) -> Result<Transcript> {
        crate::indic::IndicConformer::transcribe(self, pcm, language)
    }
}

#[cfg(feature = "indic")]
impl LanguageDetector for crate::indic::IndicConformer {
    /// The model's probabilities, with those of one spoken language written two ways (Hindi
    /// and Urdu) added on the language Auto writes ([`crate::auto::SAME_SPEECH`]): the model
    /// splits such speech evenly between the two, and half a share must not lose to a
    /// neighbour such as Punjabi.
    fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
        let mut probs = crate::indic::IndicConformer::detect(self, pcm, allowed)?;
        crate::auto::fold_same_speech(&mut probs);
        Ok(probs)
    }

    fn unmistakable(&self, pcm: &[f32]) -> Result<bool> {
        crate::indic::IndicConformer::unmistakable(self, pcm)
    }

    fn glance(&self, pcm: &[f32], allowed: &[Language]) -> Result<Option<(Language, f32)>> {
        let all = LanguageDetector::detect(self, pcm, &self.languages())?;
        let sure = all.first().map_or(0.0, |p| p.1);
        Ok(all
            .iter()
            .find(|(l, _)| allowed.contains(l))
            .map(|&(l, _)| (l, sure)))
    }
}

/// Two-stage language identification for Auto over two kinds of language: a `refined` group
/// that `second` tells apart (the Indian languages, by IndicConformer) and the rest, which
/// `first` tells apart (English, Chinese, Spanish and French, by Whisper).
///
/// The decision that matters is the first one: is the sentence in a group language at all?
/// Neither stage can answer alone. On whole FLEURS clips Whisper gives an Indian language
/// some share, but on the 1 to 3 second sentences of a live conversation it hears Gujarati or
/// Hindi as English, Chinese or Spanish more often than not (its Indian share is under 0.2
/// for 57 % of 1.3 s windows and 26 % of 2 s windows), and IndicConformer will write any
/// sound in an Indian script. Together they do answer ([`GroupRule`]): the sentence then
/// goes to the group's languages by `second`, or to the others by `first`.
///
/// Each stage runs only if it has something to decide: with only group languages allowed,
/// the second stage alone; with none, the first alone.
pub struct CascadeDetector {
    first: Arc<dyn LanguageDetector>,
    second: Arc<dyn LanguageDetector>,
    refined: Vec<Language>,
    pub rule: GroupRule,
}

/// Evidence that a sentence is in one of the group's languages, as a logistic model of three
/// numbers the two stages give:
///
/// * the share `first` gives the group, among every language it knows (it is about zero for
///   speech outside the group: never above 0.003 in 90 English, Spanish, French and Chinese
///   windows, so any real share counts for a lot);
/// * how unsure `first` is of its best language outside the group (it is sure of real
///   English: 0.96 or more in 19 windows of 20; Indian speech it mishears leaves it torn);
/// * how sure `second` is of its best language (it hesitates between its languages on
///   speech that is none of them);
/// * the share `first` gives languages outside the group other than English. Only the rule of
///   Whisper `small` counts it: `small` takes some short Indian sentences for Chinese.
///
/// Fitted on 314 FLEURS windows of 1.3 to 3 s and 24 windows of Indian-accented English;
/// cross-validated by clip it kept 92 %, 99 % and 99 % of Indian-language windows (1.3, 2 and
/// 3 s) and every other window, where the previous rule (group share of at least 0.2) kept
/// 43 %, 74 % and 81 % (docs/language-identification.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupRule {
    /// Weight of log10(group share by `first`).
    pub group_share: f32,
    /// Weight of log10(1 - `first`'s best probability outside the group).
    pub first_unsure: f32,
    /// Weight of `second`'s best probability.
    pub second_sure: f32,
    /// Weight of `first`'s share for languages outside the group other than English.
    pub first_foreign: f32,
    /// Added to the evidence. The fit gave 2.85; 0.75 more loses no English window in the
    /// measurements and suits sessions that allow Indian languages at all.
    pub bias: f32,
}

impl Default for GroupRule {
    fn default() -> Self {
        Self {
            group_share: 0.75,
            first_unsure: 1.37,
            second_sure: 1.64,
            first_foreign: 0.0,
            bias: 3.6,
        }
    }
}

impl GroupRule {
    /// The rule when `first` is Whisper `small`. `small` gives short English more Indian share
    /// than the large model does, above all English with an Indian accent (a median of 0.10 in
    /// 2 s windows), so the default rule sends most of it to the Indian languages. What tells
    /// the two apart is how sure `small` is of English. When it is sure of Chinese, that says
    /// less: it hears Chinese in short Gujarati and Hindi.
    ///
    /// Fitted at the window of `small`'s guess (`whisper::SMALL_DETECT_MARGIN`) on
    /// 1.3 to 3 s of FLEURS (804 windows), English meetings (149), English with an Indian
    /// accent (128, one person) and sentences of live sessions (84). The fit gave a bias of
    /// 0.84; 0.25 more keeps Indian speech of 2 s and longer as it was
    /// (docs/language-identification.md).
    pub const WHISPER_SMALL: Self = Self {
        group_share: 1.43,
        first_unsure: 2.21,
        second_sure: 3.29,
        first_foreign: 3.16,
        bias: 1.09,
    };

    const FLOOR: f32 = 1e-4;

    /// Probability that the sentence is in a group language.
    pub fn group_probability(
        &self,
        group_share: f32,
        best_outside: f32,
        second_best: f32,
        foreign_share: f32,
    ) -> f32 {
        let z = self.group_share * (group_share.max(0.0) + Self::FLOOR).log10()
            + self.first_unsure * ((1.0 - best_outside).max(0.0) + Self::FLOOR).log10()
            + self.second_sure * second_best
            + self.first_foreign * foreign_share
            + self.bias;
        1.0 / (1.0 + (-z).exp())
    }
}

impl CascadeDetector {
    pub fn new(
        first: Arc<dyn LanguageDetector>,
        second: Arc<dyn LanguageDetector>,
        refined: Vec<Language>,
    ) -> Self {
        Self {
            rule: first.group_rule().unwrap_or_default(),
            first,
            second,
            refined,
        }
    }

    /// Moves the decision towards the group's languages (positive) or away from them.
    pub fn lean(mut self, towards_group: f32) -> Self {
        self.rule.bias += towards_group;
        self
    }
}

impl LanguageDetector for CascadeDetector {
    fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
        let in_refined = |l: &Language| self.refined.contains(l);
        let group: Vec<Language> = allowed.iter().copied().filter(in_refined).collect();
        if group.is_empty() {
            return self.first.detect(pcm, allowed);
        }
        // The second stage scores every group language whatever the candidates are, so one
        // call serves both the group decision and the choice within the group.
        let second = self.second.detect(pcm, &self.refined)?;
        let within: Vec<(Language, f32)> = {
            let kept: Vec<(Language, f32)> = second
                .iter()
                .copied()
                .filter(|(l, _)| group.contains(l))
                .collect();
            let sum: f32 = kept.iter().map(|p| p.1).sum();
            if sum > 0.0 {
                kept.into_iter().map(|(l, p)| (l, p / sum)).collect()
            } else {
                Vec::new()
            }
        };
        if within.is_empty() {
            return self.first.detect(pcm, allowed);
        }
        if group.len() == allowed.len() {
            return Ok(within);
        }
        // Unmistakably a group language: the first stage is not asked. Whisper's language
        // guess runs its encoder, which is a good part of transcribing a short sentence.
        if self.second.unmistakable(pcm)? {
            return Ok(within);
        }
        // The first stage is asked about every language, not only the allowed ones: the rule
        // was fitted on its probabilities over all of them.
        let first = self.first.detect(pcm, &Language::ALL)?;
        let outside: Vec<(Language, f32)> = first
            .iter()
            .copied()
            .filter(|(l, _)| !in_refined(l) && allowed.contains(l))
            .collect();
        let outside_sum: f32 = outside.iter().map(|p| p.1).sum();
        if first.is_empty() || outside_sum <= 0.0 {
            return Ok(within);
        }
        let group_share: f32 = first
            .iter()
            .filter(|(l, _)| in_refined(l))
            .map(|p| p.1)
            .sum();
        let best_outside = first
            .iter()
            .filter(|(l, _)| !in_refined(l))
            .map(|p| p.1)
            .fold(0.0f32, f32::max);
        let second_best = second.iter().map(|p| p.1).fold(0.0f32, f32::max);
        let foreign_share: f32 = first
            .iter()
            .filter(|(l, _)| !in_refined(l) && *l != Language::English)
            .map(|p| p.1)
            .sum();
        let p_group =
            self.rule
                .group_probability(group_share, best_outside, second_best, foreign_share);
        let mut out: Vec<(Language, f32)> = within
            .into_iter()
            .map(|(l, p)| (l, p * p_group))
            .chain(
                outside
                    .into_iter()
                    .map(|(l, p)| (l, p / outside_sum * (1.0 - p_group))),
            )
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(out)
    }

    /// The second stage alone: cheap (its encoder pass is reused if the text is then decoded
    /// in one of its languages), and enough for a partial result.
    fn glance(&self, pcm: &[f32], allowed: &[Language]) -> Result<Option<(Language, f32)>> {
        let second = self.second.detect(pcm, &self.refined)?;
        let sure = second.first().map_or(0.0, |p| p.1);
        Ok(second
            .iter()
            .find(|(l, _)| allowed.contains(l))
            .map(|&(l, _)| (l, sure)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str, Vec<Language>);
    impl Recognizer for Fake {
        fn name(&self) -> &str {
            self.0
        }
        fn supports(&self, l: Language) -> bool {
            self.1.contains(&l)
        }
        fn transcribe(&self, _: &[f32], language: Language) -> Result<Transcript> {
            Ok(Transcript {
                text: self.0.into(),
                language,
                language_probs: vec![],
                segments: vec![],
                words: vec![],
            })
        }
    }

    #[test]
    fn routes_by_support_and_preference() {
        use Language::*;
        let whisper: Arc<dyn Recognizer> = Arc::new(Fake("whisper", vec![English, Hindi]));
        let indic: Arc<dyn Recognizer> = Arc::new(Fake("indic", vec![Hindi, Odia]));
        let r = Router::new(vec![whisper, indic]);
        assert_eq!(r.pick(English).unwrap().name(), "whisper");
        assert_eq!(r.pick(Odia).unwrap().name(), "indic");
        assert_eq!(
            r.pick(Hindi).unwrap().name(),
            "whisper",
            "first supporting engine"
        );
        let r = r.prefer(Hindi, &["indic"]);
        assert_eq!(r.pick(Hindi).unwrap().name(), "indic");
        assert!(r.pick(Tamil).is_none());
        assert_eq!(r.supported(), vec![English, Hindi, Odia]);
        assert!(matches!(
            r.transcribe(&[], Tamil),
            Err(AsrError::Unsupported(Tamil))
        ));
        assert_eq!(r.transcribe(&[], Odia).unwrap().text, "indic");
    }

    struct FixedLid(Vec<(Language, f32)>);
    impl LanguageDetector for FixedLid {
        fn detect(&self, _: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
            let mut v: Vec<(Language, f32)> = self
                .0
                .iter()
                .copied()
                .filter(|(l, _)| allowed.contains(l))
                .collect();
            let sum: f32 = v.iter().map(|p| p.1).sum();
            v.iter_mut().for_each(|p| p.1 /= sum.max(f32::MIN_POSITIVE));
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            Ok(v)
        }
    }

    /// A detector that counts how often it is asked; "unmistakable" when its best
    /// probability is 0.99 or more.
    struct Counting(std::sync::atomic::AtomicUsize, FixedLid);
    impl Counting {
        fn new(probs: Vec<(Language, f32)>) -> Arc<Self> {
            Arc::new(Self(Default::default(), FixedLid(probs)))
        }
        fn calls(&self) -> usize {
            self.0.load(std::sync::atomic::Ordering::Relaxed)
        }
    }
    impl LanguageDetector for Counting {
        fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.1.detect(pcm, allowed)
        }
        fn unmistakable(&self, _: &[f32]) -> Result<bool> {
            Ok(self.1.0.iter().any(|p| p.1 >= 0.99))
        }
    }

    use Language::*;
    const INDIAN: [Language; 4] = [Hindi, Gujarati, Marathi, Odia];

    fn cascade(
        first: Vec<(Language, f32)>,
        second: Vec<(Language, f32)>,
    ) -> (CascadeDetector, Arc<Counting>, Arc<Counting>) {
        let (first, second) = (Counting::new(first), Counting::new(second));
        let c = CascadeDetector::new(first.clone(), second.clone(), INDIAN.to_vec());
        (c, first, second)
    }

    fn top(c: &CascadeDetector, allowed: &[Language]) -> (Language, f32) {
        let out = c.detect(&[], allowed).unwrap();
        let sum: f32 = out.iter().map(|p| p.1).sum();
        assert!((sum - 1.0).abs() < 1e-4, "probabilities sum to 1: {out:?}");
        assert!(out.iter().all(|(l, _)| allowed.contains(l)), "{out:?}");
        out[0]
    }

    /// The case the old rule lost: a short Gujarati sentence. Whisper hears no Indian language
    /// in it (measured on a live recording: Chinese 0.78, Spanish 0.11, English 0.07) and
    /// IndicConformer is sure of Gujarati.
    #[test]
    fn a_short_indian_sentence_the_first_stage_mishears_stays_indian() {
        let (c, _, _) = cascade(
            vec![
                (Chinese, 0.78),
                (Spanish, 0.11),
                (English, 0.07),
                (French, 0.04),
            ],
            vec![(Gujarati, 0.97), (Hindi, 0.02), (Marathi, 0.01)],
        );
        let all = [
            English, Chinese, Spanish, French, Hindi, Gujarati, Marathi, Odia,
        ];
        let (lang, p) = top(&c, &all);
        assert_eq!(lang, Gujarati);
        assert!(p > 0.7, "{p}");
    }

    /// Real English: Whisper is sure of it and IndicConformer hesitates between its languages.
    #[test]
    fn clear_english_stays_english() {
        let (c, _, _) = cascade(
            vec![(English, 0.999), (Spanish, 0.001)],
            vec![(Marathi, 0.35), (Hindi, 0.3), (Gujarati, 0.2), (Odia, 0.15)],
        );
        let (lang, p) = top(&c, &[English, Hindi, Gujarati]);
        assert_eq!(lang, English);
        assert!(p > 0.9, "{p}");
    }

    /// Whisper sure of English against an IndicConformer that is sure of Hindi (Hindi with
    /// English words does this): by default the first stage keeps it, and a lean towards the
    /// group hands it to the second.
    #[test]
    fn the_lean_decides_a_sentence_that_could_be_either() {
        let first = vec![(English, 0.995), (Chinese, 0.005)];
        let second = vec![(Hindi, 0.9), (Gujarati, 0.05), (Marathi, 0.05)];
        let (c, _, _) = cascade(first.clone(), second.clone());
        assert_eq!(top(&c, &[English, Hindi, Gujarati]).0, English);
        let (c, _, _) = cascade(first, second);
        assert_eq!(top(&c.lean(1.5), &[English, Hindi, Gujarati]).0, Hindi);
    }

    /// English with an Indian accent, 2 s, as Whisper `small` and IndicConformer hear it
    /// (measured): the rule of the large model takes it for Hindi, the one of `small` does not.
    #[test]
    fn a_first_stage_brings_its_own_rule() {
        struct Small(FixedLid);
        impl LanguageDetector for Small {
            fn detect(&self, pcm: &[f32], allowed: &[Language]) -> Result<Vec<(Language, f32)>> {
                self.0.detect(pcm, allowed)
            }
            fn group_rule(&self) -> Option<GroupRule> {
                Some(GroupRule::WHISPER_SMALL)
            }
        }
        let small = |first: &[(Language, f32)], second: &[(Language, f32)]| {
            CascadeDetector::new(
                Arc::new(Small(FixedLid(first.to_vec()))),
                Arc::new(FixedLid(second.to_vec())),
                INDIAN.to_vec(),
            )
        };
        let heard = [(English, 0.83), (Hindi, 0.13), (Marathi, 0.04)];
        let read = [
            (Hindi, 0.32),
            (Gujarati, 0.27),
            (Marathi, 0.22),
            (Odia, 0.19),
        ];
        let (large, _, _) = cascade(heard.to_vec(), read.to_vec());
        assert_eq!(top(&large, &[English, Hindi, Gujarati]).0, Hindi);
        let c = small(&heard, &read);
        assert_eq!(top(&c, &[English, Hindi, Gujarati]).0, English);
        // Hindi that `small` half hears as English is still Hindi.
        let c = small(
            &[(English, 0.4), (Hindi, 0.6)],
            &[(Hindi, 0.8), (Gujarati, 0.2)],
        );
        assert_eq!(top(&c, &[English, Hindi, Gujarati]).0, Hindi);
        // A short Gujarati sentence that `small` takes for Chinese (measured), and Chinese.
        let gujarati = [(Gujarati, 0.95), (Hindi, 0.05)];
        let c = small(
            &[(Chinese, 0.96), (Hindi, 0.03), (English, 0.01)],
            &gujarati,
        );
        assert_eq!(top(&c, &[English, Chinese, Hindi, Gujarati]).0, Gujarati);
        let c = small(&[(Chinese, 0.999), (English, 0.001)], &read);
        assert_eq!(top(&c, &[English, Chinese, Hindi, Gujarati]).0, Chinese);
        // The lean is added to the rule in use.
        let c = small(&heard, &read).lean(1.5);
        assert_eq!(c.rule.bias, GroupRule::WHISPER_SMALL.bias + 1.5);
        assert_eq!(top(&c, &[English, Hindi, Gujarati]).0, Hindi);
    }

    #[test]
    fn any_real_group_share_from_the_first_stage_counts() {
        // Whisper splits between English and Hindi; IndicConformer says Gujarati.
        let (c, _, _) = cascade(
            vec![(English, 0.55), (Hindi, 0.4), (Urdu, 0.05)],
            vec![(Gujarati, 0.6), (Hindi, 0.4)],
        );
        let (lang, p) = top(&c, &[English, Hindi, Gujarati, Odia]);
        assert_eq!(
            lang, Gujarati,
            "the group by both stages, the language by the second"
        );
        assert!(p > 0.5, "{p}");
    }

    #[test]
    fn the_rule_follows_its_three_inputs() {
        let r = GroupRule::default();
        let base = r.group_probability(0.0, 0.97, 0.6, 0.0);
        assert!(
            r.group_probability(0.05, 0.97, 0.6, 0.0) > base,
            "group share"
        );
        assert!(
            r.group_probability(0.0, 0.7, 0.6, 0.0) > base,
            "first stage unsure"
        );
        assert!(
            r.group_probability(0.0, 0.97, 0.95, 0.0) > base,
            "second stage sure"
        );
        // The fitted numbers: sure English with a hesitant second stage, and the reverse.
        assert!(r.group_probability(0.0, 0.999, 0.35, 0.0) < 0.15);
        assert!(r.group_probability(0.0, 0.7, 0.97, 0.0) > 0.75);
        assert!(r.group_probability(0.5, 0.45, 0.9, 0.0) > 0.97);
    }

    #[test]
    fn only_group_languages_allowed_skips_the_first_stage() {
        let (c, first, second) = cascade(
            vec![(English, 0.9), (Hindi, 0.1)],
            vec![(Gujarati, 0.5), (Hindi, 0.3), (Marathi, 0.2)],
        );
        let out = c.detect(&[], &[Hindi, Gujarati]).unwrap();
        assert_eq!(out[0].0, Gujarati);
        assert!(
            (out[0].1 - 0.625).abs() < 1e-4,
            "renormalized over the two: {out:?}"
        );
        assert_eq!(first.calls(), 0);
        assert_eq!(second.calls(), 1);
    }

    #[test]
    fn no_group_language_allowed_skips_the_second_stage() {
        let (c, first, second) = cascade(
            vec![(English, 0.6), (French, 0.3), (Hindi, 0.1)],
            vec![(Hindi, 1.0)],
        );
        let out = c.detect(&[], &[English, French]).unwrap();
        assert_eq!(out[0].0, English);
        assert_eq!((first.calls(), second.calls()), (1, 0));
    }

    #[test]
    fn a_narrow_list_is_judged_on_every_language_the_stages_know() {
        // English and Hindi allowed. Whisper hears Chinese (0.8): it is unsure of English,
        // and the second stage is sure of Gujarati, a language that is not allowed. The
        // sentence is Indian; of the allowed languages that leaves Hindi.
        let (c, first, second) = cascade(
            vec![(Chinese, 0.8), (English, 0.2)],
            vec![(Gujarati, 0.9), (Hindi, 0.1)],
        );
        let (lang, _) = top(&c, &[English, Hindi]);
        assert_eq!(lang, Hindi);
        assert_eq!((first.calls(), second.calls()), (1, 1));
    }

    #[test]
    fn a_group_language_the_first_stage_cannot_identify_stays_reachable() {
        // Whisper has no Odia: the second stage finds it.
        let (c, _, _) = cascade(
            vec![(Hindi, 0.5), (English, 0.3), (Chinese, 0.2)],
            vec![(Odia, 0.9), (Hindi, 0.1)],
        );
        assert_eq!(top(&c, &[English, Hindi, Odia]).0, Odia);
    }

    #[test]
    fn an_unmistakable_group_sentence_does_not_cost_the_first_stage() {
        let (c, first, second) = cascade(
            vec![(English, 0.9), (Hindi, 0.1)],
            vec![(Gujarati, 0.995), (Hindi, 0.005)],
        );
        let (lang, p) = top(&c, &[English, Hindi, Gujarati]);
        assert_eq!(lang, Gujarati);
        assert!(p > 0.99);
        assert_eq!(first.calls(), 0, "Whisper is not asked");
        assert_eq!(second.calls(), 1);
    }

    #[test]
    fn a_glance_asks_only_the_second_stage() {
        let (c, first, second) = cascade(
            vec![(English, 1.0)],
            vec![(Gujarati, 0.7), (Hindi, 0.2), (Marathi, 0.1)],
        );
        // Gujarati is not allowed: the best allowed one, with the stage's own certainty.
        assert_eq!(
            c.glance(&[], &[English, Hindi]).unwrap(),
            Some((Hindi, 0.7))
        );
        assert_eq!(c.glance(&[], &[English, French]).unwrap(), None);
        assert_eq!((first.calls(), second.calls()), (0, 2));
    }

    #[test]
    fn a_second_stage_without_an_answer_leaves_the_first() {
        let (c, _, _) = cascade(vec![(English, 0.7), (Hindi, 0.3)], vec![]);
        assert_eq!(top(&c, &[English, Hindi]).0, English);
    }
}
