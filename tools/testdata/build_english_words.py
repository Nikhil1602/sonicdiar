"""Builds crates/sd-asr/data/latin/english.tsv, the English words that sd_asr::latin can recognise when
they are written in the letters of an Indian language, and names.tsv, the names it leaves as they are.

One line per word: word, rank (1 = most frequent), 1 if it is a headword with an inflecting ending
(plural, -ed, -ers, -est, -ions), and its sound keys in the alphabet of sd_asr::latin, written the
way the word is said and spelled in India (so "class" also has a long a, "new" also has a y).

Sources (see crates/sd-asr/data/latin/README.md for the licences):
  * CMU Pronouncing Dictionary, file cmudict.dict (github.com/cmusphinx/cmudict)   - sounds
  * SCOWL en_US Hunspell dictionary 2020.12.07, index.dic and index.aff of the npm
    package dictionary-en 4.0.0                                                     - which words, endings
  * IlyaSemenov/wikipedia-word-frequency, results/enwiki-2023-04-13.txt             - frequency rank

names.tsv has one line per name: name, rank, sound keys. A name is a headword the dictionary writes with
a capital ("Texas", "Gordon") that is no ordinary word as well ("Mark" is not in it, "mark" is a word).
Its rank is the one it would have among the words, so that a word and a name are compared like two
words. A word that reads as a name is left in its own letters: without the names, "टेक्सास" was "taxes".

usage: build_english_words.py <cmudict.dict> <index.dic> <index.aff> <enwiki counts> <english.tsv> [<names.tsv>]
"""
import bisect, re, sys, itertools

CONS = {'B': 'b', 'CH': 'c', 'D': 'D', 'DH': 'X', 'F': 'f', 'G': 'g', 'HH': 'h', 'JH': 'j', 'K': 'k', 'L': 'l', 'M': 'm',
        'N': 'n', 'P': 'p', 'R': 'r', 'S': 's', 'SH': 'S', 'T': 'T', 'TH': 'Q', 'V': 'v', 'W': 'v', 'Y': 'y', 'ZH': 'Z', 'Z': 'z'}
# words written with a capital that people say in the middle of a Hindi or Gujarati sentence
CAPITAL = {w.lower(): w for w in ('English Hindi India Indian Monday Tuesday Wednesday Thursday Friday Saturday Sunday '
           'January February March April May June July August September October November December Google Facebook '
           'YouTube Microsoft Windows Android Internet French German American British Chinese Japanese Russian '
           'European Australian Christmas').split()}
CAPITAL.pop('march'); CAPITAL.pop('may'); CAPITAL.pop('internet'); CAPITAL.pop('windows')
# said the Indian way, which the dictionary's American sounds miss
EXTRA = {'police': ['pulis'], 'from': ['frOm'], 'tomorrow': ['TumAro', 'TumOro'], 'together': ['TugeXar'],
         'engineer': ['injIniar', 'injiniar', 'enjIniar'], 'material': ['maTerial', 'maTIrial', 'meTIrial'],
         'schedule': ['SeDyUl', 'SeDUl'], 'record': ['rikOrD', 'rikArD', 'rekOrD'], 'real': ['rial'], 'really': ['rialI'],
         'question': ['kveScan', 'kvescan'], 'suggestion': ['sajeSan', 'sajeScan'], 'video': ['vIDio'],
         'restaurant': ['resTorenT', 'resTorxnT', 'resTOrenT', 'resTOrxnT'], 'hotel': ['hoTal'], 'position': ['pozISxn']}


VOWEL_PHONES = {'AA', 'AE', 'AH', 'AO', 'AW', 'AY', 'EH', 'ER', 'EY', 'IH', 'IY', 'OW', 'OY', 'UH', 'UW'}


def last_is(b, i):
    return i == len(b) - 1


def bare(p):
    return re.sub(r'\d', '', p)


