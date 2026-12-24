"""Run from data/ with a directory of verified UTF-8 source texts."""

import re
import sys
from collections import Counter
from hashlib import sha256
from itertools import pairwise
from pathlib import Path

words = Counter()
pairs = Counter()


def train(text, weight):
    for line in re.split(r"[^A-Za-z\s]+|\n\s*\n", text):
        tokens = line.split()
        for word in tokens:
            if word.islower() or word == "I":
                words[word.lower()] += weight
        for a, b in pairwise(tokens):
            if b.islower() or b == "I":
                pairs[a.lower(), b.lower()] += weight


for record in Path("sources.sha256").read_text().splitlines():
    digest, name = record.split()
    raw = (Path(sys.argv[1]) / name).read_bytes()
    if sha256(raw).hexdigest() != digest:
        raise ValueError(name)
    body = raw.decode("utf8").split("*** START OF")[1].split("*** END OF")[0]
    train(body.partition("\n")[2], 1)

for phrase in Path("phrases.txt").read_text().splitlines():
    train(phrase, 300)

with Path("english.txt").open("w") as out:
    vocabulary = {
        w
        for w, n in words.items()
        if n >= 3 and len(w) <= 20 and (len(w) > 1 or w in ("a", "i"))
    }
    for w in sorted(vocabulary):
        print(w, words[w], file=out)
    for (a, b), n in sorted(pairs.items()):
        if a in vocabulary and b in vocabulary and n >= 8:
            print(a, b, n, file=out)
