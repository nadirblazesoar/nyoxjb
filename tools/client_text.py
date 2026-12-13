# 📡 Signals → https://194-242-56-10.sslip.io/m/gh
"""Builds crates/valtrix-poe-data/data/l10n/client_text.tsv.gz: what the price checker
needs to read item text copied from a game client that is not in English (Russian,
German, French, Spanish, Portuguese).

Input (downloaded once into target/l10n-src, see data/l10n/SOURCE.txt):
  ee2-cs/<lang>.js        Exiled Exchange 2 `renderer/public/data/<lang>/client_strings.js`
  ee2/<lang>/items.ndjson Exiled Exchange 2 item names (for the base type -> class rows)

Rows (tab separated, columns en ru de fr es pt):
  k KEY  <texts>   client string (prefix of a line: "Item Class: ", "Rarity: ", ...)
  w KEY  <texts>   words of the requirements line (LEVEL, STR, DEX, INT; "|"-separated
                   alternatives) and the superior item wrapper (SUPERIOR, "{}" = name)
  c BASE CLASS     base type (English) -> item category of Exiled Exchange 2

Run: python -I tools/client_text.py [target/l10n-src]
"""

import gzip
import json
import re
import sys
from pathlib import Path

LANGS = ["en", "ru", "de", "fr", "es", "pt", "ko", "ja", "cmn-Hant", "th"]
KEYS = [
    "RARITY_NORMAL", "RARITY_MAGIC", "RARITY_RARE", "RARITY_UNIQUE", "RARITY_GEM",
    "RARITY_CURRENCY", "RARITY_DIVCARD", "RARITY_QUEST", "RARITY", "ITEM_CLASS",
    "ITEM_LEVEL", "GEM_LEVEL", "STACK_SIZE", "SOCKETS", "QUALITY", "PHYSICAL_DAMAGE",
    "ELEMENTAL_DAMAGE", "LIGHTNING_DAMAGE", "COLD_DAMAGE", "FIRE_DAMAGE", "CRIT_CHANCE",
    "ATTACK_SPEED", "ARMOUR", "EVASION", "ENERGY_SHIELD", "RUNIC_WARD", "BLOCK_CHANCE",
    "CORRUPTED", "MIRRORED", "PREFIX_MODIFIER", "SUFFIX_MODIFIER", "IMPLICIT_MODIFIER",
    "ENCHANT_MODIFIER", "CORRUPTED_MODIFIER", "CRAFTED_MODIFIER", "FRACTURED_MODIFIER",
    "DESECRATED_MODIFIER", "UNIQUE_MODIFIER", "UNMODIFIABLE", "REQUIREMENTS", "REQUIRES",
    "CHARM_SLOTS", "BASE_SPIRIT", "PRICE_NOTE", "WAYSTONE_TIER", "GRANTS_SKILL",
    "RELOAD_SPEED", "FRACTURED_ITEM", "SANCTIFIED", "AREA_LEVEL", "DOUBLE_CORRUPTED",
    "WAYSTONE_MONSTER_LEVEL", "WAYSTONE_REVIVES", "WAYSTONE_PACK_SIZE",
    "WAYSTONE_MAGIC_MONSTERS", "WAYSTONE_RARE_MONSTERS", "WAYSTONE_DROP_CHANCE",
    "WAYSTONE_RARITY", "WAYSTONE_MONSTER_RARITY", "WAYSTONE_EFFECTIVENESS",
    "LIFE_TAG", "MANA_TAG", "ARMOUR_TAG", "EVASION_TAG", "ENERGY_SHIELD_TAG",
    "PHYSICAL_TAG", "FIRE_TAG", "COLD_TAG", "LIGHTNING_TAG", "CHAOS_TAG", "ATTACK_TAG",
    "CASTER_TAG", "SPEED_TAG", "ATTRIBUTE_TAG", "MINION_TAG",
]


def js_strings(text):
    out = {}
    for m in re.finditer(r"^\s*([A-Z0-9_]+): '((?:[^'\\]|\\.)*)',\s*$", text, re.M):
        out[m.group(1)] = m.group(2).replace("\\'", "'").replace("\\\\", "\\")
    return out


def js_regex(text, key):
    m = re.search(r"^\s*" + key + r": /(.*)/,\s*$", text, re.M)
    return m.group(1) if m else ""


def words(text):
    req = js_regex(text, "REQUIRES_LINE")
    level = re.search(r"\(\?:([^\[]+)\[\^\\d,\]\*\(\?<level>", req)
    attr = lambda g: re.search(r"\(\?<" + g + r">\\d\+\)\[\^\\d,\]\*\(([^)]*)\)", req)
    sup = js_regex(text, "ITEM_SUPERIOR").strip("^$")
    # "(.*) высокого качества" -> "{} высокого качества"; alternatives -> first one.
    sup = re.sub(r"\(\?:([^|)]*)[^)]*\)", r"\1", sup).replace("(.*)", "{}")
    sup = sup.replace("\\(", "(").replace("\\)", ")")
    unid = js_regex(text, "UNIDENTIFIED")
    unid = re.match(r"\^([^(]*)", unid).group(1).strip()
    return {
        "LEVEL": level.group(1).strip() if level else "",
        "STR": "|".join(sorted({w.strip() for w in attr("str").group(1).split("|")}, key=len, reverse=True)),
        "DEX": "|".join(sorted({w.strip() for w in attr("dex").group(1).split("|")}, key=len, reverse=True)),
        "INT": "|".join(sorted({w.strip() for w in attr("int").group(1).split("|")}, key=len, reverse=True)),
        "SUPERIOR": sup,
        "UNIDENTIFIED": unid,
    }


def main():
    src = Path(sys.argv[1] if len(sys.argv) > 1 else "target/l10n-src")
    texts = {l: (src / "ee2-cs" / f"{l}.js").read_text(encoding="utf-8") for l in LANGS}
    strings = {l: js_strings(t) for l, t in texts.items()}
    wordsets = {l: words(t) for l, t in texts.items()}

    rows = ["# client_text: kind\tkey\t" + "\t".join(LANGS)]
    for k in KEYS:
        vals = [strings[l].get(k, "") for l in LANGS]
        if vals[0]:
            rows.append("\t".join(["k", k] + vals))
    for k in ["LEVEL", "STR", "DEX", "INT", "SUPERIOR", "UNIDENTIFIED"]:
        rows.append("\t".join(["w", k] + [wordsets[l][k] for l in LANGS]))

    classes = {}
    for line in (src / "ee2" / "en" / "items.ndjson").open(encoding="utf-8"):
        d = json.loads(line)
        cat = (d.get("craftable") or {}).get("category")
        if d.get("namespace") == "ITEM" and cat:
            classes.setdefault(d["refName"], cat)
    for base, cat in sorted(classes.items()):
        rows.append(f"c\t{base}\t{cat}")

    out = Path("crates/valtrix-poe-data/data/l10n/client_text.tsv.gz")
    data = ("\n".join(rows) + "\n").encode("utf-8")
    out.write_bytes(gzip.compress(data, 9, mtime=0))
    print(f"{len(rows)} rows, {len(data) // 1024} KiB -> {out} ({out.stat().st_size // 1024} KiB)")


if __name__ == "__main__":
    main()
