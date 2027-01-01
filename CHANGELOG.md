# Changelog

What is new in each published version, and what to check when you update. The figures were measured
on one Windows laptop, mostly with recordings of people reading aloud
([benchmarks](docs/benchmarks.md)). Technical words are in the [glossary](docs/glossary.md).

## 0.2.0

January 2027.

### New

**Any PC**

- **Packages for graphics cards.** On Windows and Linux, the files with `vulkan` in the name run the
  more accurate Whisper model on an NVIDIA, AMD or Intel card. They also work on a PC without one
  ([which to take](docs/installation.md#1-choose-a-package)).
- **The speech model that suits the PC** is chosen when a session starts, and a session that falls
  behind changes to a lighter one ([report](docs/automatic-settings.md)).
- **Text appears sooner:** about half a second after a sentence ends in the Indian languages, and
  1.2 seconds for a typical English sentence on a laptop without a graphics card.

**Indian languages**

- **Fewer errors:** 15.4 of 100 words are wrong in the mean of 11 languages, with the
  [language models](docs/installation.md#language-models) you build once from the source code
  ([report](docs/error-rate.md)).
- **Short sentences land in the right language more often:** at 2 seconds, 81% to 82% do with all 15
  languages possible. `languages` names the ones a meeting uses, and `mixed_speech` keeps Hindi with
  English words in Hindi ([report](docs/language-identification.md)).
- **`custom_words`:** a list of names and terms to expect ([report](docs/custom-words.md)).
- **`english_as_english`:** writes the English words of a sentence in English letters
  ([report](docs/english-words.md)).
- **`indic_compact`:** the model in 0.9 GB of memory in place of 2.6 GB, from a copy you make once
  ([how](docs/installation.md#optional-the-compact-copy)).

**Speakers**

- **People keep their label after a pause,** and short remarks no longer create new speakers. 93% of
  sentences end up with the right label in four test meetings ([report](docs/speaker-rules.md)).

**Guides:** [installation](docs/installation.md), [benchmarks](docs/benchmarks.md),
[command line](docs/command-line.md) and a [glossary](docs/glossary.md).

### Updating from 0.1.0

Settings written for 0.1.0 still work and keep their meaning, and the models you downloaded can stay.
Check these points:

- **A speaker can be missing.** `final.speaker` is null while SonicDiar is not sure who speaks, also
  with speaker labels switched on. A later `speaker_revision` event names the sentence.
- **There is a new event, `models`.** It says which speech models a session uses and why. A program
  that stops at an event it does not know needs a change.
- **Three defaults changed,** for settings you leave out:

  | Setting | In 0.1.0 | Now |
  |---|---|---|
  | `whisper_model` | the large model | the best installed model that keeps up on this PC |
  | `indic` | off | on, when IndicConformer is installed |
  | `gpu` | off | on, when the package and the PC can |

- **Fetch the model for your PC once:** `fetch_models("models", only="auto")`. Without a graphics card
  that is a smaller Whisper model (264 MB). The large one from 0.1.0 falls behind there.
- **Rust only:** `indic` and `gpu` are now `Option<bool>`, and `Event` has the new variant `Models`.
  The C functions are the same.

## 0.1.0

October 2026. The first release: microphone and system audio recorded together, echo cancellation, live
text in 15 languages and speaker labels, for Windows, macOS and Linux, with packages for C, Python
and Node.js.
