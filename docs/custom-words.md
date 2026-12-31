# Names and terms for a session

December 2026. Why names and rare terms came out wrong in the Indian languages, the setting
that lets an application list them, how the search uses the list, and what it gains and costs.

## What was wrong

IndicConformer's search uses a word model of 200,000 words per language. A word outside it
is charged as unknown, so the search prefers a known word that sounds close. On the FLEURS
test set about 6 in 100 reference words are outside the word model (1,403 of 22,275, in 11
languages), and the engine wrote 51% of them right. They are names, places, foreign terms and
rare inflected forms: "આઇસલૅન્ડમાંથી" (from Iceland), "અસુનસિયોનની" (of Asunción).

These are the words a reader notices, and the application often knows them before the
session starts: the people in the meeting, the product, the customer. The engine had no way
to be told.

## The setting

| Where | How | Default |
|---|---|---|
| SDK | `"transcription": { "custom_words": ["નિખિલ", "क्वांटम"] }` | empty |
| Demo page | "Names and terms to expect" (Setup), one to a line | empty |
| `sdctl process`, `sdctl asr` | `--custom-words <file>`, one to a line | none |

* **Write each word in the script of the language it is spoken in.** IndicConformer writes
  every word in the script of the sentence, so a word listed in Latin letters cannot match.
  A name that is spoken in two languages is listed twice: "નિખિલ", "निखिल".
* **An ending may follow a listed word.** "રામ" also covers "રામને" and "રામનું". A word of
  fewer than three letters is matched only as it is listed.
* **An entry of several words counts word by word.** "ક્વોન્ટમ કમ્પ્યુટિંગ" lists two words.
* **It works in the Indian languages that have a word model** (`indic_lm`): all 11 when the
  language models are built. English, Chinese, Spanish and French are transcribed by Whisper,
  which the list does not reach.
* **It works with `english_as_english`.** The word is recognised in the language's script
  first and is then rewritten in English letters like any other English word.
* **Keep the list to the words of the session.** Every listed word is also written a little
  more often where it was not said (see the measurements).

A session reports in a `warning` when it starts:

* a list that cannot do anything: no IndicConformer, no language models, or no word model
  for a language of the session;
* entries in Latin letters, with their number;
* a list of more than 1,000 entries.

## How the search uses the list

The search (`crates/sd-asr/src/ctc_beam.rs`) builds each sentence piece by piece and keeps
the 32 best beginnings. The list (`crates/sd-asr/src/custom.rs`) changes three things:

1. **A listed word is a known word.** It is not charged as unknown, neither when it ends nor
   earlier, while it is being spelled.
2. **A beginning that spells a listed word holds a bonus:** 1 nat for each letter spelled so
   far. Without it, the right beginning often drops out of the 32 before the word is
   complete. When the word ends, the bonus stays only for the listed word it is, or begins
   with; a word that merely started like a listed word gives all of it back.
3. **A word that begins with a listed word of three letters or more keeps that word's bonus
   and is not charged as unknown.** That is the ending rule. Tamil and Malayalam change the
   last letter of a word before an ending ("ராமன்", "ராமனை"; "രാമൻ", "രാമനെ"), so the form
   before the ending is matched as well.

Words are compared in the letters the speech model writes, without regard to punctuation or
to the two encodings of Malayalam "nta".

### Why the ending rule

Without it, a list of dictionary forms makes the text worse. With "રામ" listed and "રામને"
spoken, "રામ" earns the bonus and "રામને" earns nothing, so the search cuts the word short.
Measured on dev with every word listed without its last letter:

| Rule | Unknown words written right | Mean word error |
|---|---|---|
| No list | 51.8% | 14.35% |
| List, exact matches only | 26.0% | 16.18% |
| List, an ending may follow | 78.5% | 12.10% |

The rule costs a little when every word is listed exactly as spoken (82.5% right against
85.0% without the rule). People list "રામ", not every form of it, so the rule is always on.

## Measurements

FLEURS, 100 clips per language, 11 languages, the engine's settings with the word and the
letter model. Scoring is the same as in the [error-rate report](error-rate.md). Three kinds
of list were given to the search:

* **The right words:** every reference word of the set that the word model does not know
  (43 to 262 different words per language on test). This is the best case: the application
  knows which rare words will be said.
* **Words nobody says:** unknown words taken from elsewhere that do not occur in the set:
  those of the other set (about 30 to 230 per language), or 1,000 or 5,000 unknown words of
  the text corpus.
* **Without the ending:** the right words with their last one or two letters removed, as
  when the application lists the dictionary form.

### The bonus (dev)

One bonus was chosen for all languages on dev.

| Bonus per letter | Right words: written right | Right words: mean word error | 1,000 words nobody says: mean word error |
|---|---|---|---|
| No list | 51.8% | 14.35% | 14.35% |
| 0.75 | 79.1% | 12.07% | 14.40% |
| **1** | **82.5%** | **11.82%** | **14.51%** |
| 1.25 | 84.5% | 11.72% | 14.69% |
| 1.5 | 85.8% | 11.66% | 15.02% |
| 2 | 87.3% | 11.87% | 15.70% |

