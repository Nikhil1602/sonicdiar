<p align="center">
  <img src="docs/images/banner.png" width="880" alt="SonicDiar. Records both sides of a meeting and writes down what was said and who said it. On the device, in 15 languages.">
</p>

<p align="center">
  <a href="https://github.com/Nikhil1602/sonicdiar/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Nikhil1602/sonicdiar/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  <a href="https://github.com/Nikhil1602/sonicdiar/releases"><img src="https://img.shields.io/github/v/release/Nikhil1602/sonicdiar?style=flat-square&label=release&filter=v*" alt="Latest release"></a>
  <a href="#licence"><img src="https://img.shields.io/badge/licence-MIT%20or%20Apache--2.0-3b6fd9?style=flat-square" alt="Licence: MIT or Apache-2.0"></a>
  <img src="https://img.shields.io/badge/Rust-1.94-b7410e?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.94">
  <br>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-0e1a33?style=flat-square" alt="Platforms: Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/SDK-Rust%20%7C%20C%20%7C%20Python%20%7C%20Node.js-0e1a33?style=flat-square" alt="SDK: Rust, C, Python, Node.js">
  <img src="https://img.shields.io/badge/languages-15-257de0?style=flat-square" alt="15 languages">
  <img src="https://img.shields.io/badge/runs-on%20the%20device-1f8a4c?style=flat-square" alt="Runs on the device">
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#measured-performance">Performance</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#platform-support">Platforms</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#documentation">Docs</a>
</p>

**SonicDiar is an audio engine for meeting capture, packaged as an SDK.** It records the microphone and the computer's own audio as two aligned streams, removes the echo between them, and produces a live transcript with speaker labels. Audio and transcripts stay on the machine.

It is written in Rust and has the same API in Rust, C, Python and Node.js.

