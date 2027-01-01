//! Whisper (whisper.cpp 1.8.3 via whisper-rs) as a batch engine over 16 kHz mono segments.
//!
//! Language handling follows the product rules: a fixed language is passed through; `Auto`
//! runs Whisper's language identification and keeps only the allowed languages that Whisper
//! knows (all product languages but Odia), so it can never pick a language outside the list.
//!
//! Encoder context: Whisper always encodes a 30 s window (1500 frames of 20 ms), however short
//! the speech, so on a CPU a 2 s utterance costs as much as 30 s. whisper.cpp can encode fewer
//! frames (`audio_ctx`): transcription uses the utterance's length plus a margin
//! ([`WhisperConfig::ctx_margin`]), and so does language detection, up to a limit
//! ([`WhisperConfig::detect_margin`], [`WhisperConfig::detect_ctx`]).
//!
//! With `small`, whose guess does well with the transcription's window, both encode the same
//! sentence in the same way, one after the other. So once a few sentences in a row were in one
//! language, the next one is transcribed in it first and its language is read from the encoder
//! output that is left ([`Ahead`]): one decoder step and not a second encoder pass.
//!
//! A shortened window has one failure mode: not seeing the silence after the speech, the
//! decoder sometimes runs on (repeats the sentence, or adds a phrase such as "thanks for
//! watching"). Those segments are impossible on their own timestamps (past the audio, faster
//! than speech, or repeating earlier text), so such a result is decoded again with the full
//! window ([`implausible`]).

use std::ffi::{c_int, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

use crate::lang::{Language, LanguageChoice};
use crate::{AsrError, Result, Segment, Transcript};

#[derive(Debug, Clone)]
pub struct WhisperConfig {
    pub model: PathBuf,
    pub threads: usize,
    pub use_gpu: bool,
    /// GPU index in whisper.cpp's device order (integrated GPUs may come first).
    pub gpu_device: i32,
    /// Beam width; 0 or 1 uses greedy decoding.
    pub beam_size: usize,
    /// Transcription encodes the utterance's frames plus this many (20 ms each); `None`
    /// encodes the full 30 s window.
    pub ctx_margin: Option<u32>,
    /// Language detection encodes at most this many frames (20 ms each) from the start; 0 or
    /// 1500: the full 30 s window.
    pub detect_ctx: u32,
    /// Below the full window, language detection encodes the utterance's frames plus this
    /// many, if that is less than `detect_ctx`. `None`: what is right for the model, which is
    /// [`SMALL_DETECT_MARGIN`] for `small` and always `detect_ctx` for the larger ones.
    pub detect_margin: Option<u32>,
}

impl WhisperConfig {
    pub fn new(model: impl Into<PathBuf>) -> Self {
        Self {
            model: model.into(),
            threads: std::thread::available_parallelism().map_or(4, |n| n.get().min(8)),
            use_gpu: false,
            gpu_device: 0,
            beam_size: 5,
            ctx_margin: None,
            detect_ctx: 0,
            detect_margin: None,
        }
    }

    /// The encoder context that language detection uses for `samples` of audio; 0: 30 s.
    fn detect_window(&self, samples: usize, small: bool) -> u32 {
        if self.detect_ctx == 0 || self.detect_ctx >= FULL_CTX {
            return 0;
        }
        let margin = self.detect_margin.or(small.then_some(SMALL_DETECT_MARGIN));
        match margin.map(|m| audio_ctx(samples, m)) {
            None | Some(0) => self.detect_ctx,
            Some(n) => n.min(self.detect_ctx),
        }
    }
}

/// Encoder frames (20 ms) in Whisper's 30 s window.
const FULL_CTX: u32 = 1500;
/// Width of Whisper `small`'s encoder; `base` and `tiny` are narrower, `medium` and `large`
/// wider.
const SMALL_STATE: i32 = 768;
/// What Whisper `small` needs after the speech to guess the language as well as with a window
/// of 10 s. The large model does not manage with less than 10 s: at this margin it is right
/// for 76 % of Indian sentences of 2 s, not 82 %.
pub const SMALL_DETECT_MARGIN: u32 = 128;
/// Samples (16 kHz) per encoder frame.
const SAMPLES_PER_FRAME: usize = 320;

/// The encoder context for `samples` of audio with `margin` frames to spare, rounded up to a
/// multiple of 32 frames; 0 (whisper.cpp's default, the full window) when that reaches 30 s.
pub fn audio_ctx(samples: usize, margin: u32) -> u32 {
    let frames = samples.div_ceil(SAMPLES_PER_FRAME) as u32 + margin;
    let rounded = frames.div_ceil(32) * 32;
    if rounded >= FULL_CTX { 0 } else { rounded }
}

pub struct WhisperEngine {
    /// Decoding state, created once: creating one per call re-initializes the GPU backend
    /// (measured ~1.2 s per call on Vulkan). Calls on one engine are serialized.
    state: Mutex<WhisperState>,
    /// Language detection's own state, so that a guess never waits for a transcription.
    detect_state: Mutex<WhisperState>,
    short_window: Mutex<ShortWindow>,
    cfg: WhisperConfig,
    /// Token ids from end-of-text up are special (timestamps, language, task tokens).
    eot: i32,
    /// Start-of-transcript, after which Whisper names the language.
    sot: i32,
    /// The token of each language, by whisper.cpp's language id.
    language_tokens: Vec<i32>,
    small: bool,
    ahead: Mutex<Ahead>,
}

/// Set to anything but 0, this environment variable keeps the graphics driver out of the
/// process: Whisper runs on the processor, whatever the settings say. For a PC whose driver
/// fails, because a failure inside a driver ends the application.
pub const NO_GPU: &str = "SONICDIAR_NO_GPU";

/// What has to happen once, before anything of whisper.cpp.
fn prepare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // whisper.cpp logs to stderr by default; route it through `tracing` instead.
        whisper_rs::install_logging_hooks();
        #[cfg(vulkan_at_run_time)]
        {
            unsafe extern "C" {
                fn sd_vulkan_open() -> c_int;
            }
            if std::env::var_os(NO_GPU).is_some_and(|v| !v.is_empty() && v != "0") {
                tracing::info!("no graphics card is used: {NO_GPU} is set");
            // SAFETY: src/vulkan.c; called once, before ggml asks for Vulkan.
            } else if unsafe { sd_vulkan_open() } == 0 {
                tracing::info!("no graphics card is used: this PC has no Vulkan library");
            }
        }
    });
}

