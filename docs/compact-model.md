# A smaller IndicConformer

December 2026. IndicConformer took 2.6 GB of memory. This is a copy of it with 8-bit weights:
what it saves, what it costs in accuracy, how it is made and used, and what was not measured.

## What was wrong

IndicConformer is the engine for the 11 Indian languages. Its encoder, the network that
turns sound into what the decoder reads, holds about 2.4 GB of 32-bit weights, and a process
that transcribes with it peaks at 2.6 GB. On a laptop with 8 GB that is more than a meeting
application, a browser and the meeting itself leave free. It has been an open item since the
[M3 report](m3-report.md).

Where the weights are (`encoder.onnx` and the files beside it):

| Part of the encoder | Nodes | Weights |
|---|---|---|
| Matrix products of the 24 layers (attention and feed-forward) | 289 | 2,124 MB |
| 1x1 convolutions of the 24 layers | 48 | 302 MB |
| Other convolutions (the input stage, and one over time in each layer) | 29 | 2 MB |

## What the copy is

The same network, with the weights of the 289 matrix products and the 48 1x1 convolutions
stored in 8 bits. It is made with ONNX Runtime's dynamic quantization:

* **The weights are rounded once**, when the copy is made. Each weight tensor gets its own
  scale: the range of its values is mapped onto 0 to 255.
* **The values that flow through the network are rounded as it runs**, to 8 bits over the
  range they have in that sentence. Nothing has to be calibrated on speech beforehand.
* **The products are computed in integers** and scaled back.
* **The rest is unchanged:** the small convolutions, the normalisations, and everything
  outside the encoder. The CTC decoder, the vocabulary and the language masks serve both
  copies, and so do the language models.

The copy is one file, `encoder.int8.onnx`, of 654 MB. The published encoder is a 3 MB graph
with 2.4 GB of weight files beside it.

### Making it

The published model is gated and pinned by hash, and a copy of it cannot be downloaded, so
it is made on the machine:

```bash
pip install onnx onnxruntime
```

```bash
python tools/models/quantize_indicconformer.py
```

It takes about 45 s and 5 GB of free memory, and writes
`models/indicconformer/assets/encoder.int8.onnx`. The result is the same file every time:
with onnx 1.24.0 and onnxruntime 1.31.1 its SHA-256 begins `60348b00e6c96e94`.

## The setting

| Where | How | Default |
|---|---|---|
| SDK | `"transcription": { "indic_compact": true }` | automatic |
| Demo page | "Smaller IndicConformer" (Setup), offered once the copy is there | automatic |
| `sdctl process`, `sdctl asr` | `--indic-compact` | off |

* **A session that asks for the copy and does not find it does not start.** Loading the
  published encoder in its place would take the memory the application meant to save. The
  error names the file and the script.
* **A session that does not load IndicConformer ignores the setting**, so an application
  can leave it on for every session of a small machine.
* **`sonicdiar::models::indic_compact_installed(models_dir)`** says whether the copy is
  there.
* **Left open, it is used where it is needed:** when it has been made, and less than 4 GB of
  memory is available or the processor runs at most 4 threads
  ([automatic-settings.md](automatic-settings.md)). Elsewhere the published model is loaded,
  because the copy was measured on one processor only (see "Not measured").

## Measurements

FLEURS, 100 clips per language, 11 languages (1,100 clips per set; 13,800 s of speech on
test), through the engine: `sdctl asr eval` on 8 threads of a Core i5-12450HX, with the word
and letter models and the settings of the [error-rate report](error-rate.md), and its
scoring.

A recording session of the demo page was running on the same laptop throughout, so the
times are a little above those of an idle machine: the error-rate report measured 0.063 s
for the published model, here it is 0.072 s. Both encoders were timed under the same load.
The first run of the copy over the test set had one language at three times the time of
the others; it was repeated, with the same text, and the repeat is the figure given.

### Result

| | Published | Compact |
|---|---|---|
| Mean word error, test | 15.43% | 15.40% |
| Mean word error, dev | 14.35% | 14.50% |
| Mean character error, test | 4.59% | 4.51% |
| Computing time for 1 s of speech, test set | 0.072 s | 0.051 s |
| The same, dev set | 0.070 s | 0.049 s |
| The same on 4 threads (Hindi clips) | 0.071 s | 0.054 s |
| Peak memory, Hindi clips (language models of one language) | 2,631 MB | 943 MB |
| Peak memory, all 11 languages in one process | 3,641 MB | 2,222 MB |
| Time to load the engine | 7.3 s | 3.0 s |
| Encoder on disk | 2.4 GB | 654 MB |

