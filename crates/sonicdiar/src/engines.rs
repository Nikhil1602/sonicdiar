//! Speech recognition engines behind one router: Whisper (English, Chinese, Spanish, French,
//! and the Indian languages when IndicConformer is not loaded) and IndicConformer (11 Indian
//! languages), with the matching language detector for Auto.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sd_asr::ctc_beam::BeamConfig;
use sd_asr::indic::{Decoding, IndicConfig, IndicConformer, IndicLm};
use sd_asr::router::CascadeDetector;
use sd_asr::whisper::{WhisperConfig, WhisperEngine};
use sd_asr::{Language, LanguageDetector, Recognizer, Router};

use crate::{Error, Result};

/// IndicConformer decoding options.
#[derive(Debug, Clone)]
pub struct IndicOptions {
    /// Load the encoder with 8-bit weights, `encoder.int8.onnx` (`sd_asr::indic::Encoder`).
    pub compact: bool,
    pub decoding: Decoding,
    /// Directory of word language models `<code>.bin`: CTC decoding then uses beam search with
    /// the model of the language, where one exists.
    pub lm: Option<PathBuf>,
    pub lm_beam: usize,
    /// Word-model weight, bonus per word and unknown-word penalty. None: the measured
    /// setting, which differs with and without a letter model (`BeamConfig`).
    pub lm_alpha: Option<f32>,
    pub lm_beta: Option<f32>,
    pub lm_unk: Option<f32>,
    /// Weight of the letter models `<code>.letters.bin` in the same directory (0: not used)
    /// and their bonus per letter. None: the measured setting.
    pub lm_letters: Option<f32>,
    pub lm_letter_bonus: Option<f32>,
    /// Write spoken numbers as digits where a verified number table exists.
    pub numbers_as_digits: bool,
    /// Write the English words of a sentence in an Indian language in English letters
    /// (`sd_asr::latin`).
    pub english_as_english: bool,
    /// Names and terms the session expects, in the script of the language they are spoken
    /// in (`sd_asr::custom`), and the bonus for each letter of one (None: the measured
    /// setting). Used where the language has a word model.
    pub custom_words: Vec<String>,
    pub custom_bonus: Option<f32>,
    /// Auto with both engines: added to the evidence that a sentence is in an Indian language
    /// (`sd_asr::router::GroupRule`). 0 is the measured balance; a positive lean writes a
    /// sentence that could be either in the Indian language.
    pub auto_lean: f32,
}

impl Default for IndicOptions {
    fn default() -> Self {
        Self {
            compact: false,
            decoding: Decoding::Ctc,
            lm: None,
            lm_beam: 32,
            lm_alpha: None,
            lm_beta: None,
            lm_unk: None,
            lm_letters: None,
            lm_letter_bonus: None,
            numbers_as_digits: true,
            english_as_english: false,
            custom_words: Vec::new(),
            custom_bonus: None,
            auto_lean: 0.0,
        }
    }
}

/// Whisper decoding options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhisperOptions {
    /// Beam size (1: greedy, the fastest).
    pub beam: usize,
    pub gpu: bool,
    pub gpu_device: i32,
    /// Transcription encodes the utterance plus this many 20 ms frames instead of the full
    /// 30 s window; `None`: the full window. Models whose results mostly need the full window
    /// anyway (large-v3-turbo) stop shortening it by themselves (see `sd_asr::whisper`).
    pub ctx_margin: Option<u32>,
    /// Language detection encodes at most this many 20 ms frames; 0: the full 30 s.
    pub detect_ctx: u32,
    /// Language detection encodes the utterance plus this many 20 ms frames, up to
    /// `detect_ctx`; `None`: what is right for the model.
    pub detect_margin: Option<u32>,
}

impl WhisperOptions {
    /// Whisper's original encoder window: the full 30 s for transcription and detection.
    pub fn full_window(self) -> Self {
        Self {
            ctx_margin: None,
            detect_ctx: 0,
            detect_margin: None,
            ..self
        }
    }
}

/// The encoder windows were measured on FLEURS (CPU, Auto, docs/asr-speed.md): 2.6 s of margin
/// and a 10 s detection window made `small` 2.1x faster and large-v3-turbo 1.2-1.7x faster,
/// with the same accuracy and language identification as the full window.
impl Default for WhisperOptions {
    fn default() -> Self {
        Self {
            beam: 1,
            gpu: false,
            gpu_device: 0,
            ctx_margin: Some(128),
            detect_ctx: 500,
            detect_margin: None,
        }
    }
}