/// Why [`runs_here`] can be false, for the user.
pub const NEEDS_AVX2: &str = "this build of Whisper needs a processor with the AVX2, FMA and F16C \
     instructions, and this one does not have them; build SonicDiar on this machine, or use \
     IndicConformer alone (the Indian languages)";

/// Whether this processor can run the Whisper in this build. whisper.cpp picks its
/// instructions when it is compiled, and calling it without them ends the process. The
/// release builds (`GGML_NATIVE=OFF`) need AVX2, FMA and F16C on x86-64: Intel Core from 2013
/// on and AMD from 2015 on have them, and many Pentium and Celeron processors do not. Any
/// other build is made for the machine that compiled it.
pub fn runs_here() -> bool {
    #[cfg(target_arch = "x86_64")]
    if option_env!("GGML_NATIVE").is_some_and(|v| v.eq_ignore_ascii_case("off")) {
        return is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("fma")
            && is_x86_feature_detected!("f16c");
    }
    true
}

/// A graphics card that whisper.cpp can use, in a build with GPU support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicsCard {
    /// For [`WhisperConfig::gpu_device`].
    pub index: i32,
    pub name: String,
    /// Graphics built into the processor, which share its memory.
    pub built_in: bool,
    /// Bytes: the card's own memory, or for `built_in` what it may take of the system's.
    pub memory_total: u64,
    pub memory_free: u64,
}

/// The graphics cards, in the order of [`WhisperConfig::gpu_device`]. Empty in a build without
/// GPU support, and on a processor this build's Whisper cannot run on.
pub fn graphics_cards() -> Vec<GraphicsCard> {
    use whisper_rs::whisper_rs_sys as sys;
    if !runs_here() {
        return Vec::new();
    }
    prepare();
    let mut out = Vec::new();
    // SAFETY: ggml fills its device list once and keeps the devices for the life of the
    // process. Every index is below the count, and `description` is a NUL-terminated string
    // owned by its device.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            let kind = sys::ggml_backend_dev_type(dev);
            let built_in = kind == sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU;
            if !built_in && kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU {
                continue;
            }
            let (mut free, mut total) = (0usize, 0usize);
            sys::ggml_backend_dev_memory(dev, &mut free, &mut total);
            let name = sys::ggml_backend_dev_description(dev);
            out.push(GraphicsCard {
                index: out.len() as i32,
                name: if name.is_null() {
                    "graphics card".into()
                } else {
                    std::ffi::CStr::from_ptr(name)
                        .to_string_lossy()
                        .into_owned()
                },
                built_in,
                memory_total: total as u64,
                memory_free: free as u64,
            });
        }
    }
    out
}

