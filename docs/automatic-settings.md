# Settings that suit the PC

January 2027. A session chooses its models for the PC it runs on, and changes to a lighter one
if the text falls behind. This is what it looks at, what it picks, what was measured, and what
was not.

## What was wrong

The default Whisper model was large-v3-turbo on every PC. On a laptop processor it takes 2 to
3 seconds of computing for a second of speech ([asr-speed.md](asr-speed.md)), and the released
packages run Whisper on the processor only. Whoever kept the defaults got text that fell
further and further behind, and a warning that said so. The compact copy of IndicConformer,
which a PC with little memory needs, was off until somebody turned it on.

## What is chosen

Three settings are left open by default, and each can still be set:

| Setting | Default | What the default does |
|---|---|---|
| `whisper_model` | `"auto"` | The best installed model that keeps up: large-v3-turbo on a graphics card, `small` on a processor |
| `gpu` | `null` | Whisper on a graphics card if the build can use one and it has 1.2 GB of memory free. A separate card is preferred to graphics built into the processor |
| `indic_compact` | `null` | IndicConformer from its compact copy, if that has been made, when less than 4 GB of memory is available or the processor runs at most 4 threads |

Nothing is downloaded by a session. It chooses among the models that are installed, and
`fetch_models(only="auto")` or `sdctl models fetch --only auto` fetches the Whisper model that
suits the PC: `whisper-large-v3-turbo-q5` (574 MB) where the build finds a separate graphics
card, otherwise `whisper-small-q8` (264 MB).

### A card is tried before it is trusted

The name and the memory of a graphics card do not say whether it is fast enough. So the
session runs one short piece of work on it, the language detection of 3 s of silence, and
takes the model only if that is done in time: 300 ms for the large models, 250 ms for `small`.
If not, the next way is tried: `small` on the card, then `small` on the processor.

| Trial, second run | small (8-bit) | large-v3-turbo (q5) |
|---|---|---|
| NVIDIA RTX 2050 | 49 ms | 194 ms |
| Intel UHD 770 (built into the processor) | 822 ms | 2,719 ms |
| Processor, Core i5-12450HX | 626 ms | 5,004 ms |

The built-in graphics of this laptop are slower than its processor. A card that needs more
than 1 s is remembered as too slow until the application ends, so the next session does not
try it again. The processor itself has no trial: there is nothing lighter to go to.

### When the text falls behind all the same

Another program can take the processor or the card in the middle of a meeting. When three
sentences in a row appear 5 s late or more, or one appears 20 s late, a session with
`whisper_model: "auto"` loads the next lighter model beside the running one and changes to it
before its next sentence. No sentence is lost or transcribed twice. This happens once in a
session. A session that has nothing lighter to go to sends a `warning`.

On a processor the session already starts with the lightest model there is, so this helps
sessions that began on a graphics card.

### What the application is told

A `models` event is sent when the session starts, and again after a change:

```json
{"type": "models", "whisper": "ggml-small-q8_0.bin", "graphics_card": null,
 "indic": true, "indic_compact": false,
 "reason": "ggml-small-q8_0.bin runs on the processor: no graphics card that SonicDiar can use was found."}
```

The demo page shows the reason under 'Speech model'. `sdctl asr machine` prints what was found
on a PC and what suits it; `--time <model>` runs the trial on the processor and on each card.

### Processors without AVX2

Release builds of Whisper need AVX2, which Intel Core has had since 2013 and AMD since 2015.
Many Pentium and Celeron processors lack it, and Whisper would end the whole application
there. The session checks first: one that names only Indian languages runs on IndicConformer,
and any other gets an error at the start that says why.

## The 8-bit copy of Whisper small

`whisper-small-q8` is new in the model list: whisper.cpp's own published copy of `small` with
8-bit weights, 264 MB where `small` is 488 MB. It makes as many errors:

| FLEURS test set, 30 clips per language | small | small, 8-bit |
|---|---|---|
| English, word error | 7.6% | 7.6% |
| Spanish, word error | 5.6% | 5.6% |
| French, word error | 14.6% | 15.0% |
| Chinese, character error | 15.4% | 15.3% |

With 30 clips per language, differences of this size say nothing.

## Measurements

### Speed in sentences

12 English FLEURS clips, cut into 16 sentences by the voice detector as a live session does it,
5.0 s long in the median. Language detection included, greedy decoding, nothing else running
unless it says so below.
Core i5-12450HX with 12 GB of memory, NVIDIA RTX 2050.

| Model | On | Computing for 1 s of speech | One sentence, median | 95th percentile | Sentences that took longer than they last | Word error | Memory, peak |
|---|---|---|---|---|---|---|---|
| small, 8-bit | RTX 2050 | 0.06 s | 0.24 s | 0.49 s | 0 of 16 | 9.4% | 0.4 GB |
| large-v3-turbo q5 | RTX 2050 | 0.27 s | 1.27 s | 2.29 s | 2 of 16 | 4.9% | 0.7 GB |
| small, 8-bit | processor, 8 threads | 0.36 s | 1.17 s | 4.38 s | 2 of 16 | 9.4% | 0.8 GB |
| small | processor, 8 threads | 0.51 s | 2.15 s | 4.98 s | 4 of 16 | 9.8% | 1.0 GB |
| small, 8-bit | processor, 4 threads | 0.45 s | 1.39 s | 5.52 s | 5 of 16 | 9.4% | 0.8 GB |
| small, 8-bit | processor, 2 threads | 0.68 s | 2.13 s | 8.28 s | 5 of 16 | 9.4% | 0.8 GB |
| large-v3-turbo q5 | processor, 8 threads | 4.39 s | 24.0 s | 28.6 s | 16 of 16 | 5.7% | 1.2 GB |

