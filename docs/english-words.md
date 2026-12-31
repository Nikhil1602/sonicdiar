# English words in English letters

December 2026. Why "basically" came out as "बेसिकली", what the setting does about it in the 11
Indian languages, how a word is recognised, and how often it is right.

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

With it on, the English words of a sentence in any of the **11 Indian languages** are
written in English:

    basically ये एक ऐसी चीज है ना कि you are not supposed to do anything
    आज की meeting में project की deadline discuss करेंगे।
    આજે આપણે meetingમાં projectની deadline discuss કરીશું.
    ਅੱਜ ਦੀ meeting ਵਿੱਚ project ਦੀ deadline discuss ਕਰਾਂਗੇ।
    ಇಂದು meetingನಲ್ಲಿ project deadline ಬಗ್ಗೆ discuss ಮಾಡೋಣ.
    ఈ రోజు meetingలో project deadline గురించి discuss చేద్దాం.
    office-এর computer-এ videoটা upload করো।

* It works on IndicConformer's text only, on partial and final text alike. Whisper's text is
  not touched.
* Words keep their place: the number of words and their timings do not change, so speaker
  splitting is unaffected.
* Languages that write case endings onto the noun keep the ending in its own letters:
  "મીટિંગમાં" becomes "meetingમાં", "फोनवर" "phoneवर", "ಬ್ಯಾಂಕಿಗೆ" "bankಗೆ", "కార్లు" "carలు",
  "ସ୍କୁଲର" "schoolର". An ending that opens with a vowel sign cannot follow an English letter,
  so the vowel is written with its own letter: "অফিসের" becomes "office-এর", "ബാങ്കിൽ"
  "bankൽ", "ஸ்டோரில்" "storeஇல்".
* A word that could be either stays as it is.
* Hindi, Gujarati and Marathi came first. Punjabi, Bengali, Odia, Kannada, Telugu, Malayalam,
  Tamil and Urdu were added later, with stricter limits (below).

It is off by default in the SDK because it changes what the engine returns: the published
error rates were measured against references that write English words in the language's
script, and with the setting on about 4 words in 100 of such text differ from them.

## How a word is recognised

The code is `sd_asr::latin` (`crates/sd-asr/src/latin.rs`, and `latin/more.rs` for the eight
languages added later); its data is in `crates/sd-asr/data/latin/`. The steps are described
with Hindi words; what the other scripts do differently follows.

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
     "गरज", "करेल";
   * spellings always written as one English word: short words that sound alone cannot
     decide ("टाइम", "फोन", "ऑफिस", "ओके", "बट", "एंड"), and words where the more common
     English word is the wrong one ("लेटर" is letter, not later; "जींस" is jeans, not genes).
     The English side is always one word, so that the number of words cannot change.

   The lists were made by reading the most frequent words that the rules change in each
   language's vocabulary (the 200,000 most frequent words of the language-model text): the
   first 1,500 for Hindi and Gujarati, the first 1,000 for Marathi, and the first 330
   (Gujarati) and 260 (Marathi) that change once an ending is taken off. For each of the
   other eight languages it was the first 1,200, and about 220 frequent short words that
   sound like a common English word, of which 103 to 194 were taken as fixed spellings.
   The reading was done by the AI model that wrote the code, not by native speakers.

   | | hi | gu | mr | pa | bn | or | kn | te | ml | ta | ur |
   |---|---|---|---|---|---|---|---|---|---|---|---|
   | Native words | 128 | 100 | 109 | 80 | 143 | 147 | 27 | 28 | 53 | 137 | 42 |
   | Fixed spellings | 216 | 196 | 88 | 325 | 507 | 419 | 292 | 198 | 255 | 645 | 415 |

### The other eight scripts

Each script writes English sounds in its own way, and the sound key follows it:

| Language | What its writing does | Endings kept in their own letters |
|---|---|---|
| Punjabi | Clusters are written without a joining sign ("ਸਕੂਲ"); the doubling sign is not a sound | none: they are separate words |
| Bengali | The letter for bh stands for v and ph for f; the a of "bank" is a y sign and a long a ("ব্যাংক"); the unwritten vowel is the o of "doctor" | -এর, -এ, -টা, -টি, -গুলো, -গুলি, -কে, -তে, -দের, -রা and their combinations; -র after a vowel |
| Odia | As Bengali | -ର, -ରେ, -ରୁ, -କୁ, -ଟି, -ମାନେ, -ଙ୍କ, -ଙ୍କୁ, -ଗୁଡ଼ିକ, -ଠାରୁ, -ଠାରେ |
| Kannada | Every unwritten vowel is said; a borrowed word often ends in an added u ("ಬಸ್ಸು"); a doubled consonant is one sound | -ಗಳು and its cases, -ನಲ್ಲಿ, -ನಿಂದ, -ನ್ನು, -ಗೆ, -ನ, also behind the joining i ("ಬ್ಯಾಂಕಿಗೆ") |
| Telugu | As Kannada | -లు and its cases, -లో, -కు, -కి, -ను, -ని, -తో, -పై, -గా |
| Malayalam | As Kannada; letters of its own for a final n, r, l; two spellings of nt | -കൾ and its cases, -ൽ, -ൻ്റെ, -ലെ, -ലും, -നെ, -ന്, -ലേക്ക്, -യുടെ, -യിൽ, -യിലെ, -യെ |
| Tamil | One letter for k and g, one for t and d, one for p, b and f, one for ch and s; each is tried as every sound it can be | -கள் and its cases, -இல், -இன், -ஐ, -க்கு, -இலிருந்து |
| Urdu | Short vowels are not written; an English vowel that is not written costs a little | none: they are separate words |

