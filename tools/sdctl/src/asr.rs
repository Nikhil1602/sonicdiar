//! `sdctl asr eval`: measure an ASR engine on the FLEURS subsets (tools/testdata/fetch_fleurs.py).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use sd_asr::Language;
use sd_asr::ctc_beam::BeamConfig;
use sd_asr::indic::{Decoding, IndicConfig, IndicConformer};
use sd_asr::metrics::{ErrorCount, char_errors, word_errors};

use crate::CliResult;

#[derive(clap::Subcommand)]
pub enum Cmd {
    /// Word/character error rate, language-ID accuracy and speed per language.
    Eval(EvalArgs),
    /// Rescore `asr eval --out` TSVs with stricter and more lenient text comparison.
    Score(ScoreArgs),
    /// Build a word trigram language model (Kneser-Ney) from a text corpus.
    LmBuild(LmBuildArgs),
    /// Build a letter language model from a text corpus (used beside the word model).
    LettersBuild(LettersBuildArgs),
    /// Tune IndicConformer's LM decoding (weight, word bonus, unknown-word penalty, letter-model
    /// weight) on a FLEURS split: the encoder runs once per clip, then every setting is decoded.
    TuneLm(TuneLmArgs),
    /// Transcribe WAV files with Whisper and print segments, words and timings.
    Transcribe(TranscribeArgs),
    /// Show what SonicDiar finds on this PC and which models suit it.
    Machine(MachineArgs),
}

#[derive(clap::Args)]
pub struct MachineArgs {
    /// Also time these Whisper models on the processor and on every graphics card, with the
    /// short run that the automatic choice makes at the start of a session.
    #[arg(long)]
    time: Vec<PathBuf>,
}

#[derive(clap::Args)]
pub struct TranscribeArgs {
    /// 16 kHz mono WAV files.
    #[arg(required = true)]
    wavs: Vec<PathBuf>,
    #[arg(long, default_value = "models/ggml-small.bin")]
    model: PathBuf,
    /// auto or a language code.
    #[arg(long, default_value = "auto")]
    language: String,
    #[arg(long, default_value_t = 1)]
    beam: usize,
    #[arg(long, default_value_t = 128)]
    ctx_margin: u32,
    #[arg(long, default_value_t = 500)]
    detect_ctx: u32,
    #[arg(long)]
    detect_margin: Option<u32>,
    /// The original full 30 s window (slower).
    #[arg(long)]
    full_window: bool,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(clap::Args)]
pub struct TuneLmArgs {
    /// IndicConformer assets directory.
    #[arg(long, default_value = "models/indicconformer/assets")]
    indic: PathBuf,
    /// Directory of `<code>.bin` language models.
    #[arg(long, default_value = "models/lm")]
    lm_dir: PathBuf,
    /// FLEURS split to tune on (use dev; report on test).
    #[arg(long, default_value = "bench/data/fleurs-dev")]
    data: PathBuf,
    /// Comma-separated languages.
    #[arg(long)]
    langs: String,
    #[arg(long, default_value_t = 100)]
    limit: usize,
    #[arg(long)]
    threads: Option<usize>,
    #[arg(long, default_value = "0.05,0.1,0.2,0.3,0.5", value_delimiter = ',')]
    alphas: Vec<f32>,
    #[arg(
        long,
        default_value = "0,0.25,0.5,1",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    betas: Vec<f32>,
    #[arg(
        long,
        default_value = "0,-2,-5",
        value_delimiter = ',',
        allow_hyphen_values = true
    )]
    unks: Vec<f32>,
    /// Letter-model weights to try, where `<lm-dir>/<code>.letters.bin` exists (0: without).
    #[arg(long, default_value = "0,0.2", value_delimiter = ',')]
    letters: Vec<f32>,
    /// Bonus per letter (nats, before the weight).
    #[arg(long, default_value_t = BeamConfig::default().letter_bonus, allow_hyphen_values = true)]
    letter_bonus: f32,
    #[arg(long, default_value_t = 32)]
    beam: usize,
}

