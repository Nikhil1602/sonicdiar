# When is a voice a new speaker?

January 2027. Why one person was shown as several speakers, the rules that decide it now,
what they do on the labelled meetings, and what is left. The models are those of the
[M4 report](m4-report.md): WeSpeaker ResNet34 for the voices, pyannote segmentation-3.0 for
overlap.

## What was wrong

Every finished sentence is turned into an embedding, a vector that describes the voice. Until
now a sentence further than 1.0 from every known voice opened a new speaker at once, however
short it was. On four AMI meetings with 4 people each, that showed **107 speaker ids for 16
people**. At least 91 of them were opened for somebody already known, or for two people
talking at once.

The reason is in how much a short sentence says about a voice. Distance of a piece of speech
to the same person's voice, on the same meetings:

| Length of the speech | Beyond 1.0, so a "new" speaker |
|---|---|
| 0.6 s | 65% |
| 1 s | 31% |
| 1.5 s | 16% |
| 2 s | 11% |
| 3 s | 4% |
| 5 s | 0% |

Other people's voices are at 1.34 to 1.37 on average, and almost never within 1.0. The
threshold was right for 3 s of speech and much too strict for "yes, I think so".

Two more things went wrong:

* **Sentences under 1 s were never compared with anybody.** They took the speaker before
  them. They are 22% of the sentences, and 62% of them had the right speaker.
* **The correction kept splinters.** Re-clustering (every minute, and at the end) left 29
  speakers for the 16 people.

## The rules now

They are in `crates/sd-diar/src/voices.rs`; the values are `OnlineConfig`'s defaults.

**As each sentence ends:**

1. **Known voice.** The nearest one within 1.0 for 3 s of speech or more, and up to 0.35
   further for shorter speech.
2. **New speaker.** Only when 4 s of speech agree on a voice nobody has: one long sentence, or
   several shorter ones that are close to each other. The earlier ones get the name as well.
   The first voice of a session needs no such proof.
3. **Not sure yet.** Anything else has no speaker for now.
4. **Under 1 s of speech.** Compared with the known voices, but it never changes one or opens
   one. If two voices fit almost equally well (within 0.1), it is "not sure yet".

**At each re-clustering:**

5. Pieces of 2 s or more form the groups; shorter ones join the nearest group.
6. Two groups whose average voices are within 0.95 of each other are one person.
7. A group with less than 4 s of speech is a splinter, not a person. It joins the nearest
   speaker.
8. A sentence without a speaker gets the nearest one. If it is long enough to have a voice of
   its own and is far from everybody (1.28), it stays without a speaker, rather than get
   somebody else's name.
9. A name once given can be corrected, never taken back.

## What an application sees

| | |
|---|---|
| `final` with `speaker: null` | It is not sure who speaks. `parts` and `overlaps` are empty. Show the source ("Mic") or "not sure". |
| `speaker_revision` | Names that sentence as soon as it is clear, at the latest at the next re-clustering. It also corrects earlier names, as before. |
| After the session | A sentence can still have no speaker, when somebody said less than 4 s in all and sounds like nobody else. |

`speaker` was already nullable. With diarization on it was never null; now it can be.

The demo page shows such a sentence as "Mic · not sure who", in grey, and changes it when the
name is known.

## Measurements

The four AMI meetings of the M4 report (92 minutes, 1,194 sentences, 16 people), replayed
sentence by sentence through the engine:

| | Rules before | Rules now |
|---|---|---|
| Speaker ids shown live, for 16 people | 107 | **24** |
| Speaker ids after re-clustering | 29 | **15** |
| Sentences as first shown: right / wrong / not sure | 84 / 16 / 0% | **89.5 / 3.0 / 7.4%** |
| Sentences after re-clustering: right / wrong / not sure | 87 / 13 / 0% | **93.3 / 6.7 / 0%** |
| Sentences under 1 s as first shown | 62 / 38 / 0% | **67.4 / 8.7 / 23.9%** |
| Sentences under 1 s after re-clustering | 65 / 35 / 0% | **77.5 / 22.5 / 0%** |
| A person speaks again: same id / another / none yet | 79 / 21 / 0% | **90 / 4 / 6%** |
| Speech with the wrong speaker, as first shown | 6.9% | **4.1%** |
| Speech with the wrong speaker, after re-clustering | 5.6% | **3.9%** |
| Diarization error after re-clustering, no overlap marks | 28.6% | **26.9%** |