def indian(word, phones):
    """Pronunciations the way the word is said in India where the dictionary only has the American one."""
    out = [phones]
    b = [bare(p) for p in phones]
    if word.endswith('ile') and len(b) >= 2 and b[-1] == 'L' and b[-2] in ('AH', 'IH'):          # mobile, hostile, missile
        out = [phones[:-2] + ['AY1', 'L']]
    for i in range(len(b) - 2):                                                                  # actually, usually: -ua-
        if phones[i] == 'AH0' and b[i + 1] == 'W' and b[i + 2] in VOWEL_PHONES:
            out.append(phones[:i] + ['UW0'] + phones[i + 2:])
    if word.endswith('man') and phones[-3:] == ['M', 'AH0', 'N']:                                # chairman, salesman
        out.append(phones[:-2] + ['AE2', 'N'])
    if re.search(r'i[sz]ation', word):                                                           # organization
        for i in range(len(b) - 4):
            if b[i] in ('AH', 'IH') and b[i + 1] == 'Z' and b[i + 2] == 'EY' and b[i + 3] == 'SH':
                out.append(phones[:i] + ['AY2'] + phones[i + 1:])
    return out


def spelled(word, b):
    """For each vowel sound, the vowel letters that spell it - when the word has as many vowel-letter groups as vowel
    sounds (a silent final e aside); otherwise {}. Indian spellings follow the English letters for weak vowels."""
    groups = [(m.start(), m.group()) for m in re.finditer(r'[aeiou]+|y(?![aeiou])', word)]
    groups = [g for g in groups if not (g[1] == 'y' and g[0] == 0)]
    sounds = [i for i, p in enumerate(b) if p in VOWEL_PHONES]
    if groups and len(groups) == len(sounds) + 1 and groups[-1][1] == 'e' and word.endswith('e') and b[-1] not in VOWEL_PHONES:
        groups = groups[:-1]
    if len(groups) != len(sounds):
        return {}
    return {i: g[1] for i, g in zip(sounds, groups)}


def written_e(word, b, i):
    """The weak last vowel of "message", "private", "market", "payment" is written as a full e."""
    rest = b[i + 1:]
    return ((rest == ['JH'] and word.endswith('age')) or (rest == ['T'] and re.search(r'(ate|et)$', word))
            or (rest == ['S'] and re.search(r'(ace|ase)$', word)) or (rest == ['N', 'T'] and word.endswith('ment')))


def keys(word, phones):
    alts = []
    n = len(phones)
    b = [bare(p) for p in phones]
    has_o, has_a = 'o' in word, 'a' in word
    letters = spelled(word, b)
    YOD = ('T', 'D', 'N', 'S', 'Z', 'SH', 'TH', 'L', 'CH', 'JH')
    for i, raw in enumerate(phones):
        p = b[i]
        stress = raw[-1] if raw[-1].isdigit() else ''
        last = i == n - 1
        nxt = b[i + 1] if not last else None
        nxt2 = b[i + 2] if i + 2 < n else None
        prev = b[i - 1] if i else None
        if p == 'Y':
            # "senior", "million": written with a full i
            weak = nxt in ('AH', 'ER') and phones[i + 1][-1] == '0'
            alts.append(['y', 'I', 'i'] if weak and prev in CONS else ['y'])
        elif p == 'G' and nxt == 'Z' and 'x' in word: alts.append(['g', 'k'])      # "exactly": Gujarati writes kz
        elif p in CONS: alts.append([CONS[p]])
        elif p == 'NG': alts.append(['n'] if nxt in ('K', 'G') else ['ng'])
        elif p == 'AA':
            if nxt == 'R': alts.append(['A'])
            elif prev == 'W': alts.append(['O', 'A'])                              # quality, want, watch
            else: alts.append(['A'] if has_a and not has_o else (['O'] if has_o and not has_a else ['O', 'A']))
        elif p == 'AE':
            # "class", "staff", "dance", "example": said and written with a long a
            bath = (nxt in ('S', 'F', 'TH') or (nxt == 'N' and nxt2 in ('S', 'T', 'CH')) or (nxt == 'M' and nxt2 == 'P')
                    or (nxt == 'N' and nxt2 == 'D' and re.search(r'mand|^brand', word))
                    or (nxt == 'M' and last_is(b, i + 1) and re.search(r'gram$|^exam$', word)))
            alts.append(['E', 'A'] if bath else ['E'])
        elif p == 'AH':
            if last and stress == '0': alts.append(['A'])
            elif stress == '0':
                v = ['x']
                if written_e(word, b, i) or letters.get(i) == 'e': v.append('e')
                if letters.get(i) == 'o': v.append('o')
                if letters.get(i) == 'i': v.append('i')
                if letters.get(i) == 'u': v += ['u', 'yu'] if prev in YOD else ['u']
                alts.append(v)
            else: alts.append(['a'])
        elif p == 'AO':
            if nxt == 'R': alts.append(['O', 'o'] if has_o else ['A', 'O'])
            else: alts.append(['O'])
        elif p == 'AW': alts.append(['Au'])
        elif p == 'AY': alts.append(['Ai'])
        elif p in ('EH', 'EY'): alts.append(['e'])
        elif p == 'ER': alts.append(['xr'] if stress == '0' else ['ar'])
        elif p == 'IH':
            first_vowel = not any(q in VOWEL_PHONES for q in b[:i])
            if stress == '0': alts.append(['q', 'e'] if (first_vowel and word[0] == 'e') or written_e(word, b, i) or letters.get(i) == 'e' else ['q'])
            else: alts.append(['i'])
        elif p == 'IY':
            if nxt in VOWEL_PHONES: alts.append(['i'])                             # media, idea: short before a vowel
            elif word.startswith('re') and not any(q in VOWEL_PHONES for q in b[:i]): alts.append(['I', 'i'])   # review, refund
            else: alts.append(['I'])
        elif p == 'OW': alts.append(['o'])
        elif p == 'OY': alts.append(['Oi'])
        elif p == 'UH': alts.append(['u'])
        elif p == 'UW':
            # "new", "tube", "duty", "issue": said with a y in India
            yod = prev in YOD and re.search(r'ew|u', word) and 'oo' not in word and 'ou' not in word
            if stress != '1' and nxt in VOWEL_PHONES: alts.append(['u', 'yu'] if yod else ['u'])
            else: alts.append(['U', 'yU'] if yod else ['U'])
        else: return set()
    return {''.join(c) for c in itertools.islice(itertools.product(*alts), 48)}


