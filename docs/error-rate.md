# Word error rate of the Indian languages

December 2026. Where IndicConformer's errors on the 11 Indian languages came from, what
changed, what was tried and dropped, and how to measure it again.

## Result

The mean word error rate of the 11 languages fell from 16.64% to 15.43% on the FLEURS test
set and from 15.97% to 14.35% on dev. The speech model is the same; the changes are in how
its output is searched and written.

| Language | Test, before | Test, now | Dev, before | Dev, now | Character error on test, before | now |
|---|---|---|---|---|---|---|
| Hindi | 6.7% | 6.8% | 8.9% | 8.7% | 2.9% | 2.9% |
| Punjabi | 11.0% | 11.3% | 10.2% | 10.0% | 3.8% | 3.9% |
| Bengali | 13.6% | 12.6% | 13.6% | 12.3% | 3.7% | 2.8% |
| Kannada | 14.9% | 12.9% | 17.4% | 13.3% | 3.9% | 2.8% |
| Urdu | 14.8% | 14.8% | 13.7% | 13.6% | 5.0% | 5.1% |
| Gujarati | 16.8% | 16.0% | 15.5% | 14.0% | 5.1% | 3.8% |
| Marathi | 18.2% | 16.5% | 15.6% | 14.6% | 5.4% | 4.7% |
| Malayalam | 20.3% | 16.8% | 24.5% | 17.9% | 4.4% | 3.3% |
| Odia | 17.7% | 17.2% | 17.8% | 16.7% | 4.9% | 4.4% |
| Telugu | 18.6% | 17.8% | 18.2% | 17.5% | 4.5% | 4.4% |
| Tamil | 30.3% | 27.1% | 20.4% | 19.3% | 14.6% | 12.4% |
| Mean | 16.64% | 15.43% | 15.97% | 14.35% | 5.3% | 4.6% |

"Before" is the committed code of 30 December 2026, run on the same machine.

- **The change on test is −1.20 points, with a 95% interval of −1.52 to −0.88** (paired
  bootstrap over the clips). On dev it is −1.62 points (−2.02 to −1.21).
- **Malayalam, Kannada, Tamil and Marathi gained most.** They are the four languages with
  the most words outside the word list, and Kannada wrote no number as digits before.
- **Hindi, Urdu and Punjabi did not move** (0.3 points or less either way, which is noise).
  About 98% of their words are in the word list, and their numbers were already digits.
- **It is not only the numbers.** On the clips whose reference has no digits, the mean fell
  from 14.63% to 13.98% on test and from 14.26% to 13.40% on dev.
- **Against the figures published in October** (16.72% on test and 16.05% on dev,
  docs/m3-report.md) the change is −1.29 and −1.69 points. The committed code already scored
  0.08 points below those figures on both sets: its text differs from the text saved in
  October in 18 of the 1,100 test clips, by where a word is joined. The decoding code has
  not changed since October, and the cause was not traced.

What each step gave, as the mean of the 11 languages:

| Step | Dev | Test |
|---|---|---|
| Before | 15.97% | 16.64% |
| Number rules | 15.28% | 16.01% |
| One spelling of Malayalam "nta" | 15.20% | 15.97% |
| Letter model, with the weights chosen for it | 14.35% | 15.43% |

On test the first two steps together are −0.66 points (95% interval −0.86 to −0.49) and the
letter model is −0.54 points (−0.81 to −0.27). On dev they are −0.77 points (−1.06 to −0.53)
and −0.85 points (−1.13 to −0.56). The second row is the text of the first with the new
number rules applied; the third is the engine run with `--lm-letters 0`.

## How it was measured

- **Same data and scoring as in October** (docs/m3-report.md): FLEURS, the first 100 clips per
  language of the test and dev sets, and the lenient word error rate of
  `sd_asr::metrics::normalize_lenient`. The scoring rule was not touched, so every point of
  the reduction is a change in the text the engine writes.
