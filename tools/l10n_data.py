"""Builds `crates/valtrix-poe-data/data/l10n/game_text.tsv.gz`: the game's own texts in
English and the nine other languages of the game client (Russian, German, French,
Spanish, Portuguese (Brazil), Korean, Japanese, Traditional Chinese, Thai), so the app
can show item names, modifier lines and passive names in the interface language and
read items copied from a non-English client.

Developer-side, run once per game patch; the app never downloads translations.

Source (pinned, downloaded once into a cache under `target/l10n-src/`):
  Exiled Exchange 2 (https://github.com/Kvan7/Exiled-Exchange-2, MIT (c) 2020
  Alexander Drozdov / 2024 Kvan7; game data (c) Grinding Gear Games), commit `EE2_COMMIT`:
  renderer/public/data/<lang>/items.ndjson and stats.ndjson for en, ru, de, fr, es, pt, ko, ja, cmn-Hant, th.
  Each item row pairs the localized `name` with the English `refName`; each stat row
  pairs the English `ref` with per-language `matchers` (the game's stat texts, numbers
  as `#`, signs folded into the number).

Second source, for what Exiled Exchange 2 does not carry (gem descriptions and tags,
small passives, tree and craft lines the trade site has no filter for): the game's own
tables from GGG's public patch server, exported with pathofexile-dat
(https://github.com/SnosMe/poe-dat-viewer, MIT). Copy `tools/game_tables.json` to
`target/dat-export/config.json`, set its `patch`, run `pathofexile-dat` in that folder.

Output rows (tab separated, `\\n` for line breaks, empty cell = no translation):
  n  <english item / unique / gem name>   ru de fr es pt ko ja zh-Hant th
  p  <english notable / keystone name>    ru de fr es pt ko ja zh-Hant th
  s  <english stat text with #>           ru de fr es pt ko ja zh-Hant th
  d  <english gem description>            ru de fr es pt
  t  <english gem tag>                    ru de fr es pt

Usage (stdlib only):
  python -I tools/l10n_data.py [--cache target/l10n-src] [--out crates/valtrix-poe-data/data/l10n]
  python -I tools/l10n_data.py --check     # coverage of the bundled craft / tree texts
"""

import gzip
import json
import os
import re
import sys
import time
import urllib.request

EE2_COMMIT = "a8d66bf2208866e649863598dd3671c645184dd9"  # master, 2026-12-17
USER_AGENT = "Valtrix-data/1.0 (contact: https://github.com/dvxzr/poe2-valtrix)"
LANGS = ["en", "ru", "de", "fr", "es", "pt", "ko", "ja", "cmn-Hant", "th"]
BASE = f"https://raw.githubusercontent.com/Kvan7/Exiled-Exchange-2/{EE2_COMMIT}/renderer/public/data"


