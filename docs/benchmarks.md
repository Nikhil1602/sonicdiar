# Benchmarks

Every measured result of SonicDiar on one page, as charts with a short explanation. Each section names
the report that describes the method, and what was not measured. Words you do not know are in the
[glossary](glossary.md).

**On this page:** [How it was measured](#how-it-was-measured) ·
[Summary](#summary) ·
[Accuracy by language](#accuracy-by-language) ·
[Names, terms and English words](#names-terms-and-english-words) ·
[Language detection](#language-detection) ·
[Who is speaking](#who-is-speaking) ·
[Speed, delay and memory](#speed-delay-and-memory) ·
[Recording](#recording) ·
[Measure it yourself](#measure-it-yourself)

## How it was measured

- **One computer:** a Windows 11 laptop with an Intel Core i5-12450HX, 12 GB of memory and an NVIDIA
  RTX 2050 with 4 GB, between October 2026 and January 2027.
- **Text** was measured on [FLEURS](glossary.md#fleurs): 100 recordings per language of people reading
  sentences aloud. **A lively meeting is harder,** and how much harder has not been measured.
- **Speakers** were measured on four recorded English meetings of four people each from the
  [AMI](glossary.md#ami) collection, 92 minutes in all.
- **Small differences mean little.** With 100 recordings per language, two results less than about half a
  point apart can be chance.

## Summary

| What | Result | Report |
|---|---|---|
| Recording for 4 hours | 0 frames dropped and 0 gaps on both sources; 7 device restarts per source, all recovered; 9% of one CPU core | [M2.5](m2.5-report.md) |
| After a crash | The process was killed after about 30 minutes; the journal recovered 1,794.7 s per source with no gaps | [M2.5](m2.5-report.md) |
| Finding speech | F1 of 0.976 on clean speech, and 0.950 with noise as loud as the speech | [M2](m2-report.md) |
| Live text | After 0.5 s (median) and 2.1 s (95th percentile) | [M3](m3-report.md) |
| Final text | 1.8 s (median) and 3.1 s (95th percentile) after the speech ends | [M3](m3-report.md) |
| Final text, Indian languages only | 0.56 s (median) after a sentence ends: 13 short sentences replayed at speed, IndicConformer on 4 threads | [Delay](live-latency.md) |
| Word error, English, Spanish, French | 4.5%, 3.2% and 6.0%; Chinese 8.2% per character | [M3](m3-report.md) |
| Word error, Indian languages | 15.4% as the mean of 11; lowest Hindi at 6.8%, highest Tamil at 27.1%. Character error 4.6% | [Error rate](error-rate.md) |
| Language detection | Right on 99.7% of whole clips of about 13 s. Single sentences of 2 s: 81% to 82% in the Indian languages; in English 98% to 100% read aloud and 90% to 92% in meetings | [Language identification](language-identification.md) |
| Names and terms | 82% of the rare words written right when they are listed, 51% without a list | [Names and terms](custom-words.md) |
| English words in English letters | 1,737 of 42,574 words changed in written sentences; no native word among them, 7 given the wrong English word | [English words](english-words.md) |
| Speaker labels, live | 90% of sentences have the right speaker as first shown, 3% a wrong one and 7% none yet; 93% are right after the automatic correction | [Speaker rules](speaker-rules.md) |
| Speaker labels, whole recording | 15–16% diarization error, against 40.5% for a plain baseline | [M4](m4-report.md) |
| IndicConformer's compact copy | 0.9 GB of memory and 0.051 s per second of speech, where the published model takes 2.6 GB and 0.072 s; word error 15.4% with both | [Compact model](compact-model.md) |

## Accuracy by language

**How to read it.** A [word error rate](glossary.md#word-error-rate-wer) of 5% means that about 5 of 100
words are wrong:

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/word-error-dark.png">
    <img src="images/word-error-light.png" width="880" alt="A word error rate as a picture: of 100 spoken words, 4.5 are wrong in English, 6.8 in Hindi and 15.4 in the mean of the 11 Indian languages.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/error-rate-dark.png">
    <img src="images/error-rate-light.png" width="880" alt="Word error rate by language on the FLEURS test set: Spanish 3.2%, English 4.5%, French 6.0%, Hindi 6.8%, Chinese 8.2% per character, Punjabi 11.3%, Bengali 12.6%, Kannada 12.9%, Urdu 14.8%, Gujarati 16.0%, Marathi 16.5%, Malayalam 16.8%, Odia 17.2%, Telugu 17.8%, Tamil 27.1%">
  </picture>
</p>

- **Two engines share the work.** Whisper writes English, Chinese, Spanish and French. IndicConformer
  writes the 11 Indian languages, where Whisper large-v3-turbo scored 32.5% on Hindi and 84.5–116.5% on
  five others. More than 100% is possible because added words count too.
- **Two language models help IndicConformer.** Each Indian language has a word model and a letter model;
  the letter model judges the words that the word list does not have.
- **Tamil looks worse than it is.** 4 of its 100 test clips contain the sentence read several times, and
  every extra reading counts as an error. Without those clips it is 19.6%.
- **On a PC without a graphics card,** Whisper `small` takes over. On 12 English clips, 9.4% of the
  words were wrong with it and 4.9% with large-v3-turbo. The Indian languages are not affected.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/character-error-dark.png">
    <img src="images/character-error-light.png" width="880" alt="Character error rate of the Indian languages on the FLEURS test set: Bengali 2.8%, Kannada 2.8%, Hindi 2.9%, Malayalam 3.3%, Gujarati 3.8%, Punjabi 3.9%, Odia 4.4%, Telugu 4.4%, Marathi 4.7%, Urdu 5.1%, Tamil 12.4%">
  </picture>
</p>

- **One wrong letter makes a whole word wrong.** That weighs heavily on languages that join words.
  Counted by letters, the error is 2.8–5.1% for ten of the Indian languages and 12.4% for Tamil.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/error-kinds-dark.png">
    <img src="images/error-kinds-light.png" width="880" alt="What the word errors of the Indian languages are, as a share of all words on the FLEURS dev and test sets: one or two letters of the word 5.2%; the same letters, joined or split differently 2.7%; one sign 2.3%; a different word 1.8%; a number written differently 1.3%; the reference is in English letters 0.6%; words added or left out 0.5%; 14.4% in total">
  </picture>
</p>

- **Most word errors are small.** Of every 100 words, 5.2 are wrong by one or two letters, 2.7 are only
  joined or split differently and 2.3 differ by one sign. 1.8 are a different word.
- **Part of it is the reference text.** It writes some words in English letters, the same number as
  digits in one sentence and as a word in the next, and some words in two accepted spellings.

Reports: [word error rate of the Indian languages](error-rate.md), [M3](m3-report.md),
[settings that suit the PC](automatic-settings.md).

## Names, terms and English words

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/custom-words-dark.png">
    <img src="images/custom-words-light.png" width="880" alt="Words outside the 200,000-word model that are written right, in the 11 Indian languages on the FLEURS test set, by the list of names and terms the application gives: no list 51.2%; the right words listed 81.8%; the same words listed without their last letter 77.3%; 1,000 unrelated words listed 50.9%">
  </picture>
</p>

- **A list of names and terms helps the rare words.** About 6 in 100 words are outside the word model:
  names, places and rare forms. Half of them come out wrong. With the session's words listed
  ([`custom_words`](custom-words.md)), 82% are written right, and 77% when they are listed without their
  endings. The mean word error is then 12.9%.
- **An unrelated list costs little.** With 1,000 listed words that nobody says, the mean word error is
  15.6%.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/english-words-dark.png">
    <img src="images/english-words-light.png" width="880" alt="Share of the words of written sentences that are recognised as English and written in English letters, by language, on 200 FLEURS reference sentences each: Tamil 2.1%, Bengali 3.1%, Urdu 3.2%, Punjabi 3.2%, Marathi 3.6%, Odia 4.0%, Hindi 4.1%, Kannada 4.1%, Gujarati 5.1%, Malayalam 6.4%, Telugu 7.1%. 1,737 of 42,574 words changed; none was a native word and 7 were given the wrong English word.">
  </picture>
</p>

- **English words can be written in English letters** with [`english_as_english`](english-words.md): about 4
  in 100 words of written text, from 2 in Tamil to 7 in Telugu. Tamil is low on purpose: one Tamil letter
  stands for several sounds, so short words are left alone.
- **It leaves native words alone.** In 2,200 written sentences no native word was changed, and 7 of the
  1,737 changed words were given the wrong English word.
- **Words nobody reviewed are wrong more often.** Each language has a reviewed list of its most frequent
  words of this kind. Beyond that list, about 1 changed word in 25 is wrong.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/names-dark.png">
    <img src="images/names-light.png" width="880" alt="What 220 words are that are left as they are because they read as an English name, 20 drawn at random in each of the 11 Indian languages: a name or a native word 76.4%, either a name or an English word 18.6%, an everyday English word 5.0%.">
  </picture>
</p>

- **English names stay as they are.** A word that reads as one of 6,209 English names keeps its own
  letters: "टेक्सास" is not written "taxes", nor "बंगलौर" "bungler". Of 220 such words drawn at random,
  168 are names or native words, 41 could be a name or an English word, and 11 are everyday English
  words that go unwritten.
- **Names outside that table are not known.** They can still come out as an English word that sounds like
  them, in small letters.

Reports: [names and terms for a session](custom-words.md), [English words in English letters](english-words.md).

## Language detection

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/language-id-dark.png">
    <img src="images/language-id-light.png" width="880" alt="Share of 2-second sentences written in the right language, one at a time with all 15 languages allowed, with Whisper large-v3-turbo and with Whisper small. Indian languages: 82.4% and 81.1%. English read aloud: 100% and 97.9%. English in meetings: 90.4% and 92.3%. English with an Indian accent: 97.7% and 77.3%. Spanish, French and Chinese: 93.1% and 95.8%">
  </picture>
</p>

- **The chart shows the hard case.** Whole clips of about 13 s are right 99.7% of the time. Live sentences
  are short: in three recorded sessions, 19 of 26 were under 2 s.
- **Length decides.** Indian sentences of 3 s are right 93% of the time, those of 1.3 s only 63% with
  Whisper `small` and 66% with large-v3-turbo.
- **Naming the meeting's languages is the strongest remedy.** Three recorded sessions of Gujarati, Hindi
  and English were replayed: 20 of 22 clear sentences came out in the right language, and all 22 with the
  three languages named and `mixed_speech` set to `"native"`.
- **English with an Indian accent is the weak spot of `small`:** 77% at 2 s and 98% at 3 s, measured on one
  person.

The figures for `small` come from clips, speakers or recordings that its rule was not fitted on. The rule
of large-v3-turbo was fitted on some of these sentences; a fit without them gives figures within 3 points.

Report: [language identification on short sentences](language-identification.md).

## Who is speaking

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/speakers-dark.png">
    <img src="images/speakers-light.png" width="880" alt="Share of sentences whose speaker label is right, on four AMI meetings of four people each. All sentences as first shown: 90% right, 7% not sure yet, 3% somebody else; after the automatic correction 93% right, 7% somebody else. Sentences under 1 s as first shown: 67% right, 24% not sure yet, 9% somebody else; after correction 78% right, 22% somebody else.">
  </picture>
</p>

- **It goes by the voice.** Someone who pauses and speaks again keeps their label: the next labelled
  sentence of a person has the same one 95.5% of the time as first shown.
- **It says when it is not sure.** A new voice has no label until about 4 seconds of its speech agree. The
  sentences before that are then labelled as well.
- **Few labels too many.** The 16 people of the four meetings get 24 labels while the meetings run and 15
  after the correction.
- **Very short sentences are the hard part.** Less than a second of speech says little about a voice, and
  more than one in five of these ends up with the wrong person.

Reports: [when is a voice a new speaker?](speaker-rules.md), [M4](m4-report.md).

## Speed, delay and memory

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/keeps-up-dark.png">
    <img src="images/keeps-up-light.png" width="880" alt="Seconds of computing for one second of speech. Finding speech 0.004 and telling speakers apart 0.03, on the processor. IndicConformer 0.07 and its compact copy 0.05, on the processor. On a graphics card: Whisper small 0.06, large-v3-turbo 0.27. On the processor: Whisper small 0.36 with 8 threads, 0.45 with 4 and 0.68 with 2; large-v3-turbo 4.39, the only one above 1, so the only one that does not keep up.">
  </picture>
</p>

- **Only one combination is too slow:** Whisper large-v3-turbo on a processor. A session does not choose it
  there. It takes `small`, and changes to a lighter model if the text falls behind all the same.
- **The Indian languages have room to spare.** At 0.07 s, a processor ten times slower would still keep up.
  That is an estimate; slower processors were not measured.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/delay-dark.png">
    <img src="images/delay-light.png" width="880" alt="Delay of the text in a live recording of 4 minutes. Live text while somebody speaks: 0.5 s in the median, 2.1 s at the 95th percentile. Final text after the sentence ends: 1.8 s and 3.1 s.">
  </picture>
</p>

- **Part of every delay is a pause of 0.3 s,** by which the program knows that a sentence is over.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/memory-dark.png">
    <img src="images/memory-light.png" width="880" alt="Peak memory of the program. Recording only 0.03 GB; Whisper large-v3-turbo on a graphics card 0.7 GB; Whisper small on the processor 0.8 GB; IndicConformer 2.6 GB, its compact copy 0.9 GB.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/compact-model-dark.png">
    <img src="images/compact-model-light.png" width="880" alt="IndicConformer's published model against its compact copy with 8-bit weights, on the FLEURS test set. Peak memory while transcribing: 2.6 GB and 0.9 GB. Computing time per second of speech: 0.072 s and 0.051 s. Mean word error of the 11 Indian languages: 15.4% and 15.4%">
  </picture>
</p>

- **The compact copy is the same network with [8-bit weights](glossary.md#quantization).** A script makes it
  once on your computer. It loads in 3 s where the published model takes 7 s.
- **The error rate is the same within what the test can show.** It is 15.4% with either on the test set; on
  the dev set, 14.50% with the copy and 14.35% with the published model.
- **Other processors were not measured.**

Reports: [settings that suit the PC](automatic-settings.md), [Whisper on a CPU](asr-speed.md),
[how soon the text appears](live-latency.md), [a smaller IndicConformer](compact-model.md).

## Recording

| 4 hours on real devices | Result |
|---|---|
| Sound recorded | 14,400 s from each source, 0 frames dropped, 0 gaps |
| Memory | 31 to 32 MB from 30 minutes to the end |
| Processor | 9.0% of one core: recording, echo cancellation, gain control, finding speech and compression |
| Microphone against system audio | 0.7 ppm apart, 2.5 thousandths of a second per hour |
| Devices restarted on the way | 7 per source, all recovered |

Finding speech in noise. 1 would be perfect:

| Speech against noise | Precision | Recall | F1 |
|---|---|---|---|
| clean | 0.959 | 0.994 | 0.976 |
| 20 dB | 0.959 | 0.987 | 0.973 |
| 10 dB | 0.956 | 0.981 | 0.968 |
| 5 dB | 0.953 | 0.978 | 0.965 |
| 0 dB: equally loud | 0.935 | 0.966 | 0.950 |

Transcription and speaker labels did not run in the 4-hour test. The noise test used two computer voices.

Reports: [M2](m2-report.md), [M2.5](m2.5-report.md).

## Measure it yourself

The test recordings are public, and the commands are in the
[command-line guide](command-line.md#measuring-accuracy).