/// IndicConformer decoding options.
#[derive(clap::Args, Debug, Clone)]
pub struct IndicOpts {
    /// Load IndicConformer's encoder with 8-bit weights, `encoder.int8.onnx` in the assets
    /// directory (made by tools/models/quantize_indicconformer.py): about a third of the
    /// memory.
    #[arg(long)]
    pub indic_compact: bool,
    /// IndicConformer decoding: ctc or rnnt.
    #[arg(long, default_value = "ctc")]
    pub indic_decoding: Decoding,
    /// Directory of word language models `<code>.bin` (`sdctl asr lm-build`): CTC decoding
    /// then uses beam search with the model of the language, where one exists.
    #[arg(long)]
    pub indic_lm: Option<PathBuf>,
    /// Beam width for LM decoding.
    #[arg(long, default_value_t = 32)]
    pub lm_beam: usize,
    /// Word-model weight [default: 0.1 with a letter model, 0.2 without].
    #[arg(long)]
    pub lm_alpha: Option<f32>,
    /// Bonus per word in nats [default: 0.25 with a letter model, 0.5 without].
    #[arg(long, allow_hyphen_values = true)]
    pub lm_beta: Option<f32>,
    /// Penalty in nats for a word outside the word model's vocabulary [default: -2 with a
    /// letter model, -5 without].
    #[arg(long, allow_hyphen_values = true)]
    pub lm_unk: Option<f32>,
    /// Weight of the letter models `<code>.letters.bin` in the same directory
    /// (`sdctl asr letters-build`); 0 turns them off [default: 0.2].
    #[arg(long)]
    pub lm_letters: Option<f32>,
    /// Bonus per letter in nats, before the weight [default: 1].
    #[arg(long, allow_hyphen_values = true)]
    pub lm_letter_bonus: Option<f32>,
    /// Keep spoken numbers as words (by default they are written as digits where a
    /// verified number table exists).
    #[arg(long)]
    pub no_itn: bool,
    /// Write the English words of a sentence in an Indian language in English letters
    /// ("बेसिकली" becomes "basically"). Off by default, so that error rates are measured on
    /// the model's own output.
    #[arg(long)]
    pub english_words: bool,
    /// File of names and terms the session expects, one to a line, in the script of the
    /// language they are spoken in ("નિખિલ"). IndicConformer then writes them more often,
    /// where the language has a word model (--indic-lm); an ending may follow a listed word.
    #[arg(long)]
    pub custom_words: Option<PathBuf>,
    /// Bonus in nats for each letter of a word from --custom-words [default: 1].
    #[arg(long, allow_hyphen_values = true)]
    pub lm_word_bonus: Option<f32>,
    /// Auto with both engines: lean towards the Indian languages (positive) or away from
    /// them when a sentence could be either.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub auto_lean: f32,
}

#[derive(clap::Args)]
pub struct LettersBuildArgs {
    /// Text corpus, one sentence per line (e.g. bench/data/indiccorp/hi.txt).
    #[arg(long)]
    corpus: PathBuf,
    /// Output model file (e.g. models/lm/hi.letters.bin).
    #[arg(long)]
    out: PathBuf,
    /// Letters per n-gram (2 to 8).
    #[arg(long, default_value_t = sd_asr::letters::LetterBuildConfig::default().order)]
    order: usize,
    /// Drop n-grams of four letters and more seen fewer times than this.
    #[arg(long, default_value_t = sd_asr::letters::LetterBuildConfig::default().min_count)]
    min_count: u32,
}

#[derive(clap::Args)]
pub struct LmBuildArgs {
    /// Text corpus, one sentence per line (e.g. bench/data/indiccorp/hi.txt).
    #[arg(long)]
    corpus: PathBuf,
    /// Output model file (e.g. models/lm/hi.bin).
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 3)]
    order: usize,
    /// Vocabulary size (most frequent words).
    #[arg(long, default_value_t = 200_000)]
    vocab: usize,
    /// Drop bigrams/trigrams seen fewer times than this from the stored model.
    #[arg(long, default_value_t = 2)]
    min_count: u32,
}

#[derive(clap::Args)]
pub struct ScoreArgs {
    /// TSV files written by `sdctl asr eval --out` (or by other engines in the same format).
    #[arg(required = true)]
    tsv: Vec<PathBuf>,
    /// Write spoken numbers in the hypotheses as digits before scoring (sd_asr::itn), with
    /// this minimum value for a single number word.
    #[arg(long)]
    itn_min: Option<u64>,
    /// With --itn-min: also write each row (language, reference, hypothesis after
    /// conversion) to this TSV, for inspection.
    #[arg(long)]
    rewritten: Option<PathBuf>,
}

#[derive(clap::Args)]
pub struct EvalArgs {
    /// Whisper ggml model file.
    #[arg(long)]
    model: Option<PathBuf>,
    /// IndicConformer assets directory (models/indicconformer/assets). With --model too,
    /// Indic languages are routed to IndicConformer and Auto uses Whisper then IndicConformer.
    #[arg(long)]
    indic: Option<PathBuf>,
    #[command(flatten)]
    indic_opts: IndicOpts,
    /// Directory with one FLEURS subset per language (bench/data/fleurs).
    #[arg(long, default_value = "bench/data/fleurs")]
    data: PathBuf,
    /// Comma-separated languages (codes or names), or "all".
    #[arg(long, default_value = "all")]
    langs: String,
    /// "fixed": decode with the true language; "auto": detect among the product languages the
    /// engines support, then decode; "lid": language detection only (no decoding).
    #[arg(long, default_value = "fixed")]
    mode: String,
    /// Utterances per language.
    #[arg(long, default_value_t = 100)]
    limit: usize,
    #[arg(long)]
    threads: Option<usize>,
    /// Beam width (1 = greedy).
    #[arg(long, default_value_t = 5)]
    beam: usize,
    #[arg(long)]
    gpu: bool,
    /// GPU index (whisper.cpp device order).
    #[arg(long, default_value_t = 0)]
    gpu_device: i32,
    /// Whisper: encode each utterance plus this many 20 ms frames instead of the full 30 s.
    #[arg(long, default_value_t = 128)]
    ctx_margin: u32,
    /// Whisper: language detection encodes at most this many 20 ms frames (0: the full 30 s).
    #[arg(long, default_value_t = 500)]
    detect_ctx: u32,
    /// Whisper: language detection encodes each utterance plus this many 20 ms frames, up to
    /// --detect-ctx (1500: always --detect-ctx) [default: what is right for the model].
    #[arg(long)]
    detect_margin: Option<u32>,
    /// Whisper: the original full 30 s window for transcription and detection (slower).
    #[arg(long)]
    full_window: bool,
    /// Evaluate on this many seconds of each utterance, from where its speech starts (plus
    /// --clip-offset): live sentences are 1 to 3 s long, FLEURS utterances about 12 s.
    #[arg(long)]
    pub clip_seconds: Option<f32>,
    /// With --clip-seconds: start this many seconds after the speech starts.
    #[arg(long, default_value_t = 0.0)]
    pub clip_offset: f32,
    /// Cut each utterance into sentences with the voice detector and transcribe them one by
    /// one, as a live session does; the joined text is scored. Also prints how long a
    /// sentence takes.
    #[arg(long)]
    live: bool,
    /// Write every hypothesis to this TSV.
    #[arg(long)]
    out: Option<PathBuf>,
}

