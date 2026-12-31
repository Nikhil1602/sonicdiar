//! A recording session: capture, processing, transcription and diarization, delivering
//! [`Event`]s until it is stopped.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sd_capture::DeviceSelector;
use sd_core::Source;
use sd_engine::{AsrSetup, Recorder, RecorderConfig};
use serde::Serialize;

use crate::config::{Config, Transcription};
use crate::engines::{Engines, IndicOptions, WhisperOptions};
use crate::events::{self, Event, SourceHealth};
use crate::{Error, Result};

/// A running session. Dropping it stops it (without the summary [`Session::stop`] returns).
///
/// [`Session::stop`] finishes the transcription of speech still queued, which produces more
/// events; keep calling [`Session::next_event`] after it until it returns `None`.
pub struct Session {
    recorder: Option<Recorder>,
    events: Events,
    journal_dir: PathBuf,
    started: Instant,
}

/// A session's event stream, usable from another thread than the session (clone it from
/// [`Session::events`]): one thread can wait for events while another stops the session.
#[derive(Clone)]
pub struct Events {
    rx: crossbeam_channel::Receiver<sd_engine::RecorderEvent>,
    /// Events the session itself raised while starting (warnings); delivered first.
    notices: crossbeam_channel::Receiver<Event>,
    levels: bool,
    health: bool,
}

impl Events {
    /// The next event, waiting up to `timeout`; `None` if none arrived in time. Once the
    /// session has stopped and every event was read, `None` at once.
    pub fn next(&self, timeout: Duration) -> Option<Event> {
        if let Ok(e) = self.notices.try_recv() {
            return Some(e);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let e = self.rx.recv_timeout(left).ok()?;
            if let Some(e) = events::convert(e, self.levels, self.health) {
                return Some(e);
            }
        }
    }
}

/// What [`Session::stop`] reports.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub journal_dir: PathBuf,
    /// Seconds from start to stop.
    pub duration: f64,
    pub sources: Vec<SourceHealth>,
    /// Frames written to the journal (all sources).
    pub journaled_frames: u64,
    pub journal_errors: u64,
    /// Nothing was dropped between capture and disk.
    pub complete: bool,
}

fn selector(s: &str, what: &str) -> Result<Option<DeviceSelector>> {
    Ok(match s {
        "none" => None,
        "default" => Some(DeviceSelector::Default),
        "" => return Err(Error::Config(format!("{what}: empty device"))),
        id => Some(DeviceSelector::Id(id.to_string())),
    })
}

fn parse_source(s: &str) -> Result<Source> {
    match s {
        "mic" => Ok(Source::Mic),
        "system" => Ok(Source::System),
        other => Err(Error::Config(format!(
            "source must be \"mic\" or \"system\", not {other:?}"
        ))),
    }
}

/// A new journal directory under the system's temporary directory.
fn default_journal_dir() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sonicdiar-{}-{stamp}", std::process::id()))
}

/// `mixed_speech: "native"`: added to the evidence for an Indian language. With it, every
/// Gujarati and Hindi sentence of three recorded test sessions was kept (14 of 14) and every
/// English one (8 of 8); on FLEURS it costs about 1 short English sentence in 20
/// (docs/language-identification.md).
const NATIVE_LEAN: f32 = 0.75;

/// Which engines a session loads and which languages it may transcribe, decided from the
/// configuration and from whether IndicConformer is installed. No model is opened here.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AsrPlan {
    pub language: sd_asr::LanguageChoice,
    /// The languages Auto is narrowed to; empty: every language the loaded engines support.
    pub wanted: Vec<sd_asr::Language>,
    pub whisper: bool,
    pub indic: bool,
    /// Auto with both engines: how far the choice between an Indian language and another
    /// leans towards the Indian one (`sd_asr::router::GroupRule`).
    pub lean: f32,
    /// Problems worth telling the application about once the session runs.
    pub warnings: Vec<String>,
}

