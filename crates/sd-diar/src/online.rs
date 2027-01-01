//! Live diarization of one audio source, utterance by utterance.
//!
//! * Each finished utterance (a final transcript's audio) is embedded with the measured
//!   windows (3 s every 1.5 s). Who it is, when a voice is a new speaker, when the answer is
//!   "not sure yet", and how re-clustering corrects earlier utterances: [`crate::voices`].
//! * Each window also has its own speaker, so [`OnlineDiarizer::turns`] can split an
//!   utterance where the speaker changes within it.
//! * With a segmentation model ([`OnlineDiarizer::with_segmentation`]), frames of an
//!   utterance where two people speak at once are recorded; [`OnlineDiarizer::utterance`]
//!   gives them the nearest other speaker in time (within [`OVERLAP_REACH_S`]).

use std::sync::Arc;

use crate::embed::Embedder;
use crate::segment::{FRAME_STEP, SegmentationModel, SpeakerCount};
use crate::voices::{Voices, Window};
use crate::{Result, SAMPLE_RATE};

/// How far (seconds) to look for the second speaker of an overlap.
pub const OVERLAP_REACH_S: f64 = 5.0;

/// Speech shorter than this (seconds) says too little about a voice to compare it.
const MIN_VOICE_S: f32 = 0.4;

/// Utterances named or renamed: (utterance id, speaker).
pub type Revisions = Vec<(u64, u32)>;

/// One utterance's speakers, in absolute samples of the source's timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct UtteranceSpeakers {
    /// Majority speaker; None while it is not sure who this is (then there are no turns or
    /// overlaps either).
    pub speaker: Option<u32>,
    /// Who speaks when within the utterance: (start, end, speaker), in time order.
    pub turns: Vec<(u64, u64, u32)>,
    /// Second speakers where two people speak at once: (start, end, speaker).
    pub overlaps: Vec<(u64, u64, u32)>,
}

/// Distances are Euclidean between unit vectors (0 to 2). The values are measured on AMI
/// (docs/speaker-rules.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnlineConfig {
    pub window_s: f32,
    pub step_s: f32,
    /// Shorter utterances are only compared with the known voices.
    pub min_embed_s: f32,
    /// Distance for being a known speaker, for `window_s` or more of speech.
    pub assign_threshold: f32,
    /// Shorter speech may be further away: by `short_slack * (1 - seconds / window_s)`.
    pub short_slack: f32,
    /// An utterance under `min_embed_s` has a speaker only if the next voice is at least this
    /// much further away than the nearest.
    pub short_margin: f32,
    /// Seconds of agreeing speech that make a new speaker (0: a first utterance is enough).
    pub confirm_s: f32,
    pub recluster_every_s: f32,
    /// Windows at least this long form the clusters of a re-clustering.
    pub anchor_s: f32,
    /// Re-clustering cut (average linkage).
    pub cluster_threshold: f32,
    /// Small clusters are absorbed only into a large cluster closer than this.
    pub absorb_max: f32,
    /// Clusters whose mean voices are closer than this are one person.
    pub merge_max: f32,
    /// Windows shorter than `anchor_s`, and utterances that never had a speaker, join a
    /// cluster closer than this.
    pub join_max: f32,
}

impl Default for OnlineConfig {
    fn default() -> Self {
        Self {
            window_s: 3.0,
            step_s: 1.5,
            min_embed_s: 1.0,
            assign_threshold: 1.0,
            short_slack: 0.35,
            short_margin: 0.1,
            confirm_s: 4.0,
            recluster_every_s: 60.0,
            anchor_s: 2.0,
            cluster_threshold: 1.0,
            absorb_max: 1.2,
            merge_max: 0.95,
            join_max: 1.28,
        }
    }
}

pub struct OnlineDiarizer {
    embedder: Arc<Embedder>,
    cfg: OnlineConfig,
    segmenter: Option<Arc<SegmentationModel>>,
    voices: Voices,
}