/// Transcription options shared by `sdctl process` and `sdctl record`.
#[derive(clap::Args, Debug, Clone)]
pub struct AsrArgs {
    /// Transcribe with this Whisper ggml model (English, Chinese, Spanish, French; the Indic
    /// languages too when --indic is not given).
    #[arg(long)]
    pub asr_model: Option<PathBuf>,
    /// Transcribe the Indic languages (Odia included) with IndicConformer from this assets
    /// directory (models/indicconformer/assets). Auto then identifies the language in two
    /// stages: Whisper, then IndicConformer within the Indic languages.
    #[arg(long)]
    pub indic: Option<PathBuf>,
    #[command(flatten)]
    pub indic_opts: IndicOpts,
    /// Transcription language: auto (default) or a language name/code.
    #[arg(long, default_value = "auto")]
    pub language: String,
    /// Run Whisper on the GPU (Vulkan builds).
    #[arg(long)]
    pub gpu: bool,
    #[arg(long, default_value_t = 1)]
    pub gpu_device: i32,
    /// Whisper model to change to if recognition falls behind the speech (on the same device).
    #[arg(long)]
    pub asr_lighter: Option<PathBuf>,
    /// CPU threads per engine.
    #[arg(long)]
    pub asr_threads: Option<usize>,
    /// Also print partial results.
    #[arg(long)]
    pub partials: bool,
    /// Streaming policy, for measurements: new audio between two partials (ms).
    #[arg(long)]
    pub partial_interval_ms: Option<u64>,
    /// Streaming policy, for measurements: audio before the first partial (ms).
    #[arg(long)]
    pub min_partial_ms: Option<u64>,
    /// Streaming policy, for measurements: how far the system stream must be past a mic
    /// sentence before it is shown (ms; it was 4000 until December 2026).
    #[arg(long)]
    pub bleed_lookahead_ms: Option<u64>,
    /// Speaker diarization of the transcripts (per source), with revisions.
    #[arg(long)]
    pub diarize: bool,
    /// WeSpeaker embedding model for --diarize.
    #[arg(long, default_value = "models/wespeaker_en_voxceleb_resnet34_LM.onnx")]
    pub diar_model: PathBuf,
    /// Overlap detection model for --diarize (marks where a second speaker talks at once);
    /// skipped if the file is missing or with --no-overlap.
    #[arg(long, default_value = "models/pyannote_segmentation_3_0.onnx")]
    pub seg_model: PathBuf,
    #[arg(long)]
    pub no_overlap: bool,
}

impl AsrArgs {
    pub fn enabled(&self) -> bool {
        self.asr_model.is_some() || self.indic.is_some()
    }

    /// The engine setup for the recorder or the offline processor; None when no engine is
    /// given.
    pub fn setup(&self) -> Result<Option<sd_engine::AsrSetup>, Box<dyn std::error::Error>> {
        if !self.enabled() {
            return Ok(None);
        }
        let whisper = sonicdiar::engines::WhisperOptions {
            gpu: self.gpu,
            gpu_device: self.gpu_device,
            ..Default::default()
        };
        let threads = self.asr_threads;
        let indic = Indic::load(self.indic.as_deref(), &self.indic_opts.options()?, threads)?;
        let engines =
            indic.with_whisper(self.asr_model.as_deref().map(|m| (m, &whisper)), threads)?;
        let lighter = self.asr_lighter.clone().map(|model| {
            let load: sd_engine::Lighter = std::sync::Arc::new(move || {
                let engines = indic
                    .with_whisper(Some((&model, &whisper)), threads)
                    .map_err(|e| e.to_string())?;
                Ok(sd_engine::LighterEngines {
                    router: engines.router,
                    detector: Some(engines.detector),
                    models: sd_engine::AsrModels {
                        whisper: Some(model.display().to_string()),
                        reason: format!("fell behind: changed to {}", model.display()),
                        ..Default::default()
                    },
                })
            });
            load
        });
        let mut stream = sd_asr::stream::StreamConfig::default();
        if let Some(v) = self.partial_interval_ms {
            stream.partial_interval_ms = v;
        }
        if let Some(v) = self.min_partial_ms {
            stream.min_partial_ms = v;
        }
        if let Some(v) = self.bleed_lookahead_ms {
            stream.bleed_lookahead_ms = v;
        }
        Ok(Some(sd_engine::AsrSetup {
            config: sd_asr::runner::AsrConfig {
                language: self.language.parse()?,
                allowed: engines.supported.clone(),
                partials: self.partials,
                stream,
                ..Default::default()
            },
            router: engines.router,
            detector: Some(engines.detector),
            speakers: if self.diarize {
                let seg = (!self.no_overlap && self.seg_model.exists())
                    .then_some(self.seg_model.as_path());
                if seg.is_none() && !self.no_overlap {
                    eprintln!(
                        "note: {} not found, overlapped speech is not marked",
                        self.seg_model.display()
                    );
                }
                Some(sd_engine::diarization::speaker_factory(
                    &self.diar_model,
                    seg,
                    2,
                    sd_diar::online::OnlineConfig::default(),
                )?)
            } else {
                None
            },
            lighter,
        }))
    }
}