pub(crate) fn asr_plan(t: &Transcription, indic_installed: bool) -> Result<AsrPlan> {
    use sd_asr::{Language, LanguageChoice};
    let language: LanguageChoice = t
        .language
        .parse()
        .map_err(|e| Error::Config(format!("language: {e}")))?;
    let mut wanted: Vec<Language> = Vec::new();
    for name in &t.languages {
        let l: Language = name
            .parse()
            .map_err(|e| Error::Config(format!("languages: {e}")))?;
        if !wanted.contains(&l) {
            wanted.push(l);
        }
    }
    if matches!(language, LanguageChoice::Fixed(_)) {
        wanted.clear(); // a fixed language leaves Auto nothing to choose
    }
    let native = match t.mixed_speech.as_str() {
        "auto" => false,
        "native" => true,
        other => {
            return Err(Error::Config(format!(
                "mixed_speech must be \"auto\" or \"native\", not {other:?}"
            )));
        }
    };
    let mut warnings = Vec::new();
    // The languages this session was asked for by name (none: Auto over everything).
    let named: Vec<Language> = match language {
        LanguageChoice::Fixed(l) => vec![l],
        LanguageChoice::Auto => wanted.clone(),
    };
    // Each engine is loaded only if a language of this session can reach it: IndicConformer
    // takes about 2.4 GB of memory, which an English-only session should not pay for.
    let indic = t.indic.unwrap_or(indic_installed)
        && (named.is_empty() || named.iter().any(|l| l.indic_code().is_some()));
    let by_indic = |l: &Language| indic && l.indic_code().is_some();
    // Whisper is loaded only if a language needs it: IndicConformer, when on, takes every
    // Indian language, so a session of Indian languages alone runs without Whisper.
    let needs_whisper = named.is_empty() || named.iter().any(|l| !by_indic(l));
    let whisper = t.whisper_model.is_some() && needs_whisper;
    if !whisper && !indic {
        return Err(Error::Config(
            "transcription needs a Whisper model, or IndicConformer (fetch the model group \"indic\")"
                .into(),
        ));
    }
    for l in &named {
        if by_indic(l) {
            continue;
        }
        if l.whisper_code().is_none() {
            return Err(Error::Config(format!(
                "{l} needs IndicConformer; fetch the model group \"indic\""
            )));
        }
        if !whisper {
            return Err(Error::Config(format!("{l} needs a Whisper model")));
        }
    }
    // Mixed speech kept as spoken: a sentence that could be Indian or not is written in the
    // Indian language. Whisper, told a sentence of Hindi is English, writes it in English.
    let any =
        |indian: bool| named.is_empty() || named.iter().any(|l| l.indic_code().is_some() == indian);
    let lean = if !native || language != LanguageChoice::Auto {
        0.0
    } else if !(indic && any(true)) {
        warnings.push(
            "mixed_speech \"native\" has no effect: it needs IndicConformer and an Indian \
             language among the session's languages"
                .into(),
        );
        0.0
    } else if whisper && any(false) {
        NATIVE_LEAN
    } else {
        0.0 // only Indian languages can be chosen: nothing to lean between
    };
    // English words in English letters: done on IndicConformer's text, for the languages with a
    // reviewed word list (all eleven Indian languages).
    if t.english_as_english
        && !(indic
            && (named.is_empty() || named.iter().any(|l| sd_asr::latin::SUPPORTED.contains(l))))
    {
        warnings.push(
            "english_as_english has no effect: it needs IndicConformer and an Indian language \
             among the session's languages"
                .into(),
        );
    }
    let on_whisper: Vec<String> = named
        .iter()
        .filter(|l| !by_indic(l) && l.indic_code().is_some())
        .map(|l| l.to_string())
        .collect();
    if !on_whisper.is_empty() {
        warnings.push(format!(
            "IndicConformer is {}: Whisper transcribes {} and makes several times more errors \
             (fetch the model group \"indic\")",
            if t.indic == Some(false) {
                "switched off"
            } else {
                "not installed"
            },
            on_whisper.join(", ")
        ));
    }
    Ok(AsrPlan {
        language,
        wanted,
        whisper,
        indic,
        lean,
        warnings,
    })
}

