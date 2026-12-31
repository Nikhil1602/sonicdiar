# English words written in Indian letters

Used by `sd_asr::latin` to write the English words of a sentence in any of the 11 Indian
languages in English letters ("बेसिकली" → "basically"). How it works and how it was measured:
docs/english-words.md.

## Files

| File | What it is |
|---|---|
| `english.tsv` | 45,683 English words: `word<TAB>rank<TAB>ending<TAB>keys`. `rank` 1 is the most frequent word; `ending` is 1 for a headword with an inflecting ending (plural, -ed, -ers, -est, -ions); `keys` are the word's sound keys, comma-separated, in the alphabet described in `latin.rs`. Built by `tools/testdata/build_english_words.py`. |
| `hi.tsv`, `gu.tsv`, `mr.tsv`, `pa.tsv`, `bn.tsv`, `or.tsv`, `kn.tsv`, `te.tsv`, `ml.tsv`, `ta.tsv`, `ur.tsv` | The reviewed lists of one language. A line with one word: a native word or a name that sounds like an English word, never changed. A line with two (`word<TAB>english`): this spelling is always written so. The English side is one word without a space, so that the number of words never changes; it may carry the word's ending in the language's letters (`ବ୍ୟାଙ୍କର<TAB>bankର`). Lines starting with `#` are comments. |
| `expected.tsv` | Test data: `language<TAB>word<TAB>expected output` for about 4,200 words of the 11 languages (frequent words that change, words with endings, words that must not change, and hand-written lists of everyday English words in their usual Hindi and Gujarati spelling). |

To correct a word, add a line to the language's list and run `cargo test -p sd-asr latin`.
If the change alters a line of `expected.tsv`, correct that line too.

## Sources of `english.tsv`

| Source | Used for | Licence |
|---|---|---|
| CMU Pronouncing Dictionary, `cmudict.dict` (github.com/cmusphinx/cmudict, as packaged in the PyPI package `cmudict` 1.1.3) | the pronunciation of each word, from which the keys are made | BSD-style (`LICENSE-CMUdict.txt`) |
| SCOWL en_US Hunspell dictionary 2020.12.07 (`index.dic` and `index.aff` of the npm package `dictionary-en` 4.0.0) | which words are included, and which are forms with an ending | SCOWL and Ispell licences (`LICENSE-SCOWL.txt`) |
| IlyaSemenov/wikipedia-word-frequency, `results/enwiki-2023-04-13.txt` (commit `a8318eb3`) | the frequency rank | MIT (`LICENSE-wikipedia-word-frequency.txt`) |

Copyright notices:
- CMU Pronouncing Dictionary: © 1993–2015 Carnegie Mellon University.
- SCOWL: © 2000–2018 Kevin Atkinson, and the contributors named in `LICENSE-SCOWL.txt`.
- wikipedia-word-frequency: © 2015 Ilya Semenov.

`english.tsv` is derived data: the word list, a rank, and keys computed from the
pronunciations. No source code from these projects is included.

A word is included when it is a lower-case entry of the SCOWL dictionary (or a form the
dictionary's affix rules produce), has a pronunciation, and occurs in the frequency list. A
short list of words written with a capital is added by the build script (English, India, the
days and months, some nationalities and brand names). Words of fewer than two consonants are
left out: they are never matched by sound.

## The language lists

The lists were written for this project. They were made by reading the most frequent words
that the rules change in each language's vocabulary (the 200,000 most frequent words of the
text the language models are built from, IndicCorp v2, CC0), and by adding the everyday
English words whose spelling is too short to be matched by sound. The reading was done by
the AI model that wrote the code, not by native speakers of the languages.

| List | Native words | Fixed spellings |
|---|---|---|
| `hi.tsv` | 128 | 216 |
| `gu.tsv` | 100 | 196 |
| `mr.tsv` | 109 | 88 |
| `pa.tsv` | 80 | 325 |
| `bn.tsv` | 143 | 507 |
| `or.tsv` | 147 | 419 |
| `kn.tsv` | 27 | 292 |
| `te.tsv` | 28 | 198 |
| `ml.tsv` | 53 | 255 |
| `ta.tsv` | 137 | 645 |
| `ur.tsv` | 42 | 415 |