- **Choices on dev, the result on test.** The five search weights and the size of the letter
  model were chosen on dev. Test was run to confirm them.
- **The number rules are not blind to test.** As in October, they were written from lists of
  numbers left in words in both sets. Each rule is a rule of the language (an ending, a
  spelling). The clips they change were counted, and those that got worse were read (see
  Numbers below).
- **100 clips per language is a small sample.** For one language a difference under about
  0.5 points is noise. The mean of 11 languages is steadier; the interval above says how much.
- **Experiments ran on saved encoder output.** The encoder was run once per clip and its
  frames saved; the engine's own beam search then decoded every setting in about a second
  per 100 clips. The "now" figures in the Result tables are from the engine itself
  (`sdctl asr eval`), which gave the same numbers (test mean 15.43% in both).
- **"Before" is the committed code, not the October figures.** Its text for every clip was
  rebuilt from the saved encoder output with the committed number rules. A run of the
  committed engine made before any change gave the same strict word error rate for every
  language on both sets.

## Where the errors were

### By kind

Every word error of the output before this work, on dev and test (2,200 clips, 42,900
reference words), was sorted by what differs:

| What differs | Share of all words | Share of the errors |
|---|---|---|
| One or two letters of the word | 5.5% | 35% |
| The same letters, joined or split differently | 2.7% | 17% |
| One sign (a vowel length, a nasal mark) | 2.3% | 15% |
| A number written differently | 2.2% | 14% |
| A different word | 1.9% | 12% |
| The reference is in English letters | 0.6% | 4% |
| Words added or left out | 0.4% | 3% |
| All | 15.6% | |

(All words pooled, so the total differs from the mean of the languages.)

Two things stand out. Numbers were a seventh of all errors. And a third of all errors are
one or two letters off, which is where a model of letter sequences can help.

### Words the word model does not know

The word model knows 200,000 words per language. A word outside that list can only be scored
as "unknown", whatever its letters are.

| Language | Words outside the list | Of those, wrong before | Of the words in the list, wrong before |
|---|---|---|---|
| Malayalam | 19.7% | 40% | 12.9% |
| Kannada | 11.2% | 40% | 7.9% |
| Tamil | 10.7% | 58% | 12.9% |
| Marathi | 8.2% | 56% | 10.2% |
| Telugu | 6.8% | 54% | 10.8% |
| Odia | 5.3% | 74% | 10.5% |
| Gujarati | 5.1% | 60% | 10.8% |
| Bengali | 4.0% | 70% | 8.0% |
| Urdu | 2.3% | 89% | 10.2% |
| Punjabi | 2.0% | 81% | 8.0% |
| Hindi | 1.6% | 72% | 5.5% |
| All | 6.2% | 56% | 9.5% |

(Reference words of dev and test, without those in digits or English letters.)

One word in five of Malayalam, and one in nine of Kannada and Tamil, is outside the list.
Words outside the list were wrong more than half the time, against one time in ten for words
in the list. Lists of 500,000 and a million words were tried in October and did not help
(docs/m3-report.md).

### Numbers

Numbers were already written as digits in 10 languages. What was left in words:

- **A case ending on the number word.** Gujarati "સાડત્રીસમાં" ("in 37"), Kannada
  "ಅರವತ್ತರಲ್ಲಿ", Tamil "பதினேழில்", Telugu "ఇరవైలో". The tables list bare numbers only.
- **Spellings the tables lack.** Tamil as spoken ("தொன்னூத்தி" for "தொண்ணூற்று"), the
  Malayalam glide in a joined number ("എഴുപത്തിയെട്ട്"), numbers written as one word
  ("પાંચસો"), Bengali "এগার" beside "এগারো".
- **Kannada had no digits at all.** Its generated table lists the "thousand-of" form
  ("ಎರಡು ಸಾವಿರದ", which must be followed by a smaller number) as a round 2000, so it wrote
  wrong values and was left off in October.
- **Two numbers side by side** ("chapters eleven, twelve") were left as words on purpose,
  as an unclear run.