/// The language-model directory: the configured one, or `<models_dir>/lm` when it exists.
fn indic_lm_dir(cfg: &Config, t: &Transcription) -> Option<PathBuf> {
    match &t.indic_lm {
        Some(p) if p.as_os_str() == "none" => None,
        Some(p) => Some(cfg.model_path(p)),
        None => Some(cfg.models_dir.join("lm")).filter(|d| d.is_dir()),
    }
}

/// A warning for the Indian languages among `languages` (none: all of them) that have a word
/// model in `dir` and no letter model beside it. They are searched with the word model alone,
/// which makes more errors (docs/error-rate.md).
fn letter_model_warning(dir: &Path, languages: &[sd_asr::Language]) -> Option<String> {
    let all = sd_asr::Language::ALL;
    let languages = if languages.is_empty() {
        &all[..]
    } else {
        languages
    };
    let missing: Vec<&str> = languages
        .iter()
        .filter_map(|l| l.indic_code())
        .filter(|code| {
            dir.join(format!("{code}.bin")).is_file()
                && !dir.join(format!("{code}.letters.bin")).is_file()
        })
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "no letter model for {} in {}: these languages are transcribed with more errors; \
             build <code>.letters.bin with `sdctl asr letters-build`",
            missing.join(", "),
            dir.display()
        )
    })
}

/// A list longer than this is reported: on FLEURS dev, 1,000 listed words that nobody says
/// raise the word error rate by 0.2 points and 5,000 by 0.6 (docs/custom-words.md).
const MANY_CUSTOM_WORDS: usize = 1000;

/// Warnings about `transcription.custom_words`: a list that cannot do anything, entries that
/// cannot match, and a list long enough to cost accuracy. `lm` is the language-model
/// directory IndicConformer searches with (None: it is off, or has none); `languages` are
/// the session's (none: all of them).
fn custom_words_warnings(
    words: &[String],
    lm: Option<&Path>,
    languages: &[sd_asr::Language],
) -> Vec<String> {
    let entries = words.iter().filter(|w| !w.trim().is_empty()).count();
    if entries == 0 {
        return Vec::new();
    }
    let all = sd_asr::Language::ALL;
    let languages = if languages.is_empty() {
        &all[..]
    } else {
        languages
    };
    let word_model = |dir: &Path| {
        languages
            .iter()
            .filter_map(|l| l.indic_code())
            .any(|code| dir.join(format!("{code}.bin")).is_file())
    };
    if !lm.is_some_and(word_model) {
        return vec![
            "custom_words has no effect: it needs IndicConformer and a word model (indic_lm) \
             for an Indian language of the session"
                .into(),
        ];
    }
    let mut warnings = Vec::new();
    let latin = words
        .iter()
        .filter(|w| w.chars().any(|c| c.is_ascii_alphabetic()))
        .count();
    if latin > 0 {
        warnings.push(format!(
            "{latin} of the custom_words are in Latin letters and cannot match: IndicConformer \
             writes every word in the script of the sentence's language"
        ));
    }
    if entries > MANY_CUSTOM_WORDS {
        warnings.push(format!(
            "custom_words has {entries} entries: a long list also writes its words where they \
             were not said; keep it to the names and terms of the session"
        ));
    }
    warnings
}

/// The script that makes IndicConformer's compact encoder, named in the error below.
const COMPACT_SCRIPT: &str = "tools/models/quantize_indicconformer.py";

/// The compact encoder was asked for and IndicConformer is loaded from `dir`: an error when
/// the file is not there. Loading the published encoder in its place would take the memory
/// the application meant to save.
fn compact_encoder(dir: &Path) -> Result<()> {
    let file = dir.join(sd_asr::indic::Encoder::Compact.file());
    if file.is_file() {
        return Ok(());
    }
    Err(Error::Config(format!(
        "indic_compact: {} not found; make it once with {COMPACT_SCRIPT}",
        file.display()
    )))
}