* **The price of a processor is accuracy:** about 9 words in 100 wrong in English where the
  large model on a card gets 5 wrong. The set is small, so take this as the size of the
  difference and not as an exact figure.
* **The three rows of small (8-bit) on the processor** were measured in January 2027 with the
  language guess of [language-identification.md](language-identification.md), while an editor
  kept about two cores busy. Under the same conditions, one run after the other, the guess
  before it took 1.80, 2.18 and 3.43 s for the median sentence on 8, 4 and 2 threads (0.44,
  0.54 and 0.85 s for a second of speech), with the same word error. All of these
  sentences are in English, so from the fourth on the guess came with the transcription. In a
  meeting that changes language all the time only the shorter window helps: 0.81 and not
  0.99 s for a second of speech in sentences of 2.5 s, on 4 threads.
* **The slowest sentences** did not get faster. They are the ones whose text needs the full
  30 s window after all ([asr-speed.md](asr-speed.md)).
* **Memory on a card** is the process's own; the model itself is in the card's memory.

### Starting a session

On the demo page, system audio only, with IndicConformer and the models on disk:

| PC | What was chosen | Start |
|---|---|---|
| Build with GPU support, RTX 2050 | large-v3-turbo on the RTX 2050 | 25 s the first time, then 7 to 9 s |
| The same, with only the built-in graphics visible | small (8-bit) on the processor, after the trial | 16 s the first time, then 5 s |
| Build without GPU support | small (8-bit) on the processor | 6 s |

In the last of these, English test clips were played through the speakers at a low level: the
sentences came out live, with a speaker and without a warning.

### A session that falls behind

A recording of 13 short sentences in Gujarati and Hindi, 24 s of speech, replayed at its own
speed on the processor with Whisper alone. This is harder than a real session, where
IndicConformer takes these languages.

| | Computing | Text after the sentence ended, median | 95th percentile |
|---|---|---|---|
| large-v3-turbo to the end | 331 s | 141 s | 222 s |
| large-v3-turbo, changed to small (8-bit) when it fell behind | 78 s | 17 s | 30 s |
| small (8-bit) from the start | 30 s | 1.1 s | 3.6 s |

All 13 sentences were transcribed in each run. Only how late the text came was compared, not the
text: the recording has no reference. The change was made with `sdctl process --asr-lighter`; in
a session the same engine code does it, which a test with stand-in engines covers.

## What a weak PC can expect

* **Indian languages:** IndicConformer takes 0.05 to 0.07 s for a second of speech on 8
  threads, so there is room even on a much slower processor. Memory is the limit: 2.6 GB, or
  0.9 GB with the compact copy.
* **English, Spanish, French and Chinese on four threads or more:** the text keeps up, with
  0.45 s of computing for a second of speech on this laptop's four threads.
* **The same languages on two threads:** it keeps up with some room, at 0.68 s. Short
  sentences cost more for each second than long ones, and 5 of the 16 took longer than they
  last. On an old two-core PC, which is slower per thread, the text may fall behind somebody who
  speaks without a pause.
  What is left is transcribed after the session stops.
* **The recording is not affected** by any of this. It has its own threads.

## Not measured

* **A real low-end PC.** Fewer threads were used on one recent laptop processor. An old
  processor is also slower per thread.
* **A live meeting.** Speech reached the live sessions from test clips only, for under a minute.
* **A processor without AVX2.** The check is covered by a test, not by such a PC.
* **AMD and Apple graphics, and other NVIDIA cards.** The time limits come from one card that
  is fast enough and one that is not.
* **Linux and macOS.** The choice was run on Windows only. Reading the memory has its own code
  on each system, which only CI runs so far.
* **Anything lighter than `small`.** Whisper `base` might suit two-core PCs at the price of
  more errors. It is not in the model list.

## Limits

* Graphics cards need a package with `vulkan` in its name, or a build with `--features vulkan`
  ([sdk.md](sdk.md)). Release v0.1.0 has no such package. On macOS Whisper runs on the
  processor.
* The first session on a graphics card takes longer to start, because its driver prepares the
  programs the card runs: up to 25 s was seen, and 7 to 9 s afterwards.
* The compact copy of IndicConformer has to be made once, which itself takes about 5 GB of free
  memory ([compact-model.md](compact-model.md)). A PC that needs the copy most may not be able
  to make it; it can be made on another PC and copied.

## How to repeat

```bash
cargo run --release -p sdctl -- asr machine --time models/ggml-small-q8_0.bin
```

```bash
cargo run --release -p sdctl -- asr eval --live --mode auto --beam 1 --langs en --limit 12 --threads 4 --model models/ggml-small-q8_0.bin
```

```bash
cargo run --release -p sdctl -- process <journal folder> --paced --asr-model models/ggml-large-v3-turbo-q5_0.bin --asr-lighter models/ggml-small-q8_0.bin
```