pub use sonicdiar::engines::{Engines, Indic};

impl IndicOpts {
    /// The engine options these flags describe. Reads the --custom-words file.
    pub fn options(&self) -> std::io::Result<sonicdiar::engines::IndicOptions> {
        let custom_words = match &self.custom_words {
            Some(path) => std::fs::read_to_string(path)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", path.display())))?
                .lines()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect(),
            None => Vec::new(),
        };
        Ok(sonicdiar::engines::IndicOptions {
            compact: self.indic_compact,
            decoding: self.indic_decoding,
            lm: self.indic_lm.clone(),
            lm_beam: self.lm_beam,
            lm_alpha: self.lm_alpha,
            lm_beta: self.lm_beta,
            lm_unk: self.lm_unk,
            lm_letters: self.lm_letters,
            lm_letter_bonus: self.lm_letter_bonus,
            numbers_as_digits: !self.no_itn,
            english_as_english: self.english_words,
            custom_words,
            custom_bonus: self.lm_word_bonus,
            auto_lean: self.auto_lean,
        })
    }
}

pub fn run(cmd: Cmd) -> CliResult {
    match cmd {
        Cmd::Eval(a) => eval(a),
        Cmd::Score(a) => score(a),
        Cmd::LmBuild(a) => lm_build(a),
        Cmd::LettersBuild(a) => letters_build(a),
        Cmd::TuneLm(a) => tune_lm(a),
        Cmd::Transcribe(a) => transcribe(a),
        Cmd::Machine(a) => machine(a),
    }
}