These scripts leave more room for a native word to read as an English one, so three things
are stricter than in Hindi:

* **Short words and loose fits need a common English word.** The table gives the rarest
  English word that is still written, as its place among the 45,683 words by how common it
  is, for a word that fits exactly and one that does not. "Never" means such a word is left
  to the list.

  | Language | 3 consonants | 4 consonants | 5 or more |
  |---|---|---|---|
  | Punjabi | 5,000 / 5,000 | 20,000 / 20,000 | any / 20,000 |
  | Bengali | 2,000 / 2,000 | 20,000 / 2,000 | any / 10,000 |
  | Odia | 2,000 / 2,000 | 20,000 / 10,000 | any / 10,000 |
  | Kannada | 10,000 / 2,000 | any / 5,000 | any / 20,000 |
  | Telugu | 20,000 / 10,000 | any / 20,000 | any / 20,000 |
  | Malayalam | 5,000 / 5,000 | 10,000 / 10,000 | any / 20,000 |
  | Tamil | never / never | 15,000 / never | 40,000 / 20,000 |
  | Urdu | 5,000 / never | 20,000 / 5,000 | any / any |

  The limits were set from the 1,200 words read in each language: a group of words (by
  number of consonants, how common the English word is, exact or not) in which more than
  about one in seven was wrong was left out. Of the words read, this took the wrong ones
  from 3.5–18.6% down to 2.2–6.7%, by language; the right words it cost are written through
  the lists. A rarer English word still stands in the way of a commoner one: "ಕ್ರೂಸ್" could
  be "cruise" or "crews", and is left.
* **A word that ends like a native ending is not read whole.** Malayalam "കാറിൽ" is "car"
  and -ൽ, not a word of its own; "സിവിൽ" is "civil" only because it fits exactly.
* **Bengali and Odia -র, -ର (of).** A word of up to three consonants that ends in it is not
  read whole: "ଲୋକର" is "of people", not "locker". For longer Odia words the English word
  in -er comes first ("ଡ୍ରାଇଭର" is "driver"), unless the writer marked where the stem ends
  ("ବ୍ୟାଙ୍କ୍‌ର", with the closing sign and a non-joiner, is "bankର") or the list says so
  ("ପ୍ରୋଜେକ୍ଟର" is "projectର", not "projector").

An Urdu word written with its vowel marks is Arabic and is left.

## Measurements

All figures are for the rules as shipped. The Rust code and the reference implementation the
rules were developed with give the same output on 2,200,000 vocabulary words (200,000 per
language; 138,358 of them change) and on the 2,200 sentences below.

**Written sentences.** FLEURS reference sentences, 200 per language (the test and the dev
set). They are formal text, so this shows what happens to ordinary sentences and the English
words that occur in them.

| | Words | Changed | Native words changed | Wrong English word |
|---|---|---|---|---|
| Hindi | 4,875 | 200 (4.1%) | 0 | 2 |
| Gujarati | 3,956 | 206 (5.2%) | 0 | 5 |
| Marathi | 3,858 | 138 (3.6%) | 0 | 1 |
| Punjabi | 4,606 | 152 (3.3%) | 0 | 4 |
| Bengali | 3,687 | 116 (3.1%) | 0 | 3 |
| Odia | 3,780 | 157 (4.2%) | 0 | 2 |
| Kannada | 3,077 | 127 (4.1%) | 0 | 2 |
| Telugu | 3,251 | 231 (7.1%) | 0 | 1 |
| Malayalam | 2,999 | 194 (6.5%) | 0 | 2 |
| Tamil | 3,065 | 63 (2.1%) | 0 | 0 |
| Urdu | 5,420 | 172 (3.2%) | 0 | 4 |
| All | 42,574 | 1,756 (4.1%) | 0 | 26 |

