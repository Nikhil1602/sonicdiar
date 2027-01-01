//! Session configuration. Every field has a default, so `{}` (JSON) or
//! `Config::default()` is a valid configuration: mic and system audio from the default devices,
//! processing on, no transcription.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What to record and how to process it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Models and the ONNX Runtime library (see [`crate::models::fetch`]). Model paths below are
    /// relative to it unless absolute.
    pub models_dir: PathBuf,
    /// Where the crash-safe audio journal is written (a new directory; it must not exist).
    /// Default: a new directory under the system's temporary directory.
    pub journal_dir: Option<PathBuf>,
    /// Microphone: `"default"` (follows the system default), `"none"`, or a device id from
    /// [`crate::list_devices`].
    pub mic: String,
    /// System audio (what the computer plays): `"default"`, `"none"`, or an output device id.
    pub system: String,
    /// Echo cancellation, gain control and voice activity detection; needed for transcription.
    pub processing: bool,
    /// Mic echo cancellation: `"auto"` (on when the speakers' sound reaches the mic), `"on"`,
    /// `"off"`.
    pub echo_cancellation: String,
    /// Automatic gain control on the microphone.
    pub gain_control: bool,
    /// Speech recognition; `None` (JSON `null` or absent): off.
    pub transcription: Option<Transcription>,
    /// Who spoke when; needs transcription. `None`: off.
    pub diarization: Option<Diarization>,
    /// Emit [`crate::Event::Level`] about ten times a second per source.
    pub levels: bool,
    /// Emit [`crate::Event::Health`] once a second.
    pub health: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            models_dir: PathBuf::from("models"),
            journal_dir: None,
            mic: "default".into(),
            system: "default".into(),
            processing: true,
            echo_cancellation: "auto".into(),
            gain_control: false,
            transcription: None,
            diarization: None,
            levels: false,
            health: false,
        }
    }
}

/// Speech recognition settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Transcription {
    /// `"auto"` or a language: `en`, `zh`, `es`, `fr`, `bn`, `gu`, `hi`, `kn`, `ml`, `mr`, `pa`,
    /// `ta`, `te`, `or`, `ur` (or the language's English name).
    pub language: String,
    /// The languages Auto chooses from (codes or English names), for example `["hi", "en"]`.
    /// Empty (the default): every language the loaded engines support. Naming the meeting's
    /// languages makes Auto more reliable on short and mixed speech, and saves work: when
    /// IndicConformer covers all of them, Whisper is neither loaded nor run. Ignored when
    /// `language` is a fixed language.
    pub languages: Vec<String>,
    /// What Auto does with speech that mixes an Indian language with English (Hindi with
    /// English words, say):
    /// * `"auto"` (the default): each sentence is written in the language the two engines
    ///   find it to be in. A sentence with many English words can still be taken for English,
    ///   and Whisper then writes all of it in English.
    /// * `"native"`: a sentence that could be either is written in the Indian language, word
    ///   for word (English words in its script). Sentences that are clearly in English or
    ///   another Whisper language are still written in that language. Needs IndicConformer.
    pub mixed_speech: String,
    /// Whisper ggml model file, or `"auto"` (the default): the best installed model that keeps
    /// up with speech on this PC, which is large-v3-turbo with a graphics card the build can
    /// use and `small` on a processor. With `"auto"`, a session that falls behind the speech
    /// all the same changes to a lighter model if one is installed. [`crate::Event::Models`]
    /// says what was chosen. `None`: Whisper off (then IndicConformer must be on). Whisper is
    /// loaded only if a language of this session needs it.
    pub whisper_model: Option<PathBuf>,
    /// IndicConformer for the Indian languages, from `<models_dir>/indicconformer/assets`
    /// (fetch group `indic`). `None` (JSON `null` or absent, the default): on when it is
    /// installed. Whisper makes several times more errors on these languages, so `false`
    /// is for testing only.
    pub indic: Option<bool>,
    /// Load IndicConformer with the compact copy of its encoder (`encoder.int8.onnx` beside
    /// the model's files, 8-bit weights): about 0.9 GB of memory in place of 2.6 GB, and less
    /// computing. Its word error on FLEURS differs from the published model's by less than
    /// the test can show (docs/compact-model.md). `None` (the default): when the copy is there
    /// and the PC has less than 4 GB of memory available or runs at most 4 threads. The copy
    /// is made once on the machine by `tools/models/quantize_indicconformer.py`; a session
    /// that asks for it with `true` and does not find it does not start.
    pub indic_compact: Option<bool>,
    /// Directory of IndicConformer language models, which lower its error rate: a word model
    /// `<code>.bin` per language and, where it is there, a letter model `<code>.letters.bin`
    /// beside it. `None` (the default): `<models_dir>/lm` when that directory exists.
    /// `"none"`: no language model.
    pub indic_lm: Option<PathBuf>,
    /// Emit partial results while someone is speaking.
    pub partials: bool,
    /// Write spoken numbers as digits where a verified number table exists (Indian languages).
    pub numbers_as_digits: bool,
    /// Write the English words of a sentence in an Indian language in English letters:
    /// "बेसिकली ये एक ऐसी चीज है" becomes "basically ये एक ऐसी चीज है". Off by default: every
    /// word is then written in the script of the sentence's language, as IndicConformer
    /// produces it. Words are recognised by sound against an English dictionary, with a
    /// reviewed list of native words per language; a word that could be either, and a word
    /// that reads as an English name ("टेक्सास"), stays as it is (docs/english-words.md).
    /// Needs IndicConformer.
    pub english_as_english: bool,
    /// Names and terms this session expects (people, products, places), which IndicConformer
    /// then writes more often: `["નિખિલ", "क्वांटम"]`. Write each word in the script of the
    /// language it is spoken in; a word in Latin letters cannot match. An ending may follow a
    /// listed word ("રામ" also covers "રામને"). Used for the Indian languages that have a
    /// word model (`indic_lm`). Keep the list to the words of the session: each listed word
    /// is also written a little more often where it was not said (docs/custom-words.md).
    pub custom_words: Vec<String>,
    /// Run Whisper on a graphics card (builds with GPU support only). `None` (the default):
    /// when the PC has one with enough free memory, a separate card before graphics built
    /// into the processor. `true`: on the card `gpu_device`. `false`: on the processor.
    pub gpu: Option<bool>,
    /// The card for `gpu: true`, counted in whisper.cpp's order from 0.
    pub gpu_device: i32,
    /// CPU threads per engine; `None`: the engine's default.
    pub threads: Option<usize>,
}