### One Malayalam conjunct, two encodings

Malayalam "nta" can be stored as "ന്റ" (na, virama, rra) or as "ൻ്റ" (chillu n, virama,
rra). They look the same on screen. The speech model writes both, about equally often. The
FLEURS references use the second in 69 of 85 cases, and the training text of the word model
uses the first in 98%. A word with the "wrong" one counted as an error.

### What the reference text itself does

Some errors are not the recogniser's to fix, because the reference is not consistent:

- **Words in English letters.** 2.4% of the Telugu reference words on dev are written in
  Latin letters ("Fairmont", "Holocaust", "backwoods"); the model writes them in Telugu
  script. Over all languages it is 0.4% of the reference words, and the errors on them are
  0.6% of all words.
- **Two accepted spellings.** The Urdu references write "لیے" 20 times and "لئے" 14 times;
  the Punjabi ones "ਉਹਨਾਂ" 19 times and "ਉਨ੍ਹਾਂ" 3 times; Bengali "হল" and "হলো" 7 and 4
  times. Whichever the engine writes, it is wrong part of the time.
- **Numbers.** The references write "18" in one sentence and "eighteen" in the next. All 11
  clips that the new number rules made worse are correct numbers where the reference spells
  the word out.
- **Joined and split words** differ from the reference in both directions: the output
  before this work joined 1.4% of the words that the reference writes apart and split 1.2%
  the other way. Gujarati, Marathi and Hindi leaned to joining, Urdu and Punjabi to
  splitting.
- **Tamil test** has 4 clips with the sentence read several times (docs/m3-report.md); every
  extra reading counts as an error. Without those 4 clips Tamil is 19.6% now, and was 23.3%
  before.

### Long clips

| Clip length | Clips (dev and test) | Before | Now |
|---|---|---|---|
| under 10 s | 825 | 13.5% | 12.9% |
| 10 to 15 s | 882 | 15.5% | 14.1% |
| 15 to 20 s | 349 | 15.7% | 14.7% |
| 20 to 25 s | 95 | 17.7% | 15.8% |
| 25 s and more | 49 | 29.5% | 25.9% |

The error rate rises with the length of the clip. Three of the four Tamil clips with
repeated readings are in the last row. Cutting long clips at pauses before recognition was
tried and made it worse (see below).

## What changed

### 1. A letter model beside the word model

`sd_asr::letters` is an n-gram model over letters instead of words: the probability of the
next letter given the five before it, the space between words included. It is built from the
same text as the word model, in 20 to 30 seconds per language.

- **What it adds.** For a word outside the word list, the word model has one flat penalty.
  The letter model tells a plausible form from an implausible one letter by letter, and it has
  an opinion on where a word ends.
- **In the search.** The beam search scores every letter of a piece as the piece is added:
  `0.2 × (ln P(letter | letters before) + 1)`. With it the word model weighs half as much
  (0.1 instead of 0.2), the bonus per word is 0.25 instead of 0.5, and an unknown word costs 2
  instead of 5.
- **The text is rewritten first.** The training text mixes encodings the speech model never
  writes (zero-width joiners, the older spelling of Malayalam chillu letters, which is 62% of
  the chillus in that text). `letters::model_letters` rewrites it into the model's letters
  before counting.
- **Without the file.** A language that has a word model and no `<code>.letters.bin` is
  searched with the October weights, and the SDK warns at start. The new weights without a
  letter model would be 0.5 points worse than the October weights (dev, 15.67% against
  15.20%).

Measured on dev, where it was chosen (mean of 11 languages, numbers as digits included):

| Setting | Dev |
|---|---|
| Word model alone, October weights | 15.20% |
| Letter model, 6 letters, 35 MB per language on average (adopted) | 14.35% |
| Letter model, 8 letters, 115 MB per language | 14.29% |

Where it helps, on dev and test together (before against now, so the number rules are in it
too):