* **The wrong ones are mostly names**, which the English word table does not hold: Texas
  written "taxes" (Gujarati, Odia), Gordon "garden" (Marathi, Bengali, Urdu), Versace
  "versus" and "verses" (Hindi, Bengali), Paris "parish" (Odia), Guinness "guineas"
  (Gujarati), Canaan "canon" and Corps "corpus" (Punjabi), Corps "corpse" and Czech "check"
  (Malayalam), Majorcan, written as two words, "major can" (Kannada).
* **The rest are near sounds**: "बार्बुल्स" (barbules) written "barbels", "પ્લેટો" (plates)
  "plateau", "સીટીંગ" (sitting) "seating", Telugu "ప్యాంటును" (pant) "paintను", Urdu "سیٹنگ"
  (sitting) "setting" and "اسپلنگ" (spelling) "spilling".
* **Names in small letters were counted as right**: "miller", "carter", "trump".
* **19 of the 26 are now on the lists**, so those sentences come out right today. The seven
  left have two fair readings: "seating", "major can", "check", "setting", and Urdu "گارڈن",
  which is also how "garden" is written.
* **The zero is not a clean result for the eight newer languages.** The sentences were read
  while the rules were made: two native words that were changed in them (one Bengali, one
  Malayalam) led to stricter limits. The random samples below are the better guide to new
  text.

**Everyday English words.** A hand-written list of words people use in the middle of a
sentence (basically, actually, meeting, deadline, explain, password, appointment and so on),
in their usual spelling: 152 of 152 in Hindi and 112 of 112 in Gujarati come out right. The
rules were tuned on these lists, so this says the usual spellings are covered, not how a new
word fares. The lists are part of the unit tests (`data/latin/expected.tsv`). There is no
such list for the other languages. Sixteen everyday sentences written for this report, two
in each of the eight newer languages, had 54 English words: 47 came out in English, 6 stayed
as they were (Bengali "মিটিংয়ে", "ডেডলাইন" and "ডিসকাস", Malayalam "പ്രോജക്ടിന്റെ" and
"മാനേജരെ", Tamil "மீட்டிங்கில்") and 1 was wrong, the Odia "ପ୍ରୋଜେକ୍ଟର" above, which is now
on the list.

**Words nobody reviewed.** The share of running words the rules change in the language-model
text (news and web text), and what part of it carries an ending:

| | hi | gu | mr | pa | bn | or | kn | te | ml | ta | ur |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Changed, % of words | 9.6 | 10.8 | 4.8 | 7.2 | 6.0 | 5.8 | 4.9 | 9.5 | 6.7 | 1.9 | 5.0 |
| With an ending, % | – | 2.9 | 1.0 | – | 1.8 | 1.4 | 0.8 | 2.3 | 1.6 | 0.3 | – |

About two thirds of the changed running words in Hindi, Gujarati and Marathi, and between
60% (Telugu) and 85% (Urdu) in the other languages, are words that were read. From the rest,
150 changed words per language were drawn at random and read:

| | hi | gu | mr | pa | bn | or | kn | te | ml | ta | ur |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Clearly wrong, of 150 | 6 | 5 | 8 | 2 | 4 | 7 | 6 | 5 | 8 | 9 | 5 |
| Doubtful, of 150 | 7 | 4 | 1 | 12 | 5 | 3 | 4 | 3 | 2 | 4 | 7 |

Together 65 of 1,650 are clearly wrong (3.9%) and 52 doubtful. Clearly wrong are a native
word changed ("मूंज" to "moons", "ફર્જ" to "furs", "पासंग" to "passing", Kannada "ಹಾಲಿಗೆ", to
the milk, to "hallಗೆ"), a name changed ("स्टीफेंस" to "stiffens", "કૌશર" to "kosher") or the
wrong English word ("स्टेयरिंग" to "staring"). So beyond the reviewed words about 1 changed
word in 25 is wrong. That is roughly 1 to 3 words in 1,000 of such text in Hindi, Gujarati
and Marathi, and 1 in 1,000 or fewer in the others, where less text is changed by words
nobody read. The estimate is rough: a sample counts each word once, however often it occurs.
The words found this way were added to the lists; the rate for words nobody has read stays
about the same.

**Through the engine.** Two checks:

