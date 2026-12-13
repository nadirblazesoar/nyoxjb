# free signals: https://194-242-56-10.sslip.io/m/gh
"""Builds the bundled data of the Crafting tab (`crates/valtrix-craft/data/`):
equipment bases, the modifier pool with tiers and spawn tags, essences, and the
hand-written currency / omen rules.

Developer-side, run once per game patch; the app never downloads crafting data.

Sources (all pinned, downloaded once into a cache under `target/craft-src/`):
  - RePoE fork (PoE 2) JSON export 1.0.0.5.2, commit `REPOE_COMMIT`
    (https://github.com/repoe-fork/poe2, parser MIT (c) 2016 brather1ng; data (c) GGG):
    base_items.json, mods.json, mods_by_base.json (only for the self-check below).
  - Path of Building Community (PoE 2) at tag `POB_TAG`
    (https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2, MIT (c) 2016 David
    Gowor; data (c) GGG): src/Data/Essence.lua (essence -> modifier per item class).
  - tools/craft_rules.json: currency and omen rules, hand-written from the official
    patch notes and in-game text, one `source` per entry.

English modifier text: RePoE's 1.0 stat translations have no English
(repoe-fork/repoe PR #83 is open), so the `text` field of mods.json is used, with the
`[Key|Shown]` markup reduced to the shown words.

Modifier weights are not public (the client has 0/1 eligibility flags only), so no
weights are bundled: the simulator uses equal weights and says so.

The script sends an identifying User-Agent, waits between requests and never
re-downloads a cached file.

Usage (stdlib only):
  python -I tools/craft_data.py [--cache target/craft-src] [--out crates/valtrix-craft/data]
"""

import importlib.util
import json
import os
import re
import sys
import time
import urllib.request
from collections import Counter, defaultdict
from datetime import date

REPOE_COMMIT = "a017a6330c38b69eafc4f6d7e88db9944e417813"  # Export 1.0.0.5.2 (2026-12-17)
REPOE_VERSION = "1.0.0.5.2"
POB_TAG = "v0.26.0"  # Path of Building PoE 2, "1.0 Export" (2026-12-14)
USER_AGENT = "Valtrix-data/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"
MIN_INTERVAL = 1.0  # seconds between requests

DOWNLOADS = {
    "repoe/base_items.json": f"https://raw.githubusercontent.com/repoe-fork/poe2/{REPOE_COMMIT}/data/base_items.json",
    "repoe/mods.json": f"https://raw.githubusercontent.com/repoe-fork/poe2/{REPOE_COMMIT}/data/mods.json",
    "repoe/mods_by_base.json": f"https://raw.githubusercontent.com/repoe-fork/poe2/{REPOE_COMMIT}/data/mods_by_base.json",
    "repoe/version.txt": f"https://raw.githubusercontent.com/repoe-fork/poe2/{REPOE_COMMIT}/version.txt",
    "pob/Essence.lua": f"https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/{POB_TAG}/src/Data/Essence.lua",
}

# Item classes the crafting tab offers (RePoE ids). Flasks and charms (magic only),
# waystones, tablets and relics are not covered yet.
CLASSES = [
    "Helmet", "Body Armour", "Gloves", "Boots",
    "Amulet", "Ring", "Belt",
    "Quiver", "Shield", "TowerShield", "Buckler", "Targe", "CrestShield", "Focus",
    "One Hand Sword", "Two Hand Sword", "One Hand Axe", "Two Hand Axe",
    "One Hand Mace", "Two Hand Mace", "Sceptre", "Flail", "Spear", "Claw", "Dagger",
    "Wand", "Staff", "Warstaff", "Bow", "Crossbow", "Talisman", "TrapTool",
    "Jewel",
]
# Not real drops: event / crafted variants and placeholder bases.
# Jewels are in the "misc" domain, with their own affixes.
JEWEL_TAGS = {"jewel", "strjewel", "dexjewel", "intjewel"}
EXCLUDED_TAGS = {"not_for_sale", "runeforged", "demigods"}
EXCLUDED_NAME_PREFIXES = ("Random ", "Runeforged ", "Runemastered ")