> **Status: 0.1.0.** Windows is validated on real hardware. Linux and macOS capture pass end-to-end tests in CI on virtual devices and still need a run on real hardware. See [Project status](#project-status).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/test-page-dark.png">
    <img src="docs/images/test-page-light.png" width="880" alt="The SonicDiar test page during a recording: a live transcript in English and Hindi with speaker labels, level meters, a speakers list and per-source health numbers">
  </picture>
</p>

<p align="center"><em>The bundled test page, <code>sonicdiar-ui</code>, during a session. The conversation is sample data.</em></p>

## What it does

- **Captures both sides of a meeting.** The microphone and the system audio are recorded as separate, time-aligned sources. Capture follows the default device and recovers when a device is unplugged.
- **Keeps the recording safe.** Audio goes to a crash-safe, lossless journal on disk. Replaying a journal reproduces the live output bit for bit.
- **Cleans the audio.** Echo cancellation, gain control and voice detection run before recognition. Noise suppression is available and off by default.
- **Transcribes live in 15 languages.** English, Chinese, Spanish, French and 11 Indian languages, with automatic language detection and partial text while someone is still speaking.
- **Labels the speakers by their voices.** Several people in the system audio of a call are told apart, as are several at one microphone. A new voice becomes a speaker once about 4 seconds of speech agree on it; until then the label is "not sure". A transcript is split where the speaker changes, overlapping speech is marked, and labels keep their ids when they are corrected later.
- **Fits into an app.** One configuration and one stream of JSON events in Rust, C, Python and Node.js.

## Measured performance

Every number here was measured, and each report describes the method and what is still open. The test machine was a Windows 11 laptop with a Core i5-12450HX, 12 GB of RAM and an RTX 2050 (4 GB) used through Vulkan. The measurements date from October 2026; language detection and the word error rate of the Indian languages were measured in December 2026.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/key-numbers-dark.png">
    <img src="docs/images/key-numbers-light.png" width="880" alt="Key numbers: 0 audio frames dropped in a 4-hour recording; 32 MB of memory while recording; 9% of one CPU core while recording; 0.5 s to live partial text; 1.8 s to final text after speech ends; 99.7% of whole clips in the right language, 92% for sentences of 2 seconds; 4.5% word error in English; 15.4% word error as the mean of 11 Indian languages; 16% speaker labelling error">
  </picture>
</p>

| Area | Result | Report |
|---|---|---|
| Capture, 4-hour run | 0 frames dropped and 0 journal gaps on both sources; 7 device restarts per source, all recovered; 9% of one CPU core | [M2.5](docs/m2.5-report.md) |
| Crash recovery | The process was killed after about 30 minutes; the journal recovered 1,794.7 s per source with no gaps | [M2.5](docs/m2.5-report.md) |
| Voice detection | Frame F1 of 0.976 on clean speech and 0.950 at 0 dB signal-to-noise | [M2](docs/m2-report.md) |
| Live latency | Partial text after 0.5 s (median) and 2.1 s (95th percentile); final text 1.8 s and 3.1 s after speech ends | [M3](docs/m3-report.md) |
| Text on screen, as live | Final text 0.56 s (median) after a sentence ends and first live text 0.72 s after it begins, for a recorded session of 13 short sentences replayed at speed with IndicConformer on 4 CPU threads | [How soon the text appears](docs/live-latency.md) |
| Word error rate, English, Spanish, French | 4.5%, 3.2% and 6.0% on the FLEURS test set; Chinese 8.2% per character | [M3](docs/m3-report.md) |
| Word error rate, Indian languages | 15.4% as the mean of 11 languages on the FLEURS test set; lowest Hindi at 6.8%, highest Tamil at 27.1%. Character error 4.6% | [Error rate](docs/error-rate.md) |
| Language detection | Right on 99.7% of whole clips (about 13 s). For single sentences of 2 s: 81% to 82% in the Indian languages, and in English 98% to 100% read aloud, 90% to 92% in meetings | [Language identification](docs/language-identification.md) |
| English words in English letters | In 200 written sentences each of the 11 Indian languages, 1,737 of 42,574 words were changed: no native word among them, and 7 given the wrong English word. A word that reads as one of 6,209 English names is left as it is. Of the words nobody reviewed, about 1 changed word in 40 is wrong | [English words](docs/english-words.md) |
| Names and terms | With a session's rare words listed (`custom_words`), 82% of the words outside the word model were written right on the FLEURS test set, against 51% without a list; the mean word error of the 11 Indian languages was then 12.9% | [Names and terms](docs/custom-words.md) |
| IndicConformer in less memory | The compact copy of the model (8-bit weights, `indic_compact`) takes 0.9 GB of memory where the published model takes 2.6 GB, and 0.051 s of computing per second of speech where it takes 0.072 s. Its mean word error on the FLEURS test set is 15.4%, the same as the published model's | [Compact model](docs/compact-model.md) |
| Speaker labels, offline | 15–16% diarization error on AMI meetings, against 40.5% for a plain baseline | [M4](docs/m4-report.md) |
| Speaker labels, live | 90% of sentences carry the right speaker as first shown, 3% a wrong one and 7% none yet; after the automatic correction 93% are right. Four AMI meetings of four people | [Speaker rules](docs/speaker-rules.md) |

### Speed

Compute time divided by audio time. A value below 1 keeps up with live speech.

| Stage | Hardware | Compute ÷ audio | Keeps up live |
|---|---|---|---|
| Voice detection | CPU, one thread per stream | 0.004 | Yes |
| Speaker labels | CPU | 0.02–0.03 | Yes |
| IndicConformer-600M | CPU, 8 threads | 0.07 | Yes |
| IndicConformer-600M, compact copy | CPU, 8 threads | 0.05 | Yes |
| Whisper small | CPU, 12 threads | 0.35 | Yes |
| Whisper large-v3-turbo q5 | CPU, 12 threads | 2.2–3.1 | No. A session picks Whisper small instead |

These are whole clips. In a live session the speech comes in sentences of a few seconds, which cost Whisper more for each second:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/which-model-dark.png">
    <img src="docs/images/which-model-light.png" width="880" alt="Seconds of computing for one second of speech, in sentences as a live session cuts them. On a graphics card (RTX 2050): Whisper small (8-bit) 0.06, large-v3-turbo 0.27. On the processor: small (8-bit) 0.36 with 8 threads, 0.45 with 4 and 0.68 with 2; large-v3-turbo 4.39. Below 1 it keeps up with the speech">
  </picture>
</p>

- **A session picks the model for the PC.** With a graphics card that is fast enough, and a build that can use it, that is large-v3-turbo; otherwise it is `small`. If the text falls behind during a session, it changes to a lighter model.
- **No graphics card is needed.** What it costs to go without is accuracy in English, Spanish, French and Chinese: on these clips, 9.4% of the English words were wrong with `small` and 4.9% with large-v3-turbo on the card. The Indian languages are not affected, because IndicConformer runs on the processor.

Sources: [M2](docs/m2-report.md), [M3](docs/m3-report.md), [M4](docs/m4-report.md), [Whisper on a CPU](docs/asr-speed.md), [the compact model](docs/compact-model.md) and [settings that suit the PC](docs/automatic-settings.md).

### Accuracy by language

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/error-rate-dark.png">
    <img src="docs/images/error-rate-light.png" width="880" alt="Word error rate by language on the FLEURS test set: Spanish 3.2%, English 4.5%, French 6.0%, Hindi 6.8%, Chinese 8.2% per character, Punjabi 11.3%, Bengali 12.6%, Kannada 12.9%, Urdu 14.8%, Gujarati 16.0%, Marathi 16.5%, Malayalam 16.8%, Odia 17.2%, Telugu 17.8%, Tamil 27.1%">
  </picture>
</p>

- **Two engines, one router.** Whisper handles English, Chinese, Spanish and French. IndicConformer handles the 11 Indian languages, where Whisper scored 32.5% on Hindi and 84.5–116.5% on five others.
- **Two language models help IndicConformer.** Each Indian language has a word model and a letter model; the letter model scores the words that the word list does not have. Spoken numbers are written as digits.
- **Tamil looks worse than it is.** 4 of its 100 test clips contain the sentence read several times, and every extra reading counts as an error. Without those clips it is 19.6%.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/character-error-dark.png">
    <img src="docs/images/character-error-light.png" width="880" alt="Character error rate of the Indian languages on the FLEURS test set: Bengali 2.8%, Kannada 2.8%, Hindi 2.9%, Malayalam 3.3%, Gujarati 3.8%, Punjabi 3.9%, Odia 4.4%, Telugu 4.4%, Marathi 4.7%, Urdu 5.1%, Tamil 12.4%">
  </picture>
</p>

- **Word error overstates errors in languages that join words.** One wrong letter makes a whole word wrong. Character error is 2.8–5.1% for ten of the Indian languages and 12.4% for Tamil.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/error-kinds-dark.png">
    <img src="docs/images/error-kinds-light.png" width="880" alt="What the word errors of the Indian languages are, as a share of all words on the FLEURS dev and test sets: one or two letters of the word 5.2%; the same letters, joined or split differently 2.7%; one sign 2.3%; a different word 1.8%; a number written differently 1.3%; the reference is in English letters 0.6%; words added or left out 0.5%; 14.4% in total">
  </picture>
</p>

- **Most word errors are small.** Of every 100 words, 5.2 are wrong by one or two letters, 2.7 are only joined or split differently and 2.3 differ by one sign. 1.8 are a different word.
- **Part of it is the reference text.** The references write some words in English letters, the same number as digits in one sentence and as a word in the next, and some words in two accepted spellings. No change to the engine removes those.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/custom-words-dark.png">
    <img src="docs/images/custom-words-light.png" width="880" alt="Words outside the 200,000-word model that are written right, in the 11 Indian languages on the FLEURS test set, by the list of names and terms the application gives: no list 51.2%; the right words listed 81.8%; the same words listed without their last letter 77.3%; 1,000 unrelated words listed 50.9%">
  </picture>
</p>

- **A list of names and terms helps the rare words.** About 6 in 100 words are outside the word model: names, places and rare forms. Half of them come out wrong. With the session's words listed (`custom_words`), 82% are written right, and 77% when they are listed without their endings.
- **An unrelated list costs little.** With 1,000 listed words that nobody says, the mean word error is 15.6%.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/english-words-dark.png">
    <img src="docs/images/english-words-light.png" width="880" alt="Share of the words of written sentences that are recognised as English and written in English letters, by language, on 200 FLEURS reference sentences each: Tamil 2.1%, Bengali 3.1%, Urdu 3.2%, Punjabi 3.2%, Marathi 3.6%, Odia 4.0%, Hindi 4.1%, Kannada 4.1%, Gujarati 5.1%, Malayalam 6.4%, Telugu 7.1%. 1,737 of 42,574 words changed; none was a native word and 7 were given the wrong English word.">
  </picture>
</p>

- **English words can be written in English letters.** With `english_as_english`, about 4 in 100 words of written text come out in English letters, from 2 in Tamil to 7 in Telugu. Tamil is low on purpose: one Tamil letter stands for several sounds, so short words are left alone.
- **It leaves native words alone.** In 2,200 written sentences no native word was changed, and 7 of the 1,737 changed words were given the wrong English word.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/names-dark.png">
    <img src="docs/images/names-light.png" width="880" alt="What 220 words are that are left as they are because they read as an English name, 20 drawn at random in each of the 11 Indian languages: a name or a native word 76.4%, either a name or an English word 18.6%, an everyday English word 5.0%.">
  </picture>
</p>

- **It leaves English names alone.** A word that reads as one of 6,209 English names stays in its own letters: "टेक्सास" is not written "taxes", nor "बंगलौर" "bungler". Of 220 such words drawn at random, 168 are names or native words, 41 could be a name or an English word (Lord's and "lords", Rhodes and "roads"), and 11 are everyday English words that go unwritten.
- **Names outside the English dictionary are not known.** A name the table does not hold can still come out as an English word that sounds like it, in small letters.
- **Words nobody reviewed are wrong more often.** Each language has a reviewed list of its most frequent words of this kind. Beyond that list, about 1 changed word in 25 is wrong.

Details are in the [M3 report](docs/m3-report.md), the [error-rate report](docs/error-rate.md), [Names and terms for a session](docs/custom-words.md) and [English words in English letters](docs/english-words.md).

### IndicConformer in less memory

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/compact-model-dark.png">
    <img src="docs/images/compact-model-light.png" width="880" alt="IndicConformer's published model against its compact copy with 8-bit weights, on the FLEURS test set. Peak memory while transcribing: 2.6 GB and 0.9 GB. Computing time per second of speech: 0.072 s and 0.051 s. Mean word error of the 11 Indian languages: 15.4% and 15.4%">
  </picture>
</p>

- **The compact copy is the same network with 8-bit weights.** A script makes it once on the machine from the published model: one file of 654 MB, where the published encoder is 2.4 GB.
- **It takes about a third of the memory.** 0.9 GB where the published model takes 2.6 GB, with the language models of one language loaded. It also loads in 3 s, not 7 s.
- **It computes 1.4 times as fast** on the test laptop's 8 threads.
- **The error rate is the same within what the test can show.** The mean word error on the test set is 15.4% with either. On the dev set it is 14.50% with the copy and 14.35% with the published model, a difference inside what 100 clips per language can show.
- **A session uses it by itself where it is needed,** once the copy is made: with less than 4 GB of memory available, or on a processor with at most 4 threads. `indic_compact` settles it either way. Other processors were not measured.

Details are in [A smaller IndicConformer](docs/compact-model.md).

### Language detection on short sentences

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/language-id-dark.png">
    <img src="docs/images/language-id-light.png" width="880" alt="Share of 2-second sentences written in the right language, one at a time with all 15 languages allowed, with Whisper large-v3-turbo and with Whisper small. Indian languages: 82.4% and 81.1%. English read aloud: 100% and 97.9%. English in meetings: 90.4% and 92.3%. English with an Indian accent: 97.7% and 77.3%. Spanish, French and Chinese: 93.1% and 95.8%">
  </picture>
</p>

- **Live sentences are short.** In three recorded sessions the voice detector cut the speech into sentences of 0.7 to 3 s, 19 of 26 under 2 s. Whole clips of about 13 s come out right 99.7% of the time; the chart shows the hard case.
- **Two engines decide together.** On a short sentence Whisper alone hears Gujarati or Hindi as English, Chinese or Spanish. Auto weighs Whisper's guess against how well IndicConformer's languages explain the sentence, and IndicConformer then picks the Indian language.
- **A mixed session.** Three recorded sessions of Gujarati, Hindi and English were replayed through the rules: 20 of 22 clear sentences came out in the right language, and all 22 with the three languages picked and `mixed_speech` set to `"native"`.
- **Length decides.** Indian sentences of 3 s are right 93% of the time, those of 1.3 s only 63% with `small` and 66% with large-v3-turbo. Naming the meeting's languages (`languages`) is the strongest remedy.
- **Each Whisper model has its own rule.** `small`, which a PC without a graphics card uses, is less sure of a short sentence. English with an Indian accent stays its weak spot: 77% at 2 s and 98% at 3 s, measured on one person.

The chart's figures for `small` come from clips, speakers or recordings that its rule was not fitted on. The rule of large-v3-turbo was fitted on some of these sentences; a fit without them gives figures within 3 points. Details are in [Language identification on short sentences](docs/language-identification.md).

### Who is speaking

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/speakers-dark.png">
    <img src="docs/images/speakers-light.png" width="880" alt="Share of sentences whose speaker label is right, on four AMI meetings of four people each. All sentences as first shown: 90% right, 7% not sure yet, 3% somebody else; after the automatic correction 93% right, 7% somebody else. Sentences under 1 s as first shown: 67% right, 24% not sure yet, 9% somebody else; after correction 78% right, 22% somebody else.">
  </picture>
</p>

- **It goes by the voice.** Each finished sentence is compared with the voices heard so far on the same source, so someone who pauses and speaks again keeps their label: the next labelled sentence of a person has the same one 95.5% of the time as first shown.
- **It says when it is not sure.** A new voice has no label until about 4 seconds of its speech agree. The sentences it said before that are then labelled as well.
- **Few labels too many.** The 16 people of the four meetings get 24 labels while the meetings run and 15 after the correction.
- **Very short sentences are the hard part.** Less than a second of speech says little about a voice, and more than one in five of these ends up with the wrong person.

Details are in [When is a voice a new speaker?](docs/speaker-rules.md).

## Quick start

Download a release from the [Releases page](https://github.com/Nikhil1602/sonicdiar/releases): the C library, the Python wheel or the npm package. From the release after v0.1.0 on there are two of each for Windows and Linux:

| Download | Whisper runs on | English words wrong | For |
|---|---|---|---|
| with `vulkan` in the name | a graphics card that is fast enough, otherwise the processor | 4.9% on the card | PCs with an NVIDIA, AMD or Intel graphics card, and applications that do not know their users' PCs |
| without | the processor | 9.4% | the smallest download: the C library for Windows is 4.3 MB, and 20.5 MB with `vulkan` |

The `vulkan` packages also run on a PC that has no graphics card or driver. The Indian languages run on the processor in both, with the same result.

```python
import sonicdiar as sd

sd.fetch_models("models", "core")                 # once: voice detection (~50 MB)
sd.fetch_models("models", only="auto")            # the Whisper model for this PC (260-570 MB)

config = {"transcription": {}}
with sd.Session(config) as session:
    for event in session.events(seconds=60):
        if event["type"] == "final":
            print(f'{event["source"]} {event["speaker"] or ""}: {event["text"]}')
print(session.summary)
```

<details>
<summary><b>Node.js</b></summary>

```js
const sd = require('sonicdiar');
await sd.fetchModels('models', 'core');
const session = new sd.Session({ transcription: {} });
for await (const e of session.events({ seconds: 60 })) if (e.type === 'final') console.log(e.text);
```

</details>

<details>
<summary><b>Rust</b></summary>

```rust
use sonicdiar::{Config, Session, models};
models::fetch("models".as_ref(), "core", None, &mut |_| {})?;
let mut session = Session::start(Config::from_json(r#"{"transcription": null}"#)?)?;
while let Some(event) = session.next_event(std::time::Duration::from_secs(1)) { /* ... */ }
let summary = session.stop()?;
```

</details>

<details>
<summary><b>C</b></summary>

```c
#include "sonicdiar.h"
sd_models_fetch("models", "core", NULL, NULL, NULL);
sd_session *s;
if (sd_session_start("{\"transcription\": {}}", &s) != SD_OK) {
    char *e = sd_last_error(); fprintf(stderr, "%s\n", e); sd_string_free(e); return 1;
}
char *ev;
while (running) {
    if (sd_session_next_event(s, 200, &ev) == SD_OK && ev) { handle(ev); sd_string_free(ev); }
}
char *summary;
sd_session_stop(s, &summary);
while (sd_session_next_event(s, 0, &ev) == SD_OK && ev) { handle(ev); sd_string_free(ev); }
sd_string_free(summary);
sd_session_free(s);
```

</details>

**Which model is used.** A session picks the best installed Whisper model that keeps up on the PC: large-v3-turbo on a graphics card that is fast enough, `small` on a processor. A `models` event says which one and why. Set `whisper_model` to use a certain one. See [Settings that suit the PC](docs/automatic-settings.md).

**Trying it without writing code.** `sonicdiar-ui` opens the test page shown above, with start, pause, resume and stop, the settings and the live transcript. See [Trying the SDK in the browser](#trying-the-sdk-in-the-browser).

The full guide, with every setting and event, is [docs/sdk.md](docs/sdk.md).

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/pipeline-dark.png">
    <img src="docs/images/pipeline-light.png" width="880" alt="Two paths. Recording path: capture, then a lock-free ring buffer, then a crash-safe journal on disk. Live path: a copy of every block goes to processing, then speech recognition, then speaker labels, then events for the app.">
  </picture>
</p>

The parts above capture are the same on every operating system. Each OS implements one capture backend against a shared contract: 48 kHz float audio, a host timestamp on every packet, and a real-time callback that never blocks.

<details>
<summary><b>Repository layout</b></summary>

```
crates/sd-core      types, host clock, drift estimator, timeline aligner, lock-free audio ring
crates/sd-journal   crash-safe on-disk audio journal (+ WAV export)
crates/sd-capture   native capture (Windows: WASAPI; Linux: PulseAudio API for PulseAudio/PipeWire;
                    macOS: Core Audio + process tap), device list, test playback
crates/sd-dsp       echo cancellation (AEC3), echo gate, NS, AGC2, resampling (pure-Rust WebRTC APM)
crates/sd-vad       Silero VAD on ONNX Runtime (loaded at run time) + speech segmenter
crates/sd-asr       speech recognition: Whisper, IndicConformer, Auto language ID, router,
                    streaming policy, word + letter LMs, CTC beam search, numbers as digits, metrics
crates/sd-diar      speaker diarization: Kaldi fbank, WeSpeaker embeddings, clustering, pyannote
                    segmentation (speech/overlap), live diarizer, DER
crates/sd-engine    recording sessions: capture -> drain -> journal, processing, ASR thread, health
crates/sonicdiar  the SDK: Session, Config, events (JSON), devices, models
crates/sd-ffi       C library (sonicdiar.h)
bindings/python     Python package (pyo3, maturin)
bindings/node       Node.js package (napi-rs)
tools/sdctl         CLI: devices, record, process, asr (eval/score/tune), diar (eval), journal, models,
                    simulate
tools/ui            sonicdiar-ui: a local test page for the SDK (start/pause/resume/stop, settings,
                    live transcript with speaker labels)
tools/eval          evaluation scripts (language-ID rules, recordings, live playlist)
tools/testdata      fetchers/builders for test data, LM text and number tables
tools/models        the script that makes IndicConformer's compact copy (8-bit weights)
models/             manifest and lock files of pinned (sha256) models and ONNX Runtime libraries
docs/               architecture proposal, roadmap, milestone reports
```

</details>

## Platform support

| | Windows | macOS | Linux |
|---|---|---|---|
| Code builds and tests pass | verified locally (Windows 11 x64) and in CI | verified in CI (`macos-latest`) | verified in CI (`ubuntu-latest`) |
| Audio capture | WASAPI mic + loopback, validated on real hardware | Core Audio mic + process tap (macOS 14.2+): validated in CI with virtual devices; a real Mac not yet tested | PulseAudio API (PulseAudio or PipeWire): validated in CI with virtual devices; real hardware not yet tested |
| Transcription | validated on real hardware (Whisper on Vulkan GPU or CPU; IndicConformer on CPU) | builds; not validated | builds; not validated |
| Diarization | validated (AMI and a live session) | builds; not validated | builds; not validated |

## Languages

| Engine | Languages |
|---|---|
| Whisper large-v3-turbo (whisper.cpp; GPU through Vulkan, or CPU) | English, Chinese, Spanish, French |
| IndicConformer-600M (ONNX Runtime, CPU) with a word and a letter language model per language | Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Punjabi, Tamil, Telugu, Odia, Urdu |

- **Auto is the default.** The two engines decide together whether a sentence is in an Indian language. IndicConformer then picks which one, and Whisper picks among the others. A per-meeting language memory steadies the choice, and naming the meeting's languages (`languages`) narrows it.
- **Mixed speech can lean towards the Indian language.** With `mixed_speech: "native"`, a sentence that could be either is written in the Indian language; clearly English sentences stay English.
- **Urdu speech in Auto is written in Hindi script.** Choose Urdu to get Urdu script.
- **English words inside Indian-language speech can be written in English.** With `english_as_english: true`, "बेसिकली ये एक ऐसी चीज है" becomes "basically ये एक ऐसी चीज है", in all 11 Indian languages. A word that could be either stays as it is, and an ending written onto the word stays in its own letters ("ಬ್ಯಾಂಕಿಗೆ" becomes "bankಗೆ"). A word that reads as an English name ("टेक्सास", "गॉर्डन") is left as it is; a name the English dictionary does not list can still come out as an English word that sounds like it. Without the setting, English words are written in the language's script.
- **Names and terms can be listed for a session.** With `custom_words: ["નિખિલ", "क्वांटम"]`, IndicConformer writes the listed words more often, also with an ending ("રામ" covers "રામને"). Each word is listed in the script of the language it is spoken in. Whisper's languages are not affected.
- **Spoken numbers become digits** in all 11 Indian languages.
- **IndicConformer can run in a third of the memory,** from its compact copy, which has to be made once on the machine ([Models](#models)). PCs with little memory then use it by themselves.

## Build from source

Requires Rust 1.94 (pinned in `rust-toolchain.toml`).

On Windows, building with Whisper (whisper.cpp) also needs:
- CMake (Visual Studio's bundled copy works);
- libclang, with `LIBCLANG_PATH` set to its folder;
- the release-flag fix in `tools/dev/env-windows.sh`, which you source in Git Bash before building (in PowerShell: `. tools\dev\env-windows.ps1`, which also selects the MSVC toolchain when rustup's default is GNU).

Builds for graphics cards also need the Vulkan SDK (`VULKAN_SDK`), and are made with `--features vulkan`. They run on PCs without Vulkan too. On Windows they also need a short build folder, because MSBuild cannot write paths longer than 260 characters: source the script with `gpu` (`. tools\dev\env-windows.ps1 gpu`, or `. tools/dev/env-windows.sh gpu`), which sets `CARGO_TARGET_DIR` to a folder at the root of the drive.

On Linux (Ubuntu/Debian package names), building needs CMake, clang (libclang) and `libpulse0` (present on every desktop; `libpulse-dev` also works). Capture needs a running PulseAudio or PipeWire (`pipewire-pulse`) server, which desktops have. To run the Linux capture tests on your own machine (they add and remove virtual devices on the running server): `tools/ci/linux-audio-e2e.sh existing`.

```bash
. tools/dev/env-windows.sh
```

```bash
cargo test --workspace
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

### Models

Models and the ONNX Runtime library are downloaded and hash-checked, never committed.

Core (VAD and ONNX Runtime):

```bash
cargo run --release -p sdctl -- models fetch
```

Whisper (English, Chinese, Spanish, French), the model that suits this PC:

```bash
cargo run --release -p sdctl -- models fetch --only auto
```

That is `whisper-small-q8` (264 MB), or `whisper-large-v3-turbo-q5` (574 MB) in a build with GPU support on a PC with a separate graphics card. `sdctl asr machine` shows what was found.

IndicConformer (2.5 GB) is gated on Hugging Face:
1. Accept its terms at https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual.
2. Log in with `hf auth login`, or set `HF_TOKEN`.
3. Run:

```bash
cargo run --release -p sdctl -- models fetch --group indic
```

The language models are built locally. This fetches public-domain (CC0) IndicCorp text samples, then builds a word model (a trigram, 30–60 s) and a letter model (20–30 s) per language into `models/lm/`:

```bash
python tools/testdata/fetch_indiccorp.py
```

```bash
for l in bn gu hi kn ml mr pa ta te or ur; do cargo run --release -p sdctl -- asr lm-build --corpus bench/data/indiccorp/$l.txt --out models/lm/$l.bin; done
```

```bash
for l in bn gu hi kn ml mr pa ta te or ur; do cargo run --release -p sdctl -- asr letters-build --corpus bench/data/indiccorp/$l.txt --out models/lm/$l.letters.bin; done
```

A language with a word model and no letter model still works, with the settings measured for the word model alone and a higher error rate ([error-rate report](docs/error-rate.md)). A session warns when it starts with such a language.

IndicConformer's compact copy is optional and is also made locally. It needs the published model, about 5 GB of free memory for a minute, and two Python packages:

```bash
pip install onnx onnxruntime
```

```bash
python tools/models/quantize_indicconformer.py
```

This writes `models/indicconformer/assets/encoder.int8.onnx` (654 MB), which the engine loads on PCs with little memory or few cores, or always with `indic_compact: true` ([A smaller IndicConformer](docs/compact-model.md)).

Speaker diarization models (WeSpeaker ResNet34-LM, pyannote segmentation-3.0):

```bash
cargo run --release -p sdctl -- models fetch --group diar
```

Check everything:

```bash
cargo run --release -p sdctl -- models verify --group all
```

### Trying the SDK in the browser

```bash
cargo run --release -p sonicdiar-ui -- --models models
```

The page opens at `http://127.0.0.1:8765/`. It has Start, Pause, Resume and Stop, a language
setting (Auto by default) and the live transcript labelled by speaker. The models are
picked for the PC, and the page says which and why. More in
[docs/sdk.md §9](docs/sdk.md#9-the-test-page-sonicdiar-ui).

### Recording and transcription (Windows)

```bash
cargo run --release -p sdctl -- devices
```

Record 60 s and export WAVs:

```bash
cargo run --release -p sdctl -- record --seconds 60 --out rec1 --wav
```

Record with live processing and transcription (Auto language, partial results, transcript TSV):

```bash
cargo run --release -p sdctl --features vulkan -- record --seconds 120 --out rec2 --process --asr-model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets --indic-lm models/lm --gpu --partials --transcript rec2.tsv
```

Replay a recording through processing and transcription, exactly as live:

```bash
cargo run --release -p sdctl -- process rec2 --asr-model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets --indic-lm models/lm --transcript rec2-replay.tsv
```

Without `--gpu`, Whisper runs on the CPU.

**Other options:**
- `--diarize` adds speaker labels (per source) and revisions to the transcripts. A final is split where the speaker changes, and overlapped speech is marked (`--no-overlap` turns that off).
- `--language <code>` fixes the language instead of Auto.
- `--no-itn` keeps spoken numbers as words.
- `--english-words` writes the English words of a sentence in an Indian language in English letters.
- `--custom-words <file>` lists names and terms to expect, one to a line, in the script of the language they are spoken in.
- `--indic-compact` loads IndicConformer's compact copy (0.9 GB of memory where the published model takes 2.6 GB).
- `--indic-decoding rnnt` uses RNN-T instead of CTC.

### Evaluation

FLEURS test sets (CC-BY 4.0, evaluation only) and WER / CER / language-ID accuracy per language:

```bash
python tools/testdata/fetch_fleurs.py
```

```bash
cargo run --release -p sdctl -- asr eval --model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets --indic-lm models/lm --mode auto --out target/eval/auto.tsv
```

```bash
cargo run --release -p sdctl -- asr score target/eval/auto.tsv
```

Diarization on AMI meetings (CC BY 4.0, about 180 MB):

```bash
python tools/testdata/fetch_ami.py
```

```bash
cargo run --release -p sdctl -- diar eval --overlap
```

```bash
cargo run --release -p sdctl -- diar online-eval
```

Other checks:

```bash
cargo run --release -p sdctl -- simulate --seconds 3600 --speed 120
```

```bash
cargo run --release -p sdctl -- journal inspect <journal-dir>
```

```bash
cargo run --release -p sdctl -- loopback-test
```

`loopback-test` plays about 8 s of quiet noise through the default speakers and verifies the system-audio capture of it.

## Project status

SonicDiar is at version 0.1.0. Each milestone ended with a report giving the measured numbers, the open items and anything not verified.

<details>
<summary><b>Milestones</b></summary>

| Milestone | Scope | State |
|---|---|---|
| M0 | Core types, host clock, drift estimation, real-time ring buffer, crash-safe journal, CLI, CI | **done** ([report](docs/m0-report.md)) |
| M1 | Windows capture (WASAPI mic + loopback, devices, hot-plug, default-follow, recording engine) | **done, with open items** ([report](docs/m1-report.md)) |
| M2 | AEC3 / NS / AGC2 / VAD, drift-corrected mic/system alignment, journal compression | **done, with open items** ([report](docs/m2-report.md)) |
| M2.5 | Hardening: silence-fill cap, stall watchdog, disk tiers, echo-state flag, session limit, 4 h soak | **done, with open items** ([report](docs/m2.5-report.md)) |
| M3 | Streaming ASR: Whisper (en/zh/es/fr) + IndicConformer (11 Indian languages), two-stage Auto language ID, word LM, numbers as digits, mic-bleed dedupe | **done, with open items** ([report](docs/m3-report.md)) |
| M4 | Diarization: WeSpeaker + average-linkage clustering, pyannote segmentation for speech and overlap, live labels with re-clustering and stable ids | **done, with open items** ([report](docs/m4-report.md)) |
| M5 | Multilingual and code-switching | **mostly pulled into M3**; remaining items are in the M3 report |
| M6 | Linux capture (one backend on the PulseAudio API for PulseAudio and PipeWire), CI end-to-end with virtual devices on both servers | **done in CI; real hardware open** ([report](docs/m6-report.md)) |
| M7 | macOS capture (Core Audio mic, process tap for system audio on macOS 14.2+), CI end-to-end on macOS 14 and 15 with virtual devices | **done in CI; a real Mac is open** ([report](docs/m7-report.md)) |
| M8 | SDK: Rust API, C library, Python and Node.js bindings, release workflow (wheels, npm package, licence report, SBOM, attestations) | **done** ([report](docs/m8-report.md), [guide](docs/sdk.md)) |

</details>

**Known limits**

- **Linux and macOS capture** are validated in CI with virtual devices. A run on real hardware is still open for both.
- **Graphics cards** are used through Vulkan on Windows and Linux. It was tested on one laptop, with an NVIDIA RTX 2050; no AMD card and no Linux PC with a graphics card has run it yet. Release v0.1.0 has no package for graphics cards, and on macOS Whisper runs on the processor.
- **No low-end PC has been tested.** With the test laptop held to 2 threads, Whisper `small` takes 0.68 s for a second of speech, which leaves some room: on an old two-core PC, English, Spanish, French and Chinese may still fall behind the speech. The recording is not affected, and the rest is transcribed after the session stops. Release builds of Whisper also need a processor with AVX2.
- **IndicConformer uses about 2.6 GB of memory**, with the word and letter models of one language loaded. Its compact copy uses 0.9 GB and has to be made first, which takes about 5 GB of free memory; it was measured on one processor.
- **Very short sentences can land in the wrong language.** Under about 1.5 s, more than one sentence in three in an Indian language does when all 15 languages are allowed.
- **The 4-hour run covered capture and processing.** An 8-hour run with transcription and speaker labels is still planned.
- **Speaker labels were scored on four English AMI meetings** (92 minutes), and the rules for live labels were chosen on them. Someone who says only a few seconds in a whole session can end up without a label or under somebody else's. The microphone and the system audio have separate speakers, and nobody is recognised from an earlier session.
- **Releases are on GitHub only**, not on PyPI, npm or crates.io.

The plan from M2.5 on, including the cross-platform backend contract and the test strategy, is in [docs/roadmap.md](docs/roadmap.md).

## Documentation

| Document | What it covers |
|---|---|
| [SDK guide](docs/sdk.md) | Installing, configuration, events, models, the test page |
| [Roadmap](docs/roadmap.md) | Scope, the capture backend contract, milestones, test strategy |
| [Architecture proposal](docs/architecture-proposal.md) | The original design and component choices |
| [Whisper on a CPU](docs/asr-speed.md) | Shortened encoder windows and what they changed |
| [Settings that suit the PC](docs/automatic-settings.md) | How a session picks its models, what happens when the text falls behind, what a weak PC can expect, what was not measured |
| [Language identification](docs/language-identification.md) | Why short sentences were written in the wrong language, what changed, the measurements |
| [How soon the text appears](docs/live-latency.md) | The delays between speech and text, what changed, how to measure them |
| [Word error rate of the Indian languages](docs/error-rate.md) | Where the errors came from, the letter model and number rules that lowered them, what was tried and dropped |
| [When is a voice a new speaker?](docs/speaker-rules.md) | The rules for live speaker labels, "not sure yet", what an application sees, the measurements |
| [English words in English letters](docs/english-words.md) | Writing "बेसिकली" as "basically": the setting, how a word is recognised, the measurements |
| [Names and terms for a session](docs/custom-words.md) | Listing the words a session expects: the setting, how the search uses the list, what it gains and costs |
| [A smaller IndicConformer](docs/compact-model.md) | The compact copy with 8-bit weights: how it is made and used, memory, speed, error rate, what was not measured |
| Milestone reports | [M0](docs/m0-report.md) · [M1](docs/m1-report.md) · [M2](docs/m2-report.md) · [M2.5](docs/m2.5-report.md) · [M3](docs/m3-report.md) · [M4](docs/m4-report.md) · [M6](docs/m6-report.md) · [M7](docs/m7-report.md) · [M8](docs/m8-report.md) |

## Licence

SonicDiar is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Its third-party dependencies are all permissively licensed; CI checks this with `cargo-deny` (`deny.toml`), and every release includes `THIRD-PARTY-LICENSES.md`. Models are downloaded separately under their own licences (see `models/manifest.json`; WeSpeaker requires attribution). The data tables built into the library carry their sources' licence texts beside them (`crates/sd-asr/data/`).

### Acknowledgements

SonicDiar builds on these projects and data sets:

- [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and the Whisper models (MIT)
- [IndicConformer-600M](https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual) by AI4Bharat (MIT)
- Silero VAD (MIT) and ONNX Runtime (MIT)
- WeSpeaker ResNet34-LM speaker embeddings, trained on VoxCeleb (**CC BY 4.0, attribution required**)
- pyannote segmentation-3.0 (MIT, © CNRS)
- WebRTC's echo canceller AEC3, through the pure-Rust `sonora` port
- The CMU Pronouncing Dictionary (BSD-style), the SCOWL word lists and wikipedia-word-frequency (MIT), from which the English word table is built
- Evaluation data: FLEURS (CC BY 4.0), the AMI Meeting Corpus (CC BY 4.0) and IndicCorp v2 (CC0)
