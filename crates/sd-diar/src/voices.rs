//! Who speaks in each utterance, from voice embeddings alone: the rules of live diarization
//! ([`crate::online`] adds the audio side). All times are absolute samples of one source.
//!
//! **Live**, as each utterance ends:
//! * It takes the nearest known voice within [`OnlineConfig::assign_threshold`]. Short speech
//!   gives a less certain embedding, so it may be further away
//!   ([`OnlineConfig::short_slack`]).
//! * A voice that matches nobody becomes a new speaker only once
//!   [`OnlineConfig::confirm_s`] seconds of speech agree on it, over one utterance or
//!   several. Until then those utterances have no speaker ("not sure yet").
//! * An utterance under [`OnlineConfig::min_embed_s`] is compared with the known voices but
//!   never changes them or opens one, and it stays without a speaker when two voices fit it
//!   about equally well ([`OnlineConfig::short_margin`]).
//!
//! **Re-clustering** ([`Voices::recluster`], every [`OnlineConfig::recluster_every_s`] and at
//! the end) looks at everything so far:
//! * Windows of at least [`OnlineConfig::anchor_s`] form the clusters (average linkage,
//!   small-cluster absorption); shorter ones then join the nearest cluster within
//!   [`OnlineConfig::join_max`]. Clusters whose mean voices are within
//!   [`OnlineConfig::merge_max`] of each other are one person.
//! * The same [`OnlineConfig::confirm_s`] holds: a cluster with less speech is a splinter,
//!   not a person, and joins the nearest speaker. Only an utterance that never had a
//!   speaker stays without one, if it is further than `join_max` from everybody.
//! * Clusters are matched to the current ids by shared windows (Hungarian), so ids stay
//!   stable. A speaker once given is corrected but never taken back.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use crate::SAMPLE_RATE;
use crate::cluster::{absorb_small, average_linkage, cut, min_cluster_size, unit_mean};
use crate::der::{Turn, assign_max};
use crate::embed::distance;
use crate::online::{OVERLAP_REACH_S, OnlineConfig, Revisions, UtteranceSpeakers};

/// Windows left over by the join step cluster among themselves this much more loosely: they
/// are all short.
const LEFTOVER_SLACK: f32 = 0.15;

/// An embedded stretch of an utterance.
#[derive(Debug, Clone)]
pub(crate) struct Window {
    pub start: u64,
    pub end: u64,
    pub embedding: Vec<f32>,
}

#[derive(Debug)]
struct Placed {
    window: Window,
    utterance: usize,
    /// The speaker now, and as first given; None exactly when the utterance has none.
    speaker: Option<u32>,
    first: Option<u32>,
}

#[derive(Debug)]
struct Utterance {
    id: u64,
    span: (u64, u64),
    speaker: Option<u32>,
    first: Option<u32>,
    /// Its windows; none for an utterance under `min_embed_s`.
    windows: Range<usize>,
    /// Mean embedding, unit length.
    voice: Option<Vec<f32>>,
    /// Where two speakers are active.
    overlaps: Vec<(u64, u64)>,
}

impl Utterance {
    fn seconds(&self) -> f32 {
        seconds(self.span)
    }
}

fn seconds((start, end): (u64, u64)) -> f32 {
    (end - start) as f32 / SAMPLE_RATE as f32
}

pub(crate) struct Voices {
    cfg: OnlineConfig,
    utterances: Vec<Utterance>,
    index: HashMap<u64, usize>,
    windows: Vec<Placed>,
    /// Per speaker id: the sum of the embeddings that make up the voice.
    centroids: Vec<(u32, Vec<f32>)>,
    next_speaker: u32,
    /// Utterances with windows whose voice matched nobody.
    unsure: Vec<usize>,
    since_recluster: u64,
}