impl WhisperEngine {
    pub fn new(cfg: WhisperConfig) -> Result<Self> {
        prepare();
        if !runs_here() {
            return Err(AsrError::Engine(NEEDS_AVX2.into()));
        }
        if !cfg.model.exists() {
            return Err(AsrError::MissingModel(cfg.model.display().to_string()));
        }
        let mut params = WhisperContextParameters::default();
        params.use_gpu(cfg.use_gpu);
        params.gpu_device(cfg.gpu_device);
        let path = cfg
            .model
            .to_str()
            .ok_or_else(|| AsrError::Engine("model path is not UTF-8".into()))?;
        let ctx = WhisperContext::new_with_params(path, params)
            .map_err(|e| AsrError::Engine(format!("loading {path}: {e}")))?;
        let state = ctx.create_state().map_err(engine)?;
        let detect_state = ctx.create_state().map_err(engine)?;
        let eot = ctx.token_eot();
        let sot = ctx.token_sot();
        let language_tokens = (0..=whisper_rs::get_lang_max_id())
            .map(|id| ctx.token_lang(id))
            .collect();
        let small = ctx.model_n_audio_state() <= SMALL_STATE;
        Ok(Self {
            state: Mutex::new(state),
            detect_state: Mutex::new(detect_state),
            short_window: Mutex::new(ShortWindow::default()),
            cfg,
            eot,
            sot,
            language_tokens,
            small,
            ahead: Mutex::new(Ahead::default()),
        })
    }

    /// Whether this is Whisper `small` or a model below it.
    pub fn is_small(&self) -> bool {
        self.small
    }

    /// Probabilities over `allowed` (restricted to languages Whisper knows, renormalized),
    /// highest first. Uses the start of `pcm` (16 kHz mono), as much as the window holds.
    pub fn detect_language(
        &self,
        pcm: &[f32],
        allowed: &[Language],
    ) -> Result<Vec<(Language, f32)>> {
        let window = self.cfg.detect_window(pcm.len(), self.small);
        // Only where the transcription's window is as good for the guess as its own, and not
        // when a certain window was asked for (measurements). A beam search has no single text
        // that `Watch` could follow.
        let same_window =
            self.small && window > 0 && self.cfg.detect_margin.is_none() && self.cfg.beam_size <= 1;
        let steady = self.ahead().guess(pcm.len());
        if let Some(language) = steady.filter(|_| same_window) {
            let (transcript, probs) = self.transcribe_ahead(pcm, language)?;
            if let Some(transcript) = transcript {
                self.ahead().keep(pcm, transcript);
            }
            if let Some(probs) = probs {
                return Ok(among(&probs, allowed));
            }
        }
        self.detect_language_within(pcm, allowed, window)
    }

    fn ahead(&self) -> std::sync::MutexGuard<'_, Ahead> {
        self.ahead.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The probability of each language, by whisper.cpp's id, from the encoder output that the
    /// last transcription left in `state`. This is the second half of `lang_detect`.
    fn read_language(&self, state: &mut WhisperState) -> Result<Vec<f32>> {
        state
            .decode(&[self.sot], 0, self.cfg.threads)
            .map_err(engine)?;
        let logits = state.get_logits().map_err(engine)?;
        let of: Vec<f32> = self
            .language_tokens
            .iter()
            .map(|&t| logits.get(t as usize).copied().unwrap_or(f32::MIN))
            .collect();
        let most = of.iter().copied().fold(f32::MIN, f32::max);
        let shares: Vec<f32> = of.iter().map(|l| (l - most).exp()).collect();
        let sum: f32 = shares.iter().sum();
        Ok(shares.into_iter().map(|s| s / sum).collect())
    }

    /// [`Self::detect_language`] with an encoder context of `ctx` frames; 0: 30 s.
    pub fn detect_language_within(
        &self,
        pcm: &[f32],
        allowed: &[Language],
        ctx: u32,
    ) -> Result<Vec<(Language, f32)>> {
        let mut state = self.detect_state.lock().unwrap_or_else(|p| p.into_inner());
        // whisper.cpp takes the context of a state only with a transcription. One of the first
        // 100 ms computes the spectrogram of all of `pcm`, keeps the context and ends before
        // the encoder, because 100 ms is the least it transcribes.
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(self.cfg.threads as i32);
        params.set_language(Some("en"));
        params.set_duration_ms(100);
        params.set_audio_ctx(ctx as i32);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        state.full(params, pcm).map_err(engine)?;
        let (_, probs) = state.lang_detect(0, self.cfg.threads).map_err(engine)?;
        Ok(among(&probs, allowed))
    }

