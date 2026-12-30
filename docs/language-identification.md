# Language identification on short sentences

December 2026. Why Auto wrote Gujarati and Hindi in the wrong language, what was measured,
what changed, and how to measure it again.

## The problem

In a live session a speaker began in Gujarati, moved to Hindi, then to English. The transcript
began in Telugu, got some Gujarati and Hindi right, and wrote the English in Hindi's script.
In an earlier session, Hindi with English words came out entirely in English.

Three sessions recorded that day were replayed (the journals SonicDiar keeps). The voice
detector cut the microphone's speech into 26 sentences of 0.7 to 3.0 s, 19 of them under 2 s. Every
earlier measurement of Auto (docs/m3-report.md) used whole FLEURS clips of about 12 s, where
it was 99 % right. On sentences this short, it was not:

| Stage, on Indian-language speech | 1.3 s | 2 s | 3 s | whole clip (12.8 s) |
|---|---|---|---|---|
| IndicConformer picks the right one of its 11 languages | 58 % | 78 % | 81 % | 98.5 % |
| Whisper gives the Indian languages a share of at least 0.2 (the old rule for consulting IndicConformer at all) | 43 % | 74 % | 81 % | 99.8 % |

So a short Gujarati sentence usually never reached IndicConformer: Whisper heard English,
Chinese or Spanish (a live example: Chinese 0.78 for "કેમ છો બધા મજામાં"), the sentence went to
Whisper as English, and Whisper wrote an English sentence. With "Keep the words as spoken",
which allowed only the Indian languages, English had nowhere to go: IndicConformer spreads
English speech almost evenly over its languages, and the largest sliver was often Telugu,
Kannada or Malayalam.

Whisper's language guess is also wrong on longer Hindi with English words: for a 15 s Hindi
passage played from a video it said English 0.99.

## What was measured

All of it with the project's own models on the developer's machine (Whisper
large-v3-turbo-q5, IndicConformer-600M), CPU.

* **FLEURS windows.** 24 clips for each of the 11 Indian languages, 40 English, 12 each of
  Spanish, French and Chinese. From each clip, windows of 1.3 s, 2 s and 3 s after the speech
  starts, and the whole clip: 1,310 items for IndicConformer; Whisper was run on 314 of the
  short windows (8 clips per Indian language, 12 English, 4 each of the others).