def fetch(cache, lang, name):
    path = os.path.join(cache, "ee2", lang, name)
    if not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        req = urllib.request.Request(f"{BASE}/{lang}/{name}", headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(req, timeout=60) as r:
            data = r.read()
        with open(path, "wb") as f:
            f.write(data)
        time.sleep(1.0)
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def clean(s):
    if s is None or "\ufffd" in s:
        return ""
    return s.replace("\t", " ").replace("\r", "").replace("\n", "\\n").strip()


def flat_stats(rows):
    out = []
    for r in rows:
        out.extend(r["stats"] if "stats" in r else [r])
    return out


def stat_key(s):
    return (s["ref"], s.get("id"), json.dumps(s.get("trade", {}).get("ids", {}), sort_keys=True))


def sig(m):
    return (m.get("value"), bool(m.get("negate")))


def align(en_m, loc_m):
    """Pairs English matchers with localized ones: by (value, negate) when that is
    unique on both sides, else by position."""
    pairs = []
    loc_by_sig = {}
    for m in loc_m:
        loc_by_sig.setdefault(sig(m), []).append(m)
    en_count = {}
    for m in en_m:
        en_count[sig(m)] = en_count.get(sig(m), 0) + 1
    for i, m in enumerate(en_m):
        cands = loc_by_sig.get(sig(m), [])
        if en_count[sig(m)] == 1 and len(cands) == 1:
            pairs.append((m, cands[0]))
        elif i < len(loc_m) and sig(loc_m[i]) == sig(m):
            pairs.append((m, loc_m[i]))
    return pairs


def common_affixes(strings):
    pre = os.path.commonprefix(strings)
    suf = os.path.commonprefix([s[::-1] for s in strings])[::-1]
    return pre, suf


def build(cache):
    items = {l: fetch(cache, l, "items.ndjson") for l in LANGS}
    stats = {l: flat_stats(fetch(cache, l, "stats.ndjson")) for l in LANGS}

    names = {}  # en -> {lang: text}
    for lang in LANGS[1:]:
        for it in items[lang]:
            en, loc = clean(it.get("refName")), clean(it.get("name"))
            if not en or not loc:
                continue
            names.setdefault(en, {}).setdefault(lang, loc)
    en_names = {clean(it.get("refName")) for it in items["en"]}
    names = {k: v for k, v in names.items() if k in en_names}

    lines = {}  # english matcher -> {lang: text}
    passives = {}  # english passive name -> {lang: text}
    for lang in LANGS[1:]:
        by_key = {}
        for s in stats[lang]:
            by_key.setdefault(stat_key(s), s)
        for s in stats["en"]:
            loc = by_key.get(stat_key(s))
            if not loc:
                continue
            pairs = align(s["matchers"], loc["matchers"])
            if s["ref"] == "Allocates #" or s.get("id", "").endswith("keystone_hash"):
                # Option lists naming passives ("Allocates Void", "Passives in Radius
                # of Conduit ..."): notable / keystone names, paired by node id.
                loc_strings = [m["string"] for m in loc["matchers"]]
                en_strings = [m["string"] for m in s["matchers"]]
                lp, ls = common_affixes(loc_strings)
                ep, es_ = common_affixes(en_strings)
                for em, lm in pairs:
                    if em.get("value") is None:
                        continue
                    en_name = clean(em["string"][len(ep) : len(em["string"]) - len(es_)])
                    loc_name = clean(lm["string"][len(lp) : len(lm["string"]) - len(ls)])
                    if en_name and loc_name:
                        passives.setdefault(en_name, {}).setdefault(lang, loc_name)
                continue
            if s.get("id", "").startswith("keystone_") and len(pairs) == 1:
                en_name, loc_name = clean(pairs[0][0]["string"]), clean(pairs[0][1]["string"])
                if en_name and loc_name:
                    passives.setdefault(en_name, {}).setdefault(lang, loc_name)
            if len(s["matchers"]) > 40:
                continue  # big option lists (skill names, keystones on jewels)
            for em, lm in pairs:
                en_t, loc_t = clean(em["string"]), clean(lm["string"])
                if not en_t or not loc_t or en_t.count("#") != loc_t.count("#"):
                    continue
                lines.setdefault(en_t, {}).setdefault(lang, loc_t)
    return names, passives, lines


# ---- the game's own tables -------------------------------------------------

GAME = "target/dat-export"
GAME_LANGS = {
    "ru": "Russian", "de": "German", "fr": "French", "es": "Spanish", "pt": "Portuguese",
    "ko": "Korean", "ja": "Japanese", "cmn-Hant": "Traditional Chinese", "th": "Thai",
}
SHOWN = list(GAME_LANGS)[:5]  # interface languages; the others are only read back


def plain(s):
    """Game text without markup: "[Hit|Hits]" -> "Hits", "<i>{text}" -> "text"."""
    s = re.sub(r"\[(?:[^\[\]|]*\|)?([^\[\]|]*)\]", r"\1", s or "")
    s = re.sub(r"<[^<>{}]{1,20}>\{([^{}]*)\}", r"\1", s)
    return s.replace("\r", "")


def game_table(lang, name):
    with open(f"{GAME}/tables/{lang}/{name}.json", encoding="utf-8") as f:
        return json.load(f)


def holds(cond, v):
    """Whether the range of a description line ("1|#", "!0", "5") takes `v`."""
    if cond.startswith("!"):
        return not holds(cond[1:], v)
    lo, _, hi = cond.partition("|") if "|" in cond else (cond, "", cond)
    return (lo == "#" or float(lo) <= v) and (hi == "#" or v <= float(hi))


def sample(cond):
    tries = (10, 50, 1, -10, 100, 2, 1000, 0, -1, -100)
    return next((v for v in tries if holds(cond, v)), None)


def stat_variants(text):
    """Every description as {language: [(conditions, text)]}."""
    for block in re.split(r"^description.*$", text, flags=re.M)[1:]:
        rows = [l.strip() for l in block.splitlines() if l.strip()]
        if not rows:
            continue
        count = int(rows[0].split()[0])
        out, lang = {"English": []}, "English"
        for l in rows[1:]:
            if m := re.match(r'lang "(.*)"', l):
                lang = m.group(1)
                out[lang] = []
            elif m := re.match(r'(.*?)\s*"((?:[^"\\]|\\.)*)"', l):
                conds = m.group(1).split()
                if len(conds) == count:
                    out[lang].append((conds, m.group(2)))
        yield out


HOLE = re.compile(r"\{(\d*)(?::(\+?)[^{}]*)?\}")


def template(text):
    """Description text with `#` for values, and the order of the values."""
    order = []

    def hole(m):
        order.append(int(m.group(1) or len(order)))
        return (m.group(2) or "") + "#"

    return clean(plain(HOLE.sub(hole, text)).replace("\\n", "\n")), order


def game_lines(wanted):
    """Translations of the stat lines whose shape is in `wanted`."""
    out = {}
    for name in ("passive_skill_stat_descriptions", "passive_skill_aura_stat_descriptions", "stat_descriptions"):
        with open(f"{GAME}/files/data@statdescriptions@{name}.csd", encoding="utf-16") as f:
            text = f.read()
        for d in stat_variants(text):
            for conds, en_raw in d["English"]:
                en, order = template(en_raw)
                if "• " in en and shape(en.replace("\\n", "\n")) not in wanted:
                    en = en.replace("• ", "")  # Path of Building leaves the bullets out
                if shape(en.replace("\\n", "\n")) not in wanted:
                    continue
                values = [sample(c) for c in conds]
                for lang, game in GAME_LANGS.items():
                    same = [t for c, t in d.get(game, []) if c == conds]
                    fits = [
                        t
                        for c, t in d.get(game, [])
                        if None not in values and all(holds(a, v) for a, v in zip(c, values))
                    ]
                    for raw in same + fits:
                        loc, loc_order = template(raw)
                        # Values are filled in order, so it has to be the same one.
                        if loc and loc_order == order:
                            out.setdefault(en, {}).setdefault(lang, loc)
                            break
    return out


def bundled_texts():
    craft = json.load(open("crates/valtrix-craft/data/craft.json", encoding="utf-8"))
    tree = json.load(open("crates/valtrix-build/data/tree.json", encoding="utf-8"))
    gems = json.load(open("crates/valtrix-build/data/gems.json", encoding="utf-8"))["gems"]
    return craft, tree, gems


def add_game(names, passives, lines):
    """Fills what is missing from the game's own tables; returns descriptions and tags."""
    craft, tree, gems = bundled_texts()

    wanted = set()
    for t in [m["t"] for m in craft["mods"]] + [l for t in tree["texts"] for l in t[1:]]:
        wanted.add(shape(t))
        wanted.update(shape(l) for l in t.split("\n"))
    wanted.update(shape(en.replace("\\n", "\n")) for en, tr in lines.items() if len(tr) < len(GAME_LANGS))
    for en, tr in game_lines(wanted).items():
        row = lines.setdefault(en, {})
        for lang, text in tr.items():
            row.setdefault(lang, text)

    def pairs(table, key, value, wanted):
        out = {}
        english = game_table("English", table)
        for lang in SHOWN:
            for a, b in zip(english, game_table(GAME_LANGS[lang], table)):
                en, loc = clean(plain(a[key])), clean(plain(b[value]))
                if en in wanted and loc and loc != en:
                    out.setdefault(en, {}).setdefault(lang, loc)
        return out

    def fill(table, more):
        for en, tr in more.items():
            for lang, text in tr.items():
                table.setdefault(en, {}).setdefault(lang, text)

    fill(passives, pairs("PassiveSkills", "Name", "Name", {t[0] for t in tree["texts"]}))
    fill(names, pairs("ActiveSkills", "DisplayedName", "DisplayedName", {g["n"] for g in gems}))
    fill(names, pairs("Ascendancy", "Name", "Name", set(tree["ascendancies"])))
    texts = {clean(g["d"]) for g in gems if g.get("d")}
    about = pairs("GemEffects", "SupportText", "SupportText", texts)
    fill(about, pairs("ActiveSkills", "Description", "Description", texts))
    # A text Path of Building words differently: the skill itself tells which one it is.
    skill_of = {e["Id"]: e["ActiveSkill"] for e in game_table("English", "GrantedEffects")}
    for lang in SHOWN:
        skills = game_table(GAME_LANGS[lang], "ActiveSkills")
        for g in gems:
            i = skill_of.get(g["e"])
            if g.get("d") and i is not None and (loc := clean(plain(skills[i]["Description"]))):
                about.setdefault(clean(g["d"]), {}).setdefault(lang, loc)
    tags = pairs("GemTags", "Name", "Name", {t for g in gems for t in g["g"]})
    return about, tags


def write(out, names, passives, lines, about, tags):
    os.makedirs(out, exist_ok=True)
    rows = ["# kind\t" + "\t".join(LANGS) + f" (Exiled Exchange 2 {EE2_COMMIT[:7]}, game tables, tools/l10n_data.py)"]
    for kind, table in (("n", names), ("p", passives), ("s", lines), ("d", about), ("t", tags)):
        for en in sorted(table):
            tr = table[en]
            cells = [tr.get(l, "") for l in LANGS[1:]]
            cells = ["" if c == en else c for c in cells]
            if any(cells):
                rows.append("\t".join([kind, en] + cells))
    data = ("\n".join(rows) + "\n").encode("utf-8")
    path = os.path.join(out, "game_text.tsv.gz")
    with open(path, "wb") as f:
        # mtime=0 keeps the file byte-identical between runs.
        f.write(gzip.compress(data, compresslevel=9, mtime=0))
    print(f"{len(names)} names, {len(passives)} passives, {len(lines)} stat lines, {len(about)} gem descriptions;"
          f" {len(data) // 1024} KiB raw -> {os.path.getsize(path) // 1024} KiB {path}")


# ---- coverage check (mirrors crates/valtrix-poe-data/src/l10n.rs) ----------

NUM = re.compile(r"[+-]?(?:\(\s*[+-]?\d+(?:\.\d+)?\s*[-–]\s*[+-]?\d+(?:\.\d+)?\s*\)|\d+(?:\.\d+)?)")


def shape(text):
    return NUM.sub("#", re.sub(r"[+-]#", "#", text))


def check(cache):
    names, passives, lines = build(cache)
    about, _ = add_game(names, passives, lines)
    keys = {shape(k.replace("\\n", "\n")) for k, tr in lines.items() if "ru" in tr}
    craft, tree, gems = bundled_texts()
    def ok(t):
        return shape(t) in keys or all(shape(l) in keys for l in t.split("\n"))

    for label, texts in (
        ("craft mods", [m["t"] for m in craft["mods"]]),
        ("tree stats", [l for t in tree["texts"] for l in t[1:]]),
    ):
        hit = sum(1 for t in texts if ok(t))
        miss = [t for t in texts if not ok(t)]
        print(f"{label}: {hit}/{len(texts)}; e.g. missing: {miss[:8]}")
    names = [t[0] for t in tree["texts"]]
    print(f"tree names with a passive translation: {sum(1 for n in names if n in passives)}/{len(names)}")
    texts = {clean(g["d"]) for g in gems if g.get("d")}
    miss = sorted(texts - set(about))
    print(f"gem descriptions: {len(texts) - len(miss)}/{len(texts)}; e.g. missing: {miss[:5]}")


def main():
    args = sys.argv[1:]
    cache = "target/l10n-src"
    out = "crates/valtrix-poe-data/data/l10n"
    do_check = False
    while args:
        flag = args.pop(0)
        if flag == "--cache":
            cache = args.pop(0)
        elif flag == "--out":
            out = args.pop(0)
        elif flag == "--check":
            do_check = True
        else:
            sys.exit(__doc__)
    if do_check:
        check(cache)
    else:
        tables = build(cache)
        about, tags = add_game(*tables)
        write(out, *tables, about, tags)


if __name__ == "__main__":
    main()
