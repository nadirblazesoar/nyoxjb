# 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
"""Hourly mirror of poe.ninja's PoE 2 economy overviews for Valtrix.

poe.ninja asks desktop apps not to call its API from every user's machine but to go
through their own backend (https://poe.ninja/docs/api). This script is that backend:
a GitHub Actions job runs it once an hour (poe.ninja's PoE 2 data refreshes about
hourly), and the result is published as static files on GitHub Pages, next to the
project's site (`tools/pages_build.py` assembles both). The app reads
`<pages>/ninja/<league-slug>/<Type>.json` — the poe.ninja response, unchanged.

Only the documented public endpoints are used:
  GET /poe2/api/economy/leagues
  GET /poe2/api/economy/exchange/current/overview?league=..&type=..

The crawl itself is `crawl()`; `tools/pages_build.py --crawl` calls it. Run on its own
(`python tools/ninja_mirror.py [out-dir]`, default `_site`) it writes only the mirror.
Env MIRROR_LIMIT=n: first n types only.
"""

import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request

BASE = "https://poe.ninja/poe2/api/economy"
UA = "Valtrix-mirror/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"
# Must match `valtrix_economy::Category::api_type`.
TYPES = [
    "Currency", "Fragments", "Abyss", "UncutGems", "LineageSupportGems", "Essences",
    "SoulCores", "Idols", "Runes", "Ritual", "Expedition", "Delirium", "Breach",
    "Verisium", "Forgemarks",
]
PAUSE = 1.0  # seconds between requests: one polite client
# The list of mirrored files. Not `index.json`: GitHub Pages serves a folder's
# `index.json` as the folder itself, and `ninja/` must not open as a page.
MANIFEST = "files.json"


def slug(league: str) -> str:
    """Same as `valtrix_economy::league_slug`."""
    return re.sub(r"[^a-z0-9]+", "-", league.lower()).strip("-")


def get(url: str):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read().decode("utf-8"))


def crawl(out: str) -> tuple[bool, list]:
    """Fetches every league's overviews into `<out>/ninja/<slug>/<Type>.json`.

    Returns `(ok, leagues)`: `leagues` lists what was written (`id`, `name`, `slug`,
    `types`); `ok` is false when the league list could not be read or more than half of
    the requests failed — such a run must not be published.
    """
    limit = int(os.environ.get("MIRROR_LIMIT", "0")) or len(TYPES)
    try:
        leagues = get(f"{BASE}/leagues")
    except Exception as e:  # noqa: BLE001
        print(f"leagues: {e}", file=sys.stderr)
        return False, []
    written = []
    failures = 0
    for lg in leagues:
        lid = lg["id"]
        entry = {"id": lid, "name": lg.get("name", lid), "slug": slug(lid), "types": []}
        for t in TYPES[:limit]:
            time.sleep(PAUSE)
            q = urllib.parse.urlencode({"league": lid, "type": t})
            try:
                data = get(f"{BASE}/exchange/current/overview?{q}")
            except Exception as e:  # noqa: BLE001 - keep mirroring the rest
                print(f"{lid} / {t}: {e}", file=sys.stderr)
                failures += 1
                continue
            if not isinstance(data, dict) or "lines" not in data:
                print(f"{lid} / {t}: unexpected response", file=sys.stderr)
                failures += 1
                continue
            path = os.path.join(out, "ninja", entry["slug"])
            os.makedirs(path, exist_ok=True)
            with open(os.path.join(path, f"{t}.json"), "w", encoding="utf-8") as f:
                json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
            entry["types"].append(t)
        written.append(entry)
        print(f"{lid}: {len(entry['types'])} types")
    # Publish only if most of it worked; a failed run keeps the previous deployment.
    total = len(leagues) * limit
    return total > 0 and failures <= total // 2, written


def manifest(leagues: list, generated_at: int) -> dict:
    """`ninja/files.json`: what the mirror holds. The app does not read it; the next
    build does, to carry over the files it could not fetch again. `fetched_at` maps a
    type to the time its file was last fetched from poe.ninja."""
    return {"generated_at": generated_at, "source": "https://poe.ninja", "leagues": leagues}


def write_manifest(out: str, index: dict) -> None:
    os.makedirs(os.path.join(out, "ninja"), exist_ok=True)
    with open(os.path.join(out, "ninja", MANIFEST), "w", encoding="utf-8") as f:
        json.dump(index, f, ensure_ascii=False, indent=1)


def main() -> int:
    out = sys.argv[1] if len(sys.argv) > 1 else "_site"
    now = int(time.time())
    ok, leagues = crawl(out)
    for lg in leagues:
        lg["fetched_at"] = {t: now for t in lg["types"]}
    write_manifest(out, manifest(leagues, now))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