| Language | Words outside the list: wrong before | now | Words in the list: wrong before | now |
|---|---|---|---|---|
| Malayalam | 40% | 29% | 12.9% | 11.1% |
| Kannada | 40% | 32% | 7.9% | 7.4% |
| Tamil | 58% | 47% | 12.9% | 13.1% |
| Marathi | 56% | 50% | 10.2% | 9.6% |
| Telugu | 54% | 48% | 10.8% | 10.8% |
| All 11 | 56% | 48% | 9.5% | 9.3% |

### 2. Numbers

`sd_asr::itn`, with hand-written additions in `crates/sd-asr/data/numbers/extra.tsv`:

- **Endings.** A number word may carry an ending of its language, which is kept with the
  digits: "સાડત્રીસમાં" becomes "37માં", "ಅರವತ್ತರಲ್ಲಿ" becomes "60ರಲ್ಲಿ", "பதினேழில்" becomes
  "17 இல்". Eight languages have a list of endings. In a number of one or two words, the
  word with the ending must keep three letters or more without it, so that Gujarati "સોના"
  (gold) does not become "100ના".
- **Spellings.** Spoken Tamil forms, the Malayalam glide, one-word spellings of every phrase,
  and a few variants per language.
- **Kannada is on.** The "thousand-of" entries are read as what they are when the table is
  loaded. All 26 different numbers the engine then wrote for Kannada on dev and test were
  compared with their reference sentences; one was wrong (a date, "the 15th, 1940", read as
  15940).
- **Complete numbers side by side are written one by one**: "এগারো বারো" becomes "11 12".
  The run still stays in words when a number word is left over, or when a bare unit follows a
  number ("एक हज़ार तेरह सौ" would have become "1013 100").

Checked against the output before this work on both sets: the new rules change 144 clips,
116 for the better, 17 with the same number of errors and 11 for the worse. Those 11 are the
correct numbers described above.

### 3. Malayalam "ന്റ"

The engine now writes "ൻ്റ" always, the sequence the Unicode Standard gives for this
conjunct. On dev this took Malayalam from 25.4% to 24.5% before numbers.

## Tried and not adopted

| Idea | Measured | Verdict |
|---|---|---|
| Rescore the 4 best hypotheses with the model's second decoder (RNN-T) | Dev mean 16.6% to 16.3% before the number rules and without the letter model; with the letter model, 0.17 points on Malayalam, Tamil and Telugu | Costs a decoder pass per hypothesis for a gain inside the noise |
| Rebuild the word models on text rewritten into the model's letters (a quarter of the Malayalam word list has letters the model cannot write) | Malayalam dev 24.53% against 24.60%, test 20.81% against 20.26%; Kannada, Telugu, Odia the same within 0.3 | No gain; the word models are unchanged |
| Cut clips longer than 15 s at pauses | Bengali, Gujarati, Hindi, Kannada dev 13.85% to 14.24% | Worse |
| Split or join words by the word list after recognition | Splitting: dev 15.35% to 16.90%; joining: no change | Worse |
| Tamil rules for doubling a consonant between words | Written Tamil itself doubles in 30 to 50% of the places a rule would | No rule fits |
| Four times more text for the letter model (Tamil, Marathi) | Tamil dev 18.0% to 19.0%, test 26.8% both; Marathi unchanged | No gain |
| A wider or narrower beam (64, 16 instead of 32) | Dev 14.35% and 14.40% against 14.35% | No gain |
| Weights per language | Differences within the noise of 100 clips | One setting for all |
| Ordinals as digits ("ग्यारहवीं" as "11वीं") | The references write both | No gain |
| Digits from 2 or from 1 instead of from 10 | Worse on dev and test | Stays at 10 |

## What is left

The same sorting, on the output of the engine now:

| What differs | Before | Now |
|---|---|---|
| One or two letters of the word | 5.5% | 5.2% |
| The same letters, joined or split differently | 2.7% | 2.7% |
| One sign (a vowel length, a nasal mark) | 2.3% | 2.3% |
| A number written differently | 2.2% | 1.3% |
| A different word | 1.9% | 1.8% |
| The reference is in English letters | 0.6% | 0.6% |
| Words added or left out | 0.4% | 0.5% |
| All (share of all words) | 15.6% | 14.4% |