    /// How long this model takes to detect a language in a window of 10 s on this machine: one
    /// run of the encoder and one decoder step. The second of two runs counts, because the
    /// first one on a graphics card also compiles its programs.
    pub fn trial(&self) -> Result<Duration> {
        const CTX: u32 = 500;
        let silence = vec![0.0; 3 * 16_000];
        self.detect_language_within(&silence, &[Language::English], CTX)?;
        let t = Instant::now();
        self.detect_language_within(&silence, &[Language::English], CTX)?;
        Ok(t.elapsed())
    }

    /// Transcribes one segment (16 kHz mono, any length; whisper.cpp windows internally).
    pub fn transcribe(
        &self,
        pcm: &[f32],
        choice: LanguageChoice,
        allowed: &[Language],
    ) -> Result<Transcript> {
        let (language, language_probs) = match choice {
            LanguageChoice::Fixed(l) => {
                if l.whisper_code().is_none() {
                    return Err(AsrError::Unsupported(l));
                }
                (l, Vec::new())
            }
            LanguageChoice::Auto => {
                let probs = self.detect_language(pcm, allowed)?;
                let best = probs.first().map(|(l, _)| *l).ok_or_else(|| {
                    AsrError::Engine("no allowed language Whisper supports".into())
                })?;
                (best, probs)
            }
        };
        let ready = self.ahead().transcribed(pcm, language);
        let mut transcript = match ready {
            Some(t) => t,
            None => self.transcribe_in(pcm, language)?,
        };
        transcript.language_probs = language_probs;
        Ok(transcript)
    }

    fn params(&self, language: Language) -> FullParams<'_, '_> {
        let strategy = if self.cfg.beam_size > 1 {
            SamplingStrategy::BeamSearch {
                beam_size: self.cfg.beam_size as i32,
                patience: -1.0,
            }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        };
        let mut params = FullParams::new(strategy);
        params.set_n_threads(self.cfg.threads as i32);
        params.set_language(language.whisper_code());
        params.set_translate(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        params.set_no_context(true);
        params.set_token_timestamps(true);
        // Steers Chinese to Simplified characters (Whisper otherwise mixes in Traditional).
        if language == Language::Chinese {
            params.set_initial_prompt("以下是普通话的句子。");
        }
        params
    }

    /// The encoder context a transcription of `samples` starts with, if it is a shortened one.
    fn short_ctx(&self, samples: usize, window: &ShortWindow) -> Option<u32> {
        self.cfg
            .ctx_margin
            .filter(|_| window.enabled())
            .map(|m| audio_ctx(samples, m))
            .filter(|&c| c > 0)
    }

    fn transcribe_in(&self, pcm: &[f32], language: Language) -> Result<Transcript> {
        let mut params = self.params(language);
        let mut window = self.short_window.lock().unwrap_or_else(|p| p.into_inner());
        let short = self.short_ctx(pcm.len(), &window);
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ctx) = short {
            let mut p = params.clone();
            p.set_audio_ctx(ctx as i32);
            state.full(p, pcm).map_err(engine)?;
            let why = implausible(&state, pcm.len());
            if window.record(why.is_some()) {
                tracing::info!(
                    "whisper: {} of {} results with a shortened window needed the full one; full window from now on",
                    window.fallbacks,
                    window.tries
                );
            }
            if let Some(why) = why {
                tracing::debug!("whisper: audio_ctx {ctx}: {why}; decoding the full window");
                params.set_audio_ctx(0);
                state.full(params, pcm).map_err(engine)?;
            }
        } else {
            params.set_audio_ctx(0);
            state.full(params, pcm).map_err(engine)?;
        }
        self.transcript(&state, language)
    }

    /// Transcribes a sentence in the language it probably has, and reads the probability of
    /// each language (by whisper.cpp's id) from what that leaves. Either is `None` if it is not
    /// what [`Self::transcribe_in`] and a guess would have given.
    fn transcribe_ahead(
        &self,
        pcm: &[f32],
        language: Language,
    ) -> Result<(Option<Transcript>, Option<Vec<f32>>)> {
        let mut window = self.short_window.lock().unwrap_or_else(|p| p.into_inner());
        let Some(ctx) = self.short_ctx(pcm.len(), &window) else {
            return Ok((None, None));
        };
        let t = Instant::now();
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let watch = Watch {
            limit: Watch::tokens(pcm.len()),
            vocabulary: state.n_vocab() as usize,
            eot: self.eot as usize,
            ..Watch::default()
        };
        let mut params = self.params(language);
        params.set_audio_ctx(ctx as i32);
        watch.attach(&mut params);
        state.full(params, pcm).map_err(engine)?;
        let transcript = if watch.stopped() || implausible(&state, pcm.len()).is_some() {
            None
        } else {
            window.record(false);
            Some(self.transcript(&state, language)?)
        };
        // After a second window the encoder output is of the end of the sentence only.
        let probs = match watch.windows() {
            1 => Some(self.read_language(&mut state)?),
            _ => None,
        };
        tracing::debug!(
            "whisper: transcribed ahead in {language:?} in {} ms; text kept: {}, language read: {}",
            t.elapsed().as_millis(),
            transcript.is_some(),
            probs.is_some()
        );
        Ok((transcript, probs))
    }

