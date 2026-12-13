# free signals: https://194-242-56-10.sslip.io/m/gh
"""Assembles the GitHub Pages site: the static pages from `site/` plus the poe.ninja
data mirror under `ninja/`.

A Pages deployment replaces the whole site, and released copies of Valtrix read the
mirror from it, so every build has to produce both parts. This script refuses to
produce an incomplete one: a failed build publishes nothing and the previous
deployment stays.

    python tools/pages_build.py --live https://<owner>.github.io/<repo> [--crawl]

  --crawl    fetch poe.ninja (the hourly run). Without it nothing is asked of poe.ninja:
             the published mirror is carried over unchanged (a push that edits the site).
  --src      site sources (default: site)
  --out      output folder (default: _site, what the Pages artifact is made of)

The carry-over rule: every mirror file of the previous manifest (`ninja/files.json` on
the published site) that was not fetched again in this run is downloaded from the
published site and published again, byte for byte. The one exception: the run crawled
successfully and the file has not been refreshed for MAX_AGE (a league poe.ninja no
longer lists goes away after that).

Standard library only.
"""

import argparse
import json
import os
import re
import shutil
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

import ninja_mirror

UA = "Valtrix-pages-build/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"
MAX_AGE = 7 * 24 * 3600
MAX_FILE = 300 * 1024  # one file of the site sources
MAX_SITE = 1536 * 1024  # all of them
GGG = "isn't affiliated with or endorsed by Grinding Gear Games"
PAGES = ("index.html", "404.html")


class BuildError(Exception):
    pass


def fetch(url: str, attempts: int = 3) -> bytes | None:
    """The body of `url`; `None` for a 404. Any other failure, after the retries, raises."""
    last = None
    for i in range(attempts):
        if i:
            time.sleep(2 * i)
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=30) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return None
            last = e
        except Exception as e:  # noqa: BLE001 - network errors of any kind are retried
            last = e
    raise BuildError(f"{url}: {last}")


def mirror_json(raw: bytes) -> bool:
    """A mirror file is poe.ninja's overview: a JSON object with `lines`."""
    try:
        data = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        return False
    return isinstance(data, dict) and "lines" in data


def check_sources(src: str) -> None:
    for page in PAGES:
        if not os.path.isfile(os.path.join(src, page)):
            raise BuildError(f"{src}/{page} is missing")
    if os.path.exists(os.path.join(src, "ninja")):
        raise BuildError(f"{src}/ninja exists: the mirror is built into the output folder, never into the sources")
    total = 0
    for root, _, files in os.walk(src):
        for name in files:
            size = os.path.getsize(os.path.join(root, name))
            total += size
            if size > MAX_FILE:
                raise BuildError(f"{os.path.join(root, name)}: {size // 1024} KB, over the {MAX_FILE // 1024} KB limit")
    if total > MAX_SITE:
        raise BuildError(f"{src}: {total // 1024} KB, over the {MAX_SITE // 1024} KB limit")


def previous_manifest(live: str, crawled: bool) -> dict | None:
    raw = fetch(f"{live}/ninja/{ninja_mirror.MANIFEST}")
    if raw is None:
        # The name the manifest had until December 2026.
        raw = fetch(f"{live}/ninja/index.json")
    if raw is None:
        if not crawled:
            raise BuildError("no published mirror to carry over (no manifest on the published site); run with --crawl")
        print("no previous manifest: first publication")
        return None
    try:
        prev = json.loads(raw.decode("utf-8"))
        prev["leagues"][0]["slug"]  # shape check
    except (UnicodeDecodeError, ValueError, LookupError, TypeError) as e:
        raise BuildError(f"the published mirror manifest is not a manifest: {e}") from e
    return prev


