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