* **The word error is the same within what 100 clips per language can show.** On test the
  change of the mean is -0.03 points, with a 95% interval of -0.27 to +0.17 (paired
  bootstrap over clips). On dev it is +0.14 points, with an interval
  of -0.03 to +0.32.
* **The text is not the same.** 850 of the 1,100 test clips are written identically by both.
  Of the other 250, the copy makes fewer errors in 81, more in 82 and as many in 87.
* **It is 1.4 times as fast** on 8 threads, on both sets, and 1.3 times on 4.
* **With many languages in one process the language models become the larger part.** The
  word and letter models of the other ten languages add 1.0 to 1.3 GB. A session loads
  those of the languages it meets.

### By language

Word error on test and dev, published and compact:

| Language | Test, published | Test, compact | Dev, published | Dev, compact |
|---|---|---|---|---|
| Hindi | 6.8% | 7.0% | 8.7% | 9.1% |
| Punjabi | 11.3% | 11.4% | 10.0% | 10.3% |
| Bengali | 12.6% | 12.7% | 12.3% | 12.9% |
| Kannada | 12.9% | 13.4% | 13.3% | 13.2% |
| Urdu | 14.8% | 14.4% | 13.6% | 13.9% |
| Gujarati | 16.0% | 15.6% | 14.0% | 13.9% |
| Marathi | 16.5% | 17.1% | 14.6% | 15.3% |
| Malayalam | 16.8% | 17.1% | 17.9% | 17.7% |
| Odia | 17.2% | 17.1% | 16.7% | 16.3% |
| Telugu | 17.8% | 17.5% | 17.5% | 17.6% |
| Tamil | 27.1% | 26.2% | 19.3% | 19.2% |
| **Mean** | **15.43%** | **15.40%** | **14.35%** | **14.50%** |

### The copies that were tried

Which weights to store in 8 bits, and whether as signed or unsigned numbers, was chosen on
the 100 Hindi test clips for speed and memory, and on both sets for accuracy.

| Copy | File | Peak memory | Computing time for 1 s of speech |
|---|---|---|---|
| Published | 2.4 GB | 2,631 MB | 0.065 s |
| Matrix products, signed | 880 MB | 1,154 MB | 0.036 s |
| Matrix products, unsigned | 880 MB | 1,156 MB | 0.049 s |
| Matrix products and 1x1 convolutions, all signed | 654 MB | 941 MB | 0.088 s |
| Matrix products signed, 1x1 convolutions unsigned (`--weights int8`) | 654 MB | 941 MB | 0.037 s |
| **Matrix products and 1x1 convolutions, all unsigned (the compact copy)** | **654 MB** | **943 MB** | **0.049 s** |

* **The 1x1 convolutions are worth including:** 211 MB less memory at the same speed.
* **Signed convolutions are slow** in ONNX Runtime: slower than the published model.
* **Unsigned weights were chosen** although signed matrix weights are faster here. The
  next section says why.

### Signed or unsigned weights