    /// The result of the last transcription in `state`.
    fn transcript(&self, state: &WhisperState, language: Language) -> Result<Transcript> {
        let mut segments = Vec::new();
        let mut words: Vec<Segment> = Vec::new();
        for i in 0..state.full_n_segments() {
            let Some(seg) = state.get_segment(i) else {
                continue;
            };
            let text = seg.to_str_lossy().map_err(engine)?.trim().to_string();
            if is_annotation(&text) {
                continue;
            }
            // Words from token timestamps: a token starting with a space starts a word
            // (scripts without spaces get one "word" per token). Bytes are joined before
            // decoding, so characters split across tokens stay intact.
            let mut word: Option<(Vec<u8>, i64, i64)> = None;
            for k in 0..seg.n_tokens() {
                let Some(tok) = seg.get_token(k) else {
                    continue;
                };
                if tok.token_id() >= self.eot {
                    continue;
                }
                let data = tok.token_data();
                let bytes = tok.to_bytes().map_err(engine)?;
                let starts_word = bytes.first() == Some(&b' ') || word.is_none();
                match (&mut word, starts_word) {
                    (Some(w), false) => {
                        w.0.extend_from_slice(bytes);
                        w.2 = data.t1;
                    }
                    _ => {
                        if let Some((b, t0, t1)) = word.take() {
                            push_word(&mut words, &b, t0, t1);
                        }
                        word = Some((bytes.to_vec(), data.t0, data.t1));
                    }
                }
            }
            if let Some((b, t0, t1)) = word.take() {
                push_word(&mut words, &b, t0, t1);
            }
            segments.push(Segment {
                start_ms: seg.start_timestamp() * 10,
                end_ms: seg.end_timestamp() * 10,
                text,
                no_speech_prob: seg.no_speech_probability(),
            });
        }
        let text = segments
            .iter()
            .map(|s| s.text.as_str())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Ok(Transcript {
            text,
            language,
            language_probs: Vec::new(),
            segments,
            words,
        })
    }
}

/// Follows a transcription that is made ahead of the guess, and ends it early when it goes
/// wrong. Speech in another language often comes out as nonsense, which Whisper notices only at
/// the end and then tries again, up to five times: seconds of work for nothing.
#[derive(Debug, Default)]
struct Watch {
    /// Tokens that are more than anyone says in this audio.
    limit: u32,
    vocabulary: usize,
    eot: usize,
    /// Encoder passes, one for each window of audio.
    windows: AtomicU32,
    /// Times the decoder began, one for each window and one for each further try.
    tries: AtomicU32,
    stopped: AtomicBool,
}

impl Watch {
    /// The limit for `samples` of audio. Fast speech is about 8 tokens a second.
    fn tokens(samples: usize) -> u32 {
        30 + 12 * (samples / 16_000) as u32
    }

    fn windows(&self) -> u32 {
        self.windows.load(Ordering::Relaxed)
    }

    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// Whether the transcription has to end, before its token number `n`.
    fn stop_at(&self, n: u32) -> bool {
        if n == 0 {
            self.tries.fetch_add(1, Ordering::Relaxed);
        }
        if n >= self.limit || self.tries.load(Ordering::Relaxed) > self.windows() {
            self.stopped.store(true, Ordering::Relaxed);
        }
        self.stopped()
    }

    /// `self` has to outlive the transcription with these parameters.
    fn attach(&self, params: &mut FullParams) {
        let me = std::ptr::from_ref(self).cast_mut().cast();
        // SAFETY: both callbacks take the pointer for a `Watch`, which they only read and
        // change through atomics.
        unsafe {
            params.set_start_encoder_callback(Some(on_window));
            params.set_start_encoder_callback_user_data(me);
            params.set_filter_logits_callback(Some(on_token));
            params.set_filter_logits_callback_user_data(me);
        }
    }
}