def carry_over(out: str, live: str, prev: dict | None, fresh: list, crawled: bool, now: int) -> tuple[list, list]:
    """Merges the fresh crawl with the previous manifest. Returns `(leagues, expired)`:
    the manifest entries of everything now under `<out>/ninja`, and the `slug/Type`
    files that were dropped for being older than MAX_AGE."""
    leagues = []
    by_slug = {}
    for lg in fresh:
        entry = {**lg, "fetched_at": {t: now for t in lg["types"]}}
        leagues.append(entry)
        by_slug[entry["slug"]] = entry
    expired = []
    carried = 0
    for old in (prev or {}).get("leagues", []):
        slug = old["slug"]
        if not re.fullmatch(r"[a-z0-9-]+", slug):
            raise BuildError(f"previous manifest: bad league slug {slug!r}")
        times = old.get("fetched_at") or {}
        for t in old.get("types", []):
            if t not in ninja_mirror.TYPES:
                continue  # a type this version no longer mirrors
            entry = by_slug.get(slug)
            if entry and t in entry["types"]:
                continue  # fetched again in this run
            fetched_at = int(times.get(t, prev.get("generated_at", 0)))
            if crawled and now - fetched_at > MAX_AGE:
                expired.append(f"{slug}/{t}")
                continue
            raw = fetch(f"{live}/ninja/{slug}/{t}.json")
            if raw is None or not mirror_json(raw):
                raise BuildError(f"cannot carry over ninja/{slug}/{t}.json: not on the published site or not mirror data")
            path = os.path.join(out, "ninja", slug)
            os.makedirs(path, exist_ok=True)
            with open(os.path.join(path, f"{t}.json"), "wb") as f:
                f.write(raw)
            if entry is None:
                entry = {"id": old["id"], "name": old.get("name", old["id"]), "slug": slug, "types": [], "fetched_at": {}}
                leagues.append(entry)
                by_slug[slug] = entry
            entry["types"].append(t)
            entry["fetched_at"][t] = fetched_at
            carried += 1
    for entry in leagues:
        entry["types"].sort(key=ninja_mirror.TYPES.index)
    leagues = [e for e in leagues if e["types"]]
    print(f"mirror: {sum(len(e['types']) for e in leagues)} files, {carried} carried over, {len(expired)} expired")
    for name in expired:
        print(f"  expired: {name}")
    return leagues, expired


def local_refs(html: str) -> list:
    return re.findall(r"""(?:href|src)\s*=\s*["']([^"']+)["']""", html)


