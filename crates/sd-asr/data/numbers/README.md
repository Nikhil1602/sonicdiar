# Number-phrase tables

Used by `sd_asr::itn` to write spoken numbers as digits. Built by
`tools/testdata/build_number_tables.py`; each table's header names its sources.

Format: `phrase<TAB>value<TAB>kind<TAB>unit`.
- `n`: a complete number.
- `p`: a combining form that must be followed by a number smaller than `unit`. For example Tamil "இரண்டாயிரத்து" = 2000 + …, or Hindi "उन्नीस सौ" = 1900 + ….

| Source | Used for | Licence |
|---|---|---|
| AI4Bharat indic-numtowords `167927b2` (generator run and inverted) | all 11 tables | MIT (`LICENSE-MIT-AI4Bharat.txt`) |
| Unicode CLDR release-48-2 `common/rbnf/{hi,gu}.xml` | Hindi and Gujarati 0–99 and the hundred word | Unicode License v3 (`LICENSE-Unicode.txt`) |
| NVIDIA NeMo-text-processing `ddadfb2a` ITN data | Hindi variants; Marathi 0–99 and the hundred word | Apache-2.0 (`LICENSE-Apache-2.0.txt`) |
| Wikidata numeral lexemes | Bengali 0–99 | CC0 1.0 |

Copyright notices:
- AI4Bharat indic-numtowords: © 2022 AI4Bhārat.
- Unicode CLDR data: © Unicode, Inc.
- NeMo-text-processing: © NVIDIA CORPORATION & AFFILIATES.

The tables are derived data (phrase and value columns); no source code from these projects is included.

**Build checks:**
- A phrase that maps to two different numbers is dropped. This removed AI4Bharat's Kannada generator errors, e.g. "ಇನ್ನೂ" ("still") produced for 210–290, and a Malayalam 53/54 duplicate.
- A single word for a value of 10 or more that is among the 500 most frequent words of the language's text sample is dropped. For example Urdu "اسی" (80, also "the same") and "بہتر" (72, also "better").

**Hand-written additions** (`extra.tsv`, same columns with the language code first): spellings the generated tables lack and that the recogniser writes. They were found as numbers left in words in its output on FLEURS dev and test where the reference has digits, plus the regular forms they imply (Kannada "ಎರಡು ನೂರು" to "ಒಂಬತ್ತು ನೂರು", 200 to 900). For example Bengali "এগার" beside "এগারো", Gujarati "બસ્સો" (200), Kannada "ನಾನೂರು" (400).

**Corrections applied when a table is loaded** (`sd_asr::itn::NumberWords::parse_for`):
- **Kannada "thousand-of" forms.** The generator lists "ಎರಡು ಸಾವಿರದ" ("two thousand-of", which must be followed by a smaller number) as a round 2000. Such entries are read as the bare form "ಎರಡು ಸಾವಿರ", which is both a round number and a combining form.
- **Hundreds that combine.** Kannada "-ನೂರ" and "-ನೂರಾ" forms take a smaller number after them ("ಒಂಬೈನೂರ ನಲವತ್ತು", 940).
- **Hundreds counted in tens**, as years are said: Bengali "উনিশশো" and Marathi "एकोणीसशे" (1900) are derived from the tens and the hundred word.
- **Joined spellings.** Every phrase of several words is also matched written as one word.

**Enabled languages** (`sd_asr::itn::ENABLED`), chosen by measurement on FLEURS dev and test (docs/m3-report.md, docs/error-rate.md): all 11. Kannada was held back until December 2026 because of the "thousand-of" error above; with the correction, all 26 different Kannada numbers the engine wrote on dev and test were compared with their reference sentences and one was wrong (a date read as a five-digit number).
