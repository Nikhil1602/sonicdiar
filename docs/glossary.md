# Glossary

Every technical word used in the [README](../README.md), the guides and the reports, in plain
words. No background is needed. Each entry says what the word means and, where it helps, what
SonicDiar does with it.

**Sections:** [Sound and recording](#sound-and-recording) ·
[Cleaning the sound](#cleaning-the-sound) ·
[Turning speech into text](#turning-speech-into-text) ·
[Languages](#languages) ·
[Who is speaking](#who-is-speaking) ·
[Measuring quality](#measuring-quality) ·
[Speed and computers](#speed-and-computers) ·
[Software and downloads](#software-and-downloads)

**Short of time?** These eight explain most of the README:
[system audio](#system-audio) ·
[echo cancellation](#echo-cancellation-aec) ·
[voice detection](#voice-detection-vad) ·
[speech recognition](#speech-recognition-asr) ·
[model](#model) ·
[diarization](#diarization) ·
[word error rate](#word-error-rate-wer) ·
[computing time](#computing-time-real-time-factor)

## Sound and recording

### Capture

Taking sound from the computer's devices while it happens. SonicDiar captures two things at
once: the microphone and the [system audio](#system-audio).

### System audio

Everything the computer plays. In an online meeting, that is the other people. Recording it is
also called **loopback**, because the sound is led back into a recording on its way to the
loudspeakers.

### Source

One of the two recordings of a session: `mic` or `system`. They are kept apart from start to
finish, so your own voice and the voices of the call are never mixed into one file.

### Sample and sample rate

Digital sound is a long list of numbers, each the air pressure at one moment. One number is a
**sample**. The **sample rate** is how many are taken per second. SonicDiar records at 48,000 per
second (48 kHz). The speech models listen at 16,000 (16 kHz), which is enough for speech.

### Audio frame

One sample from every channel at one moment. Stereo sound has two channels, so its frames hold
two samples. "0 frames dropped" means that not one moment of sound is missing.

### Ring buffer

A waiting area in memory between the audio devices and the rest of the program. When its end is
reached, it continues at its start, hence the name. It is **lock-free**: the side that brings
sound never has to wait for the side that takes it away. This is why a busy computer does not
leave holes in the recording.

### Journal

The recording on disk. It is written in small, separately checked pieces while the meeting runs,
so after a crash everything up to the last moments is still readable. `sdctl journal export` turns
it into an ordinary WAV file ([command-line guide](command-line.md#recordings-on-disk)).

### Lossless compression

Making a file smaller without changing the sound, as a ZIP file does with documents. The journal
uses it. MP3, in contrast, throws part of the sound away.

### Bit-for-bit replay

Feeding a saved recording through the program again and getting exactly the same result as live.
It makes errors repeatable, and it allows a meeting to be transcribed later.

### Clock drift

Two sound devices never run at exactly the same speed. Over hours, the microphone and the system
audio slide apart by a few thousandths of a second. SonicDiar measures this drift and lines the
two up. It is given in **ppm**, parts per million: 1 ppm is 3.6 thousandths of a second per hour.

### WASAPI, Core Audio, PulseAudio, PipeWire

The parts of the operating system that give programs access to sound: WASAPI on Windows, Core Audio
on macOS, PulseAudio or PipeWire on Linux.

### Process tap

The way to record system audio on macOS. Apple added it in macOS 14.2, which is why older versions
give only the microphone.

### Virtual device

A pretend microphone or loudspeaker made of software. Test machines in data centres have no real
ones, so the automatic tests for macOS and Linux use virtual devices.

### Soak test

Letting a program run for hours to find faults that only show with time, such as memory that
slowly fills up. SonicDiar's ran for 4 hours ([report](m2.5-report.md)).

## Cleaning the sound

### Echo cancellation (AEC)

Without headphones, the microphone also hears the loudspeakers, so the other people would be
recorded twice. Echo cancellation knows what the loudspeakers play and removes it from the
microphone. SonicDiar uses **AEC3**, the method of the Chrome browser's video calls.

### Bleed

What is left when echo cancellation does not catch everything: a few words of the other side in
the microphone's recording. SonicDiar compares both texts and removes such repeats. The
`bleed_removed` event reports it.

### Noise suppression (NS)

Reducing steady background noise, such as a fan. It is available and switched off by default.

### Automatic gain control (AGC)

Turning quiet voices up and loud ones down, like a hand on the volume knob.

### Signal-to-noise ratio (SNR)

How much louder the speech is than the noise, in **decibels (dB)**. At 20 dB the speech is clearly
in front. At 0 dB both are equally loud.

### Voice detection (VAD)

Deciding, many times a second, whether somebody is speaking. It saves work, because silence is
not transcribed, and it cuts the sound into [utterances](#utterance). The full name is **voice
activity detection**. SonicDiar uses a small model called **Silero**.

### Utterance

A stretch of speech between two pauses. It is often one sentence, and the guides simply say
"sentence". Text, language and speaker are decided for each utterance.

## Turning speech into text

### Speech recognition (ASR)

Turning spoken words into written text. ASR stands for **automatic speech recognition**.

### Model

A program part that was not written by hand but learned from many examples. A speech model has
heard thousands of hours of speech together with the right text. It is stored as one or more large
files, which you [download once](installation.md#3-download-the-models).

### Weights

The learned numbers inside a model. There are hundreds of millions of them, and they make up
nearly all of its size.

### Whisper

A family of speech models published by OpenAI. SonicDiar uses it for English, Spanish, French and
Chinese, in two sizes: **small**, which is fast enough for an ordinary processor, and
**large-v3-turbo**, which makes fewer errors and needs a [graphics card](#graphics-card-gpu) for live
text.

### IndicConformer

A speech model for Indian languages by AI4Bharat, a research lab at IIT Madras. SonicDiar uses it
for all 11 Indian languages. It makes several times fewer errors on them than Whisper and needs no
graphics card.

### Encoder and decoder

The two halves of a speech model. The **encoder** turns the sound into a description of what was
heard. The **decoder** turns that description into text.

### Token

The piece of text a model works with. It can be a letter, part of a word or a short word.

### CTC and RNN-T

Two ways for a decoder to get from sound to text. **CTC** rates the possible tokens for each short
moment of sound, and the best path through them is the text. **RNN-T** also looks at the text
written so far. SonicDiar uses CTC, which works together with [language models](#language-model).

### Beam search

Keeping several possible sentences in play while decoding and choosing the best at the end, in
place of settling every word at once. It works like a chess player who thinks through several
moves.

### Language model

Knowledge of which words and letters usually follow each other. When two words sound alike, it
picks the likelier one. Each Indian language has two: a **word model**, which knows 200,000 words
and which of them follow each other, and a **letter model**, which judges words the first one has
never seen.

### Trigram

The kind of word model used here. It judges each word by the two words before it.

### Words outside the model

Names, places and rare word forms that are not among the word model's 200,000 words. They are the
hardest to get right. About 6 in 100 words are of this kind
([Names and terms for a session](custom-words.md)).

### Custom words

A list of names and terms that an application gives for a meeting, so that they are written
correctly more often. See [`custom_words`](custom-words.md).

### Numbers as digits

Writing "twenty-five" as "25". The technical name is **inverse text normalisation (ITN)**.

### Partial and final text

**Partial** text appears while somebody is still speaking and can change. **Final** text comes
once the sentence is over and stays.

## Languages

### Language detection (Auto)

Working out which language a sentence is in, without being told. Also called **language
identification (LID)**. Very short sentences are the hard case, because there is little to go by
([report](language-identification.md)).

### Router

The part that sends each sentence to the right engine: Whisper or IndicConformer.

### Mixed speech

Changing languages within a sentence or a conversation, for example Hindi with English words. The
technical name is **code-switching**.

### Script

The letters a language is written in. Hindi and Marathi use Devanagari, Tamil uses Tamil letters,
English uses Latin letters. SonicDiar can write the English words of an Indian-language sentence in
[English letters](english-words.md).

## Who is speaking

### Diarization

Working out who spoke when. The answer is a label such as `S1` or `S2`, not a name, because
SonicDiar does not know who the people are. Your application can let the user give the labels
names.

### Voice embedding

A list of 256 numbers that describes how a voice sounds, like a fingerprint. Two recordings of the
same person give similar lists, whatever is said. Comparing embeddings is how SonicDiar tells
whether it has heard a voice before.

### Clustering

Sorting many voice embeddings into groups that belong together, one group per person. SonicDiar
repeats it every minute with everything heard so far. That is called **re-clustering**, and it
corrects earlier labels.

### Speaker revision

A correction of an earlier label, sent as a `speaker_revision` event. It also names sentences that
were "not sure yet" at first. A label can be corrected, but it is never taken back.

### Not sure yet

What a sentence gets in place of a label until about 4 seconds of a new voice have been heard. A
missing label was found to be better than a wrong one ([report](speaker-rules.md)).

### Overlap

Two people speaking at once. SonicDiar marks where it happens and who the second speaker is.

## Measuring quality

### Word error rate (WER)

The most common measure of speech recognition: how many words are wrong for every 100 spoken.
Lower is better. Wrong, missing and added words all count.

> Spoken: the meeting starts at **ten** tomorrow<br>
> Written: the meeting starts at **then** tomorrow<br>
> One of 6 words is wrong, so the word error rate is 17%.

One wrong letter makes the whole word wrong. Languages that join many parts into long words, such as
Tamil or Malayalam, therefore look worse than they read.

### Character error rate (CER)

The same count with letters in place of words. It is fairer to languages with long words, and it is
the usual measure for Chinese, which is written without spaces.

### Diarization error rate (DER)

The share of the speaking time that has the wrong speaker, no speaker, or a speaker where nobody
spoke. Lower is better. It is a strict measure: short interjections and overlapping speech count in
full.

### Precision, recall and F1

**Precision**: of everything that was marked as speech, how much was speech. **Recall**: of all
the speech, how much was found. **F1** joins the two into one number, where 1 is perfect.

### Median and 95th percentile

The **median** is the middle value: half of the cases are better, half are worse. At the **95th
percentile**, 19 of 20 cases are better. The first tells you what is usual, the second how bad it
gets on a bad day. Reports also write them as **p50** and **p95**.

### Test set and dev set

Recordings with a known right answer. Settings are chosen on the **dev** (development) set. The
**test** set is kept aside and used only to measure, so that the result is not flattered.

### FLEURS

A public collection of people reading sentences aloud in about 100 languages. SonicDiar's word
error rates are measured on it. Reading aloud is easier to recognise than a lively meeting, so
expect more errors in a real one.

### AMI

A public collection of recorded meetings of four people, in English, where it is known who spoke
when. The speaker labels are measured on it.

### Confidence interval

The range in which the true value very probably lies. A test on 100 recordings cannot be exact, and
when two results differ by less than this range, the difference may be chance.

## Speed and computers

### Computing time (real-time factor)

How many seconds the computer works on one second of speech. At 0.3 it is finished long before the
next second arrives. Above 1 the text falls further and further behind. Also called **RTF**.

### Latency

Delay. Here: the time from the speech to the text on the screen.

### Processor (CPU), core and thread

The **processor** does the computer's general work. It has several **cores**, each of which works by
itself. A **thread** is one line of work for a core. "9% of one core" means that the processor hardly
notices.

### Graphics card (GPU)

A second processor, made for doing very many simple calculations at once. That suits speech models.
It can be a separate card, which is usually fast, or built into the processor, which is often slower
than the processor itself for this work.

### Vulkan

The common language in which programs talk to graphics cards of any make. Packages with `vulkan` in
their name can use the card ([which package](installation.md#1-choose-a-package)).

### AVX2

A set of fast calculating instructions that Intel processors have had since 2013 and AMD processors
since 2015. Whisper needs it.

### Quantization

Storing a model's [weights](#weights) with fewer digits: in 8 bits where there were 32. The model
becomes much smaller and faster and, done with care, hardly less accurate. The **compact copy** of
IndicConformer is made this way ([report](compact-model.md)).

### On the device

Everything is computed on your own computer. No sound and no text is sent over the internet.

## Software and downloads

### SDK and library

A **library** is a part that programmers build into their own application. An **SDK** (software
development kit) is a library together with everything needed to use it. SonicDiar is an SDK, not a
finished application.

### API

The set of commands through which an application uses a library.

### Event

A message from SonicDiar to the application, such as "here is a final sentence" or "the microphone
was unplugged". The application reads them one after the other. All of them are listed in the
[SDK guide](sdk.md#3-events).

### JSON

A simple text format for data, such as `{"text": "hello", "speaker": "S1"}`. SonicDiar's settings
and events use it in C, Python and Node.js.

### Binding

A thin layer that makes a library usable from another programming language. SonicDiar is written in
Rust and has bindings for C, Python and Node.js.

### Rust, crate and Cargo

**Rust** is the programming language SonicDiar is written in. A **crate** is a Rust library, and
**Cargo** is the tool that builds it.

### Wheel, npm package, C library

The ready-made downloads. A **wheel** (`.whl`) is for Python, an **npm package** (`.tgz`) for Node.js
and Electron, and the **C library** for C, C++ and any other language that can call C.

### Building from source

Making the program from its source code on your own computer, in place of downloading it ready-made
([how](installation.md#build-from-source)).

### ONNX Runtime and whisper.cpp

The engines that run the models. **ONNX Runtime** by Microsoft runs IndicConformer, voice detection
and the speaker models. **whisper.cpp** runs Whisper.

### Checksum (SHA-256)

A fingerprint of a file. If one letter of the file changes, so does the fingerprint. SonicDiar knows
the fingerprint of every model and refuses a file that does not match.

### Gated model

A model whose terms you have to accept on a website before you can download it. IndicConformer is
gated on Hugging Face, a site where models are published. An **access token** then proves to the
site who you are ([steps](installation.md#indian-languages)).

### CI

**Continuous integration**: computers at GitHub that build and test the program after every change,
on Windows, macOS and Linux.
