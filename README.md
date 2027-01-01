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
  <a href="#what-is-sonicdiar">What is it?</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#your-first-transcript">First transcript</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#accuracy">Accuracy</a> ·
  <a href="#speed-and-memory">Speed</a> ·
  <a href="#research-reports">Reports</a> ·
  <a href="#glossary">Glossary</a> ·
  <a href="#documentation">Docs</a>
</p>

## What is SonicDiar?

**SonicDiar records a meeting on your computer and writes down what was said and who said it, while the meeting is running.** It hears both sides: your microphone, and the other people through the computer's own sound. It understands 15 languages. Nothing is sent over the internet.

It is a building block for programmers and not a finished application. You add it to your own program in **Python, Node.js, C or Rust**, and it reports every sentence with its time, its language and its speaker. Typical uses are meeting notes, live captions, call recording and research on speech.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/test-page-dark.png">
    <img src="docs/images/test-page-light.png" width="880" alt="The SonicDiar test page during a recording: a live transcript in English and Hindi with speaker labels, level meters, a speakers list and per-source health numbers">
  </picture>
</p>

<p align="center"><em>The bundled test page, <code>sonicdiar-ui</code>, during a session. The conversation is sample data.</em></p>

### What it does

- **Records both sides, separately.** Your microphone and the [system audio](docs/glossary.md#system-audio) stay two recordings, lined up in time.
- **Keeps the recording safe.** It is written to disk at once, so a crash or an unplugged headset does not lose it.
- **Writes live in 15 languages:** English, Spanish, French, Chinese and 11 Indian languages. It finds out which one is spoken by itself.
- **Tells the speakers apart by their voices,** also when several people talk in the same call.
- **Runs on ordinary computers.** A graphics card makes it more accurate in some languages and is not required.
- **Stays private.** Sound and text never leave the computer. The only download is the speech models, once.

### Key numbers

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/key-numbers-dark.png">
    <img src="docs/images/key-numbers-light.png" width="880" alt="Key numbers: 0 audio frames dropped in a 4-hour recording; 32 MB of memory and 9% of one CPU core while recording without text; 0.5 s to live partial text and 1.8 s to final text after speech ends, in the median with a graphics card; 99.7% of whole clips in the right language, 81% for Indian sentences of 2 seconds; 4.5% word error in English; 15.4% as the mean of 11 Indian languages; 93% of sentences with the right speaker in four meetings, 90% as first shown.">
  </picture>
</p>

All numbers on this page were measured on one Windows laptop, and the [benchmarks](docs/benchmarks.md) say how. The accuracy figures come from people reading aloud. **In a lively meeting, expect more errors;** how many has not been measured yet.

> **Status: version 0.1.0.** Windows is tested on real hardware. macOS and Linux are tested mostly on virtual devices. See [Platforms](#platforms) and [Known limits](#known-limits).

## Contents

| To get started | To understand it | To look things up |
|---|---|---|
| [Installation](#installation) | [How it works](#how-it-works) | [Languages](#languages) and [platforms](#platforms) |
| [Your first transcript](#your-first-transcript) | [Accuracy](#accuracy) | [Research reports](#research-reports) |
| [Trying it without writing code](#trying-it-without-writing-code) | [Speed and memory](#speed-and-memory) | [Glossary](#glossary) |
| [Build from source](docs/installation.md#build-from-source) | [Known limits](#known-limits) | [All documentation](#documentation) |

## Installation

**You need** Windows 10 or 11, macOS 12 or later (14.2 for system audio), or Linux with glibc 2.35 or later, and about 1 GB of free memory for live text, or 3 GB for the Indian languages. The [installation guide](docs/installation.md) has the details.

**1. Download** the file for your system from the [Releases page](https://github.com/Nikhil1602/sonicdiar/releases).

| You write | Take | Install with |
|---|---|---|
| Python 3.9+ | the `.whl` file | `pip install <file>.whl` |
| Node.js 18+ or Electron | the `.tgz` file | `npm install ./<file>.tgz` |
| C, C++ and others | the `.zip` or `.tar.gz` file | link the library in `lib/` |
| Rust | the source | `sonicdiar = { git = "https://github.com/Nikhil1602/sonicdiar" }` |

**2. With `vulkan` in the name, or without?** On Windows and Linux there are two of each.

| Take the one | if | English words wrong |
|---|---|---|
| with `vulkan` | the PC has a graphics card, or you do not know | 4.9% on a fast card, 9.4% without |
| without | you want the smallest download | 9.4% |

Both also run on a PC without a graphics card, and for the Indian languages they are equal. The two figures come from a short test of 12 recordings; the [accuracy](#accuracy) below comes from 100 for each language.

**3. Download the speech models,** once. The [first transcript](#your-first-transcript) below does it. The Indian languages need [a few more steps](docs/installation.md#indian-languages).

> [!IMPORTANT]
> This page describes the current source code, which is newer than the published release v0.1.0. The `vulkan` packages and the automatic choice of the model come with the next release. Until then, [build from source](docs/installation.md#build-from-source), or follow the [steps for v0.1.0](docs/installation.md#with-release-v010).

## Your first transcript

This listens for one minute and prints each sentence with its speaker. Say something, or play a video.

```python
import sonicdiar as sd

# Once: download the speech models (about 0.3 to 0.7 GB in all).
sd.fetch_models("models", "core")       # finding speech
sd.fetch_models("models", only="auto")  # speech to text: the model that suits this PC
sd.fetch_models("models", "diar")       # telling speakers apart

config = {"transcription": {}, "diarization": {"overlap": True}}
with sd.Session(config) as session:
    for event in session.events(seconds=60):
        if event["type"] == "final" and event["text"]:
            who = event["speaker"] or "not sure yet"
            print(f'{event["source"]} {who}: {event["text"]}')
```

It prints lines like these:

```
mic not sure yet: Good morning everyone.
system S1: Thanks for joining the weekly planning call.
mic S1: Shall we start with the budget?
```

`mic` is your side and `system` the other side. Each side counts its own speakers from `S1`. A new voice is "not sure yet" until about 4 seconds of it have been heard, and a later event then names those sentences too.

<details>
<summary><b>Node.js</b></summary>

```js
const sd = require('sonicdiar');

// Once: download the speech models.
await sd.fetchModels('models', 'core');
await sd.fetchModels('models', 'asr', 'auto');
await sd.fetchModels('models', 'diar');

const session = new sd.Session({ transcription: {}, diarization: { overlap: true } });
for await (const event of session.events({ seconds: 60 })) {
  if (event.type === 'final' && event.text) {
    console.log(event.source, event.speaker ?? 'not sure yet', event.text);
  }
}
```

</details>

<details>
<summary><b>Rust</b></summary>

```rust
use sonicdiar::{models, Config, Event, Session};
use std::{path::Path, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Once: download the speech models.
    let dir = Path::new("models");
    models::fetch(dir, "core", None, &mut |_| {})?;
    models::fetch(dir, "asr", Some("auto"), &mut |_| {})?;
    models::fetch(dir, "diar", None, &mut |_| {})?;

    let config = r#"{"transcription": {}, "diarization": {"overlap": true}}"#;
    let mut session = Session::start(Config::from_json(config)?)?;
    let end = std::time::Instant::now() + Duration::from_secs(60);
    while std::time::Instant::now() < end {
        if let Some(Event::Final { source, speaker, text, .. }) =
            session.next_event(Duration::from_millis(200))
        {
            println!("{source:?} {}: {text}", speaker.as_deref().unwrap_or("not sure yet"));
        }
    }
    println!("nothing lost: {}", session.stop()?.complete);
    Ok(())
}
```

</details>

<details>
<summary><b>C</b></summary>

```c
#include <stdio.h>
#include "sonicdiar.h"

int main(void) {
    /* Once: download the speech models. */
    sd_models_fetch("models", "core", NULL, NULL, NULL);
    sd_models_fetch("models", "asr", "auto", NULL, NULL);
    sd_models_fetch("models", "diar", NULL, NULL, NULL);

    sd_session *s = NULL;
    if (sd_session_start("{\"transcription\": {}, \"diarization\": {\"overlap\": true}}", &s) != SD_OK) {
        char *e = sd_last_error();
        fprintf(stderr, "%s\n", e);
        sd_string_free(e);
        return 1;
    }
    char *event = NULL, *summary = NULL;
    for (int i = 0; i < 300; i++) { /* waits up to 0.2 s each time */
        if (sd_session_next_event(s, 200, &event) == SD_OK && event) {
            puts(event); /* one event as JSON */
            sd_string_free(event);
        }
    }
    sd_session_stop(s, &summary);
    while (sd_session_next_event(s, 0, &event) == SD_OK && event) { /* the last sentences */
        puts(event);
        sd_string_free(event);
    }
    sd_string_free(summary);
    sd_session_free(s);
    return 0;
}
```

</details>

Every setting and every event is in the [SDK guide](docs/sdk.md).

### Trying it without writing code

`sonicdiar-ui` opens the page shown at the top in your browser, with start, pause and stop, all settings and the live text. It is part of the source code:

```bash
cargo run --release -p sonicdiar-ui -- --models models
```

To prepare your computer for that, see [Build from source](docs/installation.md#build-from-source). For the terminal there is `sdctl`, described in the [command-line guide](docs/command-line.md).

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/pipeline-dark.png">
    <img src="docs/images/pipeline-light.png" width="880" alt="The way of the sound in eight steps. The recording: 1 listen (capture), 2 hand over (ring buffer), 3 save to disk (journal). The live text, from a copy of the sound: 4 clean up (echo cancellation), 5 find speech (voice detection), 6 write it down (speech recognition), 7 tell who spoke (diarization), 8 tell the app (events).">
  </picture>
</p>

1. **Listen.** The operating system hands over the sound of the microphone and everything the computer plays ([capture](docs/glossary.md#capture)).
2. **Hand over.** A waiting area in memory takes the sound in, so that a busy computer leaves no holes ([ring buffer](docs/glossary.md#ring-buffer)).
3. **Save.** The recording goes to disk in small checked pieces ([journal](docs/glossary.md#journal)).
4. **Clean up.** Without headphones, your microphone also hears the other people from the loudspeakers. That echo is removed ([echo cancellation](docs/glossary.md#echo-cancellation-aec)).
5. **Find speech.** A small model finds where somebody speaks and where a sentence ends ([voice detection](docs/glossary.md#voice-detection-vad)).
6. **Write it down.** The language is worked out, and one of two engines writes the text: **[Whisper](docs/glossary.md#whisper)** for English, Spanish, French and Chinese, **[IndicConformer](docs/glossary.md#indicconformer)** for the Indian languages, where it makes far fewer errors ([speech recognition](docs/glossary.md#speech-recognition-asr)).
7. **Tell who spoke.** The sound of the voice is turned into a list of numbers and compared with the voices heard so far ([diarization](docs/glossary.md#diarization)).
8. **Tell the app.** Your program receives each result as a message ([event](docs/glossary.md#event)).

Every blue word in the picture, and every other technical word here, is explained in the [glossary](docs/glossary.md).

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

## Accuracy

### How many words are right?

Speech recognition is measured by its **word error rate**: how many of 100 words are wrong. Lower is better.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/word-error-dark.png">
    <img src="docs/images/word-error-light.png" width="880" alt="A word error rate as a picture: of 100 spoken words, 4.5 are wrong in English, 6.8 in Hindi and 15.4 in the mean of the 11 Indian languages.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/error-rate-dark.png">
    <img src="docs/images/error-rate-light.png" width="880" alt="Word error rate by language on the FLEURS test set: Spanish 3.2%, English 4.5%, French 6.0%, Hindi 6.8%, Chinese 8.2% per character, Punjabi 11.3%, Bengali 12.6%, Kannada 12.9%, Urdu 14.8%, Gujarati 16.0%, Marathi 16.5%, Malayalam 16.8%, Odia 17.2%, Telugu 17.8%, Tamil 27.1%">
  </picture>
</p>

- **Most errors are small.** In the Indian languages, 1.8 of every 100 words are really a different word. The others are mostly off by a letter or two, or joined or split differently.
- **Tamil looks worse than it is.** In 4 of its 100 recordings the sentence is read several times, and every repeat counts as an error. Without those it is 19.6%.
- **Names and terms can be listed.** Rare words are written right 82% of the time when the application lists them, and 51% without a list ([how](docs/custom-words.md)).

### Is it the right language?

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/language-id-dark.png">
    <img src="docs/images/language-id-light.png" width="880" alt="Share of 2-second sentences written in the right language, one at a time with all 15 languages allowed, with Whisper large-v3-turbo and with Whisper small. Indian languages: 82.4% and 81.1%. English read aloud: 100% and 97.9%. English in meetings: 90.4% and 92.3%. English with an Indian accent: 97.7% and 77.3%. Spanish, French and Chinese: 93.1% and 95.8%">
  </picture>
</p>

- **Long recordings are almost always right:** 99.7% of clips of about 13 seconds. The chart shows the hard case, a single sentence of 2 seconds with all 15 languages possible.
- **Naming the meeting's languages helps most,** for example `"languages": ["hi", "en"]`.

### Is it the right speaker?

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/speakers-dark.png">
    <img src="docs/images/speakers-light.png" width="880" alt="Share of sentences whose speaker label is right, on four AMI meetings of four people each. All sentences as first shown: 90% right, 7% not sure yet, 3% somebody else; after the automatic correction 93% right, 7% somebody else. Sentences under 1 s as first shown: 67% right, 24% not sure yet, 9% somebody else; after correction 78% right, 22% somebody else.">
  </picture>
</p>

- **It prefers "not sure yet" to a wrong name,** and corrects earlier labels as it hears more.
- **Very short sentences are the hard part.** A brief "yes" says little about a voice.

More charts, the methods and what was not measured: [Benchmarks](docs/benchmarks.md).

## Speed and memory

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/keeps-up-dark.png">
    <img src="docs/images/keeps-up-light.png" width="880" alt="Seconds of computing for one second of speech. Finding speech 0.004 and telling speakers apart 0.03, on the processor. IndicConformer 0.07 and its compact copy 0.05, on the processor. On a graphics card: Whisper small 0.06, large-v3-turbo 0.27. On the processor: Whisper small 0.36 with 8 threads, 0.45 with 4 and 0.68 with 2; large-v3-turbo 4.39, the only one above 1, so the only one that does not keep up.">
  </picture>
</p>

- **The engine picks the model that suits the PC:** the large Whisper model on a fast graphics card, the small one on a processor. If the text still falls behind, it changes to a lighter model ([how](docs/automatic-settings.md)).
- **The recording is never affected.** If the text is late, the rest is written after the meeting ends.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/delay-dark.png">
    <img src="docs/images/delay-light.png" width="880" alt="Delay of the text in a live recording of 4 minutes. Live text while somebody speaks: 0.5 s in the median, 2.1 s at the 95th percentile. Final text after the sentence ends: 1.8 s and 3.1 s.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/memory-dark.png">
    <img src="docs/images/memory-light.png" width="880" alt="Peak memory of the program. Recording only 0.03 GB; Whisper large-v3-turbo on a graphics card 0.7 GB; Whisper small on the processor 0.8 GB; IndicConformer 2.6 GB, its compact copy 0.9 GB.">
  </picture>
</p>

- **For PCs with little memory,** IndicConformer has a compact copy with nearly the same error rate: 15.4% with both on the test recordings ([how to make it](docs/installation.md#optional-the-compact-copy)).

## Languages

| Engine | Languages |
|---|---|
| [Whisper](docs/glossary.md#whisper) | English, Chinese, Spanish, French |
| [IndicConformer](docs/glossary.md#indicconformer) | Bengali, Gujarati, Hindi, Kannada, Malayalam, Marathi, Odia, Punjabi, Tamil, Telugu, Urdu |

| If you want to | Use this setting |
|---|---|
| let SonicDiar find the language of every sentence | nothing, it is the default |
| narrow the choice to the languages of the meeting | `languages: ["hi", "en"]` |
| keep mixed sentences in the Indian language | [`mixed_speech: "native"`](docs/language-identification.md) |
| write "basically" and not "बेसिकली" inside a Hindi sentence | [`english_as_english: true`](docs/english-words.md) |
| have names and terms written right | [`custom_words: ["નિખિલ", "क्वांटम"]`](docs/custom-words.md) |
| get Urdu in Urdu script | `language: "ur"`. Automatic detection writes spoken Urdu in Hindi script |

Spoken numbers become digits in all 11 Indian languages.

## Platforms

| | Windows | macOS | Linux |
|---|---|---|---|
| Builds and passes its tests | Windows 11, and in [CI](docs/glossary.md#ci) | in CI | in CI |
| Recording on real devices | **Tested,** up to 4 hours | One MacBook Air: 60 s from both sources without a gap. Changing devices is not tested yet | Not yet. Tested in CI with virtual devices |
| Live text and speakers | **Tested** on a processor and on an NVIDIA card | Builds; not tested | Builds; not tested |
| Graphics card | NVIDIA, AMD, Intel, through [Vulkan](docs/glossary.md#vulkan). Tested on an NVIDIA RTX 2050 | Not used | As on Windows; not tested |

## Known limits

- **Real meetings are not measured.** The word error rates come from people reading aloud, the speaker figures from four English meetings of 92 minutes in all.
- **Very short sentences can land in the wrong language.** Under about 1.5 seconds, that happens to more than one Indian sentence in three when all 15 languages are possible.
- **Speakers are not recognised across recordings.** Every session starts anew, and microphone and system audio have separate speakers. Somebody who says only a few seconds can end up without a label or under somebody else's.
- **No weak PC was tested.** With the laptop held to 2 threads, the small Whisper model still keeps up with some room to spare. An old two-core PC may fall behind in English, Spanish, French and Chinese.
- **Whisper needs a processor with [AVX2](docs/glossary.md#avx2)** (Intel Core from 2013, AMD from 2015).
- **The longest test ran for 4 hours without transcription.** A long run with everything switched on is still planned.
- **Downloads are on GitHub only,** not on PyPI, npm or crates.io.

## Research reports

Each report says how something was measured, what was tried and dropped, and what is still open.

| Question | Short answer | Report |
|---|---|---|
| How many errors are there in the Indian languages, and of what kind? | 15.4 of 100 words on average. Only 1.8 of them are really a different word | [Word error rate](docs/error-rate.md) |
| How good are English, Spanish, French and Chinese? | 4.5%, 3.2% and 6.0% of words; 8.2% of characters in Chinese | [Speech-to-text (M3)](docs/m3-report.md) |
| How is the language of a short sentence found? | Two engines decide together: 81% to 82% right at 2 seconds in the Indian languages | [Language identification](docs/language-identification.md) |
| When is a voice a new speaker? | After about 4 seconds that agree. 93% of sentences end up with the right label | [Speaker rules](docs/speaker-rules.md) |
| How can names be written right? | With a list of the words to expect: 82% right, 51% without | [Names and terms](docs/custom-words.md) |
| Can English words stay in English letters? | Yes, in all 11 Indian languages. 7 of 1,737 changed words were wrong | [English words](docs/english-words.md) |
| Which model suits which PC? | The large one with a fast graphics card, the small one without | [Settings that suit the PC](docs/automatic-settings.md) |
| Can the Indian model need less memory? | Yes: 0.9 GB in place of 2.6 GB, with nearly the same error rate | [A smaller IndicConformer](docs/compact-model.md) |
| How fast is Whisper without a graphics card? | The small model keeps up, the large one does not | [Whisper on a CPU](docs/asr-speed.md) |
| How soon does the text appear? | Half a second after a sentence in the Indian languages, 1.8 seconds with both engines | [Delay](docs/live-latency.md), [M3](docs/m3-report.md#6-live-session-real-capture-laptop-speakers-and-mic) |
| Is anything lost in a long recording? | Nothing in 4 hours, and the recording survived a crash | [Four-hour test (M2.5)](docs/m2.5-report.md) |
| How well are echo and noise handled? | Speech is still found when noise is as loud as the voice (F1 0.95) | [Audio processing (M2)](docs/m2-report.md) |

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

## Glossary

The words you need to follow this page. The [full glossary](docs/glossary.md) explains more than 70.

| Word | In plain words |
|---|---|
| [SDK](docs/glossary.md#sdk-and-library) | A part that programmers build into their own application |
| [System audio](docs/glossary.md#system-audio) | Everything the computer plays: in a call, the other people |
| [Journal](docs/glossary.md#journal) | The recording on disk, written so that a crash does not destroy it |
| [Echo cancellation](docs/glossary.md#echo-cancellation-aec) | Removing the loudspeakers' sound from the microphone |
| [Voice detection (VAD)](docs/glossary.md#voice-detection-vad) | Finding where somebody is speaking |
| [Speech recognition (ASR)](docs/glossary.md#speech-recognition-asr) | Turning spoken words into text |
| [Model](docs/glossary.md#model) | A program part that learned from examples, stored in a large file |
| [Whisper](docs/glossary.md#whisper), [IndicConformer](docs/glossary.md#indicconformer) | The two speech models: one for English, Spanish, French and Chinese, one for the Indian languages |
| [Language model](docs/glossary.md#language-model) | Knowledge of which words usually follow each other, to choose between words that sound alike |
| [Partial and final text](docs/glossary.md#partial-and-final-text) | Text while somebody is still speaking, and the finished sentence |
| [Diarization](docs/glossary.md#diarization) | Working out who spoke when |
| [Voice embedding](docs/glossary.md#voice-embedding) | A list of numbers that describes a voice, like a fingerprint |
| [Word error rate (WER)](docs/glossary.md#word-error-rate-wer) | How many of 100 words are wrong |
| [Character error rate (CER)](docs/glossary.md#character-error-rate-cer) | The same, counted in letters |
| [Median, 95th percentile](docs/glossary.md#median-and-95th-percentile) | The usual case, and how bad it gets in 1 case of 20 |
| [Computing time](docs/glossary.md#computing-time-real-time-factor) | How long the computer works on one second of speech. Above 1 it falls behind |
| [Graphics card (GPU)](docs/glossary.md#graphics-card-gpu), [Vulkan](docs/glossary.md#vulkan) | A second processor that suits speech models, and the way programs talk to it |
| [Quantization](docs/glossary.md#quantization) | Storing a model with fewer digits, so that it is smaller and faster |
| [FLEURS](docs/glossary.md#fleurs), [AMI](docs/glossary.md#ami) | Public recordings with known right answers, for measuring |
| [Event](docs/glossary.md#event) | A message from SonicDiar to your program |

## Documentation

| Guide | What is in it |
|---|---|
| [Installation](docs/installation.md) | Packages, models, Indian languages, building from source, troubleshooting |
| [SDK guide](docs/sdk.md) | Every setting and event, models, platforms, privacy, the test page |
| [Command line](docs/command-line.md) | Recording, transcribing and measuring from a terminal |
| [Benchmarks](docs/benchmarks.md) | Every result, with charts |
| [Glossary](docs/glossary.md) | Every technical word in plain words |
| [Research reports](#research-reports) | The measurements in full |
| [Roadmap](docs/roadmap.md), [architecture proposal](docs/architecture-proposal.md) | The plan, and the original design |

**Questions and faults:** open an [issue](https://github.com/Nikhil1602/sonicdiar/issues).

**Privacy.** The recording stays on disk until you delete it. Recording other people may need their consent where you live ([more](docs/sdk.md#7-privacy)).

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