fn transcribe(a: TranscribeArgs) -> CliResult {
    let mut cfg = sd_asr::whisper::WhisperConfig::new(&a.model);
    cfg.beam_size = a.beam;
    if !a.full_window {
        cfg.ctx_margin = Some(a.ctx_margin);
        cfg.detect_ctx = a.detect_ctx;
        cfg.detect_margin = a.detect_margin;
    }
    if let Some(t) = a.threads {
        cfg.threads = t;
    }
    let w = sd_asr::whisper::WhisperEngine::new(cfg)?;
    let choice: sd_asr::LanguageChoice = a.language.parse()?;
    for wav in &a.wavs {
        let pcm = read_wav_16k(wav)?;
        let t0 = Instant::now();
        let t = w.transcribe(&pcm, choice, &sd_asr::Language::ALL)?;
        println!(
            "{} ({:.2} s audio, {:.2} s compute) [{}]",
            wav.display(),
            pcm.len() as f64 / 16_000.0,
            t0.elapsed().as_secs_f64(),
            t.language.code()
        );
        for s in &t.segments {
            println!(
                "  {:>6.2}-{:>6.2}  {}",
                s.start_ms as f64 / 1000.0,
                s.end_ms as f64 / 1000.0,
                s.text
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `seconds` of `pcm` (16 kHz) starting `offset` seconds after its speech starts: the first
/// 20 ms frame louder than a tenth of the loud frames' level (95th percentile), less 50 ms.
/// Shorter if the utterance ends first.
fn clip(pcm: &[f32], offset: f32, seconds: f32) -> Vec<f32> {
    const FRAME: usize = 320;
    let rms: Vec<f32> = pcm
        .as_chunks::<FRAME>()
        .0
        .iter()
        .map(|f| (f.iter().map(|v| v * v).sum::<f32>() / FRAME as f32).sqrt())
        .collect();
    if rms.is_empty() {
        return pcm.to_vec();
    }
    let mut sorted = rms.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = sorted[(sorted.len() - 1) * 95 / 100];
    let onset = rms.iter().position(|&v| v > 0.1 * loud).unwrap_or(0) * FRAME;
    let start = (onset.saturating_sub(800) + (offset.max(0.0) * 16_000.0) as usize).min(pcm.len());
    let end = (start + (seconds.max(0.0) * 16_000.0) as usize).min(pcm.len());
    pcm[start..end].to_vec()
}

fn read_wav_16k(path: &std::path::Path) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let r = hound::WavReader::open(path)?;
    let spec = r.spec();
    if spec.sample_rate != 16_000 || spec.channels != 1 {
        return Err(format!("{}: expected 16 kHz mono", path.display()).into());
    }
    Ok(match spec.sample_format {
        hound::SampleFormat::Int => r
            .into_samples::<i16>()
            .map(|s| s.map(|v| v as f32 / 32768.0))
            .collect::<Result<_, _>>()?,
        hound::SampleFormat::Float => r.into_samples::<f32>().collect::<Result<_, _>>()?,
    })
}

fn eval(a: EvalArgs) -> CliResult {
    let langs: Vec<Language> = if a.langs == "all" {
        Language::ALL.to_vec()
    } else {
        a.langs
            .split(',')
            .map(str::parse)
            .collect::<Result<_, _>>()?
    };
    let (auto, lid_only) = match a.mode.as_str() {
        "fixed" => (false, false),
        "auto" => (true, false),
        "lid" => (true, true),
        other => return Err(format!("--mode must be fixed, auto or lid, not {other}").into()),
    };
    let t_load = Instant::now();
    let engines = Engines::load(
        a.model.as_deref(),
        a.indic.as_deref(),
        &a.indic_opts.options()?,
        &{
            let o = sonicdiar::engines::WhisperOptions {
                beam: a.beam,
                gpu: a.gpu,
                gpu_device: a.gpu_device,
                ctx_margin: Some(a.ctx_margin),
                detect_ctx: a.detect_ctx,
                detect_margin: a.detect_margin,
            };
            if a.full_window { o.full_window() } else { o }
        },
        a.threads,
    )?;
    if a.model.is_some() {
        println!("whisper.cpp: {}", whisper_rs::print_system_info().trim());
    }
    let Engines {
        router,
        detector,
        supported,
        stages,
        ..
    } = engines;
    println!(
        "engines loaded in {:.1} s; mode {}; languages {}",
        t_load.elapsed().as_secs_f64(),
        a.mode,
        supported
            .iter()
            .map(|l| l.code())
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut tsv = match &a.out {
        Some(p) => {
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            let mut f = std::fs::File::create(p)?;
            use std::io::Write;
            write!(
                f,
                "language\tfile\tdetected\terrors\tref_len\treference\thypothesis"
            )?;
            if auto && stages.len() > 1 {
                for (name, _) in &stages {
                    write!(f, "\tprobs_{name}")?;
                }
            }
            writeln!(f)?;
            Some(f)
        }
        None => None,
    };

    println!(
        "{:<10} {:>4} {:>8} {:>8} {:>7}  {}",
        "language",
        "n",
        "metric",
        "rate",
        "rtf",
        if auto {
            "LID accuracy / confusions"
        } else {
            ""
        }
    );
    let (mut all_audio, mut all_time) = (0.0f64, 0.0f64);
    // --live: (seconds of speech, seconds to transcribe) of every sentence.
    let mut sentences: Vec<(f64, f64)> = Vec::new();
    for lang in langs {
        if !supported.contains(&lang) {
            println!(
                "{:<10}  not supported by the engines (skipped)",
                lang.name()
            );
            continue;
        }
        let dir = a.data.join(lang.fleurs_config());
        let manifest = std::fs::read_to_string(dir.join("manifest.tsv")).map_err(|e| {
            format!(
                "{}: {e} (run tools/testdata/fetch_fleurs.py)",
                dir.display()
            )
        })?;
        let mut total = ErrorCount::default();
        let (mut audio_s, mut time_s) = (0.0f64, 0.0f64);
        let (mut n, mut lid_ok) = (0usize, 0usize);
        // What Auto should answer: Urdu speech is written as Hindi by design.
        let expected =
            sd_asr::auto::same_speech_target(lang, &sd_asr::auto::SAME_SPEECH, &supported);
        let mut confusions: BTreeMap<Language, usize> = BTreeMap::new();
        for line in manifest.lines().skip(1).take(a.limit) {
            let mut cols = line.split('\t');
            let (Some(file), Some(reference)) = (cols.next(), cols.next()) else {
                continue;
            };
            let pcm = read_wav_16k(&dir.join(file))?;
            let pcm = match a.clip_seconds {
                Some(seconds) => clip(&pcm, a.clip_offset, seconds),
                None => pcm,
            };
            let t = Instant::now();
            // Auto: each stage's own probabilities, for offline analysis of the combination.
            let mut stage_probs = Vec::new();
            if auto && tsv.is_some() && stages.len() > 1 {
                for (_, d) in &stages {
                    stage_probs.push(d.detect(&pcm, &supported)?);
                }
            }
            let parts = if a.live {
                live_sentences(&pcm)?
            } else {
                Vec::new()
            };
            let mut joined: Option<sd_asr::Transcript> = None;
            for part in &parts {
                let t = Instant::now();
                let language = if auto {
                    let probs = detector.detect(part, &supported)?;
                    let top = probs.first().map_or(Language::English, |p| p.0);
                    sd_asr::auto::same_speech_target(top, &sd_asr::auto::SAME_SPEECH, &supported)
                } else {
                    lang
                };
                let tr = router.transcribe(part, language)?;
                sentences.push((part.len() as f64 / 16_000.0, t.elapsed().as_secs_f64()));
                joined = Some(match joined {
                    None => tr,
                    Some(mut j) => {
                        j.text = format!("{} {}", j.text, tr.text);
                        j
                    }
                });
            }
            let language = if joined.is_some() {
                lang
            } else if auto {
                let probs = detector.detect(&pcm, &supported)?;
                let top = probs.first().map_or(Language::English, |p| p.0);
                sd_asr::auto::same_speech_target(top, &sd_asr::auto::SAME_SPEECH, &supported)
            } else {
                lang
            };
            let tr = if let Some(j) = joined {
                j
            } else if lid_only {
                sd_asr::Transcript {
                    text: String::new(),
                    language,
                    language_probs: Vec::new(),
                    segments: Vec::new(),
                    words: Vec::new(),
                }
            } else {
                router.transcribe(&pcm, language)?
            };
            time_s += t.elapsed().as_secs_f64();
            audio_s += if a.live {
                parts.iter().map(|p| p.len() as f64 / 16_000.0).sum()
            } else {
                pcm.len() as f64 / 16_000.0
            };
            let e = if lang.scored_by_characters() {
                char_errors(reference, &tr.text)
            } else {
                word_errors(reference, &tr.text)
            };
            total.add(e);
            n += 1;
            if tr.language == expected {
                lid_ok += 1;
            } else {
                *confusions.entry(tr.language).or_default() += 1;
            }
            if let Some(f) = &mut tsv {
                use std::io::Write;
                write!(
                    f,
                    "{}\t{file}\t{}\t{}\t{}\t{reference}\t{}",
                    lang.code(),
                    tr.language.code(),
                    e.errors,
                    e.reference,
                    tr.text.replace(['\t', '\n'], " ")
                )?;
                for probs in &stage_probs {
                    let cells: Vec<String> = probs
                        .iter()
                        .map(|(l, p)| format!("{}:{p:.4}", l.code()))
                        .collect();
                    write!(f, "\t{}", cells.join(","))?;
                }
                writeln!(f)?;
            }
        }
        all_audio += audio_s;
        all_time += time_s;
        let lid = if auto {
            let mut c: Vec<_> = confusions.into_iter().collect();
            c.sort_by(|x, y| y.1.cmp(&x.1));
            let top: Vec<String> = c
                .iter()
                .take(3)
                .map(|(l, k)| format!("{}×{k}", l.code()))
                .collect();
            format!(
                "{:>5.1}%  {}",
                100.0 * lid_ok as f64 / n.max(1) as f64,
                top.join(" ")
            )
        } else {
            String::new()
        };
        println!(
            "{:<10} {:>4} {:>8} {:>7.1}% {:>7.3}  {lid}",
            lang.name(),
            n,
            if lang.scored_by_characters() {
                "CER"
            } else {
                "WER"
            },
            100.0 * total.rate(),
            time_s / audio_s.max(1e-9),
        );
    }
    println!(
        "overall real-time factor {:.3} ({:.0} s of audio in {:.0} s)",
        all_time / all_audio.max(1e-9),
        all_audio,
        all_time
    );
    if !sentences.is_empty() {
        let n = sentences.len();
        let slow = sentences.iter().filter(|(s, t)| t > s).count();
        let median = |f: fn(&(f64, f64)) -> f64| {
            let mut v: Vec<f64> = sentences.iter().map(f).collect();
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[(v.len() - 1) * 95 / 100])
        };
        let (length, _) = median(|s| s.0);
        let (time, time95) = median(|s| s.1);
        println!(
            "{n} sentences as a live session cuts them, {length:.1} s long (median): {time:.2} s to transcribe (median), {time95:.2} s (95th percentile); {slow} took longer than they last"
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn machine(a: MachineArgs) -> CliResult {
    let m = sonicdiar::auto::Machine::detect();
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    println!("processor threads   {}", m.threads);
    println!(
        "Whisper runs here   {}",
        if m.whisper_runs {
            "yes"
        } else {
            sd_asr::whisper::NEEDS_AVX2
        }
    );
    if let Some(mem) = m.memory {
        let available = mem
            .available
            .map_or("unknown".into(), |a| format!("{:.1} GB available", gb(a)));
        println!("memory              {:.1} GB, {available}", gb(mem.total));
    }
    for c in &m.graphics_cards {
        println!(
            "graphics card {}     {}{}, {:.1} GB, {:.1} GB free",
            c.index,
            c.name,
            if c.built_in { " (built in)" } else { "" },
            gb(c.memory_total),
            gb(c.memory_free)
        );
    }
    if m.graphics_cards.is_empty() {
        println!("graphics cards      none that this build can use");
    }
    println!("Whisper model       {}", m.recommended_whisper());
    println!(
        "IndicConformer      {}",
        if m.wants_compact() {
            "compact copy, if it has been made"
        } else {
            "published model"
        }
    );
    let places = std::iter::once(None).chain(m.graphics_cards.iter().map(Some));
    for card in places {
        for model in &a.time {
            let t = Instant::now();
            let engines = Engines::load(
                Some(model),
                None,
                &Default::default(),
                &sonicdiar::engines::WhisperOptions {
                    gpu: card.is_some(),
                    gpu_device: card.map_or(0, |c| c.index),
                    ..Default::default()
                },
                None,
            )?;
            let loaded = t.elapsed();
            let Some(whisper) = &engines.whisper else {
                continue;
            };
            let trial = whisper.trial()?;
            println!(
                "{} on {}: trial {} ms, {:.1} s with loading",
                model.display(),
                card.map_or("the processor", |c| &c.name),
                trial.as_millis(),
                (loaded + trial).as_secs_f64()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The sentences of `pcm` as a live session cuts them (Silero VAD, default settings).
fn live_sentences(pcm: &[f32]) -> Result<Vec<Vec<f32>>, Box<dyn std::error::Error>> {
    Ok(crate::diar::vad_regions(pcm)?
        .iter()
        .map(|&(a, b)| pcm[(a as usize).min(pcm.len())..(b as usize).min(pcm.len())].to_vec())
        .filter(|p| !p.is_empty())
        .collect())
}

/// Per language: strict WER (as `eval`), lenient WER, lenient CER, and lenient WER on the
/// utterances whose reference has no digits (engines write numbers as words or digits, and
/// FLEURS references mix both, so this isolates the number-format effect).
fn score(a: ScoreArgs) -> CliResult {
    use sd_asr::metrics::{char_errors_lenient, word_errors_lenient};
    use std::io::Write;
    let mut rewritten = match &a.rewritten {
        Some(p) => {
            let mut f = std::fs::File::create(p)?;
            writeln!(f, "language\treference\thypothesis_before\thypothesis")?;
            Some(f)
        }
        None => None,
    };
    for path in &a.tsv {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut lines = text.lines();
        let header: Vec<&str> = lines.next().unwrap_or_default().split('\t').collect();
        let col = |name: &str| {
            header
                .iter()
                .position(|h| *h == name)
                .ok_or_else(|| format!("{}: no column {name}", path.display()))
        };
        let (c_lang, c_ref, c_hyp) = (col("language")?, col("reference")?, col("hypothesis")?);
        #[derive(Default)]
        struct Acc {
            n: usize,
            strict: ErrorCount,
            words: ErrorCount,
            chars: ErrorCount,
            no_digits: ErrorCount,
            n_no_digits: usize,
            /// Numbers written as digits by --itn-min, and how many of them occur in the
            /// reference.
            digits_written: usize,
            digits_in_reference: usize,
        }
        let mut per: BTreeMap<String, Acc> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for line in lines {
            let cells: Vec<&str> = line.split('\t').collect();
            let (Some(lang), Some(r), Some(h)) =
                (cells.get(c_lang), cells.get(c_ref), cells.get(c_hyp))
            else {
                continue;
            };
            let language: Option<Language> = lang.parse().ok();
            if !order.iter().any(|o| o == lang) {
                order.push(lang.to_string());
            }
            let itn_h;
            let h = match (
                a.itn_min,
                language.and_then(sd_asr::itn::NumberWords::for_language),
            ) {
                (Some(min_value), Some(words)) => {
                    itn_h = words.rewrite(h, &sd_asr::itn::ItnConfig { min_value });
                    itn_h.as_str()
                }
                _ => *h,
            };
            if let Some(f) = &mut rewritten {
                writeln!(f, "{lang}\t{r}\t{}\t{h}", cells[c_hyp])?;
            }
            let acc = per.entry(lang.to_string()).or_default();
            if a.itn_min.is_some() {
                let numbers = |t: &str| -> Vec<String> {
                    sd_asr::metrics::normalize_lenient(t)
                        .split(' ')
                        .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()))
                        .map(str::to_string)
                        .collect()
                };
                let before = numbers(cells[c_hyp]);
                let reference = numbers(r);
                for n in numbers(h) {
                    if !before.contains(&n) {
                        acc.digits_written += 1;
                        acc.digits_in_reference += usize::from(reference.contains(&n));
                    }
                }
            }
            acc.n += 1;
            let by_chars = language.is_some_and(|l| l.scored_by_characters());
            acc.strict.add(if by_chars {
                char_errors(r, h)
            } else {
                word_errors(r, h)
            });
            acc.words.add(word_errors_lenient(r, h));
            acc.chars.add(char_errors_lenient(r, h));
            if !sd_asr::metrics::normalize_lenient(r)
                .chars()
                .any(|c| c.is_ascii_digit())
            {
                acc.n_no_digits += 1;
                acc.no_digits.add(word_errors_lenient(r, h));
            }
        }
        println!("{}", path.display());
        println!(
            "  {:<10} {:>4} {:>11} {:>9} {:>9} {:>17}{}",
            "language",
            "n",
            "strict",
            "lenient",
            "CER",
            "lenient, no digits",
            if a.itn_min.is_some() {
                "   numbers written (in reference)"
            } else {
                ""
            }
        );
        for lang in &order {
            let acc = &per[lang];
            let name = lang
                .parse::<Language>()
                .map_or(lang.clone(), |l| l.name().to_string());
            println!(
                "  {:<10} {:>4} {:>10.1}% {:>8.1}% {:>8.1}% {:>9.1}% (n={})",
                name,
                acc.n,
                100.0 * acc.strict.rate(),
                100.0 * acc.words.rate(),
                100.0 * acc.chars.rate(),
                100.0 * acc.no_digits.rate(),
                acc.n_no_digits
            );
            if a.itn_min.is_some() {
                println!(
                    "{:>88}",
                    format!(
                        "{} ({}, {:.0}%)",
                        acc.digits_written,
                        acc.digits_in_reference,
                        100.0 * acc.digits_in_reference as f64 / acc.digits_written.max(1) as f64
                    )
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn lm_build(a: LmBuildArgs) -> CliResult {
    let t = Instant::now();
    let cfg = sd_asr::lm::BuildConfig {
        order: a.order,
        vocab: a.vocab,
        min_count: a.min_count,
    };
    let (lm, rep) = sd_asr::lm::build(&a.corpus, &cfg)?;
    if let Some(d) = a.out.parent() {
        std::fs::create_dir_all(d)?;
    }
    lm.save(&a.out)?;
    let bytes = std::fs::metadata(&a.out)?.len();
    println!(
        "{}: {} sentences, {} words ({} distinct, {:.2}% outside the {}-word vocabulary)",
        a.corpus.display(),
        rep.sentences,
        rep.tokens,
        rep.distinct_words,
        100.0 * rep.oov_rate,
        a.vocab
    );
    println!(
        "  n-grams stored per order {:?}; discounts {:?}",
        rep.sizes,
        rep.discounts
            .iter()
            .map(|d| format!("{:.2}/{:.2}/{:.2}", d[0], d[1], d[2]))
            .collect::<Vec<_>>()
    );
    println!(
        "  wrote {} ({:.0} MB) in {:.0} s",
        a.out.display(),
        bytes as f64 / 1e6,
        t.elapsed().as_secs_f64()
    );
    Ok(ExitCode::SUCCESS)
}

fn letters_build(a: LettersBuildArgs) -> CliResult {
    let t = Instant::now();
    let cfg = sd_asr::letters::LetterBuildConfig {
        order: a.order,
        min_count: a.min_count,
        max_bytes: 0,
    };
    let (lm, rep) = sd_asr::letters::LetterLm::build(&a.corpus, &cfg)?;
    if let Some(d) = a.out.parent() {
        std::fs::create_dir_all(d)?;
    }
    lm.save(&a.out)?;
    println!(
        "{}: {} letters, {} symbols; n-grams stored per length {:?}",
        a.corpus.display(),
        rep.letters,
        rep.symbols,
        rep.sizes
    );
    println!(
        "  wrote {} ({:.0} MB) in {:.0} s",
        a.out.display(),
        std::fs::metadata(&a.out)?.len() as f64 / 1e6,
        t.elapsed().as_secs_f64()
    );
    Ok(ExitCode::SUCCESS)
}

/// Lenient WER of `hyps` against `refs`.
fn corpus_wer(refs: &[String], hyps: &[String]) -> f64 {
    let mut total = ErrorCount::default();
    for (r, h) in refs.iter().zip(hyps) {
        total.add(sd_asr::metrics::word_errors_lenient(r, h));
    }
    total.rate()
}

fn tune_lm(a: TuneLmArgs) -> CliResult {
    let mut cfg = IndicConfig::new(&a.indic);
    if let Some(t) = a.threads {
        cfg.threads = t;
    }
    let model = IndicConformer::new(cfg)?;
    for code in a.langs.split(',') {
        let lang: Language = code.parse()?;
        let lm_path = a
            .lm_dir
            .join(format!("{}.bin", lang.indic_code().unwrap_or(code)));
        let lm = sd_asr::lm::NgramLm::load(&lm_path)?;
        let letters = sd_asr::letters::LetterLm::load(&lm_path.with_extension("letters.bin")).ok();
        let dir = a.data.join(lang.fleurs_config());
        let manifest = std::fs::read_to_string(dir.join("manifest.tsv"))
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        let t = Instant::now();
        let mut frames = Vec::new();
        let mut refs = Vec::new();
        for line in manifest.lines().skip(1).take(a.limit) {
            let mut cols = line.split('\t');
            let (Some(file), Some(reference)) = (cols.next(), cols.next()) else {
                continue;
            };
            let pcm = read_wav_16k(&dir.join(file))?;
            frames.push(model.language_frames(&pcm, lang)?);
            refs.push(reference.to_string());
        }
        let greedy: Vec<String> = frames
            .iter()
            .map(|f| model.decode_frames(f, None, None, None).text)
            .collect();
        println!(
            "{} ({} clips from {}, encoded in {:.0} s): greedy WER {:.1}%",
            lang.name(),
            frames.len(),
            dir.display(),
            t.elapsed().as_secs_f64(),
            100.0 * corpus_wer(&refs, &greedy)
        );
        let weights: &[f32] = match letters {
            Some(_) => &a.letters,
            None => &[0.0],
        };
        let mut grid = Vec::new();
        for &alpha in &a.alphas {
            for &beta in &a.betas {
                for &unk in &a.unks {
                    for &weight in weights {
                        grid.push((alpha, beta, unk, weight));
                    }
                }
            }
        }
        // Settings are independent: decode them on all cores.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = std::sync::Mutex::new(Vec::<(f64, f32, f32, f32, f32)>::new());
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(alpha, beta, unk, weight)) = grid.get(i) else {
                            break;
                        };
                        let bc = BeamConfig {
                            beam: a.beam,
                            alpha,
                            beta,
                            unk_penalty: unk,
                            letters: weight,
                            letter_bonus: a.letter_bonus,
                            ..Default::default()
                        };
                        let hyps: Vec<String> = frames
                            .iter()
                            .map(|f| {
                                model
                                    .decode_frames(f, Some(&lm), letters.as_ref(), Some(&bc))
                                    .text
                            })
                            .collect();
                        let w = corpus_wer(&refs, &hyps);
                        results
                            .lock()
                            .expect("not poisoned")
                            .push((w, alpha, beta, unk, weight));
                    }
                });
            }
        });
        let mut results = results.into_inner().expect("not poisoned");
        results.sort_by(|x, y| x.0.total_cmp(&y.0));
        for (w, alpha, beta, unk, weight) in results.iter().take(5) {
            println!(
                "  WER {:5.1}%  --lm-alpha {alpha} --lm-beta {beta} --lm-unk {unk} --lm-letters {weight}",
                100.0 * w
            );
        }
        if let Some(worst) = results.last() {
            println!("  (worst {:.1}%)", 100.0 * worst.0);
        }
    }
    Ok(ExitCode::SUCCESS)
}
