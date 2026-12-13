# 📡 Signals → https://194-242-56-10.sslip.io/m/gh
"""Downloads the item, unique, skill gem, rune and essence art the Build page shows, for
`cargo run -p valtrix-app --example pack_icons` to downscale and pack.

Developer-side, run once per game patch; the app itself never downloads art.

Sources:
  - RePoE fork (PoE 2) JSON exports, pinned to one commit (`REPOE_COMMIT`):
    base_items.json (`visual_identity.dds_file`), uniques.json, skill_gems.json
    (`icon_dds_file`). https://github.com/repoe-fork/poe2
  - The converted art RePoE publishes on its GitHub Pages site
    (https://repoe-fork.github.io/poe2/Art/....webp). It is a volunteer site: the
    script sends an identifying User-Agent, makes at most 4 requests a second and
    keeps a download cache (`target/icon-src/`, outside git) so a re-run fetches
    only files it does not have yet.

The art is (c) Grinding Gear Games, extracted from the game client by RePoE. Valtrix
is not affiliated with GGG; the art is removed on request (open an issue at
https://github.com/dvxzr/poe2-valtrix).

Usage (stdlib only):
  python -I tools/repoe_icons.py [--out target/icon-src] [--limit N] [--refresh-json]

Writes `<out>/manifest.json`: {"commit", "version", "names": {"base:<base type>" |
"unique:<unique name>" | "gem:<gem name>" | "socket:<rune, soul core or idol>" |
"essence:<essence>": "<art path>.dds"}} and the art as
`<out>/art/<art path>.webp`.
"""

import json
import os
import sys
import time
import urllib.error
import urllib.request

REPOE_COMMIT = "a017a6330c38b69eafc4f6d7e88db9944e417813"  # Export 1.0.0.5.2 (2026-12-17)
REPOE_VERSION = "1.0.0.5.2"
JSON_URL = "https://raw.githubusercontent.com/repoe-fork/poe2/" + REPOE_COMMIT + "/data/{}.json"
ART_URL = "https://repoe-fork.github.io/poe2/{}.webp"
USER_AGENT = "Valtrix-icons/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"
MIN_INTERVAL = 0.25  # at most 4 requests per second

# Item classes shown on the paper doll (equipment, flasks, charms, jewels).
EQUIPMENT = {
    "Amulet", "Ring", "Belt",
    "Body Armour", "Helmet", "Gloves", "Boots",
    "Shield", "TowerShield", "Buckler", "Targe", "CrestShield", "Focus", "Quiver",
    "One Hand Sword", "Two Hand Sword", "One Hand Axe", "Two Hand Axe",
    "One Hand Mace", "Two Hand Mace", "Sceptre", "Flail", "Spear", "Claw", "Dagger",
    "Wand", "Staff", "Warstaff", "Bow", "Crossbow", "Talisman",
    "LifeFlask", "ManaFlask", "UtilityFlask", "Jewel",
}

_last_request = 0.0


def fetch(url):
    global _last_request
    wait = _last_request + MIN_INTERVAL - time.monotonic()
    if wait > 0:
        time.sleep(wait)
    _last_request = time.monotonic()
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def load_json(out, name, refresh):
    path = os.path.join(out, "json", name + ".json")
    if refresh or not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        data = fetch(JSON_URL.format(name))
        with open(path, "wb") as f:
            f.write(data)
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def art_key(dds):
    """`Art/2DItems/X.dds` → `Art/2DItems/X` (the Pages site serves `.webp`)."""
    return dds[:-4] if dds.lower().endswith(".dds") else dds


def manifest(out, refresh):
    bases = load_json(out, "base_items", refresh)
    uniques = load_json(out, "uniques", refresh)
    gems = load_json(out, "skill_gems", refresh)
    names = {}
    for b in bases.values():
        if b.get("item_class") not in EQUIPMENT or b.get("release_state") == "unreleased":
            continue
        dds = (b.get("visual_identity") or {}).get("dds_file")
        if dds and b.get("name"):
            names.setdefault("base:" + b["name"], dds)
    # What a modifier came from (the Build page's item tooltip): the socketed rune,
    # soul core or idol, and the essence.
    for b in bases.values():
        if b.get("release_state") == "unreleased" or not b.get("name"):
            continue
        dds = (b.get("visual_identity") or {}).get("dds_file")
        if not dds:
            continue
        if b.get("item_class") == "SoulCore":
            names.setdefault("socket:" + b["name"], dds)
        elif b.get("item_class") == "StackableCurrency" and "Essence of" in b["name"]:
            names.setdefault("essence:" + b["name"], dds)
    for u in uniques.values():
        if u.get("is_alternate_art"):
            continue
        dds = (u.get("visual_identity") or {}).get("dds_file")
        if dds and u.get("name"):
            names.setdefault("unique:" + u["name"], dds)
    for g in gems.values():
        item = g.get("base_item") or {}
        name = item.get("display_name") or ""
        if not name or name.startswith("[") or item.get("release_state") == "unreleased":
            continue
        dds = g.get("icon_dds_file")
        if not dds:
            # No skill icon: the gem item's own art.
            dds = ((bases.get(item.get("id")) or {}).get("visual_identity") or {}).get("dds_file")
        if dds:
            names.setdefault("gem:" + name, dds)
    return names


def main():
    args = sys.argv[1:]
    out = "target/icon-src"
    limit = None
    refresh = "--refresh-json" in args
    if "--out" in args:
        out = args[args.index("--out") + 1]
    if "--limit" in args:
        limit = int(args[args.index("--limit") + 1])
    names = manifest(out, refresh)
    if limit is not None:
        # A few of each kind, to check the mapping.
        picked = {}
        for kind in ("base:", "unique:", "gem:", "socket:", "essence:"):
            for k in sorted(n for n in names if n.startswith(kind))[: max(1, limit // 3)]:
                picked[k] = names[k]
        names = picked
    with open(os.path.join(out, "manifest.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(
            {"commit": REPOE_COMMIT, "version": REPOE_VERSION, "names": dict(sorted(names.items()))},
            f,
            ensure_ascii=False,
            indent=0,
        )
    paths = sorted({art_key(d) for d in names.values()})
    todo = [p for p in paths if not os.path.exists(os.path.join(out, "art", p + ".webp"))]
    print(f"{len(names)} names, {len(paths)} art files, {len(todo)} to download "
          f"(~{len(todo) * MIN_INTERVAL / 60:.0f} min at most 4 requests/s)")
    failed, size, start = [], 0, time.monotonic()
    for i, p in enumerate(todo, 1):
        url = ART_URL.format(urllib.request.quote(p))
        try:
            data = fetch(url)
        except urllib.error.HTTPError as e:
            failed.append(f"{p}: HTTP {e.code}")
            continue
        except (urllib.error.URLError, TimeoutError) as e:
            failed.append(f"{p}: {e}")
            continue
        dest = os.path.join(out, "art", p + ".webp")
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        with open(dest + ".part", "wb") as f:
            f.write(data)
        os.replace(dest + ".part", dest)
        size += len(data)
        if i % 100 == 0 or i == len(todo):
            print(f"  {i}/{len(todo)}  {size / 1e6:.1f} MB  {time.monotonic() - start:.0f} s", flush=True)
    for f in failed:
        print("failed:", f)
    print(f"done: {len(todo) - len(failed)} downloaded, {len(failed)} failed")


if __name__ == "__main__":
    main()