impl Voices {
    pub fn new(cfg: OnlineConfig) -> Self {
        Self {
            cfg,
            utterances: Vec::new(),
            index: HashMap::new(),
            windows: Vec::new(),
            centroids: Vec::new(),
            next_speaker: 0,
            unsure: Vec::new(),
            since_recluster: 0,
        }
    }

    fn fresh(&mut self) -> u32 {
        self.next_speaker += 1;
        self.next_speaker - 1
    }

    /// How far speech of this length may be from a voice and still be the same person.
    fn reach(&self, seconds: f32) -> f32 {
        self.cfg.assign_threshold
            + self.cfg.short_slack * (1.0 - seconds / self.cfg.window_s).max(0.0)
    }

    /// The nearest voice and its distance, and the distance of the next one.
    fn nearest(&self, v: &[f32]) -> Option<(u32, f32, f32)> {
        let mut best: Option<(u32, f32, f32)> = None;
        for (id, sum) in &self.centroids {
            let d = distance(&unit_mean([sum.as_slice()]), v);
            best = Some(match best {
                None => (*id, d, f32::INFINITY),
                Some((_, bd, _)) if d < bd => (*id, d, bd),
                Some((b, bd, next)) => (b, bd, next.min(d)),
            });
        }
        best
    }

    /// The known voice this is, if it is near enough and no other is within `margin` of it.
    fn known(&self, v: &[f32], seconds: f32, margin: f32) -> Option<u32> {
        self.nearest(v)
            .filter(|&(_, d, next)| d < self.reach(seconds) && next - d >= margin)
            .map(|(id, _, _)| id)
    }

    fn add_to_voice(&mut self, speaker: u32, v: &[f32], weight: f32) {
        match self.centroids.iter_mut().find(|c| c.0 == speaker) {
            Some((_, sum)) => sum.iter_mut().zip(v).for_each(|(s, x)| *s += x * weight),
            None => self
                .centroids
                .push((speaker, v.iter().map(|x| x * weight).collect())),
        }
    }

    /// Adds an utterance and returns its speaker (None: not sure yet) and the earlier
    /// utterances whose speaker is known or different now.
    pub fn add(
        &mut self,
        id: u64,
        span: (u64, u64),
        windows: Vec<Window>,
        overlaps: Vec<(u64, u64)>,
    ) -> (Option<u32>, Revisions) {
        let u = self.utterances.len();
        let secs = seconds(span);
        let voice = (!windows.is_empty())
            .then(|| unit_mean(windows.iter().map(|w| w.embedding.as_slice())));
        let short = secs < self.cfg.min_embed_s;
        let mut changed = BTreeSet::new();
        let speaker = match &voice {
            None => None,
            Some(v) if short => self.known(v, secs, self.cfg.short_margin),
            Some(v) => {
                let s = self
                    .known(v, secs, 0.0)
                    .or_else(|| self.confirm(v, secs, &mut changed));
                match s {
                    Some(s) => self.add_to_voice(s, v, windows.len() as f32),
                    None => self.unsure.push(u),
                }
                s
            }
        };
        let first = self.windows.len();
        if !short {
            for window in windows {
                // A window takes its own nearest voice when that is close enough (the speaker
                // changes inside the utterance), else the utterance's.
                let speaker = speaker.map(|s| match self.nearest(&window.embedding) {
                    Some((own, d, _)) if d < self.cfg.assign_threshold => own,
                    _ => s,
                });
                self.windows.push(Placed {
                    window,
                    utterance: u,
                    speaker,
                    first: speaker,
                });
            }
        }
        self.index.insert(id, u);
        self.utterances.push(Utterance {
            id,
            span,
            speaker,
            first: speaker,
            windows: first..self.windows.len(),
            voice,
            overlaps,
        });
        self.since_recluster += span.1 - span.0;
        if self.since_recluster as f32 >= self.cfg.recluster_every_s * SAMPLE_RATE as f32 {
            changed.extend(self.recluster_changes());
        }
        changed.remove(&u);
        (self.utterances[u].speaker, self.revisions(changed))
    }