ONNX Runtime multiplies unsigned inputs by signed weights with a processor instruction that
can clip a sum on x86-64 processors without the VNNI instructions (AVX-VNNI or AVX512-VNNI).
Its documentation calls that generally not a big issue, and says unsigned weights do not
have it
([quantization guide](https://onnxruntime.ai/docs/performance/model-optimizations/quantization.html)).
The test laptop has VNNI, so the clipping cannot be measured here.

| | Compact (unsigned) | `--weights int8` (signed matrix weights) |
|---|---|---|
| Mean word error, test | 15.40% | 15.45% |
| Mean word error, dev | 14.50% | 14.48% |
| Computing time for 1 s of speech, test set | 0.051 s | 0.038 s |
| Peak memory, Hindi clips | 943 MB | 941 MB |
| Same result on every processor | yes, per ONNX Runtime | not on x86-64 without VNNI |

The default is the copy whose result does not depend on the processor. On a machine with
VNNI, `python tools/models/quantize_indicconformer.py --weights int8` makes the faster one
under the same file name; the engine loads either.

### Language detection

IndicConformer also decides which Indian language a sentence is in, from the same encoder.
`sdctl asr eval --mode lid` on the test clips, with IndicConformer alone choosing among its
11 languages (no memory of the session, no list of the meeting's languages):

| | Published | Compact |
|---|---|---|
| Whole clips (about 13 s) | 1,098 of 1,100 right | 1,097 of 1,100 right |
| The first 2 s of speech of each clip | 929 of 1,100 right (84.5%) | 928 of 1,100 right (84.4%) |

On the 2 s cuts the answer is the same for 1,037 clips. Where it differs, 24 are right only
with the published encoder and 23 only with the copy.

With both engines loaded, as in a session that detects the language (Whisper small on the
processor, all 15 languages allowed), on the first 2 s of speech of 20 clips of each Indian
language: 187 of 220 right with the published encoder and 185 with the copy. The answer is
the same for 211 clips; 4 are right only with the published encoder and 2 only with the
copy.

### Recorded sessions

Seven recorded sessions (82 lines, 68 of them in an Indian language) were replayed through
`sdctl process` with each encoder. There is no reference text for them.

* **The lines, their times and their speakers are the same** in all seven.
* **55 lines have the same text.** In 22 a word differs.
* **5 lines change language.** They are 1.1 to 2.2 s long, and the language was uncertain
  with either encoder: the best score was 0.24 to 0.49. Half the lines of these sessions
  are under 2 s. Sentences this short are the known weak spot of language detection
  ([language identification](language-identification.md)); the copy moves some of them, as
  it moves 6 in 100 of the 2 s cuts above.

An eighth session was still being recorded and was left out.

### Other checks

* **RNN-T decoding works with the copy** (`--indic-decoding rnnt`): 9.5% on 30 Hindi clips
  with either encoder.
* **The engine needs five files to run the copy:** `encoder.int8.onnx`, `ctc_decoder.onnx`,
  `vocab.json`, `language_masks.json` and `preprocessor.ts`, 647 MB together. `sdctl asr eval`
  ran from a folder with only these. The SDK still looks for the whole published model
  before it turns IndicConformer on by itself (see "Limits").
* **The text depends on the ONNX Runtime version.** The engine's library (1.23) and the
  Python package that makes the copy (1.31) write 113 of the 1,100 test clips differently
  with the same copy (15.40% and 15.50%). With the published encoder they agree on every
  clip. The figures here are the engine's.

## What was tried and dropped

* **Signed 1x1 convolutions:** 0.088 s per second of speech, slower than the published
  model.
* **The matrix products alone:** 211 MB more memory for no gain in accuracy (dev 14.57%,
  test 15.36% with signed weights, measured with the Python runtime).
* **The remaining convolutions:** 2 MB of weights, and the input stage is where rounding
  costs most. They were left alone.

## Not measured

* **Other processors.** Everything here ran on one Intel laptop processor with VNNI. An
  x86-64 processor without VNNI, AMD processors, and ARM processors (Apple silicon) were not
  measured, neither for speed nor for accuracy. ONNX Runtime says 8-bit models can be slower
  than 32-bit ones on old processors.
* **A live session.** Recorded sessions were replayed through the engine; no session was
  run from a microphone with the copy.
* **Conversational speech.** FLEURS is read speech, and the recorded sessions have no
  reference text.
* **A longer run.** Memory was read as the peak of runs of up to 17 minutes, not over hours.

## Limits

* The copy has to be made on the machine, with Python and two packages. Nothing downloads
  it.
* `transcription.indic: null` turns IndicConformer on when the whole published model is
  installed, 2.5 GB on disk, also when only the copy will be loaded. A folder with the five
  files alone needs `"indic": true`, and `sdctl models verify` reports it as incomplete.
  That was run with `sdctl`, not through an SDK session.
* A session chooses between the two when it starts. It does not change to the copy later.

## How to repeat

The copy, then the test set with and without it:

```bash
python tools/models/quantize_indicconformer.py
```

```bash
cargo run --release -p sdctl -- asr eval --indic models/indicconformer/assets --indic-lm models/lm --langs bn,gu,hi,kn,ml,mr,pa,ta,te,or,ur --indic-compact --out target/eval/compact-test.tsv
```

```bash
cargo run --release -p sdctl -- asr score target/eval/compact-test.tsv
```

Add `--data bench/data/fleurs-dev` for dev. Memory is the peak working set of the `sdctl`
process (`PeakWorkingSet64` in PowerShell).