def verify(out: str, live: str, prev: dict | None, expired: list) -> None:
    """Everything a deployment must have. Raises instead of publishing less."""
    prefix = urllib.parse.urlparse(live).path.rstrip("/") + "/"  # "/poe2-valtrix/"
    pages = {}
    for page in PAGES:
        path = os.path.join(out, page)
        if not os.path.isfile(path) or os.path.getsize(path) == 0:
            raise BuildError(f"{page} is missing or empty")
        with open(path, encoding="utf-8") as f:
            pages[page] = f.read()
        if GGG not in pages[page]:
            raise BuildError(f"{page}: the Grinding Gear Games notice is missing")
        # The mirror is public data, but the site does not lead to it.
        if any("ninja/" in ref for ref in local_refs(pages[page])):
            raise BuildError(f"{page} links to the mirror")

    def must_exist(page: str, rel: str) -> None:
        rel = rel.split("#")[0].split("?")[0]
        target = os.path.join(out, *rel.split("/")) if rel else out
        if os.path.isdir(target):
            target = os.path.join(target, "index.html")
        if not os.path.isfile(target):
            raise BuildError(f"{page}: {rel or '/'} does not exist in the site")

    # index.html: relative paths, plus absolute URLs of this site (Open Graph needs
    # them absolute): the published address and the canonical one the page declares.
    own = [live + "/"]
    canonical = re.search(r'rel="canonical" href="([^"]+)"', pages["index.html"])
    if canonical:
        own.append(canonical.group(1).rstrip("/") + "/")
    for ref in local_refs(pages["index.html"]) + re.findall(r'content="(https?://[^"]+)"', pages["index.html"]):
        base = next((b for b in own if ref.startswith(b)), None)
        if base:
            must_exist("index.html", ref[len(base) :])
        elif not re.match(r"[a-z][a-z0-9+.-]*:|#|//", ref, re.I):
            if ref.startswith("/"):
                raise BuildError(f"index.html: {ref} is root-relative; the site is served from {prefix}")
            must_exist("index.html", ref)
    # 404.html is served at any address: only paths from the site's root work in it.
    refs_404 = local_refs(pages["404.html"]) + re.findall(r"url\(([^)]+)\)", pages["404.html"])
    for ref in refs_404:
        ref = ref.strip("\"'")
        if re.match(r"[a-z][a-z0-9+.-]*:|#|//", ref, re.I):
            continue
        if not ref.startswith(prefix):
            raise BuildError(f"404.html: {ref} must start with {prefix}")
        must_exist("404.html", ref[len(prefix) :])
    # Stylesheets: url() relative to the stylesheet.
    for root, _, files in os.walk(out):
        for name in files:
            if name.endswith(".css"):
                with open(os.path.join(root, name), encoding="utf-8") as f:
                    for ref in re.findall(r"url\(([^)]+)\)", f.read()):
                        ref = ref.strip("\"'")
                        if not ref.startswith("data:") and not os.path.isfile(os.path.join(root, *ref.split("/"))):
                            raise BuildError(f"{name}: {ref} does not exist")

    ninja = os.path.join(out, "ninja")
    count = 0
    for root, _, files in os.walk(ninja):
        for name in files:
            path = os.path.join(root, name)
            # Pages serves index.html, and index.json too, as the folder itself.
            if name.endswith(".html") or name.startswith("index."):
                raise BuildError(f"{path}: the mirror folder must not open as a page")
            if os.path.relpath(path, ninja) == ninja_mirror.MANIFEST:
                continue
            with open(path, "rb") as f:
                if not mirror_json(f.read()):
                    raise BuildError(f"{path} is not mirror data")
            count += 1
    if count == 0:
        raise BuildError("the mirror is empty")
    if not os.path.isfile(os.path.join(ninja, ninja_mirror.MANIFEST)):
        raise BuildError(f"ninja/{ninja_mirror.MANIFEST} is missing")
    for old in (prev or {}).get("leagues", []):
        for t in old.get("types", []):
            name = f"{old['slug']}/{t}"
            if t in ninja_mirror.TYPES and name not in expired and not os.path.isfile(os.path.join(ninja, old["slug"], f"{t}.json")):
                raise BuildError(f"ninja/{name}.json was published before and is missing now")
    print(f"verified: {len(PAGES)} pages, {count} mirror files")


def build(src: str, out: str, live: str, crawled: bool) -> None:
    live = live.rstrip("/")
    now = int(time.time())
    check_sources(src)  # before any network request
    if os.path.exists(out):
        shutil.rmtree(out)
    shutil.copytree(src, out)
    prev = previous_manifest(live, crawled)
    fresh = []
    if crawled:
        ok, fresh = ninja_mirror.crawl(out)
        if not ok:
            raise BuildError("the poe.ninja crawl failed; nothing is published")
    leagues, expired = carry_over(out, live, prev, fresh, crawled, now)
    # `generated_at` stays the time of the last successful crawl.
    generated_at = now if crawled else int((prev or {}).get("generated_at", now))
    ninja_mirror.write_manifest(out, ninja_mirror.manifest(leagues, generated_at))
    verify(out, live, prev, expired)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--src", default="site")
    ap.add_argument("--out", default="_site")
    ap.add_argument("--live", required=True, help="URL of the published site, e.g. https://owner.github.io/repo")
    ap.add_argument("--crawl", action="store_true", help="fetch poe.ninja instead of only carrying the mirror over")
    args = ap.parse_args()
    try:
        build(args.src, args.out, args.live, args.crawl)
    except BuildError as e:
        print(f"pages build failed: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