impl OnlineDiarizer {
    pub fn new(embedder: Arc<Embedder>, cfg: OnlineConfig) -> Self {
        Self {
            embedder,
            cfg,
            segmenter: None,
            voices: Voices::new(cfg),
        }
    }

    /// Also detects overlapped speech in each utterance (pyannote segmentation-3.0).
    pub fn with_segmentation(mut self, model: Arc<SegmentationModel>) -> Self {
        self.segmenter = Some(model);
        self
    }

    /// Absolute ranges of `pcm` (starting at `start`) where two speakers are active.
    fn overlap_ranges(&self, start: u64, pcm: &[f32]) -> Result<Vec<(u64, u64)>> {
        let Some(seg) = &self.segmenter else {
            return Ok(Vec::new());
        };
        let count = seg.count(pcm, 2.5)?;
        let half = (FRAME_STEP / 2) as u64;
        let end = start + pcm.len() as u64;
        let mut out: Vec<(u64, u64)> = Vec::new();
        for (i, &c) in count.counts.iter().enumerate() {
            if c < 2 {
                continue;
            }
            let centre = start + SpeakerCount::centre(i);
            let (a, b) = (centre.saturating_sub(half), (centre + half).min(end));
            if a >= end {
                break;
            }
            match out.last_mut() {
                Some(last) if a <= last.1 + 1 => last.1 = b,
                _ => out.push((a, b)),
            }
        }
        Ok(out)
    }

    /// The windows of an utterance starting at sample `start`, embedded: a single one up to
    /// `window_s`, none under [`MIN_VOICE_S`].
    fn embed_windows(&self, start: u64, pcm: &[f32]) -> Result<Vec<Window>> {
        let sr = SAMPLE_RATE as f32;
        let (win, step) = (
            (self.cfg.window_s * sr) as usize,
            (self.cfg.step_s * sr) as usize,
        );
        let mut starts = Vec::new();
        if pcm.len() < (MIN_VOICE_S * sr) as usize {
            return Ok(Vec::new());
        }
        if pcm.len() <= win {
            starts.push(0);
        } else {
            let mut s = 0;
            while s + win < pcm.len() {
                starts.push(s);
                s += step;
            }
            starts.push(pcm.len() - win);
        }
        let mut out = Vec::new();
        for s in starts {
            let e = (s + win).min(pcm.len());
            if let Some(embedding) = self.embedder.embed(&pcm[s..e])? {
                out.push(Window {
                    start: start + s as u64,
                    end: start + e as u64,
                    embedding,
                });
            }
        }
        Ok(out)
    }

    /// Adds a finished utterance (16 kHz mono audio starting at sample `start` of the
    /// source's timeline). Returns its speaker (None: not sure yet), and the earlier
    /// utterances whose speaker is known or different now: (utterance id, speaker).
    pub fn add(&mut self, id: u64, start: u64, pcm: &[f32]) -> Result<(Option<u32>, Revisions)> {
        let windows = self.embed_windows(start, pcm)?;
        let overlaps = self.overlap_ranges(start, pcm)?;
        let span = (start, start + pcm.len() as u64);
        Ok(self.voices.add(id, span, windows, overlaps))
    }

    /// The current speaker of every utterance: (utterance id, speaker).
    pub fn speakers(&self) -> Vec<(u64, Option<u32>)> {
        self.voices.speakers()
    }

    /// Current speakers of one utterance: majority, turns from its windows, overlaps.
    pub fn utterance(&self, id: u64) -> Option<UtteranceSpeakers> {
        self.voices.utterance(id)
    }

    /// Speaker turns over all utterances at 10 ms resolution, as now (`first == false`) or as
    /// first given. Speech without a speaker has no turn.
    pub fn turns(&self, first: bool) -> Vec<crate::der::Turn> {
        self.voices.turns(first)
    }

    /// Re-clusters everything so far; returns the utterances whose speakers changed (their
    /// majority speaker or any window's speaker) with their majority speaker now.
    pub fn recluster(&mut self) -> Revisions {
        self.voices.recluster()
    }
}
