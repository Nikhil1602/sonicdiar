//! Chooses the models for the PC a session runs on: which Whisper, on the processor or on
//! which graphics card, and whether IndicConformer is loaded from its compact copy. Used where
//! the configuration leaves the choice open (`whisper_model: "auto"`, `gpu: null`,
//! `indic_compact: null`). The measurements behind the numbers are in
//! docs/automatic-settings.md.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sd_asr::whisper::GraphicsCard;

/// `whisper_model` that leaves the model to SonicDiar.
pub const AUTO: &str = "auto";

/// Whisper models that need a graphics card to keep up with speech, best first.
const LARGE: [&str; 2] = ["ggml-large-v3-turbo-q5_0.bin", "ggml-large-v3-turbo.bin"];
/// Whisper models that keep up on a processor, best first: the 8-bit copy of `small` makes as
/// few errors as `small` in less time and with 0.2 GB less memory.
const SMALL: [&str; 2] = ["ggml-small-q8_0.bin", "ggml-small.bin"];
/// Models that are never recommended, for a PC that has only these.
const OTHER: [&str; 2] = ["ggml-medium-q5_0.bin", "ggml-large-v3-q5_0.bin"];

/// A card with less free memory than this is not given a model: large-v3-turbo (q5) takes
/// about 1 GB with its working memory.
const CARD_MEMORY: u64 = 1_200 << 20;

/// IndicConformer is loaded from its compact copy when less memory than this is available: the
/// published model takes 2.6 GB, and the rest of the session and the system need some too.
const COMPACT_BELOW: u64 = 4 << 30;
/// With less than this, the published model does not fit without pushing programs to disk.
const PUBLISHED_NEEDS: u64 = 2_800 << 20;
/// The compact copy also computes 1.4 times as fast, which processors with this few threads
/// (two cores, or four without hyper-threading) need more than the others.
const FEW_THREADS: usize = 4;

/// What matters about a PC for choosing models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// Threads the processor runs at once.
    pub threads: usize,
    pub memory: Option<sd_core::memory::Memory>,
    /// This build's Whisper can run on the processor (`sd_asr::whisper::runs_here`).
    pub whisper_runs: bool,
    /// Graphics cards this build can use; none in a build without GPU support.
    pub graphics_cards: Vec<GraphicsCard>,
}

impl Machine {
    /// This PC.
    pub fn detect() -> Self {
        Self {
            graphics_cards: sd_asr::whisper::graphics_cards(),
            ..Self::without_cards()
        }
    }

    /// This PC without a look at its graphics cards, which starts their driver.
    pub(crate) fn without_cards() -> Self {
        Self {
            threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
            memory: sd_core::memory::read(),
            whisper_runs: sd_asr::whisper::runs_here(),
            graphics_cards: Vec::new(),
        }
    }

    /// Memory that models can take. Half of all of it where the system does not say.
    fn available(&self) -> Option<u64> {
        self.memory.map(|m| m.available.unwrap_or(m.total / 2))
    }

    /// The card for a session that leaves the choice open: a separate card before graphics
    /// built into the processor, then the one with more free memory.
    pub(crate) fn best_card(&self) -> Option<&GraphicsCard> {
        self.graphics_cards
            .iter()
            .filter(|c| c.memory_free >= CARD_MEMORY)
            .max_by_key(|c| (!c.built_in, c.memory_free, std::cmp::Reverse(c.index)))
    }

    /// The card with this index, in whisper.cpp's order.
    pub(crate) fn card(&self, index: i32) -> Option<&GraphicsCard> {
        self.graphics_cards.iter().find(|c| c.index == index)
    }

    /// The Whisper model file to install on this PC. The large one only for a separate card:
    /// graphics built into the processor may turn out too slow for it.
    pub fn recommended_whisper(&self) -> &'static str {
        if self.best_card().is_some_and(|c| !c.built_in) {
            LARGE[0]
        } else {
            SMALL[0]
        }
    }

    /// Whether IndicConformer should be loaded from its compact copy, if there is one.
    pub fn wants_compact(&self) -> bool {
        self.threads <= FEW_THREADS || self.available().is_some_and(|a| a < COMPACT_BELOW)
    }

    /// A warning if the published IndicConformer does not fit in the memory available.
    pub(crate) fn memory_warning(&self) -> Option<String> {
        let free = self.available().filter(|&a| a < PUBLISHED_NEEDS)?;
        Some(format!(
            "IndicConformer takes 2.6 GB of memory and {:.1} GB is available: this PC may become \
             slow. Close other programs, or make the compact copy of the model (0.9 GB) with \
             tools/models/quantize_indicconformer.py",
            free as f64 / (1u64 << 30) as f64
        ))
    }
}

/// One way to run Whisper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// Model file: a path of its own, or inside the models directory.
    pub model: PathBuf,
    /// `None`: on the processor.
    pub card: Option<GraphicsCard>,
}

impl Candidate {
    fn one_of(&self, files: &[&str]) -> bool {
        files.iter().any(|f| Path::new(f) == self.model)
    }