unsafe extern "C" fn on_window(
    _: *mut whisper_rs::WhisperSysContext,
    _: *mut whisper_rs::WhisperSysState,
    watch: *mut c_void,
) -> bool {
    // SAFETY: see `Watch::attach`.
    let watch = unsafe { &*watch.cast::<Watch>() };
    watch.windows.fetch_add(1, Ordering::Relaxed);
    true
}

/// Ends the text by leaving the decoder nothing to choose but end-of-text. Whisper may have
/// ruled that out for the very first token, so that one is left alone.
unsafe extern "C" fn on_token(
    _: *mut whisper_rs::WhisperSysContext,
    _: *mut whisper_rs::WhisperSysState,
    _: *const whisper_rs::WhisperTokenData,
    n: c_int,
    logits: *mut f32,
    watch: *mut c_void,
) {
    // SAFETY: see `Watch::attach`.
    let watch = unsafe { &*watch.cast::<Watch>() };
    if watch.stop_at(n.max(0) as u32) && n > 0 {
        // SAFETY: whisper.cpp gives one logit for each entry of the vocabulary, and nothing else
        // uses them during the callback.
        let logits = unsafe { std::slice::from_raw_parts_mut(logits, watch.vocabulary) };
        logits.fill(f32::NEG_INFINITY);
        logits[watch.eot] = 0.0;
    }
}

