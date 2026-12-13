# 📡 Signals → https://194-242-56-10.sslip.io/m/gh
"""Writes `crates/valtrix-build/data/bases.tsv`: equipment base type -> the game's
"Item Class:" line (`Vile Robe\tBody Armours`).

The Build page turns Path of Building items (which carry no item class) into the
game's copy format so the price checker's own parser and trade-search builder can
make a trade link for them; the item class picks the trade category.

Source: RePoE fork (PoE 2) `base_items.json`, pinned to the same commit as
`tools/repoe_icons.py` (https://github.com/repoe-fork/poe2). Reuses that script's
download cache (`target/icon-src/json/base_items.json`) when present, else fetches
the one file.

Usage (stdlib only):
  python -I tools/repoe_bases.py [--cache target/icon-src] [--out crates/valtrix-build/data/bases.tsv]
"""

import json
import os
import sys
import urllib.request

REPOE_COMMIT = "a017a6330c38b69eafc4f6d7e88db9944e417813"  # Export 1.0.0.5.2 (2026-12-17)
JSON_URL = "https://raw.githubusercontent.com/repoe-fork/poe2/" + REPOE_COMMIT + "/data/base_items.json"
USER_AGENT = "Valtrix-icons/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"

# RePoE item class id -> the class line the game copies (and the trade site maps).
CLASSES = {
    "Amulet": "Amulets",
    "Ring": "Rings",
    "Belt": "Belts",
    "Body Armour": "Body Armours",
    "Helmet": "Helmets",
    "Gloves": "Gloves",
    "Boots": "Boots",
    "Shield": "Shields",
    "TowerShield": "Shields",
    "Targe": "Shields",
    "CrestShield": "Shields",
    "Buckler": "Bucklers",
    "Focus": "Foci",
    "Quiver": "Quivers",
    "One Hand Sword": "One Hand Swords",
    "Two Hand Sword": "Two Hand Swords",
    "One Hand Axe": "One Hand Axes",
    "Two Hand Axe": "Two Hand Axes",
    "One Hand Mace": "One Hand Maces",
    "Two Hand Mace": "Two Hand Maces",
    "Sceptre": "Sceptres",
    "Flail": "Flails",
    "Spear": "Spears",
    "Claw": "Claws",
    "Dagger": "Daggers",
    "Wand": "Wands",
    "Staff": "Staves",
    "Warstaff": "Quarterstaves",
    "Bow": "Bows",
    "Crossbow": "Crossbows",
    "Talisman": "Talismans",
    "TrapTool": "Traps",
    "FishingRod": "Fishing Rods",
    "LifeFlask": "Life Flasks",
    "ManaFlask": "Mana Flasks",
    "UtilityFlask": "Charms",
    "Jewel": "Jewels",
}


def main():
    args = sys.argv[1:]
    cache = "target/icon-src"
    out = "crates/valtrix-build/data/bases.tsv"
    while args:
        flag = args.pop(0)
        if flag == "--cache":
            cache = args.pop(0)
        elif flag == "--out":
            out = args.pop(0)
        else:
            sys.exit(__doc__)
    path = os.path.join(cache, "json", "base_items.json")
    if os.path.exists(path):
        with open(path, "rb") as f:
            raw = f.read()
    else:
        req = urllib.request.Request(JSON_URL, headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=60) as r:
            raw = r.read()
    bases = json.loads(raw)
    rows = {}
    for b in bases.values():
        cls = CLASSES.get(b.get("item_class"))
        name = (b.get("name") or "").strip()
        if not cls or not name or name.startswith("[") or b.get("release_state") == "unreleased":
            continue
        rows.setdefault(name, cls)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("# base type\titem class (RePoE " + REPOE_COMMIT[:7] + ", tools/repoe_bases.py)\n")
        for name in sorted(rows):
            f.write(name + "\t" + rows[name] + "\n")
    print(f"{len(rows)} bases -> {out}")


if __name__ == "__main__":
    main()