    /// The model's file name, for the user.
    pub fn name(&self) -> String {
        self.model
            .file_name()
            .unwrap_or(self.model.as_os_str())
            .to_string_lossy()
            .into_owned()
    }

    /// Where it runs, for the user.
    pub fn place(&self) -> String {
        match &self.card {
            Some(c) => c.name.clone(),
            None => "the processor".into(),
        }
    }

    /// How long [`sd_asr::whisper::WhisperEngine::trial`] may take for this to keep up. Only
    /// for a graphics card, and only if something in `rest` is known to keep up instead.
    pub fn time_limit(&self, rest: &[Candidate]) -> Option<Duration> {
        let instead = rest.iter().any(|c| c.one_of(&SMALL));
        (self.card.is_some() && instead).then(|| {
            if self.one_of(&LARGE) {
                LARGE_TRIAL
            } else {
                SMALL_TRIAL
            }
        })
    }
}

/// An RTX 2050 needs 194 ms with large-v3-turbo (q5) and 0.28 s for a second of speech, and
/// 49 ms with `small` (q8) and 0.11 s. At these limits a second of speech takes about half a
/// second, as it does with `small` on the processor it was measured on.
const LARGE_TRIAL: Duration = Duration::from_millis(300);
const SMALL_TRIAL: Duration = Duration::from_millis(250);

/// A card that took this long is too slow for every model: `small` is about four times as
/// fast as large-v3-turbo. Graphics built into an Intel Core (UHD 770) needs 2.7 s.
pub(crate) const HOPELESS_TRIAL: Duration = Duration::from_millis(1_000);