/// Whisper's probabilities, by its language id, as those of `allowed`, adding up to 1, highest
/// first.
fn among(probs: &[f32], allowed: &[Language]) -> Vec<(Language, f32)> {
    let mut out: Vec<(Language, f32)> = allowed
        .iter()
        .filter_map(|&l| {
            let id = whisper_rs::get_lang_id(l.whisper_code()?)?;
            Some((l, *probs.get(id as usize)?))
        })
        .collect();
    let sum: f32 = out.iter().map(|(_, p)| p).sum();
    if sum > 0.0 {
        out.iter_mut().for_each(|(_, p)| *p /= sum);
    }
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

/// Transcribing a sentence before its language is known.
///
/// A guess and a transcription each run the encoder, which is most of the work for a short
/// sentence. The encoder output does not depend on the language, so a transcription leaves all
/// a guess needs. If the language is then another one, or the other engine's, the decoding was
/// for nothing ([`Watch`] keeps that short), so this is done only while sentence after sentence
/// is in one language.
#[derive(Debug, Default)]
struct Ahead {
    /// The language the last guessed sentence was transcribed in, and how many in a row were.
    language: Option<Language>,
    run: u32,
    /// Length of the sentence guessed last, until it is transcribed here.
    open: Option<usize>,
    /// A sentence that was transcribed for its guess, with its text.
    ready: Option<(Vec<f32>, Transcript)>,
}

impl Ahead {
    /// Sentences in a row in one language before the next is transcribed ahead.
    const RUN: u32 = 3;

    /// A guess is asked for a sentence of `samples`. Gives the language to transcribe it in
    /// first, if the sentences before it make that worthwhile.
    fn guess(&mut self, samples: usize) -> Option<Language> {
        // The sentence before this one was not transcribed here: it was another engine's.
        if self.open.replace(samples).is_some() {
            self.run = 0;
        }
        self.ready = None;
        self.language.filter(|_| self.run >= Self::RUN)
    }

    /// Keeps the text of a sentence that was transcribed for its guess.
    fn keep(&mut self, pcm: &[f32], transcript: Transcript) {
        self.ready = Some((pcm.to_vec(), transcript));
    }

    /// A transcription of `pcm` in `language` is asked for. Gives the text if it is ready.
    fn transcribed(&mut self, pcm: &[f32], language: Language) -> Option<Transcript> {
        // Live text of a sentence still being spoken is transcribed without a guess.
        if self.open == Some(pcm.len()) {
            self.open = None;
            self.run = match self.language == Some(language) {
                true => self.run + 1,
                false => 1,
            };
            self.language = Some(language);
        }
        let (audio, transcript) = self.ready.take()?;
        (transcript.language == language && audio == pcm).then_some(transcript)
    }
}

/// Whisper's non-speech annotations, learned from subtitles: "[BLANK_AUDIO]", "(music)",
/// "♪ ♪", "*laughs*". A segment made only of them is not speech.
fn is_annotation(text: &str) -> bool {
    let mut close = None;
    let mut speech = false;
    for c in text.chars() {
        match close {
            Some(end) if c == end => close = None,
            Some(_) => {}
            None => match c {
                '[' => close = Some(']'),
                '(' => close = Some(')'),
                '*' => close = Some('*'),
                c if c.is_alphanumeric() => speech = true,
                _ => {}
            },
        }
    }
    !text.is_empty() && !speech
}

/// Whether shortened windows pay off for the loaded model. A result that needs the full window
/// is decoded twice, so the shortened window is given up once most results need the full one.
/// large-v3-turbo is such a model: with a shortened window its text is right but its timestamps
/// run far past the audio (24 of 25 FLEURS English clips); `small` needed it for 8 of 125.
#[derive(Debug, Default)]
struct ShortWindow {
    tries: u32,
    fallbacks: u32,
    off: bool,
}

impl ShortWindow {
    /// Results seen before deciding.
    const PROBE: u32 = 8;

    fn enabled(&self) -> bool {
        !self.off
    }

    /// Records one result; true when this turned the shortened window off.
    fn record(&mut self, fell_back: bool) -> bool {
        self.tries += 1;
        self.fallbacks += u32::from(fell_back);
        if !self.off && self.tries >= Self::PROBE && self.fallbacks * 2 > self.tries {
            self.off = true;
            return true;
        }
        false
    }
}

/// A decoded result that cannot be right: a segment ending well past the audio, text faster
/// than anyone speaks, or a segment repeating text already decoded. Seen when the encoder
/// window is shortened (the decoder runs on past the speech).
fn implausible(state: &WhisperState, samples: usize) -> Option<String> {
    let audio_ms = (samples as i64) * 1000 / 16_000;
    let mut earlier = String::new();
    for i in 0..state.full_n_segments() {
        let Some(seg) = state.get_segment(i) else {
            continue;
        };
        let (t0, t1) = (seg.start_timestamp() * 10, seg.end_timestamp() * 10);
        let text = seg
            .to_str_lossy()
            .map(|t| t.into_owned())
            .unwrap_or_default();
        let norm: String = text
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        let chars = norm.chars().count() as i64;
        let why = if t1 > audio_ms + 500 {
            "ends after the audio"
        } else if chars >= 8 && (t1 - t0) * 40 < chars * 1000 {
            // Faster than ~40 characters a second (speech is about 15 in Latin scripts, 5 in
            // Chinese).
            "too fast"
        } else if chars >= 8 && earlier.contains(norm.as_str()) {
            "repeats earlier text"
        } else {
            earlier.push_str(&norm);
            continue;
        };
        return Some(format!(
            "segment {i} {why} ({t0}-{t1} ms of {audio_ms} ms): {}",
            text.trim()
        ));
    }
    None
}

/// Appends a word (whisper.cpp times are in 10 ms units).
fn push_word(words: &mut Vec<Segment>, bytes: &[u8], t0: i64, t1: i64) {
    let text = String::from_utf8_lossy(bytes).trim().to_string();
    if !text.is_empty() {
        words.push(Segment {
            start_ms: t0 * 10,
            end_ms: t1.max(t0) * 10,
            text,
            no_speech_prob: 0.0,
        });
    }
}

fn engine(e: whisper_rs::WhisperError) -> AsrError {
    AsrError::Engine(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotations_are_not_speech() {
        for a in [
            "[BLANK_AUDIO]",
            "(music)",
            " [Music] ",
            "♪ ♪",
            "*laughs*",
            "[inaudible",
            "♪",
        ] {
            assert!(is_annotation(a), "{a}");
        }
        for s in [
            "",
            "Okay.",
            "Hello [laughs]",
            "Okay. Um... ♪ Eh ♪",
            "(1) first",
            "ठीक है",
        ] {
            assert!(!is_annotation(s), "{s}");
        }
    }

    #[test]
    fn the_shortened_window_is_given_up_when_most_results_need_the_full_one() {
        let mut w = ShortWindow::default();
        // A model that mostly needs the full window: off after the probe.
        for i in 0..ShortWindow::PROBE {
            assert!(w.enabled());
            assert_eq!(w.record(true), i + 1 == ShortWindow::PROBE);
        }
        assert!(!w.enabled());
        // A model that rarely does: stays on.
        let mut w = ShortWindow::default();
        for i in 0..200 {
            w.record(i % 16 == 0);
        }
        assert!(w.enabled());
    }

    #[test]
    fn audio_ctx_covers_the_audio_and_falls_back_to_the_full_window() {
        // (see `implausible` for the decode-side guard; it needs a model to test)
        // 2 s = 100 frames + 64 margin = 164 -> 192.
        assert_eq!(audio_ctx(32_000, 64), 192);
        assert_eq!(audio_ctx(1, 0), 32);
        // 28 s + margin passes 1500 frames: the full window.
        assert_eq!(audio_ctx(28 * 16_000, 128), 0);
        assert_eq!(audio_ctx(31 * 16_000, 0), 0);
    }

    fn text(language: Language) -> Transcript {
        Transcript {
            text: "text".into(),
            language,
            language_probs: Vec::new(),
            segments: Vec::new(),
            words: Vec::new(),
        }
    }

    /// Guesses and transcribes sentences of different lengths, `n` in a row in `language`.
    fn sentences(ahead: &mut Ahead, language: Language, n: usize) {
        for i in 0..n {
            let pcm = vec![0.1; 100 + i];
            ahead.guess(pcm.len());
            assert!(ahead.transcribed(&pcm, language).is_none());
        }
    }

    #[test]
    fn a_sentence_is_transcribed_ahead_once_the_language_is_steady() {
        use Language::{English, French};
        let mut a = Ahead::default();
        sentences(&mut a, English, 2);
        assert_eq!(a.guess(10), None, "two sentences do not make a habit");
        a.transcribed(&[0.0; 10], English);
        assert_eq!(a.guess(20), Some(English));
        // The text is kept for exactly that sentence in that language, once.
        let pcm = [0.5; 20];
        a.keep(&pcm, text(English));
        assert_eq!(a.transcribed(&pcm, English).unwrap().text, "text");
        assert!(a.transcribed(&pcm, English).is_none(), "used once");
        // Another language: the text is dropped and the count starts again.
        assert_eq!(a.guess(20), Some(English));
        a.keep(&pcm, text(English));
        assert!(a.transcribed(&pcm, French).is_none());
        assert_eq!(a.guess(20), None);
        a.transcribed(&pcm, French);
        sentences(&mut a, French, 1);
        assert_eq!(a.guess(20), Some(French));
    }

    #[test]
    fn a_sentence_that_went_to_another_engine_ends_the_habit() {
        let mut a = Ahead::default();
        sentences(&mut a, Language::English, 5);
        assert!(a.guess(20).is_some());
        // No transcription followed. Live text of the next sentence does not count as one.
        a.transcribed(&[0.0; 15], Language::English);
        assert_eq!(a.guess(30), None);
        a.transcribed(&[0.0; 30], Language::English);
        assert_eq!(a.guess(40), None);
    }

    #[test]
    fn a_try_ends_when_whisper_starts_over_or_writes_too_much() {
        let new = || Watch {
            limit: Watch::tokens(2 * 16_000),
            ..Watch::default()
        };
        // One window after the other, each decoded once.
        let w = new();
        for _ in 0..2 {
            w.windows.fetch_add(1, Ordering::Relaxed);
            assert!((0..40).all(|n| !w.stop_at(n)));
        }
        // A second try of the same window.
        let w = new();
        w.windows.fetch_add(1, Ordering::Relaxed);
        assert!((0..10).all(|n| !w.stop_at(n)));
        assert!(w.stop_at(0) && w.stop_at(1) && w.stopped());
        // More than anyone says in 2 s.
        let w = new();
        w.windows.fetch_add(1, Ordering::Relaxed);
        assert!((0..54).all(|n| !w.stop_at(n)));
        assert!(w.stop_at(54));
    }

    #[test]
    fn other_audio_of_the_same_length_does_not_get_the_text() {
        let mut a = Ahead::default();
        sentences(&mut a, Language::English, 3);
        assert!(a.guess(20).is_some());
        a.keep(&[0.5; 20], text(Language::English));
        assert!(a.transcribed(&[0.4; 20], Language::English).is_none());
    }

    #[test]
    fn a_language_guess_covers_the_sentence_up_to_its_limit() {
        let mut cfg = WhisperConfig::new("model.bin");
        let (small, large) = (true, false);
        // By default the full 30 s, like the original.
        assert_eq!(cfg.detect_window(2 * 16_000, small), 0);
        assert_eq!(cfg.detect_window(2 * 16_000, large), 0);
        // Below that, the window of `small` follows the sentence, up to the limit; the large
        // model always gets all of it.
        cfg.detect_ctx = 500;
        assert_eq!(cfg.detect_window(2 * 16_000, small), 256);
        assert_eq!(cfg.detect_window(20 * 16_000, small), 500);
        assert_eq!(cfg.detect_window(40 * 16_000, small), 500);
        assert_eq!(cfg.detect_window(2 * 16_000, large), 500);
        // A margin that was asked for holds for every model.
        cfg.detect_margin = Some(64);
        assert_eq!(cfg.detect_window(2 * 16_000, small), 192);
        assert_eq!(cfg.detect_window(2 * 16_000, large), 192);
        // One as long as the full window: always the limit.
        cfg.detect_margin = Some(FULL_CTX);
        assert_eq!(cfg.detect_window(2 * 16_000, small), 500);
    }
}
