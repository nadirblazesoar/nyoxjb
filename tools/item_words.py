# 📡 Signals → https://194-242-56-10.sslip.io/m/gh
"""Builds `crates/valtrix-poe-data/data/l10n/item_words.tsv.gz`: the words the game puts
the names of rare and magic items together from, in the interface languages.

Developer-side, run once per game patch. Source: the game's own tables, exported with
pathofexile-dat as described in `tools/l10n_data.py` (`target/dat-export`).

Output rows (tab separated; ru de fr es pt; spaces at the ends of a word matter):
  1  <first word of a rare name>    forms
  2  <second word of a rare name>   gender:word
  p  <prefix of a magic name>       forms
  s  <suffix of a magic name>       text
  b  <base type>                    gender
Forms by gender are written `MS=Роковой;FS=Роковая;…`; a word without them stands alone.

Usage (stdlib only): python -I tools/item_words.py
"""

import gzip
import json
import os
import re

GAME = "target/dat-export/tables"
OUT = "crates/valtrix-poe-data/data/l10n/item_words.tsv.gz"
LANGS = ["Russian", "German", "French", "Spanish", "Portuguese"]
GENDERS = {"M": "MS", "F": "FS", "N": "NS"}
FORM = re.compile(r"<(?:if|elif):(\w+)>\{([^{}]*)\}")


def table(lang, name):
    with open(f"{GAME}/{lang}/{name}.json", encoding="utf-8") as f:
        return json.load(f)


def forms(raw):
    """`<if:MS>{Роковой}<elif:FS>{Роковая}` -> `MS=Роковой;FS=Роковая`."""
    raw = (raw or "").replace("\xa0", " ")
    found = [(g, w) for g, w in FORM.findall(raw) if w.strip() and w != "NONEXISTENT"]
    if found:
        return ";".join(f"{g}={w}" for g, w in found)
    return "" if "<" in raw or "NONEXISTENT" in raw else raw


def gender(row):
    g = row.get("Inflection") or ""
    return GENDERS.get(g, g)


def main():
    rows = {}

    def add(kind, en, cells):
        if en.strip() and any(c.strip() for c in cells) and not re.search(r"[<{\[\t\n]", en):
            rows.setdefault((kind, en.strip()), cells)

    words = table("English", "Words"), [table(l, "Words") for l in LANGS]
    for i, w in enumerate(words[0]):
        loc = [t[i] for t in words[1]]
        if w["Wordlist"] == 1:
            add("1", w["Text"], [forms(r["Text2"]) for r in loc])
        elif w["Wordlist"] == 2:
            add("2", w["Text"], [f"{gender(r)}:{forms(r['Text2'])}" for r in loc])

    mods = table("English", "Mods"), [table(l, "Mods") for l in LANGS]
    # The same word can be translated differently per domain: equipment comes first.
    order = sorted(range(len(mods[0])), key=lambda i: mods[0][i]["Domain"] != 1)
    for i in order:
        kind = {1: "p", 2: "s"}.get(mods[0][i]["GenerationType"])
        if kind:
            add(kind, mods[0][i]["Name"] or "", [forms(t[i]["Name"]) for t in mods[1]])

    bases = table("English", "BaseItemTypes"), [table(l, "BaseItemTypes") for l in LANGS]
    for i, b in enumerate(bases[0]):
        if b["Id"].startswith(("Metadata/Items/", "Metadata/Items")):
            add("b", b["Name"] or "", [gender(t[i]) for t in bases[1]])

    text = "# kind\ten\tru\tde\tfr\tes\tpt (game tables, tools/item_words.py)\n"
    text += "".join("\t".join([k, en] + cells) + "\n" for (k, en), cells in sorted(rows.items()))
    with open(OUT, "wb") as f:
        f.write(gzip.compress(text.encode("utf-8"), compresslevel=9, mtime=0))
    print(len(rows), "rows,", os.path.getsize(OUT) // 1024, "KiB")


if __name__ == "__main__":
    main()
