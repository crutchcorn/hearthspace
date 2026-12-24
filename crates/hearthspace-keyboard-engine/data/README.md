# English prediction data

The engine embeds 5,380 word counts and 4,081 word-pair counts (105,616 bytes
before indexing). The text is ASCII English. Vocabulary from fiction leans
toward older usage and misses many current terms. The original examples in
[phrases.txt](phrases.txt) give common conversational and computing phrases
extra weight. No editor input goes into this file.

## Sources and regeneration

The source catalog identifies these works as public domain in the United States.

- [11, Alice's Adventures in Wonderland](https://www.gutenberg.org/ebooks/11)
- [55, The Wonderful Wizard of Oz](https://www.gutenberg.org/ebooks/55)
- [1342, Pride and Prejudice](https://www.gutenberg.org/ebooks/1342)
- [1661, The Adventures of Sherlock Holmes](https://www.gutenberg.org/ebooks/1661)

The generator strips the front and end notices and emits aggregate counts only.
See the [source terms](https://www.gutenberg.org/policy/license.html) for
trademark conditions and restrictions outside the US. To reproduce from this
directory, place the four UTF-8 downloads from
`https://www.gutenberg.org/cache/epub/ID/pgID.txt` in a separate directory as
`11.txt`, `55.txt`, `1342.txt` and `1661.txt`. Run
`python3 generate.py /path/to/downloads`. The generator checks
[sources.sha256](sources.sha256) before writing. Site revisions require review
before refreshing the hashes. Builds and runtime need no downloads.

## Comparison

From the repository root run the following command. The two local word lists
are optional arguments. They are only read for the coverage comparison.

```sh
cargo run --release --locked -p hearthspace-keyboard-engine --example prediction -- /usr/share/dict/words /usr/share/hunspell/en_US.dic
```

The small [synthetic benchmark](../examples/prediction.rs) checks 32 targets.
Literal, case-sensitive headword coverage was 31/32 here, 32/32 for
[Fedora words](https://packages.fedoraproject.org/pkgs/words/words/) 3.0
(public domain) and 31/32 for
[Hunspell en-US](https://packages.fedoraproject.org/pkgs/hunspell-en/hunspell-en-US/)
0.20260225 (LGPL and modified BSD terms). This checks dictionary entries only,
without expanding affixes or calling Hunspell. Neither list supplies contextual
frequency counts. Neither is redistributed.

[MIT-licensed strsim](https://github.com/rapidfuzz/strsim-rs) 0.11.1 found
8/12 intended spellings at Levenshtein distance one and 12/12 with optimal
string alignment (OSA), which also accepts adjacent swaps. Length-filtered
scans averaged 107 and 174 microseconds respectively. The engine indexes
single-character deletions and verifies just those candidates with OSA.

| Query | First choice | Top three | Warm p95 |
| --- | ---: | ---: | ---: |
| Spelling | 11/12 | 12/12 | 1.0 µs |
| Prefix | 6/10 | 8/10 | 2.2 µs |
| Next word | 5/10 | 8/10 | 8.5 µs |

One local release run took 9.4 ms to build the index and answer the first
query. Warm timings repeat each prompt 100 times, including ranking but
excluding rendering and Wayland. The prompts are smoke tests, too few to
estimate real typing accuracy. The spelling score measures suggestions,
not automatic replacement.

## Touch target replay

Run `cargo run --release --locked -p hearthspace-keyboard-engine --example targets`.
The [replay](../examples/targets.rs) holds the prefix and touch coordinates
constant between fixed and predictive runs. For each intended letter it sweeps
both axes from the center to 70% of the key dimension in 5% increments on the
default 800 × 320 layout. Only taps landing on letter keys count. These are
synthetic boundary tests with correct preceding context, not an estimate of
human error rates. Names are also replayed in lowercase to exercise prediction.

| Sample | Taps | Fixed errors | Smart errors | Repaired | Introduced |
| --- | ---: | ---: | ---: | ---: | ---: |
| Prose | 8,852 | 1,341 | 843 | 499 | 1 |
| Capitalized names | 6,984 | 1,010 | 1,010 | 0 | 0 |
| Lowercase names | 6,984 | 1,010 | 985 | 27 | 2 |
| Code | 6,896 | 1,026 | 945 | 82 | 1 |

The Rust engine sums word counts and weighted preceding-word pair counts by
next letter over every matching dictionary completion. Adding 25 to the total
before normalization discounts rare prefixes. A neighboring letter needs a
score of at least 0.30 and a higher score than the touched letter. The engine
compares squared distances to key centers in units of the touched key's width
and height. The language advantage can reduce squared distance by at most 0.40.
A candidate must also lie within 0.72 key dimensions on both axes. The center
guard and fixed gaps apply before ranking.

The implementation uses the existing dictionary and geometry. It incorporates
no Android source or models. [FUTO Keyboard](https://github.com/futo-org/android-keyboard)
targets Android and its [license](https://github.com/futo-org/android-keyboard/blob/master/LICENSE.md)
restricts modification and distribution to noncommercial uses.

## Swipe replay

The engine resamples the trace and candidate key centers at 64 equal
arc-length intervals. It filters by endpoints and ranks by centered shape,
absolute location and word frequency, including the preceding word when
available. With the [FUTO Swipe Model](https://huggingface.co/futo-org/futo-swipe),
the Rust decoder also scores up to 32 candidates using connectionist temporal
classification (CTC). Its forward pass distinguishes repeated characters
separated by blank frames. The optional integration uses the FP32 encoder
and vocabulary. It does not run FUTO's separate decoder or language model.

Replay the [swipe-1 test split](https://huggingface.co/datasets/futo-org/swipe.futo.org/blob/d71bf5fd7f45b3e7c2ed2d76a21b0dbd3b4ba566/test.jsonl)
from the repository root. Save the file outside the checkout. Its SHA-256 is
`d4e42e34ced1cae925a5ec94672bdaf48b4532598a1e39d72884f9c7b588721e`.
The second command requires the [optional runtime](../../../docs/DEPENDENCIES.md#optional-swipe-encoder).

```sh
cargo run --release --locked -p hearthspace-keyboard --example swipe -- /path/to/test.jsonl
cargo run --release --locked -p hearthspace-keyboard --example swipe -- /path/to/test.jsonl "${XDG_DATA_HOME:-$HOME/.local/share}/hearthspace/swipe"
```

The [benchmark](../../hearthspace-keyboard/examples/swipe.rs) skips 2,000
exploratory records and replays the next 2,000 volunteer gestures. It maps
the recorded normalized points to the default keyboard's letter rows and
scores lowercase targets without sentence context. Missing words count as
misses. One release run produced the following results.

| Decoder | In vocabulary | First choice | Top three | Median | p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Built-in | 1,240 | 956 | 1,121 | 0.094 ms | 0.256 ms |
| FUTO via Python and expanded vocabulary | 1,603 | 1,268 | 1,445 | 1.48 ms | 2.63 ms |
| FUTO via native ExecuTorch and expanded vocabulary | 1,603 | 1,268 | 1,445 | 1.42 ms | 2.46 ms |

These are warm release-to-result decoder times including local model IPC.
They exclude worker startup, contact recognition, display rendering
and editor confirmation. The benchmark fails if the requested encoder falls
back during replay. The comparison changes both model and vocabulary, so it
does not isolate the encoder's contribution.