/// The loaded engines.
pub struct Engines {
    pub router: Router,
    pub detector: Arc<dyn LanguageDetector>,
    pub supported: Vec<Language>,
    /// The individual language detectors behind `detector`, by engine name.
    pub stages: Vec<(&'static str, Arc<dyn LanguageDetector>)>,
    pub whisper: Option<Arc<WhisperEngine>>,
}

/// IndicConformer (or nothing), loaded once, around which the engines are put together with
/// one Whisper after another: the automatic choice may try more than one, and a session that
/// falls behind changes to a lighter one.
#[derive(Clone)]
pub struct Indic {
    model: Option<Arc<IndicConformer>>,
    auto_lean: f32,
}

impl Engines {
    /// Loads Whisper (from a ggml model file) and/or IndicConformer (from its assets
    /// directory). Indic languages go to IndicConformer when it is loaded; with both engines,
    /// Auto decides from both whether a sentence is in an Indian language, then asks
    /// IndicConformer which one, or Whisper which of the others.
    pub fn load(
        whisper: Option<&Path>,
        indic: Option<&Path>,
        indic_options: &IndicOptions,
        whisper_options: &WhisperOptions,
        threads: Option<usize>,
    ) -> Result<Self> {
        Indic::load(indic, indic_options, threads)?
            .with_whisper(whisper.map(|model| (model, whisper_options)), threads)
    }
}

impl Indic {
    /// Loads IndicConformer from its assets directory; `None`: the engines do without it.
    pub fn load(
        dir: Option<&Path>,
        options: &IndicOptions,
        threads: Option<usize>,
    ) -> Result<Self> {
        Ok(Self {
            model: dir
                .map(|dir| load_indic(dir, options, threads))
                .transpose()?,
            auto_lean: options.auto_lean,
        })
    }

    /// The engines with this Whisper, or without one.
    pub fn with_whisper(
        &self,
        whisper: Option<(&Path, &WhisperOptions)>,
        threads: Option<usize>,
    ) -> Result<Engines> {
        let whisper = whisper
            .map(|(model, options)| load_whisper(model, options, threads))
            .transpose()?;
        let mut engines: Vec<Arc<dyn Recognizer>> = Vec::new();
        let mut detectors: Vec<Arc<dyn LanguageDetector>> = Vec::new();
        let mut indic_langs = Vec::new();
        let mut names = Vec::new();
        if let Some(w) = &whisper {
            engines.push(w.clone());
            detectors.push(w.clone());
            names.push("whisper");
        }
        if let Some(m) = &self.model {
            indic_langs = m.languages();
            engines.push(m.clone());
            detectors.push(m.clone());
            names.push("indicconformer");
        }
        let mut router = Router::new(engines);
        for l in &indic_langs {
            router = router.prefer(*l, &["indicconformer"]);
        }
        let detector: Arc<dyn LanguageDetector> = match detectors.as_slice() {
            [one] => one.clone(),
            [first, second] => Arc::new(
                CascadeDetector::new(first.clone(), second.clone(), indic_langs)
                    .lean(self.auto_lean),
            ),
            _ => {
                return Err(Error::Config(
                    "transcription needs a Whisper model and/or the IndicConformer directory"
                        .into(),
                ));
            }
        };
        let supported = router.supported();
        let stages = names.into_iter().zip(detectors).collect();
        Ok(Engines {
            router,
            detector,
            supported,
            stages,
            whisper,
        })
    }
}

fn asr(e: sd_asr::AsrError) -> Error {
    Error::Engine(e.to_string())
}

fn load_whisper(
    model: &Path,
    options: &WhisperOptions,
    threads: Option<usize>,
) -> Result<Arc<WhisperEngine>> {
    let mut cfg = WhisperConfig::new(model);
    if let Some(t) = threads {
        cfg.threads = t;
    }
    cfg.beam_size = options.beam;
    cfg.use_gpu = options.gpu;
    cfg.gpu_device = options.gpu_device;
    cfg.ctx_margin = options.ctx_margin;
    cfg.detect_ctx = options.detect_ctx;
    cfg.detect_margin = options.detect_margin;
    Ok(Arc::new(WhisperEngine::new(cfg).map_err(asr)?))
}

fn load_indic(
    dir: &Path,
    options: &IndicOptions,
    threads: Option<usize>,
) -> Result<Arc<IndicConformer>> {
    let mut cfg = IndicConfig::new(dir);
    if let Some(t) = threads {
        cfg.threads = t;
    }
    if options.compact {
        cfg.encoder = sd_asr::indic::Encoder::Compact;
    }
    cfg.decoding = options.decoding;
    if !options.numbers_as_digits {
        cfg.itn = None;
    }
    cfg.english_words = options.english_as_english;
    cfg.custom_words = options.custom_words.clone();
    let beam = |measured: BeamConfig| BeamConfig {
        beam: options.lm_beam,
        alpha: options.lm_alpha.unwrap_or(measured.alpha),
        beta: options.lm_beta.unwrap_or(measured.beta),
        unk_penalty: options.lm_unk.unwrap_or(measured.unk_penalty),
        letters: options.lm_letters.unwrap_or(measured.letters),
        letter_bonus: options.lm_letter_bonus.unwrap_or(measured.letter_bonus),
        custom_bonus: options.custom_bonus.unwrap_or(measured.custom_bonus),
        ..measured
    };
    cfg.lm = options.lm.as_ref().map(|dir| IndicLm {
        dir: dir.clone(),
        beam: beam(BeamConfig::default()),
        words_only: BeamConfig {
            letters: 0.0,
            ..beam(BeamConfig::words_only())
        },
    });
    Ok(Arc::new(IndicConformer::new(cfg).map_err(asr)?))
}