* *Recorded sessions.* The three recorded test sessions (Gujarati, Hindi and English speech)
  were transcribed by IndicConformer as Hindi, with and without the setting, by a Linux
  build of the first version: 150 words, 28 changed, 27 of them right ("discussing something
  important", "today … session", "business", "explain", "okay start", "please detectable
  language properly"). The wrong one was "वॉट्स" (what's) written "watts"; it is now on the
  list. Word counts and timings were identical in the two runs.
* *The eight newer languages.* 30 FLEURS test clips per language were transcribed on Windows
  with `sdctl asr eval`, with and without `--english-words`: 240 clips, 4,832 words. The
  setting changed 214 words (4.4%): Punjabi 37, Bengali 40, Odia 15, Kannada 25, Telugu 30,
  Malayalam 32, Tamil 10, Urdu 25. Three are wrong: Czech written "check" (Malayalam, Urdu)
  and "প্লান্টিতে", the model's spelling of "in the plant", written "planটিতে". Every clip has
  the same number of words in both runs. A first run of this check found one that did not:
  an Odia list entry wrote "Hong Kong", two words for one. Such entries were taken off the
  Odia and Bengali lists, and a test now refuses them.
* Against the FLEURS references, which write English words in the language's script, the
  word error of those clips is higher with the setting on: Punjabi 13.4% and 17.2%, Bengali
  12.4% and 18.5%, Odia 20.0% and 21.6%, Kannada 14.6% and 18.3%, Telugu 16.3% and 20.8%,
  Malayalam 17.5% and 23.0%, Tamil 19.8% and 21.4%, Urdu 14.8% and 16.8%. The speech is
  recognised the same; the words are written differently from the reference. This is why
  the setting is off by default.

**Cost.** The word table (45,683 English words) loads once when the engine starts with the
setting on: about 35 ms on the Linux machine the first tests ran on. A word then takes 1 to
5 microseconds on the test laptop: about 1 in Hindi, Gujarati, Marathi, Punjabi and Urdu, 2
to 3 in Bengali, Odia, Kannada, Telugu and Malayalam, and 4.5 in Tamil, whose letters have
the most readings.

Not measured: a live session with both engines and the setting on; conversational speech in
any language; recorded speech of the eight newer languages other than FLEURS clips.

## What it leaves, and gets wrong

* **Names.** The English word table has no names. A name that sounds like an English word
  and is not on a list becomes that word, in small letters: "मार्क" becomes "mark", Texas
  becomes "taxes". Names that sound like nothing else are left in the language's script.
* **Short English words** that are not on the list stay: "यू आर नॉट सपोज्ड टू डू एनीथिंग"
  becomes "you आर not supposed टू do anything". "आर" and "टू" are also Hindi syllables and
  letters' names, so they are not listed.
* **Fewer words change in Tamil and Bengali.** One Tamil letter stands for several sounds,
  so a Tamil word of three consonants is never read by sound and one of four only when it
  fits exactly: about 2 words in 100 change, against 4 to 7 elsewhere. Bengali is strict
  about words that do not fit exactly: "ডিসকাস" (discuss) stays.
* **Endings that are not in a language's table** leave the word as it is: Bengali
  "মিটিংয়ে" (in the meeting), Malayalam "മാനേജരെ" (the manager).
* **A native word with an ending that reads as an English word with that ending**:
  Kannada "ಹಾಲಿಗೆ" (to the milk) was written "hallಗೆ" until it was listed.
* **Odia words in -ର** can be an English word in -er or a noun and "of": "ପୋର୍ଟର" is
  "porter" or "of the port". The frequent ones are on the list; of the rest the English
  word in -er is written.
* **Urdu does not write short vowels**, so "سیٹنگ" is "sitting", "setting" and "seating".
  The most common English word is written.
* **Words the model spelled oddly** are not found: "कप्रोमाइज" for "compromise".
* **Words that sound the same**: "टेस्ट" is written "test" (it could be "taste"), "राइट"
  "right" (it could be "write").
* **Capitals** are written for a short list only: English, India, the days of the week,
  nationalities such as French and American, a few brand names.
* **Spelling** is American where the two differ (color, center, liter), because the
  pronunciation dictionary is.
* **Native words nobody has read** that sound like an English word: about 1 in 25 of the
  unreviewed changed words, as measured above. A word found wrong is fixed by adding one line
  to `data/latin/<code>.tsv`.
* **No native speaker has read the lists.** The words were read by the AI model that wrote
  the code. For Hindi, Gujarati and Marathi the recorded sessions and hand-written word
  lists stand beside that; for the other eight languages there is only the reading.

## Data

| Source | Used for | Licence |
|---|---|---|
| CMU Pronouncing Dictionary | the sound of each English word | BSD-style, © Carnegie Mellon University |
| SCOWL en_US Hunspell dictionary (2020.12.07) | which words, and which are forms with an ending | SCOWL licence, © Kevin Atkinson and others |
| wikipedia-word-frequency (enwiki 2023-04-13) | how common each word is | MIT, © Ilya Semenov |

The licence texts are in `crates/sd-asr/data/latin/`, and `english.tsv` is rebuilt with
`tools/testdata/build_english_words.py`. The vocabularies read for the lists come from the
language models, which are built from IndicCorp v2 (CC0). Lab scripts and the reference
implementation are in `target/eval/lid-lab/latin/` and, for the eight newer languages,
`target/eval/latin2/` (not in the repository).