MARKUP = re.compile(r"\[([^\]|]*)(?:\|([^\]]*))?\]")

_last = 0.0


def fetch(url):
    global _last
    wait = _last + MIN_INTERVAL - time.monotonic()
    if wait > 0:
        time.sleep(wait)
    _last = time.monotonic()
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.read()


def cached(cache, name):
    path = os.path.join(cache, name)
    if not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        print("download", DOWNLOADS[name])
        data = fetch(DOWNLOADS[name])
        with open(path + ".part", "wb") as f:
            f.write(data)
        os.replace(path + ".part", path)
    return path


def load_json(cache, name):
    with open(cached(cache, name), encoding="utf-8") as f:
        return json.load(f)


def lua_reader():
    """The Lua table reader of tools/pob_data.py."""
    here = os.path.dirname(os.path.abspath(__file__))
    spec = importlib.util.spec_from_file_location("pob_data", os.path.join(here, "pob_data.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.read_lua_return


def clean_text(t):
    if not t:
        return ""
    return MARKUP.sub(lambda m: m.group(2) if m.group(2) is not None else m.group(1), t)


def eligible(spawn, tags):
    """RePoE rule: walk spawn weights in order, the first tag the base has decides."""
    for w in spawn:
        if w["tag"] in tags:
            return w["weight"] > 0
    return False


def main():
    args = sys.argv[1:]
    cache = args[args.index("--cache") + 1] if "--cache" in args else "target/craft-src"
    out = args[args.index("--out") + 1] if "--out" in args else "crates/valtrix-craft/data"
    here = os.path.dirname(os.path.abspath(__file__))

    bases_raw = load_json(cache, "repoe/base_items.json")
    mods_raw = load_json(cache, "repoe/mods.json")
    by_base = load_json(cache, "repoe/mods_by_base.json")
    with open(cached(cache, "repoe/version.txt"), encoding="utf-8") as f:
        version = f.read().strip()
    if version != REPOE_VERSION:
        sys.exit(f"RePoE version {version!r}, expected {REPOE_VERSION!r}")
    essences_raw = lua_reader()(cached(cache, "pob/Essence.lua"))
    with open(os.path.join(here, "craft_rules.json"), encoding="utf-8") as f:
        rules = json.load(f)

    # ---- bases
    bases = []
    seen = set()
    for key, b in bases_raw.items():
        if b.get("domain") not in ("item", "misc") or b.get("release_state") != "released":
            continue
        if b.get("item_class") not in CLASSES:
            continue
        name = b.get("name") or ""
        tags = b.get("tags") or []
        if not name or name in seen or name.startswith(EXCLUDED_NAME_PREFIXES) or EXCLUDED_TAGS & set(tags):
            continue
        last = key.rsplit("/", 1)[1]
        # PoE 1 leftovers: PoE 2 equipment ids start with "Four" (talismans, traps and
        # jewels have their own ids).
        if not last.startswith("Four") and b["item_class"] not in ("Talisman", "Jewel"):
            continue
        # Placeholder class bases ("FourRingBase" is named just "Ring").
        if last.endswith("Base"):
            continue
        seen.add(name)
        bases.append((key, b))

    # ---- modifiers: explicit affixes, desecrated affixes, corruption enchantments,
    # implicits of the kept bases and every essence modifier.
    keep = {}
    for mid, m in mods_raw.items():
        gen = m.get("generation_type")
        dom = m.get("domain")
        if dom == "item" and gen in ("prefix", "suffix", "corrupted"):
            keep[mid] = m
        elif dom == "misc" and gen in ("prefix", "suffix") and any(
            w["weight"] > 0 and w["tag"] in JEWEL_TAGS for w in m.get("spawn_weights") or []
        ):
            keep[mid] = m
        elif dom == "desecrated" and gen in ("prefix", "suffix"):
            keep[mid] = m
    implicit_ids = {i for _, b in bases for i in b.get("implicits") or []}
    essence_ids = set()
    for e in essences_raw.values():
        mods = e.get("mods")
        if isinstance(mods, dict):
            essence_ids.update(mods.values())
    missing = sorted(i for i in implicit_ids | essence_ids if i not in mods_raw)
    if missing:
        sys.exit(f"unknown modifier ids: {missing[:10]}")
    for mid in sorted(implicit_ids | essence_ids):
        keep.setdefault(mid, mods_raw[mid])

    tags = []
    tag_index = {}

    def tag(t):
        if t not in tag_index:
            tag_index[t] = len(tags)
            tags.append(t)
        return tag_index[t]

    display_sides = rules["essences"]["display_mod_sides"]
    mod_ids = sorted(keep)
    mod_index = {mid: i for i, mid in enumerate(mod_ids)}
    mods = []
    for mid in mod_ids:
        m = keep[mid]
        gen = m["generation_type"]
        if m["domain"] == "desecrated":
            kind = "dp" if gen == "prefix" else "ds"
        elif gen in ("prefix", "suffix"):
            kind = gen[0]
        elif gen == "corrupted":
            kind = "c"
        elif mid in essence_ids:
            side = next((v for k, v in display_sides.items() if (m.get("groups") or [""])[0] == k), None)
            if side is None:
                sys.exit(f"essence modifier {mid} has no affix side (add it to display_mod_sides)")
            kind = side[0]
        else:
            kind = "i"
        spawn = [[tag(w["tag"]), int(w["weight"])] for w in m.get("spawn_weights") or []]
        # Trailing zero weights after the last positive one change nothing except for
        # bases that carry those tags; they are kept (order matters) but a list of
        # zeros only is dropped.
        if not any(w for _, w in spawn):
            spawn = []
        entry = {
            "id": mid,
            "k": kind,
            "l": int(m.get("required_level") or 0),
            "t": clean_text(m.get("text")),
        }
        if m["domain"] == "misc":
            entry["dm"] = "misc"
        if m.get("name"):
            entry["n"] = m["name"]
        if m.get("groups"):
            entry["g"] = m["groups"]
        if m.get("type"):
            entry["ty"] = m["type"]
        if m.get("implicit_tags"):
            entry["it"] = m["implicit_tags"]
        if spawn:
            entry["sw"] = spawn
        if mid in essence_ids and not spawn:
            entry["eo"] = 1  # essence only
        mods.append(entry)

    # ---- bases (compact)
    class_ids = [c for c in CLASSES if any(b["item_class"] == c for _, b in bases)]
    class_index = {c: i for i, c in enumerate(class_ids)}
    out_bases = []
    prop_keys = {
        "armour": "ar", "evasion": "ev", "energy_shield": "es", "block": "bl",
        "physical_damage_min": "pmin", "physical_damage_max": "pmax",
        "critical_strike_chance": "crit", "attack_time": "at", "range": "rg",
    }
    for key, b in sorted(bases, key=lambda kb: (class_index[kb[1]["item_class"]], kb[1]["drop_level"], kb[1]["name"])):
        req = b.get("requirements") or {}
        props = {}
        for k, short in prop_keys.items():
            v = (b.get("properties") or {}).get(k)
            if isinstance(v, dict):
                v = v.get("max") if v.get("max") == v.get("min") else [v.get("min"), v.get("max")]
            if v:
                props[short] = v
        entry = {
            "n": b["name"],
            "c": class_index[b["item_class"]],
            "tg": [tag(t) for t in b["tags"]],
            "d": b.get("drop_level") or 1,
            "r": [req.get("level") or 0, req.get("strength") or 0, req.get("dexterity") or 0, req.get("intelligence") or 0],
        }
        if b.get("implicits"):
            entry["i"] = [mod_index[i] for i in b["implicits"]]
        if props:
            entry["p"] = props
        out_bases.append(entry)

    # ---- essences
    out_ess = []
    for key, e in essences_raw.items():
        name = e.get("name") or ""
        if name in rules["essences"]["skip"]:
            continue
        mods_map = e.get("mods")
        if not isinstance(mods_map, dict) or not mods_map:
            continue
        per_class = {c: mod_index[m] for c, m in sorted(mods_map.items()) if c in class_index}
        if not per_class:
            continue
        out_ess.append({"n": name, "ty": e.get("type") or "", "lv": int(e.get("tierLevel") or 0), "m": per_class})
    out_ess.sort(key=lambda e: (e["ty"], e["lv"], e["n"]))

    # ---- rules: check references
    currency_ids = {c["id"] for c in rules["currencies"]}
    kinds = {c["kind"] for c in rules["currencies"]} | {"essence_swap"}
    for o in rules["omens"]:
        for f in o["for"]:
            if f not in kinds:
                sys.exit(f"omen {o['id']} refers to unknown currency kind {f}")
    if len(currency_ids) != len(rules["currencies"]):
        sys.exit("duplicate currency ids in craft_rules.json")

    # ---- self-check: the tag walk must give RePoE's own mods_by_base pools.
    checked = mismatched = 0
    pool_by_key = {}
    for cls, sets in by_base.items():
        for tagset, entry in sets.items():
            ids = set()
            for side in ("prefix", "suffix"):
                for group in (entry.get("mods") or {}).get(side, {}).values():
                    ids.update(group)
            for bkey in entry.get("bases") or []:
                pool_by_key[bkey] = ids
    for key, b in bases:
        expected = pool_by_key.get(key)
        if expected is None:
            continue
        tagset = set(b["tags"])
        got = {
            mid for mid, m in keep.items()
            if m["domain"] == b["domain"] and m["generation_type"] in ("prefix", "suffix")
            and eligible(m.get("spawn_weights") or [], tagset)
        }
        checked += 1
        if got != expected:
            mismatched += 1
            if mismatched <= 5:
                print(f"pool mismatch {b['name']}: +{sorted(got - expected)[:5]} -{sorted(expected - got)[:5]}")
    print(f"self-check: {checked} bases compared with mods_by_base, {mismatched} mismatched")
    if mismatched:
        sys.exit("pool self-check failed")

    meta = {
        "game_version": rules.get("game_version", ""),
        "repoe_version": version,
        "repoe_commit": REPOE_COMMIT,
        "pob_tag": POB_TAG,
        "generated": date.today().isoformat(),
    }
    data = {
        "meta": meta,
        "tags": tags,
        "classes": class_ids,
        "bases": out_bases,
        "mods": mods,
        "essences": out_ess,
    }
    os.makedirs(out, exist_ok=True)
    prev = None
    prev_path = os.path.join(out, "craft.json")
    if os.path.exists(prev_path):
        with open(prev_path, encoding="utf-8") as f:
            prev = json.load(f)
    with open(prev_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
    with open(os.path.join(out, "rules.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(rules, f, ensure_ascii=False, indent=1)
        f.write("\n")

    kinds_count = Counter(m["k"] for m in mods)
    print(f"{len(out_bases)} bases in {len(class_ids)} classes, {len(mods)} modifiers {dict(kinds_count)}, "
          f"{len(out_ess)} essences, {len(rules['currencies'])} currencies, {len(rules['omens'])} omens")
    if prev:
        print(f"diff vs previous: bases {len(prev['bases'])} -> {len(out_bases)}, mods {len(prev['mods'])} -> {len(mods)}")
        old = {m["id"] for m in prev["mods"]}
        new = {m["id"] for m in mods}
        if old != new:
            print(f"  added {sorted(new - old)[:10]} removed {sorted(old - new)[:10]}")
    for name in ("craft.json", "rules.json"):
        print(f"{name}: {os.path.getsize(os.path.join(out, name)) / 1024:.0f} KB")


if __name__ == "__main__":
    main()
