# English words in English letters

December 2026. Why "basically" came out as "बेसिकली", what the new setting does about it, how a
word is recognised, and how often it is right.

## What was wrong

IndicConformer writes everything it hears in the script of the sentence's language. So in a
Hindi sentence with English words, the part Whisper transcribed is in English letters and the
part IndicConformer transcribed is not:

    बेसिकली ये एक ऐसी चीज है ना कि you are not supposed to do anything

The model is not wrong: that is how Hindi text spells the word. But someone who mixes the two
languages writes "basically".

## The setting

| Where | How | Default |
|---|---|---|
| SDK | `"transcription": { "english_as_english": true }` | off |
| Demo page | "Write English words in English letters" (Setup) | on |
| `sdctl process`, `sdctl asr` | `--english-words` | off |

With it on, the English words of a **Hindi, Gujarati or Marathi** sentence are written in
English:

    basically ये एक ऐसी चीज है ना कि you are not supposed to do anything
    आज की meeting में project की deadline discuss करेंगे।
    આજે આપણે meetingમાં projectની deadline discuss કરીશું.

* It works on IndicConformer's text only, on partial and final text alike. Whisper's text is
  not touched.
* Words keep their place: the number of words and their timings do not change, so speaker
  splitting is unaffected.
* Gujarati and Marathi write case endings onto the noun. The ending stays in its own letters:
  "મીટિંગમાં" becomes "meetingમાં", "फोनवर" becomes "phoneवर".
* A word that could be either stays as it is.
* Other Indian languages are not changed yet: each needs its own reviewed word list.

It is off by default in the SDK because it changes what the engine returns: the published
error rates were measured against references that write English words in the language's
script, and with the setting on about 4 words in 100 of such text differ from them.

## How a word is recognised

The code is `sd_asr::latin` (`crates/sd-asr/src/latin.rs`); its data is in
`crates/sd-asr/data/latin/`.

1. **Letters.** English words are written with a limited set of letters: ट and ड for t and d,
   थ and द for the two "th" sounds, no aspirates (ख घ छ ठ ढ ध भ), no dental त, no ण ळ ष, no
   nasal vowels and no nasal ending. A word with any other letter is native, and is left at
   once. This alone clears most of a sentence: में, नहीं, करेंगे, तीन, बहुत.
2. **Sound.** The word becomes a sound key: "बेसिकली" is `besikalI`. Every English word has the
   same kind of key, made from its dictionary pronunciation the way the word is said and
   spelled in India. The differences from American pronunciation that matter were put in:
   "class" and "dance" with a long a, "new" and "issue" with a y, "mobile" and "hostile"
   ending in "ile", "organization" with "ise", weak vowels written with the letter English
   spells them with ("position" as पोजीशन, "market" as मार्केट), and य and व standing for
   the second half of a vowel ("फायर", "पावर").
3. **Agreement.** The two keys must have the same consonants. Vowels may differ a little, and
   more in a longer word: nothing but an exact or near-exact match for three consonants, more
   for four, more again from five. Words of one or two consonants are not matched by sound:
   "की" is not "key", "से" is not "say", "और" is not "or". (The one exception is a word
   where य or व stands for part of a vowel, such as "फायर".)
4. **Close calls.** When two English words fit almost equally, one closer in sound and the
   other more common, the word is left alone ("स्टाक": stock or stack). When two English
   words sound the same, the one without an ending wins, then the more common: "बेस्ट" is
   "best", not "based".
5. **Reviewed lists**, one per language:
   * native words and names that sound like an English word, never changed: "बनाना" (to
     make), "परिवार", "बल्कि", "जंगल", "लायक", "सेवन"; Gujarati "સમજ", "કરેલ"; Marathi "सर्व",
     "गरज", "करेल". Hindi has 126, Gujarati 97, Marathi 108;
   * spellings always written as one English word: short words that sound alone cannot
     decide ("टाइम", "फोन", "ऑफिस", "ओके", "बट", "एंड"), and words where the more common
     English word is the wrong one ("लेटर" is letter, not later; "जींस" is jeans, not genes).
     Hindi has 216, Gujarati 196, Marathi 88.

   The lists were made by reading the most frequent words that the rules change in each
   language's vocabulary (the 200,000 most frequent words of the language-model text): the
   first 1,500 for Hindi and Gujarati, the first 1,000 for Marathi, and the first 330
   (Gujarati) and 260 (Marathi) that change once an ending is taken off.

## Measurements

All figures are for the rules as shipped. The Rust code and the reference implementation the
rules were developed with give the same output on 600,000 vocabulary words (200,000 per
language; 57,931 of them change).