def consonants(key):
    return sum(ch not in 'aAiIuUeEoOxq' for ch in key)


INFLECTION = set('SDZTX')            # plural, -ed, -ers, -est, -ions


def affixes(path):
    """Hunspell affix rules: flag -> (kind, cross, [(strip, add, condition)])."""
    rules = {}
    for line in open(path, encoding='utf-8'):
        p = line.split()
        if len(p) < 4 or p[0] not in ('PFX', 'SFX'): continue
        if len(p) == 4 and p[2] in 'YN' and p[3].isdigit():
            rules[p[1]] = (p[0], p[2] == 'Y', [])
        elif p[1] in rules:
            strip = '' if p[2] == '0' else p[2]
            add = p[3].split('/')[0]
            cond = p[4] if len(p) > 4 else '.'
            rules[p[1]][2].append((strip, '' if add == '0' else add, cond))
    return rules


def expand(dic, aff):
    """Every word form of the dictionary -> 0 for a headword, 1 for a form with an inflecting ending."""
    rules = affixes(aff)
    forms = {}

    def put(w, derived):
        if w.isalpha() and (w.islower() or w.lower() in CAPITAL):
            w = w.lower()
            forms[w] = min(forms.get(w, 9), derived)

    for line in open(dic, encoding='utf-8').read().splitlines()[1:]:
        word, _, flags = line.partition('/')
        flags = flags.split()[0] if flags else ''
        put(word, 0)
        prefixed = [word]
        for f in flags:
            kind, cross, rs = rules.get(f, ('', False, []))
            if kind != 'PFX': continue
            for strip, add, cond in rs:
                if word.startswith(strip) and re.match(cond, word):
                    pw = add + word[len(strip):]
                    put(pw, 0)
                    if cross: prefixed.append(pw)
        for f in flags:
            kind, cross, rs = rules.get(f, ('', False, []))
            if kind != 'SFX': continue
            for strip, add, cond in rs:
                for base in (prefixed if cross else prefixed[:1]):
                    if base.endswith(strip) and re.search('(?:' + cond + ')$', base):
                        put(base[:len(base) - len(strip)] + add, 1 if f in INFLECTION else 0)
    for w, d in list(forms.items()):                 # "trained", "based": listed on their own, still an ending
        if d == 0 and w.endswith('ed') and (w[:-2] in forms or w[:-1] in forms):
            forms[w] = 1
    return forms


