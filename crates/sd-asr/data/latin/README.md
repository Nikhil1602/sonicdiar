# English words written in Indian letters

Used by `sd_asr::latin` to write the English words of a sentence in any of the 11 Indian
languages in English letters ("बेसिकली" → "basically"). How it works and how it was measured:
docs/english-words.md.

## Files

| File | What it is |
|---|---|
| `english.tsv` | 45,683 English words: `word<TAB>rank<TAB>ending<TAB>keys`. `rank` 1 is the most frequent word; `ending` is 1 for a headword with an inflecting ending (plural, -ed, -ers, -est, -ions); `keys` are the word's sound keys, comma-separated, in the alphabet described in `latin.rs`. Built by `tools/testdata/build_english_words.py`. |
| `names.tsv` | 6,209 English names: `name<TAB>rank<TAB>keys`. A word that reads as one of them is left in its own letters ("टेक्सास" is not written "taxes"). `rank` is the place the name would have among the words of `english.tsv`. Built by the same script. |
| `hi.tsv`, `gu.tsv`, `mr.tsv`, `pa.tsv`, `bn.tsv`, `or.tsv`, `kn.tsv`, `te.tsv`, `ml.tsv`, `ta.tsv`, `ur.tsv` | The reviewed lists of one language. A line with one word: a native word or a name that sounds like an English word, never changed. A line with two (`word<TAB>english`): this spelling is always written so. The English side is one word without a space, so that the number of words never changes; it may carry the word's ending in the language's letters (`ବ୍ୟାଙ୍କର<TAB>bankର`). Lines starting with `#` are comments. |
| `expected.tsv` | Test data: `language<TAB>word<TAB>expected output` for about 4,400 words of the 11 languages (frequent words that change, words with endings, words that must not change, names that are left, and hand-written lists of everyday English words in their usual Hindi and Gujarati spelling). |

To correct a word, add a line to the language's list and run `cargo test -p sd-asr latin`.
If the change alters a line of `expected.tsv`, correct that line too.

## Sources of `english.tsv` and `names.tsv`

| Source | Used for | Licence |
|---|---|---|
| CMU Pronouncing Dictionary, `cmudict.dict` (github.com/cmusphinx/cmudict, as packaged in the PyPI package `cmudict` 1.1.3) | the pronunciation of each word, from which the keys are made | BSD-style (`LICENSE-CMUdict.txt`) |
| SCOWL en_US Hunspell dictionary 2020.12.07 (`index.dic` and `index.aff` of the npm package `dictionary-en` 4.0.0) | which words and names are included, and which words are forms with an ending | SCOWL and Ispell licences (`LICENSE-SCOWL.txt`) |
| IlyaSemenov/wikipedia-word-frequency, `results/enwiki-2023-04-13.txt` (commit `a8318eb3`) | the frequency rank | MIT (`LICENSE-wikipedia-word-frequency.txt`) |

Copyright notices:
- CMU Pronouncing Dictionary: © 1993–2015 Carnegie Mellon University.
- SCOWL: © 2000–2018 Kevin Atkinson, and the contributors named in `LICENSE-SCOWL.txt`.
- wikipedia-word-frequency: © 2015 Ilya Semenov.

`english.tsv` and `names.tsv` are derived data: the words and names, a rank, and keys
computed from the pronunciations. No source code from these projects is included.

Both are rebuilt with

    python tools/testdata/build_english_words.py cmudict.dict index.dic index.aff enwiki-2023-04-13.txt english.tsv names.tsv

and come out byte for byte as they are here.

A word is included when it is a lower-case entry of the SCOWL dictionary (or a form the
dictionary's affix rules produce), has a pronunciation, and occurs in the frequency list. A
short list of words written with a capital is added by the build script (English, India, the
days and months, some nationalities and brand names). Words of fewer than two consonants are
left out: they are never matched by sound.

A name is included when it is a headword the SCOWL dictionary writes with a capital, is
not an ordinary word as well ("Mark" is left out because "mark" is a word), is not an
abbreviation, has a pronunciation and occurs in the frequency list. Its rank is one more
than the number of words of the word list that are more frequent. 18 names that are rare
in India and read like an everyday word are left out (`NOT_NAMES` in the build script):
with them, "accident", "cruise", "burger" and "hormone" would not be written.

## The language lists

The lists were written for this project. They were made by reading the most frequent words
that the rules change in each language's vocabulary (the 200,000 most frequent words of the
text the language models are built from, IndicCorp v2, CC0), and by adding the everyday
English words whose spelling is too short to be matched by sound. The reading was done by
the AI model that wrote the code, not by native speakers of the languages.

| List | Native words | Fixed spellings |
|---|---|---|
| `hi.tsv` | 134 | 221 |
| `gu.tsv` | 105 | 201 |
| `mr.tsv` | 113 | 92 |
| `pa.tsv` | 81 | 339 |
| `bn.tsv` | 145 | 512 |
| `or.tsv` | 149 | 420 |
| `kn.tsv` | 28 | 295 |
| `te.tsv` | 30 | 204 |
| `ml.tsv` | 54 | 256 |
| `ta.tsv` | 141 | 650 |
| `ur.tsv` | 45 | 430 |