fn asr_setup(cfg: &Config) -> Result<Option<(AsrSetup, Vec<String>)>> {
    let Some(t) = &cfg.transcription else {
        return Ok(None);
    };
    if !cfg.processing {
        return Err(Error::Config(
            "transcription needs processing (voice activity detection)".into(),
        ));
    }
    let plan = asr_plan(t, crate::models::indic_installed(&cfg.models_dir))?;
    let whisper = t
        .whisper_model
        .as_ref()
        .filter(|_| plan.whisper)
        .map(|p| cfg.model_path(p));
    let indic = plan
        .indic
        .then(|| cfg.models_dir.join("indicconformer").join("assets"));
    for p in whisper.iter().chain(indic.iter()) {
        if !p.exists() {
            return Err(Error::Config(format!(
                "{} not found; fetch the models first (group \"asr\" or \"indic\")",
                p.display()
            )));
        }
    }
    // A session that does not load IndicConformer has nothing to make smaller.
    let compact = t.indic_compact && indic.is_some();
    if let Some(dir) = indic.as_deref().filter(|_| compact) {
        compact_encoder(dir)?;
    }
    let options = IndicOptions {
        compact,
        lm: indic_lm_dir(cfg, t),
        numbers_as_digits: t.numbers_as_digits,
        english_as_english: t.english_as_english,
        custom_words: t.custom_words.clone(),
        auto_lean: plan.lean,
        ..Default::default()
    };
    let mut warnings = plan.warnings;
    let named = match plan.language {
        sd_asr::LanguageChoice::Fixed(l) => vec![l],
        sd_asr::LanguageChoice::Auto => plan.wanted.clone(),
    };
    let searched = options.lm.as_deref().filter(|_| plan.indic);
    if let Some(dir) = searched {
        warnings.extend(letter_model_warning(dir, &named));
    }
    warnings.extend(custom_words_warnings(&t.custom_words, searched, &named));
    let engines = Engines::load(
        whisper.as_deref(),
        indic.as_deref(),
        &options,
        &WhisperOptions {
            gpu: t.gpu,
            gpu_device: t.gpu_device,
            ..Default::default() // greedy decoding keeps live latency low
        },
        t.threads,
    )?;
    let mut allowed = engines.supported.clone();
    if !plan.wanted.is_empty() {
        allowed.retain(|l| plan.wanted.contains(l));
    }
    let speakers = match &cfg.diarization {
        None => None,
        Some(d) => {
            let embed = cfg
                .models_dir
                .join("wespeaker_en_voxceleb_resnet34_LM.onnx");
            if !embed.exists() {
                return Err(Error::Config(format!(
                    "{} not found; fetch the models first (group \"diar\")",
                    embed.display()
                )));
            }
            let seg = cfg.models_dir.join("pyannote_segmentation_3_0.onnx");
            let seg = (d.overlap && seg.exists()).then_some(seg);
            Some(
                sd_engine::diarization::speaker_factory(
                    &embed,
                    seg.as_deref(),
                    2,
                    sd_diar::online::OnlineConfig::default(),
                )
                .map_err(|e| Error::Engine(format!("diarization: {e}")))?,
            )
        }
    };
    let setup = AsrSetup {
        config: sd_asr::runner::AsrConfig {
            language: plan.language,
            allowed,
            partials: t.partials,
            ..Default::default()
        },
        router: engines.router,
        detector: Some(engines.detector),
        speakers,
    };
    Ok(Some((setup, warnings)))
}