    /// A new speaker for a voice that matched nobody, if enough speech agrees on it: this
    /// utterance and earlier unsure ones, which then get the speaker too. The first voice of
    /// all needs no agreement, there is nobody to confuse it with.
    fn confirm(&mut self, v: &[f32], secs: f32, changed: &mut BTreeSet<usize>) -> Option<u32> {
        let agree: Vec<usize> = self
            .unsure
            .iter()
            .copied()
            .filter(|&p| {
                let e = &self.utterances[p];
                let reach = self.reach(secs.min(e.seconds()));
                e.voice.as_ref().is_some_and(|w| distance(w, v) < reach)
            })
            .collect();
        let total: f32 = secs
            + agree
                .iter()
                .map(|&p| self.utterances[p].seconds())
                .sum::<f32>();
        if !self.centroids.is_empty() && total < self.cfg.confirm_s {
            return None;
        }
        let s = self.fresh();
        self.unsure.retain(|p| !agree.contains(p));
        for p in agree {
            self.utterances[p].speaker = Some(s);
            let windows = self.utterances[p].windows.clone();
            if let Some(w) = self.utterances[p].voice.clone() {
                self.add_to_voice(s, &w, windows.len() as f32);
            }
            for w in &mut self.windows[windows] {
                w.speaker = Some(s);
            }
            changed.insert(p);
        }
        Some(s)
    }

    fn revisions(&self, changed: BTreeSet<usize>) -> Revisions {
        changed
            .into_iter()
            .filter_map(|u| {
                let u = &self.utterances[u];
                u.speaker.map(|s| (u.id, s))
            })
            .collect()
    }

    /// Re-clusters everything so far; returns the utterances whose speakers changed (their
    /// majority speaker or any window's) with their majority speaker now.
    pub fn recluster(&mut self) -> Revisions {
        let changed = self.recluster_changes();
        self.revisions(changed)
    }

