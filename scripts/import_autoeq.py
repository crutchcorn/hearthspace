"""Extract the recommended parametric profiles from an AutoEq checkout."""

import re
import sys
from pathlib import Path
from urllib.parse import unquote


def profiles(results):
    index = (results / "README.md").read_text(encoding="utf-8")
    for url in re.findall(r"^- \[.*?\]\((.*)\)$", index, re.MULTILINE):
        # The upstream index uses different casing for this directory.
        path = unquote(url).replace(
            "Samsung Galaxy Buds2 Pro (passive mode)",
            "Samsung Galaxy Buds2 Pro (Passive mode)",
        )
        folder = results / path
        source = folder / f"{folder.name} ParametricEQ.txt"
        preamp, *filters = source.read_text(encoding="utf-8").splitlines()
        fields = [folder.name, Path(path).parts[0], preamp.split()[1]]
        for line in filters:
            _, _, on, kind, _, freq, _, _, gain, _, _, q = line.split()
            if on != "ON" or kind not in {"LSC", "PK", "HSC"}:
                raise ValueError(line)
            fields.append(f"{kind},{freq},{gain},{q}")
        yield "\t".join(fields)


if __name__ == "__main__":
    for profile in profiles(Path(sys.argv[1]) / "results"):
        print(profile)
