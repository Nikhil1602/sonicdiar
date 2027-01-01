# How soon the text appears

December 2026. Why text spoken into the microphone appeared seconds late, what changed, and
how to measure it.

## What was wrong

A sentence goes through these steps before it is on screen: the voice detector closes it 0.3 s
after the last word, the language is identified, the sentence is decoded, and for the
microphone a check runs that it is not the far end leaking into the microphone.

* **The leak check held every microphone sentence for 4 s.** It waited until the system
  stream was 4 s past the sentence, in case the far end said the same words later. It cannot:
  leaked speech is in the system stream while the microphone hears it. The check now waits
  0.5 s (`StreamConfig::bleed_lookahead_ms`), and still waits for a system sentence that
  began before then to be decoded.
* **Live (partial) text needed a full second of speech**, then refreshed once a second, and
  was written in the session's main language whatever was being said.
* **Whisper's language guess ran for every sentence** when Indian and other languages were
  both allowed. On a processor that guess takes seconds with a large model.
* **The first sentence of a session paid for loading**: the first run of IndicConformer is
  several times slower than the rest.

## What changed

* The microphone hold: 4 s to 0.5 s. A session without system audio no longer waits for a
  system stream that never comes; it counts the 0.5 s on the microphone's own clock.
* Partial text starts after 0.5 s of speech and refreshes every 0.5 s. The pace adapts to
  the engine and the machine (`StreamCore::partial_cost`): a partial is not started more
  often than twice what the last ones cost, so a slow engine refreshes less instead of
  falling behind, and a fast one is not held back.
* Partial text follows a change of language: IndicConformer takes a glance at the audio
  (`LanguageDetector::glance`), which costs nothing extra when it then decodes it.
* A sentence that is unmistakably in an Indian language skips Whisper's guess
  (`LanguageDetector::unmistakable`): 36 % of short Indian-language sentences in the
  measurements of docs/language-identification.md, and none of 242 in other languages.
* IndicConformer is run once on silence when it loads.
* When recognition is slower than the speech, the session says so once (a warning event):
  the text is then seconds behind and growing, and the remedy is a smaller Whisper model or
  the graphics card.

## Measured

One recorded session (13 sentences of Gujarati, Hindi and English, 0.9 to 3 s each) fed to
the engine at the speed it was recorded (`sdctl process --paced`), IndicConformer only, on 4
threads of a Core i5-12450HX:

| | Before | After |
|---|---|---|
| Final text, after the sentence ended (median / worst) | 4.06 s / 4.10 s | 0.56 s / 0.64 s |
| First live text, after the sentence began (median / worst) | 1.23 s / 1.33 s | 0.72 s / 1.21 s |
| Live updates over the 13 sentences | 21 | 45 |

"Before" is the same build with the old policy set by flags
(`--bleed-lookahead-ms 4000 --partial-interval-ms 1000 --min-partial-ms 1000`).

With Whisper large-v3-turbo on the processor in the same test, recognition did not keep up at
all: its language guess and its decoding each take several times longer than a short sentence
lasts. That is what docs/asr-speed.md found for whole clips. A session that mixes English with
Indian languages needs a graphics card (a build with `--features vulkan`), or Whisper `small`.
A session chooses between them by itself ([automatic-settings.md](automatic-settings.md)).

Not measured: the GPU build after this change, and Windows itself (the test ran the Linux
build of the same code on the same machine's processor).

## Measuring it again

```bash
cargo run --release -p sdctl -- process <journal folder> --paced --partials \
  --asr-model models/ggml-large-v3-turbo-q5_0.bin --indic models/indicconformer/assets
```

It prints, for each sentence, how long after its end the text was shown, and how long after
its beginning the first live text was.

## Still open

* Whisper's language guess always encodes 10 s of audio, however short the sentence. A window
  that fits a 2 s sentence would be about a third of that work (an estimate, not measured);
  the rule that uses the guess has to be checked against the shorter window first.
* The voice detector ends a sentence after 0.3 s of silence. That is part of every delay
  above, and it also cuts speech into very short sentences, which are the hardest to identify.
* The application is told that recognition is behind, not by how much over time: the timing of
  each sentence is measured inside the engine and not yet part of the event stream.