impl Default for Transcription {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            languages: Vec::new(),
            mixed_speech: "auto".into(),
            whisper_model: Some(PathBuf::from(crate::auto::AUTO)),
            indic: None,
            indic_compact: None,
            indic_lm: None,
            partials: true,
            numbers_as_digits: true,
            english_as_english: false,
            custom_words: Vec::new(),
            gpu: None,
            gpu_device: 0,
            threads: None,
        }
    }
}

/// Speaker diarization settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Diarization {
    /// Also mark where a second speaker talks at the same time (needs the segmentation model).
    pub overlap: bool,
}

impl Default for Diarization {
    fn default() -> Self {
        Self { overlap: true }
    }
}

impl Config {
    /// `path` inside the models directory unless it is absolute.
    pub fn model_path(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.models_dir.join(path)
        }
    }

    /// Parses a configuration from JSON (unknown fields are an error, so typos are caught).
    pub fn from_json(json: &str) -> crate::Result<Self> {
        serde_json::from_str(json).map_err(|e| crate::Error::Config(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_is_the_default() {
        assert_eq!(Config::from_json("{}").unwrap(), Config::default());
    }

    #[test]
    fn partial_sections_take_defaults_and_typos_are_errors() {
        let c = Config::from_json(r#"{"system": "none", "transcription": {"language": "hi"}}"#)
            .unwrap();
        assert_eq!(c.system, "none");
        let t = c.transcription.unwrap();
        assert_eq!(t.language, "hi");
        assert!(t.whisper_model.is_some());
        assert!(Config::from_json(r#"{"sytem": "none"}"#).is_err());
    }

    #[test]
    fn what_suits_the_pc_is_the_default_and_can_be_settled() {
        let t = |json: &str| Config::from_json(json).unwrap().transcription.unwrap();
        for json in [
            r#"{"transcription": {}}"#,
            r#"{"transcription": {"whisper_model": "auto", "gpu": null, "indic_compact": null}}"#,
        ] {
            let t = t(json);
            assert_eq!(t.whisper_model.as_deref(), Some(Path::new("auto")));
            assert_eq!((t.gpu, t.indic_compact), (None, None));
        }
        // Configurations written before these could be left open keep their meaning.
        let t = t(
            r#"{"transcription": {"whisper_model": "ggml-small.bin", "gpu": true, "indic_compact": false}}"#,
        );
        assert_eq!(
            t.whisper_model.as_deref(),
            Some(Path::new("ggml-small.bin"))
        );
        assert_eq!((t.gpu, t.indic_compact), (Some(true), Some(false)));
    }

    #[test]
    fn indic_is_on_off_or_decided_by_what_is_installed() {
        let t = |json: &str| Config::from_json(json).unwrap().transcription.unwrap();
        assert_eq!(t(r#"{"transcription": {}}"#).indic, None);
        assert_eq!(t(r#"{"transcription": {"indic": null}}"#).indic, None);
        // Configurations written for the first version keep their meaning.
        assert_eq!(t(r#"{"transcription": {"indic": true}}"#).indic, Some(true));
        assert_eq!(
            t(r#"{"transcription": {"indic": false}}"#).indic,
            Some(false)
        );
        let narrowed = t(r#"{"transcription": {"languages": ["hi", "English"]}}"#);
        assert_eq!(narrowed.languages, ["hi", "English"]);
    }
}