* **The three recorded sessions**: 28 sentences, of which 22 are clearly Gujarati (6), Hindi
  (8) or English (8) by listening to what IndicConformer and Whisper wrote. They were not used
  to fit the weights below. Two settings were chosen with them in view (the default lean and
  the session's confidence level), so they are not a fully independent test.
* **24 two-second windows of the developer reading English** (earlier echo-test recordings),
  as Indian-accented English.

## What changed

**1. IndicConformer scores each language on how well it explains the sentence**
(`sd_asr::langfit`), instead of taking each language's share of the probability mass. Five
measurements per language, all from frames the encoder has already produced: the share, a
frame-by-frame vote, the probability of the tokens its own decoding emits, and how sure that
decoding is. Hindi and Urdu, one spoken language, are counted together. Cross-validated by
clip:

| Right language among 11 | 1.3 s | 2 s | 3 s | whole clip |
|---|---|---|---|---|
| Before | 58.3 % | 77.6 % | 80.7 % | 98.5 % |
| After | 72.0 % | 93.2 % | 92.7 % | 99.6 % |

Word language models were tried as a sixth measurement and added nothing on this data, so
identification does not depend on them.

**2. "Is this an Indian language at all?" is decided by both engines together**
(`sd_asr::router::GroupRule`), from three numbers: the share Whisper gives the Indian
languages (about zero for English, Spanish, French and Chinese: never above 0.003 in 90
windows), how unsure Whisper is of its best other language, and how sure IndicConformer is of
its best language. Cross-validated by clip:

| Kept on the right side | Indian, 1.3 s | Indian, 2 s | Indian, 3 s | Others (66 windows) | Indian-accented English (24) |
|---|---|---|---|---|---|
| Before (Indian share at least 0.2) | 43 % | 74 % | 81 % | 100 % | 100 % |
| After | 92 % | 99 % | 99 % | 100 % | 100 % |

**3. The session follows a clear change at once** (`sd_asr::auto::AutoConfig`): a detection
of 0.6 or more on a sentence of 1 s or more is taken as it is (it was 0.8 and 3 s, which no
live sentence reached; a Gujarati sentence detected at 0.68 after four English ones was written
as English).

**"Keep the words as spoken"** (`mixed_speech: "native"`) no longer removes English. It leans
the decision in point 2 towards the Indian language, so a sentence that could be either is
written as spoken and a clearly English sentence is written in English.

## Results

Each sentence on its own, all 15 languages allowed, right language chosen. Cross-validated by
clip: every constant of both rules was fitted without the clips it is tested on.

| | Before | After |
|---|---|---|
| Indian languages, 1.3 s | 28.4 % (25/88) | 71.6 % (63/88) |
| Indian languages, 2 s | 61.4 % (54/88) | 92.0 % (81/88) |
| Indian languages, 3 s | 66.7 % (48/72) | 91.7 % (66/72) |
| Indian languages, whole clips (12.8 s) | 98.5 % (260/264) | 99.6 % (263/264) |
| English, Spanish, French, Chinese, 1.3 to 3 s | 100 % (66/66) | 98.5 % (65/66) |
| The same, whole clips | 100 % (76/76) | 100 % (76/76) |
| Indian-accented English, 2 s | 100 % (24/24) | 100 % (24/24) |

Whole clips of all 15 languages together: 339 of 340 (99.7 %). The whole-clip rows use the
Whisper probabilities of the October run of `sdctl asr eval` on the same clips.

The three recorded sessions, replayed in order with the session logic (22 clear sentences):

| | Right | Gujarati | Hindi | English |
|---|---|---|---|---|
| Before, Auto | 8 | 0/6 | 0/8 | 8/8 |
| Before, Keep the words as spoken | 11 | 4/6 | 7/8 | 0/8 |
| After, Auto | 20 | 4/6 | 8/8 | 8/8 |
| After, Keep the words as spoken | 21 | 5/6 | 8/8 | 8/8 |
| After, Auto, with English, Hindi and Gujarati picked | 21 | 5/6 | 8/8 | 8/8 |
| After, picked languages and Keep the words as spoken | 22 | 6/6 | 8/8 | 8/8 |

Simulated sessions built from the FLEURS windows (250 sessions each, sentences of 1.3 to 3 s):

| Session | Before | After |
|---|---|---|
| One language throughout | 49.9 % | 90.5 % |
| Gujarati, Hindi and English in blocks of 2 to 5 sentences | 71.1 % | 90.9 % |
| Two languages in blocks of 3 to 6 | 47.4 % | 87.7 % |
| Hindi with an English sentence now and then | 84.0 % | 96.8 % |
| Gujarati, Hindi or English at random, every sentence | 68.7 % | 90.5 % |

The lean of "Keep the words as spoken" has a price: at that setting 3 of 66 short FLEURS
windows of other languages and 3 of the 24 Indian-accented English windows were written in an
Indian language.

## How the numbers were produced, and how far to trust them

The weights were fitted in Python on scores dumped from the real models (IndicConformer
through ONNX Runtime with the project's own feature code mirrored; Whisper through
whisper.cpp's Python binding). The Rust code was then checked against it:

* `langfit` has a unit test with the reference implementation's numbers;
* on real 2 s windows, `sdctl asr eval --mode lid --clip-seconds 2 --clip-offset 1.6` printed
  the same IndicConformer probabilities as the Python to four decimals, and Whisper
  probabilities within a few hundredths (a different whisper.cpp version);
* one recorded session (6 sentences) was run through `sdctl process` end to end with the
  final code: it chose the same language as the Python replay for 5 of them, and differently
  for a 1.2 s Gujarati sentence that both got wrong (Odia there, English in the replay).

The session tables above come from the Python replay, not from the engine itself.

What is not established: speakers and rooms beyond FLEURS and one developer's voice; Whisper
`small` (everything here used large-v3-turbo); the GPU build (the same model, but its
probabilities were not compared); Spanish, French and Chinese speakers mixing with an Indian
language.

## Measuring it again

```bash
# Short-sentence identification, per language (2 s windows; try 1.3 and 3 as well):
cargo run --release -p sdctl -- asr eval --mode lid --clip-seconds 2 \
  --model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets \
  --out target/eval/lid-2s.tsv

# A recorded session, exactly as live (the journal folder is shown on the page's Session tab):
cargo run --release -p sdctl -- process <journal folder> \
  --asr-model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets \
  --indic-lm models/lm --transcript target/eval/replay.tsv
```

`--auto-lean 0.75` on either command is "Keep the words as spoken". The TSV's `lid` column
shows what Auto saw for each sentence.

## Still open

* Sentences under about 1.5 s remain the weak spot (72 % among all 11 languages). Picking the
  meeting's languages is the strongest remedy available today.
* Partial (grey) text is still written in the session's current language until the sentence
  ends, so the first words after a change of language can appear in the wrong script for a
  moment.
* A sentence of an Indian language with English words is written in that language's script,
  English words included. Writing those words in Latin script needs a separate step.
* Whisper's language guess costs about as much as transcribing a short sentence. A small
  dedicated language-identification model for the first decision would be faster and may be
  more accurate; none has been evaluated yet.