* "Right" counts the 861 sentences in which one person does over 80% of the talking. Each
  person's own id is the one that fits their sentences best.
* The sentence figures of the rules before, and the row "speaks again", come from a copy of
  both sets of rules in Python that gives the engine's ids and error.
* Computing time did not change: 0.02 to 0.03 s per second of audio without overlap
  detection, nearly all of it the embeddings.
* A new person's name appears later than before, because it takes 4 s of speech.
* **The values were chosen on these meetings.** Each was also moved up and down by itself
  (`confirm_s` 3 to 6 s, `assign_threshold` 0.95 to 1.05, and so on, 16 variants): 88–91% of the
  sentences stay right live and 91–93% after re-clustering. On other recordings, expect
  somewhat less than the table says.

**Eight recorded sessions were tried in the same way.** Nobody has labelled their speakers, so
this counts ids only:

| | Sentences | Ids shown live | Not sure, live | Ids at the end |
|---|---|---|---|---|
| Microphone, 7 sessions, rules before | 72 | 40 | 0 | 26 |
| **Microphone, 7 sessions, rules now** | 72 | **10** | 7 | **9** |
| System audio of one session, rules before | 14 | 10 | 0 | 7 |
| **System audio of one session, rules now** | 14 | **5** | 6 | **5** |
| Playlist of 10 clips in 5 languages, rules before | 21 | 8 | 0 | 8 |
| **Playlist of 10 clips in 5 languages, rules now** | 21 | **7** | 3 | **7** |

## What is left

* **People who say little can be lost.** One person with 26 s of speech and one with 68 s have
  no id of their own after re-clustering; their sentences carry somebody else's name. The
  rules before lost the same two.
* **A meeting with much overlap still shows too many ids.** EN2002a: 10 for 4 people while it
  runs, 5 after.
* **Under 1 s the answer stays weak.** One sentence in eleven has a wrong name as first shown,
  and, once every sentence has to have one, more than one in five.
* **Microphone and system audio are separate.** "Mic · S1" and "System · S1" are not the same
  person, and nobody is recognised from an earlier session.
* **Mic sentences that turn out to be the far end leaking in** are still compared and counted
  before they are dropped.
* **Not measured:** conversations in Indian languages, other kinds of meetings, a live
  session.

## Tried and dropped

| Idea | Result on the four meetings |
|---|---|
| Only a looser threshold (1.1 to 1.2) | 31 to 55 ids live; wrong speaker 6.1–6.2% of the speech |
| "Not sure" for everything under 1 s | 27% of all sentences without a name |
| The speaker before, for everything under 1 s | 26% of them wrong live, against 9–10% |
| Groups of the same voice are not merged | No difference on the meetings; one of the recorded sessions showed one voice live and two at the end |
| Merge groups up to 1.1 apart | 9.4% of the speech wrong after re-clustering, against 3.9% |
| Keep small groups at the end | 23 ids for 16 people; no sentence more is right |
| A looser cut for the groups (1.05) | 4.4% of the speech wrong after re-clustering, against 3.9% |
| A long sentence by two people takes the voice most of its windows have | No difference |
| Re-clustering every 30 s or 120 s | No difference |

## How to run it again

```bash
python tools/testdata/fetch_ami.py
cargo run --release -p sdctl -- diar online-eval --overlap
```

It prints the ids, the diarization error and the sentences right, wrong and not sure.
`--confirm 0` opens a speaker for every unknown voice at once, and `--assign` and
`--short-slack` change the distances.
