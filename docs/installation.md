# Installation guide

How to get SonicDiar running: choose a package, install it, download the speech models, check that
it works. Words you do not know are in the [glossary](glossary.md).

**On this page:** [What you need](#what-you-need) ·
[1. Choose a package](#1-choose-a-package) ·
[2. Install it](#2-install-it) ·
[3. Download the models](#3-download-the-models) ·
[4. Check that it works](#4-check-that-it-works) ·
[Indian languages](#indian-languages) ·
[Build from source](#build-from-source) ·
[Troubleshooting](#troubleshooting) ·
[Removing it](#removing-it)

## What you need

| | Windows | macOS | Linux |
|---|---|---|---|
| Version | 10 or 11, 64-bit | 12 or later, Apple silicon or Intel. System audio needs 14.2 or later | 64-bit, glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36) with PulseAudio or PipeWire |
| Permissions | Microphone access in the privacy settings | **Microphone** and **System Audio Recording**, asked for on first use | none |

| For | Memory | Disk |
|---|---|---|
| Recording only | 32 MB | 0.1 to 0.25 GB per hour of continuous speech; up to 0.7 GB with loud stereo music |
| English, Spanish, French, Chinese | 0.8 GB | 264 MB for the model, or 574 MB for the larger one on a graphics card |
| The 11 Indian languages | 2.6 GB, or 0.9 GB with the [compact copy](#optional-the-compact-copy) | 2.5 GB, 0.1 GB for the [language models](#language-models) of each language, and 0.7 GB for the compact copy |

- **No graphics card is needed.** With one, English, Spanish, French and Chinese come out with fewer
  errors.
- **Whisper needs a processor with [AVX2](glossary.md#avx2)**: Intel Core from 2013 on, AMD from 2015
  on. Without it, the Indian languages still work.
- **What has been tested:** see [Platforms](../README.md#platforms).

## 1. Choose a package

**By programming language:** a wheel for Python 3.9 or later, an npm package for Node.js 18 or later
and Electron, a C library for everything else. Rust projects use the source directly.

**With or without `vulkan`:** on Windows and Linux there are two of each.

| Take the one | if | Whisper runs on | English words wrong |
|---|---|---|---|
| with `vulkan` in the name | the PC has an NVIDIA, AMD or Intel graphics card, or you do not know | the card if it is fast enough, otherwise the processor | 4.9% on a card, 9.4% without |
| without | you want the smallest download | the processor | 9.4% |

The `vulkan` packages also run on a PC that has no graphics card. They are larger: the C library for
Windows is 20.5 MB, and 4.3 MB without. The Indian languages run on the processor in both, with the
same result. On macOS there is one package, and it uses the processor. Both figures come from the same
12 recordings ([report](automatic-settings.md)).

> [!IMPORTANT]
> **The published release is v0.1.0, and these guides describe the current source code,** which is
> newer. The `vulkan` packages, the automatic choice of the model, `custom_words`,
> `english_as_english`, `mixed_speech` and the compact copy are not in v0.1.0. To use them today,
> [build from source](#build-from-source). With v0.1.0, name the model yourself, as shown in
> [step 3](#with-release-v010).

## 2. Install it

Download the file for your system from the
[Releases page](https://github.com/Nikhil1602/sonicdiar/releases), then:

**Python**

```bash
pip install sonicdiar-<version>-<platform>.whl
```

**Node.js**

```bash
npm install ./sonicdiar-<version>.tgz
```

**C and C++:** unpack the archive. It holds `include/sonicdiar.h`, the library in `lib/`, and
`smoke.c`, a small example. Link with `sonicdiar`.

**Rust:** add the crate from the repository to `Cargo.toml`:

```toml
sonicdiar = { git = "https://github.com/Nikhil1602/sonicdiar" }
```

SonicDiar is not on PyPI, npm or crates.io yet, so `pip install sonicdiar` without a file does not
find it.

**To check where a file comes from,** compare it with `SHA256SUMS` on the release page, or, with the
GitHub command-line tool:

```bash
gh attestation verify <file> -R Nikhil1602/sonicdiar
```

## 3. Download the models

The speech models are not in the package. You download them once into a folder, `models` in these
examples, and every file is checked before it is used.

| Group | What it is for | Download |
|---|---|---|
| `core` | Finding speech. Always needed for text | 13 to 84 MB, depending on the system |
| `asr`, with `only="auto"` | English, Spanish, French, Chinese: the Whisper model that suits this PC | 264 or 574 MB |
| `diar` | Telling speakers apart | 33 MB |
| `indic` | The 11 Indian languages. Needs [a few more steps](#indian-languages) | 2.5 GB |

**Python**

```python
import sonicdiar as sd

sd.fetch_models("models", "core")
sd.fetch_models("models", only="auto")
sd.fetch_models("models", "diar")
```

**Node.js**

```js
const sd = require('sonicdiar');

await sd.fetchModels('models', 'core');
await sd.fetchModels('models', 'asr', 'auto');
await sd.fetchModels('models', 'diar');
```

**C:** `sd_models_fetch("models", "core", NULL, NULL, NULL)`, and the same for the other groups.

### With release v0.1.0

That version does not know `"auto"`. Download Whisper small and name it in the settings:

```python
sd.fetch_models("models", only="whisper-small")
config = {"transcription": {"whisper_model": "ggml-small.bin"}}
```

## 4. Check that it works

This records 10 seconds and prints what it hears. Say something, or play a video.

```python
import sonicdiar as sd

print("SonicDiar", sd.version())
for device in sd.list_devices("input") + sd.list_devices("output"):
    print(device["kind"], "|", device["name"], "(default)" if device["is_default"] else "")

config = {"transcription": {}, "diarization": {"overlap": True}}
with sd.Session(config) as session:
    for event in session.events(seconds=10):
        if event["type"] == "models":
            print(event["reason"])
        elif event["type"] == "final" and event["text"]:
            print(event["source"], event["speaker"] or "not sure yet", event["text"])
print("nothing lost:", session.summary["complete"])
```

A new voice is "not sure yet" until about 4 seconds of it have been heard. If nothing appears, see
[Troubleshooting](#troubleshooting).

**Next:** the [SDK guide](sdk.md) has every setting and every event.

## Indian languages

They use IndicConformer, a separate model of 2.5 GB whose terms have to be accepted first.

1. Open [its page on Hugging Face](https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual),
   sign in and accept the terms.
2. Create an access token in your Hugging Face settings. Put it in the environment variable
   `HF_TOKEN`, or run `hf auth login`.
3. Download the model: `sd.fetch_models("models", "indic")`, or from the source folder:

```bash
cargo run --release -p sdctl -- models fetch --group indic
```

A session then uses it by itself whenever an Indian language is among its languages.

### Language models

They lower the error rate, and the [published figures](benchmarks.md#accuracy-by-language) were
measured with them. They are made on your computer from public-domain (CC0) text, which needs the
[source code](#build-from-source). First fetch the text:

```bash
python tools/testdata/fetch_indiccorp.py
```

Then build a word model (30 to 60 s) and a letter model (20 to 30 s) for each language. These lines are
for Bash; leave out the languages you do not need.

```bash
for l in bn gu hi kn ml mr pa ta te or ur; do cargo run --release -p sdctl -- asr lm-build --corpus bench/data/indiccorp/$l.txt --out models/lm/$l.bin; done
```

```bash
for l in bn gu hi kn ml mr pa ta te or ur; do cargo run --release -p sdctl -- asr letters-build --corpus bench/data/indiccorp/$l.txt --out models/lm/$l.letters.bin; done
```

The files in `models/lm/` can be copied to other computers. A session finds them there by itself and
warns when a language has a word model and no letter model.

### Optional: the compact copy

A copy of the model that needs 0.9 GB of memory in place of 2.6 GB, with nearly the same error rate
([report](compact-model.md)). It is made once, needs about 5 GB of free memory for a minute, and two
Python packages:

```bash
pip install onnx onnxruntime
```

```bash
python tools/models/quantize_indicconformer.py
```

This writes `models/indicconformer/assets/encoder.int8.onnx`. PCs with little memory or few cores
then use it by themselves. `"indic_compact": true` uses it everywhere.

## Build from source

You need [Rust](https://rustup.rs); the right version (1.94) is installed by itself on the first build.

| | Also needed |
|---|---|
| Windows | Visual Studio with the C++ tools and CMake, and LLVM (libclang), with `LIBCLANG_PATH` set to its `bin` folder |
| macOS | the Xcode command-line tools and CMake |
| Linux | CMake, clang and `libpulse0` (on every desktop; `libpulse-dev` also works) |

**On Windows, first prepare the terminal,** in the source folder. In PowerShell:

```powershell
. tools\dev\env-windows.ps1
```

In Git Bash it is `. tools/dev/env-windows.sh`. It finds CMake and sets the compiler flags without
which Whisper runs about nine times slower.

**Try it in the browser:**

```bash
cargo run --release -p sonicdiar-ui -- --models models
```

The page opens at `http://127.0.0.1:8765/` and downloads the missing models for you
([what it offers](sdk.md#9-the-test-page-sonicdiar-ui)).

**Build the packages:**

| Package | Command | Result |
|---|---|---|
| C library | `cargo build --release -p sonicdiar-ffi` | `target/release/`, header in `crates/sd-ffi/include/` |
| Python | `pip install "maturin>=1.7,<2"`, then `maturin build --release -m bindings/python/Cargo.toml -o dist` | a wheel in `dist/` |
| Node.js | `cargo build --release -p sonicdiar-node` | copy the library from `target/release/` to `bindings/node/prebuilds/sonicdiar.<platform>-<arch>.node`, for example `sonicdiar.win32-x64.node` |

> [!IMPORTANT]
> **To use a build on other computers, set the environment variable `GGML_NATIVE=OFF` before building.**
> Without it, Whisper is tuned to the processor of your own computer and can crash on a different one. If
> you have built before, run `cargo clean --release -p whisper-rs-sys` first. The released packages are
> built with this setting.

**Run the tests:**

```bash
cargo test --workspace
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

### With a graphics card

Install the [Vulkan SDK](https://vulkan.lunarg.com), set `VULKAN_SDK` to its folder, and add
`--features vulkan` to the build command. The result also runs on PCs without Vulkan.

On Windows the build also needs a short folder, because its tools cannot write paths longer than 260
characters. `. tools\dev\env-windows.ps1 gpu` sets one up at the root of the drive.

## Troubleshooting

| What you see | Why | What to do |
|---|---|---|
| The text comes later and later | The model is too heavy for the PC | Leave `whisper_model` at `"auto"` and install the model it suggests: `fetch_models("models", only="auto")`. The `models` event says which one runs and why |
| No text at all, and no error | `transcription` is not in the settings | Add `"transcription": {}` |
| `speaker` is always empty | `diarization` is not in the settings | Add `"diarization": {"overlap": true}` and download the group `diar` |
| `speaker` is empty for the first sentences | The voice is still new | Nothing: a `speaker_revision` event names them later |
| An Indian language is written badly, with a warning at the start | IndicConformer or its language models are missing | Follow [Indian languages](#indian-languages) |
| The model is "gated on Hugging Face" | The terms are not accepted, or the token is missing | Steps 1 and 2 of [Indian languages](#indian-languages) |
| Short sentences are written in the wrong language | There is little to go by | Name the languages of the meeting, for example `"languages": ["hi", "en"]` |
| "unknown field" at the start | A typing error in the settings, or a setting newer than your version | Compare with the [list of settings](sdk.md#2-configuration) |
| Whisper does not start, and the message names AVX2 | The processor is too old for it | Only the Indian languages work on this PC |
| The application ends when a session starts, on a PC with a graphics card | The graphics driver fails | Set the environment variable `SONICDIAR_NO_GPU=1`, or update the driver |
| macOS: no system audio | The version is older than 14.2, or the permission is missing | Allow it in System Settings, Privacy & Security, System Audio Recording |
| Linux: "no PulseAudio/PipeWire server" | No sound server is running | Start PulseAudio or PipeWire with `pipewire-pulse` |
| Windows build: `FTK1011` | The path is too long | `. tools\dev\env-windows.ps1 gpu` |

Still stuck? Open an [issue](https://github.com/Nikhil1602/sonicdiar/issues) with the text of the
error and your system. Please do not attach recordings of other people.

## Removing it

- Remove the package: `pip uninstall sonicdiar` or `npm uninstall sonicdiar`.
- Delete the `models` folder.
- **Delete your recordings.** SonicDiar never does that by itself. They are in the folder you gave as
  `journal_dir`, or in folders named `sonicdiar-…` in the system's temporary folder.
