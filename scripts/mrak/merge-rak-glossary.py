#!/usr/bin/env python3
"""Rebuild GLOSSARY.md from mrak's own terms and a copy of rak's glossary.

    git -C RAK show COMMIT:GLOSSARY.md | scripts/mrak/merge-rak-glossary.py COMMIT

Reads rak's GLOSSARY.md on standard input. Keeps the `## mrak` section of mrak's
GLOSSARY.md, replaces the `## rak language` section with rak's entries, and rebuilds
the contents as one alphabetical list of every term. rak's `rak mode` entry replaces
mrak's. Called by sync-rak-tests.sh, so the copy is pinned to the same rak commit as
t/rak/ (t/rak/RAK_COMMIT).
"""

import pathlib
import re
import sys

ENTRY = re.compile(r'<a id="([^"]+)"></a>\*\*([^*]+)\*\*')


def entries(text):
    """The glossary entries of `text`, each starting with its `<a id=…>` anchor."""
    return [e.strip() for e in re.split(r"\n\s*\n(?=<a id=)", text.strip())
            if ENTRY.match(e.strip())]


def main():
    commit = sys.argv[1]
    path = pathlib.Path(__file__).resolve().parents[2] / "GLOSSARY.md"
    rak = sys.stdin.read()
    mine = path.read_text()

    rak_entries = entries(rak.split("## Language\n", 1)[1])
    rak_ids = {ENTRY.match(e).group(1) for e in rak_entries}
    mrak_part = mine.split("\n## mrak\n", 1)[1].split("\n## rak language\n", 1)[0]
    mrak_entries = [e for e in entries(mrak_part)
                    if ENTRY.match(e).group(1) not in rak_ids]

    terms = sorted((ENTRY.match(e).groups() for e in rak_entries + mrak_entries),
                   key=lambda t: t[1].lower())
    toc = " ·\n".join(f"[{name}](#{anchor})" for anchor, name in terms)

    rak_intro = rak.split("\n", 1)[1].split("## Contents", 1)[0].strip()
    rak_intro = rak_intro.replace("The `.rak` frontend of this Rakudo fork: Raku",
                                  "rak is Raku")

    def block(es):
        return "\n\n".join(es)

    out = f"""# mrak

mrak is a second implementation of the rak language, built on mutsu, a Raku
interpreter written in Rust. The first section holds the terms specific to mrak. The
second is a copy of rak's own glossary (`GLOSSARY.md` in `cognominal/rak`), which stays
authoritative: when the two differ, rak's wins and this copy is refreshed from it.

The copy is taken from rak commit `{commit[:10]}`, the commit `t/rak/` is pinned to, by
`make mrak-sync-rak-tests`. Edit only the `## mrak` section by hand.

## Contents

{toc}

## mrak

{block(mrak_entries)}

## rak language

{rak_intro}

{block(rak_entries)}
"""
    path.write_text(out)


if __name__ == "__main__":
    main()