impl Session {
    /// Starts recording (and processing, transcription, diarization, as configured).
    pub fn start(cfg: Config) -> Result<Self> {
        sd_vad::set_runtime_library(cfg.models_dir.join(sd_vad::RUNTIME_LIBRARY));
        let journal_dir = cfg.journal_dir.clone().unwrap_or_else(default_journal_dir);
        if journal_dir.exists() {
            return Err(Error::Config(format!(
                "journal directory {} already exists",
                journal_dir.display()
            )));
        }
        if cfg.diarization.is_some() && cfg.transcription.is_none() {
            return Err(Error::Config(
                "diarization labels transcripts: it needs transcription".into(),
            ));
        }
        let mut rc = RecorderConfig::new(&journal_dir);
        rc.mic = selector(&cfg.mic, "mic")?;
        rc.system = selector(&cfg.system, "system")?;
        if rc.mic.is_none() && rc.system.is_none() {
            return Err(Error::Config("both mic and system are \"none\"".into()));
        }
        if cfg.processing {
            let aec = match cfg.echo_cancellation.as_str() {
                "auto" => sd_dsp::mic::AecMode::Auto,
                "on" => sd_dsp::mic::AecMode::On,
                "off" => sd_dsp::mic::AecMode::Off,
                other => {
                    return Err(Error::Config(format!(
                        "echo_cancellation must be \"auto\", \"on\" or \"off\", not {other:?}"
                    )));
                }
            };
            let vad = cfg.models_dir.join("silero_vad_16k_op15.onnx");
            if !vad.exists() {
                return Err(Error::Config(format!(
                    "{} not found; fetch the models first (group \"core\")",
                    vad.display()
                )));
            }
            rc.processing = Some(sd_engine::ProcessingConfig {
                mic: sd_dsp::mic::MicConfig {
                    aec,
                    gain_control: cfg.gain_control,
                    noise_suppression: None,
                    ..Default::default()
                },
                vad_model: Some(vad),
                ..Default::default()
            });
        }
        let (notices_tx, notices) = crossbeam_channel::unbounded();
        if let Some((setup, warnings)) = asr_setup(&cfg)? {
            rc.asr = Some(setup);
            for message in warnings {
                let _ = notices_tx.send(Event::Warning { message });
            }
        }
        let recorder = Recorder::start(rc).map_err(|e| Error::Engine(e.to_string()))?;
        Ok(Self {
            events: Events {
                rx: recorder.events().clone(),
                notices,
                levels: cfg.levels,
                health: cfg.health,
            },
            recorder: Some(recorder),
            journal_dir,
            started: Instant::now(),
        })
    }

    /// The next event, waiting up to `timeout`; `None` if none arrived in time. After
    /// [`Session::stop`], it returns the remaining events, then `None` at once.
    pub fn next_event(&self, timeout: Duration) -> Option<Event> {
        self.events.next(timeout)
    }

    /// A handle on the event stream for another thread.
    pub fn events(&self) -> Events {
        self.events.clone()
    }

    /// Switches `source` (`"mic"` or `"system"`) to a device id or `"default"`, without
    /// interrupting the timeline.
    pub fn set_device(&self, source: &str, device: &str) -> Result<()> {
        let source = parse_source(source)?;
        let Some(sel) = selector(device, "device")? else {
            return Err(Error::Config(
                "a running source cannot be switched to \"none\"".into(),
            ));
        };
        if let Some(r) = &self.recorder {
            r.set_device(source, sel);
        }
        Ok(())
    }

    /// Pauses: capture keeps running, but its audio is replaced by silence, so nothing is
    /// recorded or transcribed until [`Session::resume`]. Speech in progress ends (and is
    /// transcribed); event times keep counting from the start, pauses included.
    pub fn pause(&self) -> Result<()> {
        self.recorder()?.set_paused(true);
        Ok(())
    }

    /// Resumes after [`Session::pause`].
    pub fn resume(&self) -> Result<()> {
        self.recorder()?.set_paused(false);
        Ok(())
    }

    /// Whether the session is paused.
    pub fn is_paused(&self) -> bool {
        self.recorder.as_ref().is_some_and(|r| r.is_paused())
    }

    fn recorder(&self) -> Result<&Recorder> {
        self.recorder
            .as_ref()
            .ok_or_else(|| Error::Engine("the session has stopped".into()))
    }

    /// The journal directory (the crash-safe recording; `sdctl journal export` turns it into
    /// WAV files).
    pub fn journal_dir(&self) -> &Path {
        &self.journal_dir
    }

