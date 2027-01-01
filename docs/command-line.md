# Command-line guide

`sdctl` does from a terminal what the library does from a program: it records, transcribes, measures and
looks into recordings. It is part of the source code, so [build from source](installation.md#build-from-source)
first. Words you do not know are in the [glossary](glossary.md).

**On this page:** [Basics](#basics) ·
[Models](#models) ·
[Record and transcribe](#record-and-transcribe) ·
[Recordings on disk](#recordings-on-disk) ·
[Options](#options) ·
[Measuring accuracy](#measuring-accuracy) ·
[Checks](#checks)

## Basics

Each command starts with `cargo run --release -p sdctl --`. After the first build, the program itself is
at `target/release/sdctl`. Every command explains itself with `--help`.

```bash
cargo run --release -p sdctl -- devices
```

## Models

| To do | Command after `sdctl` |
|---|---|
| Download what is always needed | `models fetch` |
| Download the Whisper model that suits this PC | `models fetch --only auto` |
| Download the speaker models | `models fetch --group diar` |
| Download IndicConformer ([first accept its terms](installation.md#indian-languages)) | `models fetch --group indic` |
| See what is there | `models list` |
| Check every file | `models verify --group all` |
| See the PC's processor, memory and graphics cards, and the model that suits it | `asr machine` |

## Record and transcribe

Record 60 s and save WAV files:

```bash
cargo run --release -p sdctl -- record --seconds 60 --out rec1 --wav
```

Record 2 minutes with live text and speakers, and save the transcript as a table:

```bash
cargo run --release -p sdctl -- record --seconds 120 --out rec2 --process --partials --diarize --asr-model models/ggml-small-q8_0.bin --indic models/indicconformer/assets --indic-lm models/lm --transcript rec2.tsv
```

On a graphics card, build with `--features vulkan` and add `--gpu`:

```bash
cargo run --release -p sdctl --features vulkan -- record --seconds 120 --out rec3 --process --partials --gpu --asr-model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets --indic-lm models/lm --transcript rec3.tsv
```

`sdctl` runs the model you name. The automatic choice is part of the [library](automatic-settings.md).

## Recordings on disk

A recording is a folder, the [journal](glossary.md#journal). Check it, and see what it holds:

```bash
cargo run --release -p sdctl -- journal inspect rec2
```

Turn one source into a WAV file:

```bash
cargo run --release -p sdctl -- journal export rec2 --source mic --out mic.wav
```

Transcribe it again, exactly as live:

```bash
cargo run --release -p sdctl -- process rec2 --asr-model models/ggml-small-q8_0.bin --indic models/indicconformer/assets --indic-lm models/lm --transcript rec2-again.tsv
```

With `--paced` it runs at the speed of the recording and prints how late each sentence came.

## Options

For `record --process` and `process`:

| Option | What it does |
|---|---|
| `--language <code>` | One fixed language in place of automatic detection |
| `--partials` | Live text while somebody is still speaking |
| `--diarize` | Speaker labels for each source. A sentence is split where the speaker changes |
| `--no-overlap` | Does not mark speech by two people at once |
| `--no-itn` | Keeps spoken numbers as words |
| `--english-words` | [English words in English letters](english-words.md) |
| `--custom-words <file>` | [Names and terms to expect](custom-words.md), one to a line, in the script of their language |
| `--indic-compact` | IndicConformer's [compact copy](compact-model.md) |
| `--indic-decoding rnnt` | [RNN-T in place of CTC](glossary.md#ctc-and-rnn-t) |
| `--gpu`, `--gpu-device <n>` | Whisper on a graphics card, in a build with `--features vulkan` |
| `--asr-threads <n>` | Processor threads for each engine |

## Measuring accuracy

**Text.** Download the FLEURS test recordings (CC BY 4.0, for measuring only), run them, and count the
errors:

```bash
python tools/testdata/fetch_fleurs.py
```

```bash
cargo run --release -p sdctl -- asr eval --model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets --indic-lm models/lm --mode auto --out target/eval/auto.tsv
```

```bash
cargo run --release -p sdctl -- asr score target/eval/auto.tsv
```

`--live` cuts the recordings into sentences as a live session does, and reports the speed.

**Speakers.** Download four AMI meetings (CC BY 4.0, about 180 MB). `diar eval` measures whole recordings,
`diar online-eval` the live labels:

```bash
python tools/testdata/fetch_ami.py
```

```bash
cargo run --release -p sdctl -- diar eval --overlap
```

```bash
cargo run --release -p sdctl -- diar online-eval --overlap
```

## Checks

| What is checked | Command after `sdctl` |
|---|---|
| Nothing is lost: an hour of made-up sound, 120 times as fast | `simulate --seconds 3600 --speed 120` |
| System audio: plays about 8 s of quiet noise and looks for it in the recording | `loopback-test` |
| Echo cancellation between this PC's loudspeakers and microphone (plays speech aloud) | `echo-test` |

Capture on Linux and macOS has its own test scripts, which add and remove virtual devices on the running
system: `tools/ci/linux-audio-e2e.sh existing` and `tools/ci/mac-audio-e2e.sh existing`. What they need is
in the reports for [Linux](m6-report.md#6-how-to-run) and [macOS](m7-report.md#7-how-to-run).
