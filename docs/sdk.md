# SonicDiar SDK: integration guide

SonicDiar records a meeting from the computer it runs on: the **microphone** and the
**system audio** (what the computer plays, i.e. the other participants), as two separate
streams. Optionally it cancels the echo of the speakers in the microphone, detects speech,
transcribes it live in 15 languages and labels who spoke. Everything runs locally; nothing is
sent anywhere.

New here? The [installation guide](installation.md) goes step by step, and the
[glossary](glossary.md) explains the technical words.

The same API exists in four languages. Rust is the native one. C, Python and Node.js wrap it
and exchange the same configuration and events as JSON.

| Language | Package | Install |
|---|---|---|
| Rust | crate `sonicdiar` (`crates/sonicdiar`) | path or git dependency |
| C / C++ / any FFI | `sonicdiar-<version>-<platform>` (library + `sonicdiar.h`) | link `sonicdiar` |
| Python 3.9+ | wheel `sonicdiar-<version>-*.whl` | `pip install <wheel>` |
| Node.js 18+ / Electron | `sonicdiar-<version>.tgz` (prebuilt for all platforms) | `npm install <tgz>` |

Downloads: the GitHub Releases of the repository.

**With or without a graphics card.** From the first release after v0.1.0, each package for Windows
and Linux also comes with `vulkan` in its name:

| | Plain | `vulkan` |
|---|---|---|
| C | `sonicdiar-<version>-windows-x64.zip`, `-linux-x64.tar.gz` | `sonicdiar-<version>-windows-x64-vulkan.zip`, `-linux-x64-vulkan.tar.gz` |
| Python | `sonicdiar-<version>-cp39-….whl` | `sonicdiar-<version>+vulkan-cp39-….whl` |
| Node.js | `sonicdiar-<version>.tgz` | `sonicdiar-<version>-vulkan.tgz` |
| Whisper runs on | the processor | a graphics card (NVIDIA, AMD, Intel) that is fast enough, otherwise the processor |
| C library for Windows, packed | 4.3 MB | 20.5 MB |

The API is the same, and both have the same name, so an application installs one of them. The
`vulkan` package also runs on a PC without a graphics card, its driver or the Vulkan library, and
does there what the plain one does. An application that does not know its users' PCs can ship it
to all of them. On macOS there is one package; it runs Whisper on the processor.