    /// Stops capture, finishes the transcription of queued speech and closes the journal. The
    /// events produced meanwhile stay available from [`Session::next_event`]. Stopping can take
    /// as long as the recognizer needs for its backlog (seconds on a GPU; on a slow CPU, up to
    /// the length of the speech still queued).
    pub fn stop(&mut self) -> Result<Summary> {
        let rec = self
            .recorder
            .take()
            .ok_or_else(|| Error::Engine("already stopped".into()))?;
        let s = rec.stop().map_err(|e| Error::Engine(e.to_string()))?;
        let sources = events::health(&s.health);
        let complete = sources.iter().all(|x| x.dropped_frames == 0);
        Ok(Summary {
            journal_dir: s.journal_dir,
            duration: self.started.elapsed().as_secs_f64(),
            sources,
            journaled_frames: s.health.journaled_frames,
            journal_errors: s.health.journal_errors,
            complete,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sd_asr::{Language, LanguageChoice};

    fn t(json: &str) -> Transcription {
        Config::from_json(&format!(r#"{{"transcription": {json}}}"#))
            .unwrap()
            .transcription
            .unwrap()
    }

    #[test]
    fn indic_is_used_when_installed_unless_switched_off() {
        let plan = asr_plan(&t("{}"), true).unwrap();
        assert!(
            plan.indic && plan.whisper,
            "Auto over every language needs both"
        );
        assert_eq!(plan.language, LanguageChoice::Auto);
        assert!(plan.wanted.is_empty() && plan.warnings.is_empty());

        let plan = asr_plan(&t("{}"), false).unwrap();
        assert!(!plan.indic && plan.whisper);
        assert!(
            plan.warnings.is_empty(),
            "nobody asked for an Indian language"
        );

        let plan = asr_plan(&t(r#"{"indic": false}"#), true).unwrap();
        assert!(!plan.indic);
        let plan = asr_plan(&t(r#"{"indic": true}"#), false).unwrap();
        assert!(
            plan.indic,
            "asked for explicitly: a missing model is an error at load"
        );
    }

    #[test]
    fn indian_languages_alone_run_without_whisper() {
        let plan = asr_plan(&t(r#"{"languages": ["hi", "Gujarati", "hi"]}"#), true).unwrap();
        assert_eq!(plan.wanted, [Language::Hindi, Language::Gujarati]);
        assert!(plan.indic && !plan.whisper);

        let plan = asr_plan(&t(r#"{"language": "ta"}"#), true).unwrap();
        assert!(plan.indic && !plan.whisper);

        let plan = asr_plan(&t(r#"{"languages": ["hi", "en"]}"#), true).unwrap();
        assert!(plan.indic && plan.whisper, "English needs Whisper");

        // A fixed language leaves Auto nothing to choose from.
        let plan = asr_plan(&t(r#"{"language": "en", "languages": ["hi"]}"#), true).unwrap();
        assert!(plan.wanted.is_empty() && plan.whisper);
        assert!(!plan.indic, "English alone never reaches IndicConformer");

        let plan = asr_plan(&t(r#"{"languages": ["en", "fr"], "indic": true}"#), true).unwrap();
        assert!(plan.whisper && !plan.indic && plan.warnings.is_empty());
    }

    #[test]
    fn indian_languages_on_whisper_are_reported() {
        let plan = asr_plan(&t(r#"{"languages": ["hi", "en"]}"#), false).unwrap();
        assert!(!plan.indic && plan.whisper);
        let w = plan.warnings.join(" ");
        assert!(w.contains("not installed") && w.contains("Hindi"), "{w}");
        assert!(!w.contains("English"), "{w}");

        let plan = asr_plan(&t(r#"{"language": "gu", "indic": false}"#), true).unwrap();
        assert!(plan.warnings[0].contains("switched off"));
    }

    #[test]
    fn mixed_speech_kept_as_spoken_leans_towards_the_indian_language() {
        // A Hindi and English meeting: both engines, and by default no lean.
        let plan = asr_plan(&t(r#"{"languages": ["hi", "en"]}"#), true).unwrap();
        assert_eq!(plan.wanted, [Language::Hindi, Language::English]);
        assert!(plan.whisper && plan.indic);
        assert_eq!(plan.lean, 0.0);

        // Kept as spoken: the same languages and engines, so an English sentence is still
        // written in English, and a sentence that could be either goes to Hindi.
        let plan = asr_plan(
            &t(r#"{"languages": ["hi", "en"], "mixed_speech": "native"}"#),
            true,
        )
        .unwrap();
        assert_eq!(plan.wanted, [Language::Hindi, Language::English]);
        assert!(plan.whisper && plan.indic && plan.warnings.is_empty());
        assert!(plan.lean > 0.0);

        // No languages named: every language stays available.
        let plan = asr_plan(&t(r#"{"mixed_speech": "native"}"#), true).unwrap();
        assert!(plan.wanted.is_empty() && plan.whisper && plan.indic);
        assert!(plan.lean > 0.0);

        // Only Indian languages: nothing to lean between, and nothing to report.
        let plan = asr_plan(
            &t(r#"{"languages": ["hi", "gu"], "mixed_speech": "native"}"#),
            true,
        )
        .unwrap();
        assert!(!plan.whisper && plan.indic && plan.warnings.is_empty());
        assert_eq!(plan.lean, 0.0);

        // A fixed language is not Auto's business.
        let plan = asr_plan(&t(r#"{"language": "en", "mixed_speech": "native"}"#), true).unwrap();
        assert!(plan.whisper && !plan.indic && plan.warnings.is_empty());
        assert_eq!(plan.lean, 0.0);
    }

    #[test]
    fn the_compact_encoder_must_be_there_when_asked_for() {
        let dir = std::env::temp_dir().join(format!("sd-compact-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let message = match compact_encoder(&dir) {
            Err(Error::Config(m)) => m,
            other => panic!("{other:?}"),
        };
        assert!(
            message.contains("encoder.int8.onnx")
                && message.ends_with("make it once with tools/models/quantize_indicconformer.py"),
            "{message}"
        );
        std::fs::write(dir.join("encoder.int8.onnx"), b"").unwrap();
        assert!(compact_encoder(&dir).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn custom_words_are_reported_where_they_cannot_do_anything() {
        use sd_asr::Language::{English, Hindi, Tamil};
        let dir = std::env::temp_dir().join(format!("sd-custom-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hi.bin"), b"").unwrap();
        let list = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let said = |words: &[&str], lm: Option<&Path>, languages: &[sd_asr::Language]| {
            custom_words_warnings(&list(words), lm, languages)
        };
        // nothing listed: never mentioned
        assert!(said(&[], None, &[]).is_empty());
        assert!(said(&["", "  "], None, &[English]).is_empty());
        // a word model for a language of the session: nothing to report
        assert!(said(&["निखिल"], Some(&dir), &[]).is_empty());
        assert!(said(&["निखिल"], Some(&dir), &[Hindi, English]).is_empty());
        // no IndicConformer or no language models, or no word model for the session's languages
        for (lm, languages) in [
            (None, &[Hindi][..]),
            (Some(dir.as_path()), &[Tamil, English][..]),
            (Some(dir.as_path()), &[English][..]),
        ] {
            let warnings = said(&["निखिल"], lm, languages);
            assert_eq!(warnings.len(), 1, "{languages:?}");
            assert!(warnings[0].contains("no effect"), "{warnings:?}");
        }
        // a word in Latin letters cannot match
        let warnings = said(&["Nikhil", "निखिल"], Some(&dir), &[Hindi]);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("1 of the custom_words"),
            "{warnings:?}"
        );
        // a very long list
        let many: Vec<String> = (0..=MANY_CUSTOM_WORDS).map(|i| format!("शब्द{i}")).collect();
        let warnings = custom_words_warnings(&many, Some(&dir), &[Hindi]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("1001 entries"), "{warnings:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn english_as_english_is_reported_where_it_cannot_do_anything() {
        let said = |plan: &AsrPlan| {
            plan.warnings
                .iter()
                .any(|w| w.contains("english_as_english"))
        };
        // any language, or one with a word list: nothing to report
        for json in [
            r#"{"english_as_english": true}"#,
            r#"{"languages": ["hi", "en"], "english_as_english": true}"#,
            r#"{"language": "gu", "english_as_english": true}"#,
            r#"{"languages": ["mr", "ta"], "english_as_english": true}"#,
            r#"{"languages": ["ta", "en"], "english_as_english": true}"#,
            r#"{"language": "ur", "english_as_english": true}"#,
        ] {
            assert!(!said(&asr_plan(&t(json), true).unwrap()), "{json}");
        }
        // no IndicConformer, or no Indian language
        assert!(said(
            &asr_plan(
                &t(r#"{"languages": ["hi", "en"], "english_as_english": true}"#),
                false
            )
            .unwrap()
        ));
        assert!(said(
            &asr_plan(
                &t(r#"{"languages": ["fr", "en"], "english_as_english": true}"#),
                true
            )
            .unwrap()
        ));
        assert!(said(
            &asr_plan(
                &t(r#"{"language": "en", "english_as_english": true}"#),
                true
            )
            .unwrap()
        ));
        // off (the default): never mentioned
        assert!(!said(
            &asr_plan(&t(r#"{"languages": ["ta", "en"]}"#), true).unwrap()
        ));
    }

    #[test]
    fn mixed_speech_native_without_its_engine_is_reported_and_changes_nothing() {
        let plan = asr_plan(
            &t(r#"{"languages": ["hi", "en"], "mixed_speech": "native"}"#),
            false,
        )
        .unwrap();
        assert_eq!(plan.wanted, [Language::Hindi, Language::English]);
        assert!(plan.whisper && !plan.indic);
        assert_eq!(plan.lean, 0.0);
        assert!(
            plan.warnings.iter().any(|w| w.contains("no effect")),
            "{:?}",
            plan.warnings
        );

        // English and French: there is no Indian language to keep.
        let plan = asr_plan(
            &t(r#"{"languages": ["en", "fr"], "mixed_speech": "native"}"#),
            true,
        )
        .unwrap();
        assert_eq!(plan.wanted, [Language::English, Language::French]);
        assert!(plan.warnings.iter().any(|w| w.contains("no effect")));

        match asr_plan(&t(r#"{"mixed_speech": "hindi"}"#), true) {
            Err(Error::Config(m)) => assert!(m.contains("mixed_speech"), "{m}"),
            other => panic!("expected a configuration error, got {other:?}"),
        }
    }

    #[test]
    fn a_language_without_an_engine_is_an_error_at_start() {
        let message = |json: &str, installed: bool| match asr_plan(&t(json), installed) {
            Err(Error::Config(m)) => m,
            other => panic!("expected a configuration error, got {other:?}"),
        };
        // Whisper has no Odia.
        assert!(message(r#"{"language": "or"}"#, false).contains("IndicConformer"));
        assert!(message(r#"{"languages": ["en", "or"]}"#, false).contains("Odia"));
        // No Whisper model: English has no engine, and with nothing installed nothing does.
        assert!(message(r#"{"whisper_model": null, "language": "en"}"#, true).contains("Whisper"));
        assert!(message(r#"{"whisper_model": null}"#, false).contains("IndicConformer"));
        assert!(message(r#"{"languages": ["klingon"]}"#, true).contains("languages"));
    }

    #[test]
    fn the_language_models_are_found_next_to_the_models() {
        let dir = std::env::temp_dir().join(format!("sd-lm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config {
            models_dir: dir.clone(),
            ..Default::default()
        };
        assert_eq!(indic_lm_dir(&cfg, &t("{}")), None, "no lm directory yet");
        std::fs::create_dir_all(dir.join("lm")).unwrap();
        assert_eq!(indic_lm_dir(&cfg, &t("{}")), Some(dir.join("lm")));
        assert_eq!(indic_lm_dir(&cfg, &t(r#"{"indic_lm": "none"}"#)), None);
        assert_eq!(
            indic_lm_dir(&cfg, &t(r#"{"indic_lm": "other"}"#)),
            Some(dir.join("other"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_word_model_without_its_letter_model_is_reported() {
        let dir = std::env::temp_dir().join(format!("sd-letters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["hi.bin", "hi.letters.bin", "ta.bin", "gu.bin"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        // All languages: Tamil and Gujarati lack the letter model; Hindi has both, and the
        // languages without a word model are not this warning's business.
        let all = letter_model_warning(&dir, &[]).expect("a warning");
        assert!(all.contains("gu, ta") && !all.contains("hi"), "{all}");
        // Only the session's own languages are named.
        let named = letter_model_warning(&dir, &[Language::Tamil, Language::English]);
        assert!(named.is_some_and(|w| w.contains("for ta in")));
        assert_eq!(letter_model_warning(&dir, &[Language::Hindi]), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