- **Reference style** (Latin letters, numbers in words, two spellings, joined words) is a
  floor that no change to the engine removes. It cannot be separated exactly from real
  errors, because a one-letter difference can be either.
- **Words outside the word list are still wrong 48% of the time.** This is the largest piece
  that a better model of the language could still reach. An application that knows the
  session's names and terms can list them, which leaves 18% wrong
  ([custom-words.md](custom-words.md)).
- **Recorded sessions were replayed, not scored.** Seven recorded sessions (22 minutes, 68
  lines in Indian languages) were replayed through the engine with the letter models and
  with the word models alone. The lines, their times, speakers and languages are the same;
  the text differs in 31 lines. There is no reference text for them. Read side by side,
  three words with a doubled vowel sign are now written properly, and one Gujarati sentence
  lost the English term "ક્વોન્ટમ" (quantum) twice.
- **English terms are not lost in general.** The Hindi, Gujarati and Marathi test references
  have 283 English words in the language's letters, as `sd_asr::latin` recognises them. The
  search with the letter model writes 208 of them right, and so does the search with the
  word model alone (dev: 218 and 219 of 292). In the replayed sessions both wrote the same
  14 English words in Hindi, and in Gujarati the only one lost is "ક્વોન્ટમ" in that sentence.
- **That sentence is a word left out at the margin.** Cut from the recording and decoded
  outside the session, a slightly larger word bonus or letter bonus brings the word back,
  and no such setting is better on both dev and test than the one in use (dev 14.35% to
  14.43%, test 15.43% to 15.53%). The engine does not lean towards leaving words out: it
  writes 99.6% of the reference's number of words on dev and 100.2% on test. A list of the
  session's terms brings the word back ([custom-words.md](custom-words.md)).
- **Joined words.** Gujarati, Odia and Telugu now join more words than before (Gujarati 3.0%
  of its words, from 2.4%). A larger bonus per word was tried for Gujarati and Odia and did
  not lower their error rate on dev.
- **A better speech model** is the other lever: fine-tuning IndicConformer, or a larger
  model. Neither can be done on this laptop (no training setup, 4 GB of graphics memory).

## Cost

- **Disk.** The 11 letter models take 383 MB (20 to 45 MB each), beside 768 MB of word
  models.
- **Speed.** On the CPU the engine ran the 1,100 test clips in 872 s with the letter models
  and 861 s without (0.063 and 0.062 of real time), and the dev clips in 799 s and 779 s. That
  is 1 to 3% slower.
- **Memory.** A letter model is loaded when its language is first used, and holds between
  its file size and 1.7 times that. The peak memory of a run over Hindi clips rose from
  2,572 MB to 2,590 MB.
- **First use of a language.** Loading the letter model takes 25 to 60 ms, after 130 to
  250 ms for the word model.
- **Building.** 20 to 30 s per language, from the text the word model is built from.

## Measure it again

The letter models, once per language (`bn gu hi kn ml mr pa ta te or ur`):

```bash
cargo run --release -p sdctl -- asr letters-build --corpus bench/data/indiccorp/hi.txt --out models/lm/hi.letters.bin
```

The result tables (test, then dev with `--data bench/data/fleurs-dev`):

```bash
cargo run --release -p sdctl -- asr eval --indic models/indicconformer/assets --indic-lm models/lm --langs bn,gu,hi,kn,ml,mr,pa,ta,te,or,ur --out target/eval/indic-test.tsv
```

```bash
cargo run --release -p sdctl -- asr score target/eval/indic-test.tsv
```

Without the letter model, add `--lm-letters 0` to the first command. To tune the weights on
dev for one language:

```bash
cargo run --release -p sdctl -- asr tune-lm --langs ml --letters 0,0.1,0.2,0.3
```