    /// The cluster of every window (0..k), and whether it is a splinter further than
    /// `join_max` from every speaker.
    fn clusters(&self) -> (Vec<usize>, Vec<bool>) {
        let n = self.windows.len();
        let vector = |w: usize| self.windows[w].window.embedding.as_slice();
        let long = |w: usize| {
            let w = &self.windows[w].window;
            seconds((w.start, w.end)) >= self.cfg.anchor_s
        };
        let (mut anchors, mut rest): (Vec<usize>, Vec<usize>) = (0..n).partition(|&w| long(w));
        if anchors.is_empty() {
            std::mem::swap(&mut anchors, &mut rest);
        }
        let cluster = |members: &[usize], threshold: f32| {
            let v: Vec<&[f32]> = members.iter().map(|&w| vector(w)).collect();
            let labels = cut(v.len(), &average_linkage(&v), threshold, None);
            (v, labels)
        };
        let (v, labels) = cluster(&anchors, self.cfg.cluster_threshold);
        let labels = absorb_small(
            &v,
            &labels,
            min_cluster_size(anchors.len()),
            self.cfg.absorb_max,
        );
        let mut label = vec![usize::MAX; n];
        for (&w, l) in anchors.iter().zip(labels) {
            label[w] = l;
        }
        let centroids = |label: &[usize]| -> Vec<Vec<f32>> {
            let k = label
                .iter()
                .filter(|l| **l != usize::MAX)
                .max()
                .map_or(0, |m| m + 1);
            (0..k)
                .map(|c| unit_mean((0..n).filter(|&w| label[w] == c).map(vector)))
                .collect()
        };
        let nearest = |v: &[f32], among: &[(usize, &[f32])]| -> Option<(usize, f32)> {
            among
                .iter()
                .map(|(c, x)| (*c, distance(x, v)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        // Shorter windows join a cluster, or form their own with each other.
        let c = centroids(&label);
        let among: Vec<(usize, &[f32])> = c.iter().map(Vec::as_slice).enumerate().collect();
        let mut left = Vec::new();
        for w in rest {
            match nearest(vector(w), &among) {
                Some((c, d)) if d < self.cfg.join_max => label[w] = c,
                _ => left.push(w),
            }
        }
        if !left.is_empty() {
            let (_, labels) = cluster(&left, self.cfg.cluster_threshold + LEFTOVER_SLACK);
            for (&w, l) in left.iter().zip(labels) {
                label[w] = c.len() + l;
            }
        }
        // Average linkage compares single windows, and those of one person can be far apart. The
        // mean voices of two clusters tell better whether they are the same person.
        let c = loop {
            let c = centroids(&label);
            let closest = (0..c.len())
                .flat_map(|a| (a + 1..c.len()).map(move |b| (a, b)))
                .map(|(a, b)| (distance(&c[a], &c[b]), a, b))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            match closest {
                Some((d, a, b)) if d < self.cfg.merge_max => {
                    for l in &mut label {
                        *l = match *l {
                            l if l == b => a,
                            l if l > b => l - 1,
                            l => l,
                        };
                    }
                }
                _ => break c,
            }
        };
        // A cluster without enough speech is no speaker of its own.
        let mut speech = vec![0f32; c.len()];
        for (w, &l) in label.iter().enumerate() {
            let u = &self.utterances[self.windows[w].utterance];
            speech[l] += u.seconds() / u.windows.len() as f32;
        }
        let longest = (0..c.len()).max_by(|&a, &b| speech[a].total_cmp(&speech[b]).then(b.cmp(&a)));
        let speakers: Vec<(usize, &[f32])> = (0..c.len())
            .filter(|&k| speech[k] >= self.cfg.confirm_s || Some(k) == longest)
            .map(|k| (k, c[k].as_slice()))
            .collect();
        let target: Vec<(usize, bool)> = (0..c.len())
            .map(|k| match nearest(&c[k], &speakers) {
                Some((s, d)) if !speakers.iter().any(|x| x.0 == k) => (s, d >= self.cfg.join_max),
                _ => (k, false),
            })
            .collect();
        let mut renumber = HashMap::new();
        label
            .iter()
            .map(|&l| {
                let next = renumber.len();
                (*renumber.entry(target[l].0).or_insert(next), target[l].1)
            })
            .unzip()
    }

    fn recluster_changes(&mut self) -> BTreeSet<usize> {
        self.since_recluster = 0;
        let mut changed = BTreeSet::new();
        if self.windows.len() >= 2 {
            let (labels, far) = self.clusters();
            let k = labels.iter().max().map_or(0, |m| m + 1);
            // Match the clusters to the current ids by shared windows.
            let ids: Vec<u32> = {
                let all: BTreeSet<u32> = self.utterances.iter().filter_map(|u| u.speaker).collect();
                all.into_iter().collect()
            };
            let mut shared = vec![vec![0.0f64; ids.len()]; k];
            for (w, &l) in self.windows.iter().zip(&labels) {
                let now = self.utterances[w.utterance].speaker;
                if let Some(j) = now.and_then(|s| ids.binary_search(&s).ok()) {
                    shared[l][j] += 1.0;
                }
            }
            // A cluster that shares nothing with an id is somebody new, even if that id is free.
            let speaker_of: Vec<u32> = assign_max(&shared)
                .into_iter()
                .zip(&shared)
                .map(|(a, row)| match a.filter(|&j| row[j] > 0.0) {
                    Some(j) => ids[j],
                    None => self.fresh(),
                })
                .collect();
            // Each utterance takes the majority cluster of its windows.
            self.unsure.clear();
            for (i, u) in self.utterances.iter_mut().enumerate() {
                if u.windows.is_empty() {
                    continue;
                }
                if u.speaker.is_none() && u.windows.clone().all(|w| far[w]) {
                    self.unsure.push(i);
                    continue;
                }
                let mut votes = vec![0usize; k];
                u.windows.clone().for_each(|w| votes[labels[w]] += 1);
                let best = (0..k).max_by_key(|&c| votes[c]).expect("k > 0");
                let now = Some(speaker_of[best]);
                if u.speaker != now {
                    u.speaker = now;
                    changed.insert(i);
                }
                for w in u.windows.clone() {
                    let now = Some(speaker_of[labels[w]]);
                    if self.windows[w].speaker != now {
                        self.windows[w].speaker = now;
                        changed.insert(i);
                    }
                }
            }
            // The voices follow the clusters, without the splinters far from all of them.
            self.centroids.clear();
            for w in (0..labels.len()).filter(|&w| !far[w]) {
                let v = std::mem::take(&mut self.windows[w].window.embedding);
                self.add_to_voice(speaker_of[labels[w]], &v, 1.0);
                self.windows[w].window.embedding = v;
            }
        }
        // Utterances without windows take the nearest voice, now that the voices are settled.
        for i in 0..self.utterances.len() {
            let u = &self.utterances[i];
            if !u.windows.is_empty() {
                continue;
            }
            let nearest = u.voice.as_ref().and_then(|v| self.nearest(v));
            let previous = i.checked_sub(1).and_then(|p| self.utterances[p].speaker);
            let now = nearest.map(|n| n.0).or(previous).or(u.speaker);
            if u.speaker != now {
                self.utterances[i].speaker = now;
                changed.insert(i);
            }
        }
        changed
    }

    /// The current speaker of every utterance: (utterance id, speaker).
    pub fn speakers(&self) -> Vec<(u64, Option<u32>)> {
        self.utterances.iter().map(|u| (u.id, u.speaker)).collect()
    }

    /// Who speaks when within an utterance, now or as first given; nothing while unsure.
    fn turns_of(&self, u: &Utterance, first: bool) -> Vec<(u64, u64, u32)> {
        let Some(speaker) = (if first { u.first } else { u.speaker }) else {
            return Vec::new();
        };
        let hop = (SAMPLE_RATE / 100) as u64;
        let windows = &self.windows[u.windows.clone()];
        let mut out: Vec<(u64, u64, u32)> = Vec::new();
        let (mut at, mut j) = (u.span.0, 0usize);
        // Every 10 ms belongs to the window with the nearest centre.
        let centre = |p: &Placed| (p.window.start + p.window.end) / 2;
        while at < u.span.1 {
            let c = at + hop / 2;
            while j + 1 < windows.len()
                && centre(&windows[j + 1]).abs_diff(c) <= centre(&windows[j]).abs_diff(c)
            {
                j += 1;
            }
            let own = windows
                .get(j)
                .and_then(|w| if first { w.first } else { w.speaker });
            let s = own.unwrap_or(speaker);
            let end = (at + hop).min(u.span.1);
            match out.last_mut() {
                Some(last) if last.2 == s => last.1 = end,
                _ => out.push((at, end, s)),
            }
            at += hop;
        }
        out
    }

    /// Current speakers of one utterance: majority, turns from its windows, overlaps.
    pub fn utterance(&self, id: u64) -> Option<UtteranceSpeakers> {
        let u = &self.utterances[*self.index.get(&id)?];
        let turns = self.turns_of(u, false);
        let overlaps = match u.speaker {
            Some(s) => self.second_speakers(&u.overlaps, &turns, s),
            None => Vec::new(),
        };
        Some(UtteranceSpeakers {
            speaker: u.speaker,
            turns,
            overlaps,
        })
    }

    /// For each 10 ms of the overlap ranges: the nearest window in time whose speaker differs
    /// from the primary speaker there.
    fn second_speakers(
        &self,
        ranges: &[(u64, u64)],
        turns: &[(u64, u64, u32)],
        fallback: u32,
    ) -> Vec<(u64, u64, u32)> {
        if ranges.is_empty() {
            return Vec::new();
        }
        let hop = (SAMPLE_RATE / 100) as u64;
        let reach = (OVERLAP_REACH_S * SAMPLE_RATE as f64) as u64;
        let known: Vec<(u64, u32)> = self
            .windows
            .iter()
            .filter_map(|p| p.speaker.map(|s| ((p.window.start + p.window.end) / 2, s)))
            .collect();
        let mut out: Vec<(u64, u64, u32)> = Vec::new();
        for &(a, b) in ranges {
            let mut f = a;
            while f < b {
                let c = f + hop / 2;
                let primary = turns
                    .iter()
                    .find(|t| t.0 <= c && c < t.1)
                    .map_or(fallback, |t| t.2);
                let j = known.partition_point(|x| x.0 < c);
                let before = known[..j]
                    .iter()
                    .rev()
                    .take_while(|x| x.0 + reach >= c)
                    .find(|x| x.1 != primary);
                let after = known[j..]
                    .iter()
                    .take_while(|x| x.0 <= c + reach)
                    .find(|x| x.1 != primary);
                let second = match (before, after) {
                    (Some(p), Some(q)) => Some(if q.0 - c < c - p.0 { q.1 } else { p.1 }),
                    (p, q) => p.or(q).map(|x| x.1),
                };
                if let Some(second) = second {
                    let e = (f + hop).min(b);
                    match out.last_mut() {
                        Some(last) if last.2 == second && last.1 == f => last.1 = e,
                        _ => out.push((f, e, second)),
                    }
                }
                f += hop;
            }
        }
        out
    }

    /// Speaker turns over all utterances, as now (`first == false`) or as first given. Speech
    /// without a speaker has no turn.
    pub fn turns(&self, first: bool) -> Vec<Turn> {
        let at = |s: u64| s as f64 / SAMPLE_RATE as f64;
        self.utterances
            .iter()
            .flat_map(|u| self.turns_of(u, first))
            .map(|(a, b, s)| Turn {
                start: at(a),
                end: at(b),
                speaker: format!("spk{s}"),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit vector at `away` (Euclidean) from the voice of person `p`, in a direction that
    /// `k` picks: embeddings of one person differ from each other.
    fn voice(p: usize, away: f32, k: usize) -> Vec<f32> {
        let mut v = vec![0f32; 40];
        let cos = 1.0 - away * away / 2.0;
        v[p] = cos;
        v[10 + k] = (1.0 - cos * cos).sqrt();
        v
    }

    struct Meeting {
        voices: Voices,
        at: u64,
        id: u64,
        k: usize,
    }

    impl Meeting {
        fn new() -> Self {
            Self::with(OnlineConfig::default())
        }

        fn with(cfg: OnlineConfig) -> Self {
            Self {
                voices: Voices::new(cfg),
                at: 0,
                id: 0,
                k: 0,
            }
        }

        /// `secs` of speech of person `p`, `away` from their voice, after a pause.
        fn says(&mut self, p: usize, secs: f32, away: f32) -> (Option<u32>, Revisions) {
            self.k = (self.k + 1) % 30;
            self.hears(voice(p, away, self.k), secs)
        }

        /// `secs` of speech with this embedding, after a pause.
        fn hears(&mut self, v: Vec<f32>, secs: f32) -> (Option<u32>, Revisions) {
            let n = (secs * SAMPLE_RATE as f32) as u64;
            let start = self.at;
            self.at += n + 8_000;
            let (window, step) = (3 * SAMPLE_RATE as u64, 3 * SAMPLE_RATE as u64 / 2);
            let mut windows = Vec::new();
            let mut s = 0;
            loop {
                windows.push(Window {
                    start: start + s,
                    end: start + (s + window).min(n),
                    embedding: v.clone(),
                });
                if s + window >= n {
                    break;
                }
                s += step;
            }
            self.id += 1;
            self.voices
                .add(self.id - 1, (start, start + n), windows, Vec::new())
        }
    }

    #[test]
    fn a_short_sentence_after_a_pause_stays_the_same_speaker() {
        let mut m = Meeting::new();
        assert_eq!(m.says(0, 5.0, 0.3).0, Some(0));
        // 1.2 s of speech at 1.1 from the voice: beyond the plain threshold (1.0), but not
        // for speech this short.
        assert_eq!(m.says(0, 1.2, 1.1).0, Some(0));
        // The same distance over 3 s is somebody else, and not yet sure who.
        assert_eq!(m.says(0, 3.0, 1.1).0, None);
    }

    #[test]
    fn a_new_voice_needs_enough_speech_and_then_names_its_earlier_sentences() {
        let mut m = Meeting::new();
        m.says(0, 5.0, 0.3);
        assert_eq!(m.says(1, 1.5, 0.5), (None, vec![]));
        assert_eq!(m.says(2, 1.5, 0.5), (None, vec![]), "someone else again");
        // 1.5 + 2.6 s agree: a speaker, and the first of the two sentences is theirs as well.
        assert_eq!(m.says(1, 2.6, 0.5), (Some(1), vec![(1, 1)]));
        assert_eq!(m.voices.speakers()[2], (2, None));
        // One long sentence is enough by itself.
        assert_eq!(m.says(3, 4.5, 0.3), (Some(2), vec![]));
    }

    #[test]
    fn very_short_speech_is_compared_with_the_voices_but_opens_none() {
        let mut m = Meeting::new();
        // Nobody is known yet: no speaker, and the first voice is still the first speaker.
        assert_eq!(m.says(0, 0.6, 0.6).0, None);
        assert_eq!(m.says(0, 5.0, 0.3).0, Some(0));
        m.says(1, 5.0, 0.3);
        // Not the previous speaker, but the one it sounds like.
        assert_eq!(m.says(0, 0.6, 0.8).0, Some(0));
        // Far from everybody, however often.
        for _ in 0..10 {
            assert_eq!(m.says(2, 0.9, 0.3).0, None);
        }
        assert_eq!(m.voices.centroids.len(), 2);
    }

    #[test]
    fn very_short_speech_between_two_voices_is_not_guessed() {
        let mut m = Meeting::new();
        m.says(0, 5.0, 0.0);
        m.says(1, 5.0, 0.0);
        let between: Vec<f32> = voice(0, 0.0, 0)
            .iter()
            .zip(voice(1, 0.0, 0))
            .map(|(a, b)| (a + b) / 2f32.sqrt())
            .collect();
        let at = m.at;
        let w = Window {
            start: at,
            end: at + 9_600,
            embedding: between,
        };
        let (speaker, _) = m.voices.add(9, (at, at + 9_600), vec![w], Vec::new());
        assert_eq!(speaker, None, "0.77 from both");
        // At the end the nearest voice is the best answer there is.
        m.voices.recluster();
        assert!(m.voices.utterance(9).unwrap().speaker.is_some());
    }

    #[test]
    fn the_end_adds_no_speaker_for_a_splinter() {
        let mut m = Meeting::new();
        for _ in 0..4 {
            m.says(0, 5.0, 0.3);
            m.says(1, 5.0, 0.3);
        }
        // Person 0 once more, 2.5 s in an odd voice: nobody live, and no third speaker after.
        assert_eq!(m.says(0, 2.5, 1.2).0, None);
        let revisions = m.voices.recluster();
        assert_eq!(revisions, vec![(8, 0)]);
        let ids: BTreeSet<_> = m.voices.speakers().into_iter().map(|s| s.1).collect();
        assert_eq!(ids, BTreeSet::from([Some(0), Some(1)]));
    }

    #[test]
    fn two_ways_one_person_speaks_are_one_speaker() {
        // Sentences of one person in two manners (say, near the microphone and away from it):
        // 0.94 apart within a manner and 1.04 across, so average linkage at 1.0 parts them.
        let sentence = |manner: usize, k: usize| {
            let mut v = vec![0f32; 40];
            v[0] = 0.46f32.sqrt();
            v[5 + manner] = 0.10f32.sqrt();
            v[10 + k] = 0.44f32.sqrt();
            v
        };
        let talk = |merge_max: f32| {
            let mut m = Meeting::with(OnlineConfig {
                merge_max,
                recluster_every_s: 1000.0,
                ..Default::default()
            });
            for k in 0..12 {
                assert_eq!(m.hears(sentence(k / 6, k), 5.0).0, Some(0));
            }
            m.voices.recluster()
        };
        assert_eq!(talk(0.0).len(), 6, "split without the merge");
        assert_eq!(talk(OnlineConfig::default().merge_max), vec![]);
    }

    #[test]
    fn someone_who_says_one_sentence_stays_unsure_rather_than_wrong() {
        let mut m = Meeting::new();
        for _ in 0..4 {
            m.says(0, 5.0, 0.3);
            m.says(1, 5.0, 0.3);
        }
        assert_eq!(m.says(2, 2.5, 0.3).0, None);
        assert_eq!(m.voices.recluster(), vec![]);
        let u = m.voices.utterance(8).unwrap();
        assert_eq!((u.speaker, u.turns.len()), (None, 0));
        // More of that voice after the re-clustering still makes them a speaker.
        assert_eq!(m.says(2, 2.5, 0.3), (Some(2), vec![(8, 2)]));
    }

    #[test]
    fn a_speaker_once_given_is_corrected_but_never_taken_back() {
        let mut m = Meeting::new();
        for _ in 0..4 {
            m.says(0, 5.0, 0.3);
        }
        // Near enough live because it is short; on its own after re-clustering.
        assert_eq!(m.says(0, 1.0, 1.2).0, Some(0));
        m.says(1, 5.0, 0.3);
        m.voices.recluster();
        assert!(m.voices.speakers().iter().all(|s| s.1.is_some()));
    }

    #[test]
    fn ids_survive_reclustering_and_first_labels_are_kept() {
        let mut m = Meeting::with(OnlineConfig {
            recluster_every_s: 20.0,
            ..Default::default()
        });
        let mut shown = Vec::new();
        for i in 0..12 {
            shown.push(m.says(i % 2, 5.0, 0.4).0);
        }
        let want: Vec<Option<u32>> = (0..12).map(|i| Some(i % 2)).collect();
        assert_eq!(shown, want);
        let now: Vec<Option<u32>> = m.voices.speakers().into_iter().map(|s| s.1).collect();
        assert_eq!(now, want);
        assert_eq!(m.voices.turns(true), m.voices.turns(false));
        assert_eq!(m.voices.turns(true).len(), 12);
    }

    #[test]
    fn a_change_of_speaker_within_an_utterance_gives_two_turns() {
        let mut m = Meeting::new();
        m.says(0, 5.0, 0.3);
        m.says(1, 5.0, 0.3);
        let at = m.at;
        let s = SAMPLE_RATE as u64;
        let window = |a: u64, b: u64, p: usize| Window {
            start: at + a,
            end: at + b,
            embedding: voice(p, 0.4, 7),
        };
        let windows = vec![
            window(0, 3 * s, 0),
            window(3 * s / 2, 9 * s / 2, 0),
            window(3 * s, 6 * s, 1),
        ];
        m.voices
            .add(5, (at, at + 6 * s), windows, vec![(at + s, at + 2 * s)]);
        let u = m.voices.utterance(5).unwrap();
        let speakers: Vec<u32> = u.turns.iter().map(|t| t.2).collect();
        assert_eq!(speakers, vec![0, 1]);
        assert_eq!((u.turns[0].0, u.turns[1].1), (at, at + 6 * s));
        assert_eq!(u.overlaps, vec![(at + s, at + 2 * s, 1)], "the other voice");
    }
}