**Trying it without writing code:** `sonicdiar-ui` (`tools/ui`) opens a test page in the browser. It
has start, pause, resume and stop, the settings (language, model, devices, speaker labels) and
the live transcript labelled by speaker. See [§9](#9-the-test-page-sonicdiar-ui).

## 1. Quick start

**Python**
```python
import sonicdiar as sd

sd.fetch_models("models", "core")                         # once: voice detection (13-84 MB)
sd.fetch_models("models", only="auto")                    # the Whisper model for this PC (260-570 MB)

config = {"transcription": {}}
with sd.Session(config) as session:
    for event in session.events(seconds=60):
        if event["type"] == "final":
            print(f'{event["source"]} {event["speaker"] or ""}: {event["text"]}')
print(session.summary)
```

**Node.js**
```js
const sd = require('sonicdiar');
await sd.fetchModels('models', 'core');
const session = new sd.Session({ transcription: {} });
for await (const e of session.events({ seconds: 60 })) if (e.type === 'final') console.log(e.text);
```

**C**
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

**Rust**
```rust
use sonicdiar::{Config, Session, models};
models::fetch("models".as_ref(), "core", None, &mut |_| {})?;
let mut session = Session::start(Config::from_json(r#"{"transcription": null}"#)?)?;
while let Some(event) = session.next_event(std::time::Duration::from_secs(1)) { /* ... */ }
let summary = session.stop()?;
```

**Stopping.** Stopping finishes the transcription of speech that was still queued, and those
transcripts arrive as events **after** `stop` returns. Keep reading events until there are no
more. Python's `events()` and Node's `events()` iterators do this for you.

## 2. Configuration

Every field is optional; `{}` records the default microphone and system audio with
processing on and no transcription. Unknown fields are an error, so typos are caught.

| Field | Default | Meaning |
|---|---|---|
| `models_dir` | `"models"` | Where models and the ONNX Runtime library are. Model paths are relative to it. |
| `journal_dir` | a new temp directory | The crash-safe recording on disk; must not exist yet. |
| `mic` | `"default"` | `"default"` (follows the system default), `"none"`, or a device `id` from the device list. |
| `system` | `"default"` | The output device whose sound is captured: `"default"`, `"none"` or an id. On macOS the capture hears all apps, whichever device they play on. |
| `processing` | `true` | Echo cancellation, gain control, voice activity detection (needed for transcription). |
| `echo_cancellation` | `"auto"` | `"auto"` (on when the speakers' sound reaches the mic), `"on"`, `"off"`. |
| `gain_control` | `false` | Automatic gain control on the microphone. |
| `transcription` | `null` (off) | An object (below) turns live transcription on. |
| `diarization` | `null` (off) | `{"overlap": true}` labels speakers (needs transcription). |
| `levels` | `false` | `level` events about 10 times a second per source. |
| `health` | `false` | `health` events once a second. |

`transcription`:

**Indian languages.** With IndicConformer installed, a session uses it for the Indian languages without further settings. If `languages` (or a fixed `language`) names only Indian languages, Whisper is not loaded at all. A language with no engine (Odia without IndicConformer, for example) is an error at start, and Indian languages that would run on Whisper are reported as a `warning` event.

| Field | Default | Meaning |
|---|---|---|
| `language` | `"auto"` | `"auto"` or `en`, `zh`, `es`, `fr`, `bn`, `gu`, `hi`, `kn`, `ml`, `mr`, `pa`, `ta`, `te`, `or`, `ur`. |
| `languages` | `[]` | The languages Auto chooses from, for example `["hi", "en"]`; empty means all of them. Naming the meeting's languages makes Auto more reliable on short and mixed speech. |
| `mixed_speech` | `"auto"` | Speech that mixes an Indian language with English. `"auto"`: each sentence is written in the language the two engines find it to be in; a sentence with many English words can still be taken for English, and Whisper then writes all of it in English. `"native"`: a sentence that could be either is written in the Indian language, word for word (English words in its script, or in English letters with `english_as_english`); sentences that are clearly English are still written in English. Needs IndicConformer and at least one Indian language among the session's languages. See [language-identification.md](language-identification.md). |
| `whisper_model` | `"auto"` | `"auto"`: the best installed Whisper model that keeps up with speech on this PC, large-v3-turbo with a graphics card that the build can use and `small` on a processor. A session that falls behind all the same changes to a lighter model if one is installed. The `models` event says what was chosen ([automatic-settings.md](automatic-settings.md)). A file name (group `asr`): that model, never another. `null`: IndicConformer only. Whisper is loaded only if a language of the session needs it. |
| `indic` | `null` | IndicConformer for the 11 Indian languages (group `indic`, 2.5 GB, gated). `null`: on when it is installed. `false` sends Indian languages to Whisper, which makes several times more errors on them. |
| `indic_compact` | `null` | Load IndicConformer with its compact copy, `encoder.int8.onnx` beside the model's files (8-bit weights): 0.9 GB of memory where the published model takes 2.6 GB, 1.4 times as fast, and the same word error on FLEURS within what the test can show ([report](compact-model.md)). The copy is made once on the machine with `python tools/models/quantize_indicconformer.py`. `null`: used when it has been made and the PC has less than 4 GB of memory available or runs at most 4 threads. `true`: always; a session that does not find it does not start. `false`: never. |
| `indic_lm` | `null` | Directory of language models for IndicConformer: a word model `<code>.bin` per language and, where it is there, a letter model `<code>.letters.bin` beside it. A language with a word model and no letter model is transcribed with more errors, and the session says so in a `warning` when it starts. `null`: `<models_dir>/lm` when it exists. `"none"`: no language model. |
| `partials` | `true` | `partial` events while someone speaks. |
| `numbers_as_digits` | `true` | Spoken numbers as digits (Indian languages). |
| `english_as_english` | `false` | The English words of a sentence in any of the 11 Indian languages in English letters: "बेसिकली ये एक ऐसी चीज है" becomes "basically ये एक ऐसी चीज है", "অফিসের" becomes "office-এর". Words are recognised by sound against an English dictionary, with a reviewed list of native words per language; a word that could be either, and a word that reads as an English name ("टेक्सास"), stays as it is. Word counts and timings do not change. Off by default, because it changes the engine's text (the published error rates were measured without it). Needs IndicConformer. See [english-words.md](english-words.md). |
| `custom_words` | `[]` | Names and terms the session expects, each in the script of the language it is spoken in: `["નિખિલ", "क्वांटम"]`. IndicConformer then writes them more often, also with an ending ("રામ" covers "રામને"). With the right words listed, 82% of the words outside the word model were written right on the FLEURS test set, against 51% without a list. A word in Latin letters cannot match, and Whisper's languages are not affected. Keep the list to the words of the session: a long list also writes its words where they were not said, and the session says so in a `warning` above 1,000 entries ([custom-words.md](custom-words.md)). |
| `gpu`, `gpu_device` | `null`, `0` | Whisper on a graphics card (`vulkan` packages only). `null`: if the PC has one with enough free memory, a separate card before graphics built into the processor. `true`: on the card `gpu_device`. `false`: on the processor. |
| `threads` | engine default | CPU threads per engine. |

## 3. Events

Every event is a JSON object with a `type`. Times are seconds since the session started, on
that source's timeline. Speakers are `S1`, `S2`, ... per source.

| `type` | Fields | When |
|---|---|---|
| `device_started` | `source`, `device_id`, `device_name` | Capture started on a device (initially and after every switch). |
| `device_switching` | `source`, `reason` (`default_changed`, `removed`, `requested`, `recovery`) | Moving to another device; the timeline continues. |
| `no_device` | `source` | No usable device; capture keeps retrying. |
| `permission_needed` | `source`, `what`, `confirmed` | macOS withholds audio for lack of a permission; `what` says where to grant it. |
| `capture_problem` | `source`, `message` | The backend is recovering from a device problem. |
| `level` | `source`, `rms_dbfs`, `peak_dbfs` | With `levels`. |
| `speech` | `source`, `start`, `end` | A speech segment (voice activity detection). |
| `partial` | `source`, `utterance`, `start`, `end`, `text`, `language` | Text so far of an utterance in progress. |
| `final` | `source`, `utterance`, `start`, `end`, `text`, `language`, `language_probabilities`, `words` [{`start`,`end`,`text`}], `speaker`, `parts` [{`start`,`end`,`speaker`,`text`}], `overlaps` [{`start`,`end`,`speaker`}], `echo_unverified` | The final text of an utterance. `parts` splits it where the speaker changes; `overlaps` marks a second speaker talking at once. `speaker` is null while it is not sure who speaks (`parts` and `overlaps` are then empty). `text` is empty when nothing recognizable was said (it still replaces the partial). |
| `speaker_revision` | `source`, `utterance`, `speaker`, `parts`, `overlaps` | The speaker of an earlier final is known now, or corrected. Update your display. |
| `bleed_removed` | `source`, `utterance`, `start`, `end`, `text` | A mic utterance recognized as the other side leaking into the mic; not a final. |
| `transcription_skipped` | `source`, `utterance`, `start`, `end`, `reason` | An utterance that could not be transcribed. |
| `audio_dropped` | `source`, `frames` | The disk stalled longer than the in-memory buffer (30 s). |
| `disk_space_low`, `journal_paused`, `journal_resumed` | `free_bytes` | Disk space handling. |
| `journal_error`, `journal_recovered` | `message`, `disk_full` | Write errors and recovery. |
| `models` | `whisper`, `graphics_card`, `indic`, `indic_compact`, `reason` | Which models transcribe: Whisper's file and the card it runs on (null: the processor), and whether IndicConformer is loaded and from its compact copy. `reason` is a sentence for the user. Sent once when the session starts, and again if it fell behind and changed to a lighter model. |
| `warning` | `message` | Non-fatal problems. |
| `health` | `elapsed`, `sources` [{`source`,`timeline`,`dropped_frames`,`device_glitches`,`restarts`,`drift_ppm`}] | With `health`. |

**Pause and resume** (`pause()` / `resume()`, `sd_session_pause` / `sd_session_resume`): while
paused, capture keeps running but its audio is replaced by silence before anything sees it.
Nothing is recorded or transcribed, speech in progress ends (and is transcribed), and the mic
and system timelines stay aligned. Event times keep counting from the start, pauses included.

The summary that `stop` returns contains `journal_dir`, `duration`, `sources` (as in `health`),
`journaled_frames`, `journal_errors` and `complete` (true when nothing was dropped).

## 4. Models

Models are never bundled. `fetch_models` / `sd_models_fetch` downloads them on first use, and
`list_models` shows what is present. Every file is checked against a size and SHA-256 that are
compiled into the library, so a tampered or partial download is never used.

| Group | Contents | Size | Licence |
|---|---|---|---|
| `core` | Silero VAD + this platform's ONNX Runtime | 13–84 MB, depending on the system | MIT |
| `asr` | Whisper models. Pick one with `only`: `"auto"` is the one that suits this PC, which `list_models` marks as `recommended` (`whisper-small-q8` or `whisper-large-v3-turbo-q5`) | 0.3–1.6 GB each | MIT |
| `diar` | WeSpeaker ResNet34 (speaker embeddings) + pyannote segmentation-3.0 | ~33 MB | CC BY 4.0 (attribution: WeSpeaker / VoxCeleb), MIT |
| `indic` | IndicConformer (11 Indian languages) | 2.5 GB | MIT; gated on Hugging Face: needs a token (`HF_TOKEN`) |

## 5. Threads

All functions may be called from any thread. Reading events, stopping and downloading block:
- Python releases the GIL during them.
- Node runs them off the JavaScript thread (Promises).
- C and Rust can read events on one thread while another stops the session (in Rust, use
  `Session::events()`).

Starting a session loads the speech models, which can take a few seconds.

## 6. Platforms

| | Windows 10/11 x64 | macOS 12+ (Apple silicon and Intel) | Linux x64 (glibc 2.35+) |
|---|---|---|---|
| Microphone | WASAPI | Core Audio | PulseAudio API (PulseAudio or PipeWire) |
| System audio | WASAPI loopback | Core Audio process tap, **macOS 14.2+** | monitor of the output device |
| Permissions | microphone privacy setting | **Microphone** and **System Audio Recording** prompts (granted to the app, or to Terminal for scripts) | none |
| Validated on | real hardware | CI on macOS 14/15 (virtual devices); one MacBook Air, 60 s from both sources ([report](m7-report.md#8-first-real-mac-a-testers-macbook-air-2026-10-15)) | CI on PulseAudio and PipeWire (virtual devices); real hardware pending |

- **Electron on macOS:** add `NSMicrophoneUsageDescription` and `NSAudioCaptureUsageDescription` to the app's `Info.plist`; otherwise macOS refuses the prompts.
- **Linux packaging:** the library loads the system's `libpulse.so.0` (present on every desktop). Flatpak needs `--socket=pulseaudio`. The Python wheel is tagged `linux_x86_64`, not manylinux, because it depends on that system library.
- **Graphics cards:** the packages with `vulkan` in the name ([above](#sonicdiar-sdk-integration-guide)) and builds with `--features vulkan` can run Whisper on one. The `models` event says whether a session does. They need no installation: the graphics driver brings what they use, and it is looked up when a session starts or the models are listed.
- **A graphics driver that fails** can end the application, because it runs inside it. With the environment variable `SONICDIAR_NO_GPU=1` the driver is never started, and Whisper runs on the processor. `gpu: false` also keeps Whisper off the card, but the driver is still started.

## 7. Privacy

- Audio, transcripts and models stay on the machine. The only network access is
  `fetch_models`, which downloads the pinned files from GitHub and Hugging Face. The Hugging
  Face token, if used, is sent only to huggingface.co.
- The journal (`journal_dir`) holds the full recording until you delete it. Sessions never
  delete it themselves.
- Recording other people may need their consent where you are; the SDK does not decide that.

## 8. Known limits

- **Without a graphics card, Whisper `small` is the largest model that keeps up.** The large
  models take 2–3 s of computing for a second of speech on a laptop processor (i5-12450HX), so
  their text falls behind and `stop` waits for the rest. `"auto"` does not pick them there.
  No old or two-core processor was measured: with this
  one held to 2 threads, `small` takes 0.68 s for a second of speech, which leaves some room
  ([automatic-settings.md](automatic-settings.md)).
- **Release builds need a processor with AVX2 for Whisper** (Intel Core from 2013 on, AMD from
  2015 on; many Pentium and Celeron processors lack it). Without it, a session of Indian
  languages runs on IndicConformer and any other language is an error at start.
- **Diarization** labels are refined as more speech comes in (`speaker_revision`); the first
  label of an utterance can change. A new voice has no label until about 4 s of its speech
  have been heard, and a person who says less than that in a whole session may never get one.
  The rules and measurements: [speaker-rules.md](speaker-rules.md).
- **macOS 13–14.1:** system audio is not available; the microphone is.
- See the milestone reports in `docs/` for measured accuracy and the open items per platform.

## 9. The test page (`sonicdiar-ui`)

`sonicdiar-ui` serves a page on `http://127.0.0.1:8765/` and opens it in the browser.
- **What it is:** a thin client of the Rust SDK. Everything the page shows comes from the SDK's events.
- **Who can reach it:** only this computer. Each API call needs a token embedded in the page, so other web sites cannot drive it.

```bash
cargo run --release -p sonicdiar-ui -- --models models
```

**Options:**
- `--models <dir>`: the models directory (default `models`).
- `--port <n>`: the port (default 8765; `0` picks any free port).
- `--no-browser`: don't open the browser.

**What the page has:**
- **A first-run guide:** what the two sources are, which models are downloaded, and one button that downloads what is missing.
- **Controls:** Start, Pause, Resume and Stop, a session clock, and a level history for the mic and system audio.
- **Settings** (the Setup tab):
  - language (Auto-detect by default, or one of the 15 languages);
  - the languages in this meeting, which narrow Auto;
  - mixed speech: left to Auto, or leaning towards the Indian language ("Keep the words as spoken");
  - English words in English letters, in sentences of the Indian languages (on by default on the page; `english_as_english`);
  - names and terms to expect, one to a line in the script of the language (`custom_words`);
  - speech model: automatic (the default; the page says what was picked and why), any downloaded Whisper model, or off;
  - Whisper on the graphics card, in a build with `--features vulkan`: automatic, on or off, and which card;
  - IndicConformer (on by default when it is installed; the page shows whether its language models were found);
  - the smaller IndicConformer, once its compact copy has been made: automatic, on or off (`indic_compact`);
  - microphone and system audio device (both can also be switched while recording);
  - speaker labels and overlap marking;
  - live partial text;
  - echo cancellation;
  - mic gain control;
  - CPU threads;
  - models, with a Download button for missing ones.

  The exact configuration sent to `Session::start` is shown under "Session config" on the Developer tab.
- **Live transcript:**
  - Both sources are merged on one timeline and grouped into turns per speaker ("Mic · S1", "System · S2"). Click a name to rename the speaker.
  - Partial text is shown in grey until its final arrives.
  - Speaker revisions relabel earlier turns. "Mic · not sure who" means too little speech so far to tell the voice.
  - Pauses are marked in the transcript.
  - After stop, a summary shows whether anything was dropped and where the recording (journal) is.
  - Search (press `/`), Copy, and Save as a text file or as every event in JSON.
- **Side panel:**
  - **Setup:** the settings above;
  - **Session:** speakers and their talk time (the eye button highlights one speaker in the transcript), and health once a second;
  - **Developer:** the session config and the event log (device changes, permissions, speech segments, warnings).
- **Appearance:** light or dark theme (follows the system by default), transcript text size, and whether times are shown. The choice is kept in the browser.
- **Narrow windows:** the side panel becomes a drawer, and at phone width the controls move to the bottom edge.