**Written sentences.** FLEURS reference sentences, 100 per language. They are formal text, so
this shows what happens to ordinary sentences and the English words that occur in them.

| | Hindi | Gujarati | Marathi |
|---|---|---|---|
| Words | 2,592 | 2,116 | 2,056 |
| Changed | 102 (3.9%) | 99 (4.7%) | 66 (3.2%) |
| Native words changed | 0 | 0 | 0 |
| Wrong English word | 1 | 2 | 0 |

The three wrong ones: "बार्बुल्स" (barbules) written "barbels"; "ફ્રાન્ક" (the currency franc)
written "frank"; "સ્કીની" (of the ski) written "skinny". The last two are now on the Gujarati
list.

**Everyday English words.** A hand-written list of words people use in the middle of a
sentence (basically, actually, meeting, deadline, explain, password, appointment and so on),
in their usual spelling: 152 of 152 in Hindi and 112 of 112 in Gujarati come out right. The
rules were tuned on these lists, so this says the usual spellings are covered, not how a new
word fares. The lists are part of the unit tests (`data/latin/expected.tsv`).

**Words nobody reviewed.** In the language-model text (news and web text), the rules change
9.6% of running words in Hindi, 10.7% in Gujarati (2.8% of it words with an ending) and 4.8%
in Marathi (1.0% with an ending). About two thirds of the whole words changed are in the
reviewed part. From the rest, 150 changed words per language were drawn at random and read:

| | Hindi | Gujarati | Marathi |
|---|---|---|---|
| Clearly wrong, of 150 | 6 | 5 | 8 |
| Doubtful, of 150 | 7 | 4 | 1 |
| Wrong among 80 words with an ending | – | 1 | 2 |

Clearly wrong are a native word changed ("मूंज" to "moons", "ફર્જ" to "furs", "पासंग" to
"passing"), a name changed ("स्टीफेंस" to "stiffens", "કૌશર" to "kosher") or the wrong
English word ("स्टेयरिंग" to "staring"). So beyond the reviewed words about 1 changed word in
20 is wrong, which is roughly 1 to 3 words in 1,000 of such text. The words found this way
were added to the lists; the rate for words nobody has read stays about the same.

**Recorded sessions, through the engine.** The three recorded test sessions (Gujarati, Hindi
and English speech) were transcribed by IndicConformer as Hindi, with and without the
setting, by a Linux build of this code: 150 words, 28 changed, 27 of them right ("discussing
something important", "today … session", "business", "explain", "okay start", "please
detectable language properly"). The wrong one was "वॉट्स" (what's) written "watts"; it is now
on the list. Word counts and timings were identical in the two runs.

**Cost.** The word table (45,683 English words) loads once when the engine starts with the
setting on: about 35 ms on the Linux machine the tests ran on. A word then takes 1 to 2
microseconds.

Not measured: a live session on Windows with both engines and the setting on.

## What it leaves, and gets wrong

* **Short English words** that are not on the list stay: "यू आर नॉट सपोज्ड टू डू एनीथिंग"
  becomes "you आर not supposed टू do anything". "आर" and "टू" are also Hindi syllables and
  letters' names, so they are not listed.
* **Words the model spelled oddly** are not found: "कप्रोमाइज" for "compromise".
* **Words that sound the same**: "टेस्ट" is written "test" (it could be "taste"), "राइट"
  "right" (it could be "write").
* **Names.** A name that is also an English word and is not on the list becomes that word,
  in small letters: "मार्क" becomes "mark".
* **Capitals** are written for a short list only: English, India, the days of the week,
  nationalities such as French and American, a few brand names.
* **Spelling** is American where the two differ (color, center, liter), because the
  pronunciation dictionary is.
* **Native words nobody has read** that sound like an English word: about 1 in 20 of the
  unreviewed changed words, as measured above. A word found wrong is fixed by adding one line
  to `data/latin/<code>.tsv`.

## Data

| Source | Used for | Licence |
|---|---|---|
| CMU Pronouncing Dictionary | the sound of each English word | BSD-style, © Carnegie Mellon University |
| SCOWL en_US Hunspell dictionary (2020.12.07) | which words, and which are forms with an ending | SCOWL licence, © Kevin Atkinson and others |
| wikipedia-word-frequency (enwiki 2023-04-13) | how common each word is | MIT, © Ilya Semenov |

The licence texts are in `crates/sd-asr/data/latin/`, and `english.tsv` is rebuilt with
`tools/testdata/build_english_words.py`. The vocabularies read for the lists come from the
language models, which are built from IndicCorp v2 (CC0). Lab scripts and the reference
implementation are in `target/eval/lid-lab/latin/` (not in the repository).