def pronunciations(path):
    """word -> its pronunciations, from cmudict.dict ("word(2) P R OW ..." are variants; "#" starts a comment)."""
    out = {}
    for line in open(path, encoding='utf-8'):
        p = line.split('#')[0].split()
        if len(p) > 1:
            out.setdefault(re.sub(r'\(\d+\)$', '', p[0]), []).append(p[1:])
    return out


# Names the table leaves out. They are rare in India and are read like an everyday English word that is common
# there ("burger", "accident", "miles"); with the name in the table that word would no longer be written.
# "Puerto" is no name by itself, and the pronouncing dictionary reads it as "porter".
# Names that are rare in India and read like an everyday word that is common there: with them in the
# table "porter", "accident", "cruise", "burger" and "hormone" would be left in the language's letters
# in some of the languages. The dictionary gives "Puerto" the sound of "porter".
NOT_NAMES = set('Puerto Occident Cruz Berger Sargent Harmon Styx Lerner Lauder Mellon Myles Hades Czechs Kleenex Tran '
                'Merritt Gaines Pauling'.split())


def is_name(word):
    """A dictionary entry written with a capital that is not an abbreviation read letter by letter ("NASA")."""
    return word.isascii() and word.isalpha() and word[0].isupper() and not (word.isupper() and len(word) > 1)


def name_rows(dic, forms, prons, count, common):
    """The dictionary's names that are no ordinary word as well ("Texas", not "Mark"): (rank, name, keys).
    The rank is the one the name would have among the words: 1 + the words that are more frequent."""
    rows, seen = [], set()
    for line in open(dic, encoding='utf-8').read().splitlines()[1:]:
        name = line.partition('/')[0]
        w = name.lower()
        if (not is_name(name) or name in NOT_NAMES or w in forms or w in seen or w not in prons or w not in count
                or not re.search('[aeiouy]', w)):
            continue
        seen.add(w)
        ks = set()
        for p in prons[w]:
            # "Tues", "Ave", "Rev": an abbreviation read out in full has more sounds than letters (x and u are two)
            if len(p) > 2 * len(w) or len(p) > len(w) + w.count('x') + w.count('u'): continue
            for q in indian(w, p): ks |= keys(w, q)
        ks = sorted(k for k in ks if consonants(k) >= 2)
        if ks:
            rank = 1 + bisect.bisect_left(common, -count[w])      # common: minus the count of each word, rising
            rows.append((rank, name, ks))
    rows.sort()
    return rows


def main(cmu, dic, aff, wiki, out, names_out=None):
    forms = expand(dic, aff)
    count = {}
    for line in open(wiki, encoding='utf-8'):
        w, c = line.split()
        count[w] = int(c)
    prons = pronunciations(cmu)
    rows = []
    for w, ps in prons.items():
        if w not in forms or not re.search('[aeiouy]', w) or w not in count: continue
        ks = set()
        for p in ps:
            if len(p) > 2 * len(w): continue            # an abbreviation read out in full
            for q in indian(w, p): ks |= keys(w, q)
        ks |= set(EXTRA.get(w, ()))
        if ks: rows.append((count[w], w, forms[w], sorted(ks)))
    rows.sort(key=lambda r: (-r[0], r[1]))
    kept = 0
    with open(out, 'w', encoding='utf-8', newline='\n') as f:
        for rank, (c, w, derived, ks) in enumerate(rows, 1):
            ks = [k for k in ks if consonants(k) >= 2]     # shorter words are never matched by sound
            if not ks: continue
            kept += 1
            f.write(f"{CAPITAL.get(w, w)}\t{rank}\t{derived}\t{','.join(ks)}\n")
    print(len(rows), 'words,', kept, 'written')
    if names_out:
        names = name_rows(dic, forms, prons, count, [-r[0] for r in rows])
        with open(names_out, 'w', encoding='utf-8', newline='\n') as f:
            for rank, name, ks in names:
                f.write(f"{name}\t{rank}\t{','.join(ks)}\n")
        print(len(names), 'names written')


if __name__ == '__main__':
    main(*sys.argv[1:])