/// The ways to run Whisper on `machine` with the models `installed`, best first: a session
/// takes the first that loads and is fast enough. Empty: no known model is installed.
///
/// `gpu` and `gpu_device` are the configuration's: `Some(true)` asks for that card,
/// `Some(false)` for the processor, `None` leaves it open.
pub(crate) fn candidates(
    machine: &Machine,
    gpu: Option<bool>,
    gpu_device: i32,
    installed: impl Fn(&str) -> bool,
) -> Vec<Candidate> {
    let first = |files: &[&'static str]| files.iter().copied().find(|f| installed(f));
    let card = match gpu {
        Some(false) => None,
        Some(true) => machine.card(gpu_device),
        None => machine.best_card(),
    };
    let (large, small) = (first(&LARGE), first(&SMALL));
    let mut out = Vec::new();
    if let Some(card) = card {
        for file in [large, small].into_iter().flatten() {
            out.push(Candidate {
                model: file.into(),
                card: Some(card.clone()),
            });
        }
    }
    // On the processor the small model comes first and the large ones are a last resort.
    let other = || large.or_else(|| first(&OTHER));
    if let Some(file) = small.or_else(other) {
        out.push(Candidate {
            model: file.into(),
            card: None,
        });
    }
    out
}

/// A warning for a session that runs `chosen`: a model too slow for a processor.
pub(crate) fn slow_warning(chosen: &Candidate) -> Option<String> {
    (chosen.card.is_none() && !chosen.one_of(&SMALL)).then(|| {
        format!(
            "{} is too slow without a graphics card that SonicDiar can use: the text will fall \
             behind the speech. Fetch the model \"whisper-small-q8\" (264 MB), which keeps up on \
             a processor",
            chosen.name()
        )
    })
}

/// What to change to when `chosen` falls behind during a session: the next way with another
/// model. A processor already runs the lightest model there is.
pub(crate) fn lighter(chosen: &Candidate, rest: &[Candidate]) -> Option<Candidate> {
    rest.iter().find(|c| c.model != chosen.model).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sd_core::memory::Memory;

    const GB: u64 = 1 << 30;

    fn card(index: i32, built_in: bool, free_gb: u64) -> GraphicsCard {
        GraphicsCard {
            index,
            name: format!("card {index}"),
            built_in,
            memory_total: free_gb * GB,
            memory_free: free_gb * GB,
        }
    }

    fn pc(cards: Vec<GraphicsCard>) -> Machine {
        Machine {
            threads: 12,
            memory: Some(Memory {
                total: 16 * GB,
                available: Some(9 * GB),
            }),
            whisper_runs: true,
            graphics_cards: cards,
        }
    }

    /// The choice as (file, card index) pairs.
    fn ways(m: &Machine, gpu: Option<bool>, device: i32, files: &[&str]) -> Vec<(String, i32)> {
        candidates(m, gpu, device, |f| files.contains(&f))
            .into_iter()
            .map(|c| (c.name(), c.card.map_or(-1, |c| c.index)))
            .collect()
    }

    const TURBO: &str = "ggml-large-v3-turbo-q5_0.bin";
    const Q8: &str = "ggml-small-q8_0.bin";
    const F16: &str = "ggml-small.bin";

    fn is(got: Vec<(String, i32)>, want: &[(&str, i32)]) {
        let got: Vec<(&str, i32)> = got.iter().map(|(f, c)| (f.as_str(), *c)).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_pc_without_a_card_gets_whisper_small() {
        let m = pc(Vec::new());
        is(ways(&m, None, 0, &[TURBO, Q8, F16]), &[(Q8, -1)]);
        is(ways(&m, None, 0, &[TURBO, F16]), &[(F16, -1)]);
        assert_eq!(m.recommended_whisper(), Q8);
    }

    #[test]
    fn a_card_gets_the_large_model_and_small_stands_by() {
        // Built-in graphics is listed first and has more memory; the separate card is chosen.
        let m = pc(vec![card(0, true, 8), card(1, false, 4)]);
        is(
            ways(&m, None, 0, &[TURBO, Q8]),
            &[(TURBO, 1), (Q8, 1), (Q8, -1)],
        );
        assert_eq!(m.recommended_whisper(), TURBO);
        // Built-in graphics alone is tried too: the trial at the start decides.
        let m = pc(vec![card(0, true, 8)]);
        is(
            ways(&m, None, 0, &[TURBO, Q8]),
            &[(TURBO, 0), (Q8, 0), (Q8, -1)],
        );
        assert_eq!(m.recommended_whisper(), Q8);
    }

    #[test]
    fn a_card_that_is_full_is_not_used() {
        let mut full = card(0, false, 4);
        full.memory_free = 300 << 20;
        is(
            ways(&pc(vec![full.clone()]), None, 0, &[TURBO, Q8]),
            &[(Q8, -1)],
        );
        // Asked for by name, it is tried all the same.
        is(
            ways(&pc(vec![full]), Some(true), 0, &[TURBO, Q8]),
            &[(TURBO, 0), (Q8, 0), (Q8, -1)],
        );
    }

    #[test]
    fn the_configuration_can_settle_the_card() {
        let m = pc(vec![card(0, true, 8), card(1, false, 4)]);
        is(ways(&m, Some(false), 0, &[TURBO, Q8]), &[(Q8, -1)]);
        is(
            ways(&m, Some(true), 0, &[TURBO]),
            &[(TURBO, 0), (TURBO, -1)],
        );
        // No such card: the processor.
        is(ways(&m, Some(true), 7, &[TURBO, Q8]), &[(Q8, -1)]);
    }

    #[test]
    fn a_large_model_on_a_processor_is_a_last_resort_with_a_warning() {
        let m = pc(Vec::new());
        let only = candidates(&m, None, 0, |f| f == TURBO);
        assert_eq!(only.len(), 1);
        let w = slow_warning(&only[0]).unwrap();
        assert!(w.contains("whisper-small-q8"), "{w}");
        let small = candidates(&m, None, 0, |f| f == Q8);
        assert_eq!(slow_warning(&small[0]), None);
        is(
            ways(&m, None, 0, &["ggml-medium-q5_0.bin"]),
            &[("ggml-medium-q5_0.bin", -1)],
        );
        assert!(candidates(&m, None, 0, |_| false).is_empty());
    }

    #[test]
    fn falling_behind_changes_the_model_and_not_only_the_place() {
        let m = pc(vec![card(0, false, 4)]);
        let all = candidates(&m, None, 0, |f| f == TURBO || f == Q8);
        let next = lighter(&all[0], &all[1..]).unwrap();
        assert_eq!((next.name().as_str(), next.card.is_some()), (Q8, true));
        assert_eq!(lighter(&all[1], &all[2..]), None);
        assert_eq!(lighter(&all[2], &[]), None);
    }

    #[test]
    fn a_card_is_timed_only_where_something_else_keeps_up() {
        let m = pc(vec![card(0, true, 8)]);
        let all = candidates(&m, None, 0, |f| f == TURBO || f == Q8);
        assert_eq!(all[0].time_limit(&all[1..]), Some(LARGE_TRIAL));
        assert_eq!(all[1].time_limit(&all[2..]), Some(SMALL_TRIAL));
        assert_eq!(all[2].time_limit(&[]), None);
        // The large model alone: a slow card is still better than the processor.
        let all = candidates(&m, None, 0, |f| f == TURBO);
        assert_eq!(all[0].time_limit(&all[1..]), None);
    }

    #[test]
    fn little_memory_or_few_cores_ask_for_the_compact_copy() {
        let mut m = pc(Vec::new());
        assert!(!m.wants_compact());
        assert_eq!(m.memory_warning(), None);
        m.threads = 4;
        assert!(m.wants_compact());
        m.threads = 12;
        m.memory = Some(Memory {
            total: 8 * GB,
            available: Some(2 * GB),
        });
        assert!(m.wants_compact());
        assert!(m.memory_warning().unwrap().contains("2.0 GB is available"));
        // Where the system does not say what is free: half of it.
        m.memory = Some(Memory {
            total: 16 * GB,
            available: None,
        });
        assert!(!m.wants_compact());
        m.memory = None;
        assert!(!m.wants_compact() && m.memory_warning().is_none());
    }
}