A larger bonus finds a few more listed words and costs more when the list is long and
unrelated. 1 was chosen: its cost for 1,000 unrelated words is within the noise of a
100-clip set.

### Result (test)

| List given | Unknown words written right | Mean word error |
|---|---|---|
| None | 51.2% (718 of 1,403) | 15.43% |
| The right words | 81.8% (1,147) | 12.85% |
| The right words and as many that nobody says | 81.5% (1,144) | 12.89% |
| The right words without their last letter | 77.3% (1,085) | 13.12% |
| The right words without their last two letters | 69.9% (980) | 13.69% |
| About 100 words nobody says | 51.2% (718) | 15.46% |
| 1,000 words nobody says | 50.9% (714) | 15.60% |
| 5,000 words nobody says | 50.2% (704) | 15.93% |

By language, with the right words listed:

| Language | Word error, no list | Word error, with the list | Unknown words right, no list | With the list |
|---|---|---|---|---|
| Bengali | 12.6% | 10.0% | 28 of 80 | 67 |
| Gujarati | 16.0% | 13.8% | 50 of 112 | 90 |
| Hindi | 6.8% | 5.7% | 18 of 48 | 39 |
| Kannada | 12.9% | 10.5% | 115 of 174 | 148 |
| Malayalam | 16.8% | 11.6% | 227 of 306 | 290 |
| Marathi | 16.5% | 13.2% | 78 of 164 | 138 |
| Punjabi | 11.3% | 10.3% | 16 of 53 | 35 |
| Tamil | 27.1% | 23.8% | 88 of 169 | 137 |
| Telugu | 17.8% | 14.3% | 65 of 133 | 105 |
| Odia | 17.2% | 14.1% | 27 of 106 | 74 |
| Urdu | 14.8% | 14.0% | 6 of 58 | 24 |

* **The published error rate does not change.** The 15.4% in the README is measured without
  a list, and the engine writes the same text as before when no list is given.
* **A listed word is sometimes written where it was not said.** With the right words listed,
  27 listed words were written on test where the reference has none; with 1,000 unrelated
  words, 18; with 5,000, 68. The test set has 22,275 words.
* **Urdu gains least.** Its unknown words are written right 41% of the time with the list.
  The cause was not examined.

### With the word model alone

A language without a letter model is searched with other weights
([error-rate report](error-rate.md)). The same bonus works there (dev):

| List given | Unknown words written right | Mean word error |
|---|---|---|
| None | 45.0% | 15.20% |
| The right words | 83.4% | 11.97% |
| The right words without their last letter | 79.4% | 12.24% |
| 1,000 words nobody says | 45.0% | 15.42% |

## Through the engine

* **The evaluation command gives the same figures.** `sdctl asr eval` on the test set, with
  the right words of Hindi and Gujarati in one file, scored Hindi at 5.7% and Gujarati at
  13.8%, as in the table above.
* **A recorded session.** In one recorded Gujarati session (174 s, 15 lines) the engine wrote
  "કોમ્પ્યુટિંગ કોમ્પ્યુટિંગ" in a sentence where the earlier search, with the word model alone,
  had written "ક્વોન્ટમ કમ્પ્યુટિંગ" twice. With "ક્વોન્ટમ કમ્પ્યુટિંગ" listed, the replayed session has
  the term in both places. It also has it in a third place of the same sentence, where the
  engine wrote "કોમ્પ્યુટરની" without the list. The same sentence, cut from the recording and
  decoded without a list, has "ક્વોન્ટમ કમ્પ્યુટરની" there, so "ક્વોન્ટમ" was most likely said; whether
  the next word is "કમ્પ્યુટિંગ" or "કમ્પ્યુટર" is open, since the recording was not listened to.
  The other 14 lines are unchanged, and so are the times, speakers and languages of all 15.
* **With `english_as_english` as well**, the same sentence has "quantum computing" in English
  letters.

## What was tried and dropped

* **A cap on the letters that earn the bonus** (2 to 6 letters). It lowered the cost of an
  unrelated list and lowered the gain by more: no setting was better than the plain bonus
  on both.
* **A charge for a word that runs past a listed word.** A charge of 2 nats wrote 1.2 points
  more of the exactly listed words and 5 points fewer of the words listed without their
  ending.

## Not measured

* **A list that a person wrote for a meeting.** The lists here are taken from the reference
  text, so every listed word is spelled as the reference spells it. A word the application
  spells differently from the speaker's pronunciation gains less.
* **Conversational speech.** FLEURS is read speech.
* **Live sessions.** The search is the same in a session; one recorded session was replayed
  (above).

## Limits

* The list does not reach Whisper's languages.
* A word in Latin letters is not converted to the script of the language.
* The bonus is one setting for all words. A common word that the engine already writes
  right gains nothing from being listed.

## How to repeat

The measurements used the saved encoder output of both sets and the engine's own search.
Through the engine, with a list in `words.txt`:

```bash
cargo run --release -p sdctl -- asr eval --indic models/indicconformer/assets --indic-lm models/lm --langs hi,gu --custom-words words.txt --out target/eval/custom.tsv
```

```bash
cargo run --release -p sdctl -- asr score target/eval/custom.tsv
```
