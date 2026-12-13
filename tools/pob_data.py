# 📡 Signals → https://194-242-56-10.sslip.io/m/gh
"""Extracts the compact offline data the Build page needs from a Path of Building
(PoE 2) checkout: skill gem names / tags / descriptions / level requirements and the
passive tree (node positions, connections, names, stats).

Path of Building Community (PoE 2) — https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2
is MIT licensed (© 2016 David Gowor); the game data inside it is © Grinding Gear Games.

Usage (stdlib only, no network):
  git clone --depth 1 https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2 pob2
  python -I tools/pob_data.py pob2 crates/valtrix-build/data [tree-version]

Writes `gems.json` and `tree.json` (minified). Tree version defaults to the newest
`src/TreeData/<major>_<minor>` folder. `tree.json` also holds the sprite rectangles
of the tree's node icon and frame sheets (`skills.webp`, `frame.webp`, game art
© Grinding Gear Games), which `crates/valtrix-app/examples/pack_icons.rs` packs.
"""

import json
import math
import os
import re
import struct
import sys


# ---------------------------------------------------------------------------
# Minimal Lua table-literal reader (enough for PoB's generated data files)
# ---------------------------------------------------------------------------

TOKEN = re.compile(
    r"""
    (?P<ws>\s+|--\[\[.*?\]\]|--[^\n]*)
  | (?P<str>"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')
  | (?P<num>-?(?:0x[0-9a-fA-F]+|\d+\.?\d*(?:[eE][-+]?\d+)?|\.\d+))
  | (?P<name>[A-Za-z_][A-Za-z_0-9]*)
  | (?P<sym>[{}\[\]=,;])
    """,
    re.S | re.X,
)

ESCAPES = {"n": "\n", "t": "\t", "r": "\r", '"': '"', "'": "'", "\\": "\\"}


def unquote(s):
    body = s[1:-1]
    out = []
    i = 0
    while i < len(body):
        c = body[i]
        if c == "\\" and i + 1 < len(body):
            n = body[i + 1]
            if n.isdigit():
                j = i + 1
                while j < len(body) and j < i + 4 and body[j].isdigit():
                    j += 1
                out.append(chr(int(body[i + 1 : j])))
                i = j
                continue
            out.append(ESCAPES.get(n, n))
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def tokens(text):
    for m in TOKEN.finditer(text):
        kind = m.lastgroup
        if kind == "ws":
            continue
        yield kind, m.group()


class Reader:
    def __init__(self, text):
        self.toks = list(tokens(text))
        self.i = 0

    def peek(self, k=0):
        return self.toks[self.i + k] if self.i + k < len(self.toks) else (None, None)

    def take(self):
        t = self.toks[self.i]
        self.i += 1
        return t

    def expect(self, v):
        k, t = self.take()
        if t != v:
            raise ValueError(f"expected {v!r}, got {t!r} at token {self.i}")

    def value(self):
        k, t = self.take()
        if k == "str":
            return unquote(t)
        if k == "num":
            return int(t, 16) if t.lower().startswith(("0x", "-0x")) else (float(t) if any(c in t for c in ".eE") else int(t))
        if k == "name":
            return {"true": True, "false": False, "nil": None}.get(t, t)
        if t == "{":
            return self.table()
        raise ValueError(f"unexpected {t!r} at token {self.i}")

    def table(self):
        arr, obj = [], {}
        while True:
            k, t = self.peek()
            if t == "}":
                self.take()
                break
            if t == "[":
                self.take()
                key = self.value()
                self.expect("]")
                self.expect("=")
                obj[key] = self.value()
            elif k == "name" and self.peek(1)[1] == "=":
                self.take()
                self.take()
                obj[t] = self.value()
            else:
                arr.append(self.value())
            if self.peek()[1] in (",", ";"):
                self.take()
        if obj and arr:
            for i, v in enumerate(arr, 1):
                obj[i] = v
            return obj
        return obj if obj else arr


def read_lua_return(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    start = text.index("return")
    r = Reader(text[start + len("return") :])
    return r.value()


def seq(t):
    """Lua sequence (list, or dict with 1..n keys) → list."""
    if isinstance(t, list):
        return t
    if isinstance(t, dict):
        keys = sorted(k for k in t if isinstance(k, int))
        return [t[k] for k in keys]
    return []


# ---------------------------------------------------------------------------
# Gems
# ---------------------------------------------------------------------------

SKILL_HEAD = re.compile(r'^skills\["([^"]+)"\]\s*=\s*\{', re.M)
DESC = re.compile(r'^\tdescription = "((?:\\.|[^"\\])*)",', re.M)
LEVELS = re.compile(r"^\tlevels = \{\n(.*?)^\t\},", re.M | re.S)
LEVEL_REQ = re.compile(r"\[(\d+)\] = \{[^\n]*?levelRequirement = (\d+)")
SPIRIT = re.compile(r"spiritReservationFlat = (\d+)")


def read_skills(src):
    """grantedEffectId → (description, [level requirement per gem level], spirit)."""
    out = {}
    folder = os.path.join(src, "src", "Data", "Skills")
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".lua"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            text = f.read()
        heads = list(SKILL_HEAD.finditer(text))
        for i, m in enumerate(heads):
            block = text[m.end() : heads[i + 1].start() if i + 1 < len(heads) else len(text)]
            d = DESC.search(block)
            desc = unquote('"' + d.group(1) + '"') if d else ""
            reqs, spirit = [], 0
            lv = LEVELS.search(block)
            if lv:
                pairs = sorted((int(a), int(b)) for a, b in LEVEL_REQ.findall(lv.group(1)))
                reqs = [b for _, b in pairs]
                s = SPIRIT.search(lv.group(1))
                spirit = int(s.group(1)) if s else 0
            out[m.group(1)] = (desc, reqs, spirit)
    return out


def gems(src):
    data = read_lua_return(os.path.join(src, "src", "Data", "Gems.lua"))
    skills = read_skills(src)
    req_tables, req_index = [], {}
    out = []
    for game_id, g in sorted(data.items()):
        name = g.get("name") or ""
        if not name:
            continue
        effect = g.get("grantedEffectId") or ""
        desc, reqs, spirit = skills.get(effect, ("", [], 0))
        key = tuple(reqs)
        if key not in req_index:
            req_index[key] = len(req_tables)
            req_tables.append(list(reqs))
        attr = "s" if g.get("reqStr", 0) >= 50 else "d" if g.get("reqDex", 0) >= 50 else "i" if g.get("reqInt", 0) >= 50 else ""
        if not attr:
            # Mixed requirements: the largest one decides the colour.
            r = {"s": g.get("reqStr", 0), "d": g.get("reqDex", 0), "i": g.get("reqInt", 0)}
            attr = max(r, key=r.get) if max(r.values()) > 0 else ""
        tags = [t.strip() for t in (g.get("tagString") or "").split(",") if t.strip()]
        entry = {
            "id": (g.get("gameId") or game_id).rsplit("/", 1)[-1],
            "e": effect,
            "n": name,
            "t": g.get("gemType") or "",
            "g": tags,
            "a": attr,
            "r": req_index[key],
        }
        if effect.startswith("Support") or "Support" in (g.get("gemType") or "") or g.get("tags", {}).get("support"):
            entry["s"] = 1
        if desc:
            entry["d"] = desc
        if spirit:
            entry["sp"] = spirit
        if g.get("weaponRequirements"):
            entry["w"] = g["weaponRequirements"]
        out.append(entry)
    return {"reqs": req_tables, "gems": out}


# ---------------------------------------------------------------------------
# Passive tree
# ---------------------------------------------------------------------------

def webp_size(path):
    """Pixel size from a WebP header (VP8X / VP8L / VP8)."""
    with open(path, "rb") as f:
        b = f.read(30)
    chunk = b[12:16]
    if chunk == b"VP8X":
        return 1 + int.from_bytes(b[24:27], "little"), 1 + int.from_bytes(b[27:30], "little")
    if chunk == b"VP8L":
        v = int.from_bytes(b[21:25], "little")
        return (v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1
    w, h = struct.unpack("<HH", b[26:30])
    return w & 0x3FFF, h & 0x3FFF


ATTR_ICONS = [
    "Art/2DArt/SkillIcons/passives/plusstrength.png",
    "Art/2DArt/SkillIcons/passives/plusdexterity.png",
    "Art/2DArt/SkillIcons/passives/plusintelligence.png",
]
FRAMES = [
    "PSSkillFrame", "PSSkillFrameActive",
    "NotableFrameUnallocated", "NotableFrameAllocated",
    "KeystoneFrameUnallocated", "KeystoneFrameAllocated",
    "JewelFrameUnallocated", "JewelFrameAllocated",
    "AscendancyFrameNormalUnallocated", "AscendancyFrameNormalAllocated",
    "AscendancyFrameNotableUnallocated", "AscendancyFrameNotableAllocated",
    "AscendancyMiddle",
]

KIND = {"normal": 0, "notable": 1, "keystone": 2, "socket": 3, "class": 4, "asc_start": 5, "attribute": 6}


def tree(src, version):
    t = read_lua_return(os.path.join(src, "src", "TreeData", version, "tree.lua"))
    consts = t["constants"]
    radii = seq(consts["orbitRadii"])
    angles = [seq(a) for a in seq(consts["orbitAnglesByOrbit"])]
    groups = t["groups"]
    nodes = t["nodes"]

    classes = []
    for c in sorted(seq(t["classes"]), key=lambda c: c["integerId"]):
        classes.append(
            {
                "id": c["integerId"],
                "n": c["name"],
                "a": [{"n": a.get("name") or a.get("id"), "i": a.get("internalId", "")} for a in seq(c.get("ascendancies"))],
            }
        )

    texts, text_index = [], {}

    def text_id(name, stats):
        key = (name, tuple(stats))
        if key not in text_index:
            text_index[key] = len(texts)
            texts.append([name] + list(stats))
        return text_index[key]

    sprite_coords = t.get("spriteCoords") or {}
    skills_sheet = sprite_coords.get("skills.webp") or {}
    rects, rect_index = [], {}

    def sprite(path):
        r = skills_sheet.get(path) if path else None
        if not r:
            return -1
        if path not in rect_index:
            rect_index[path] = len(rects)
            rects.append([r["x"], r["y"], r["w"], r["h"]])
        return rect_index[path]

    attr_icons = [sprite(p) for p in ATTR_ICONS]
    frame_sheet = sprite_coords.get("frame.webp") or {}
    frames = {k: [v["x"], v["y"], v["w"], v["h"]] for k, v in frame_sheet.items() if k in FRAMES}

    asc_names = sorted({n.get("ascendancyName") for n in nodes.values() if isinstance(n, dict) and n.get("ascendancyName")})
    out_nodes, pos = [], {}
    for nid, n in sorted((k, v) for k, v in nodes.items() if isinstance(k, int) and isinstance(v, dict)):
        if n.get("isOnlyImage") or n.get("group") is None:
            continue
        g = groups.get(n["group"]) if isinstance(groups, dict) else groups[n["group"] - 1]
        if not g or g.get("isProxy"):
            continue
        o, oi = n.get("orbit", 0), n.get("orbitIndex", 0)
        a = angles[o][oi] if o < len(angles) and oi < len(angles[o]) else 0.0
        x = g["x"] + math.sin(a) * radii[o]
        y = g["y"] - math.cos(a) * radii[o]
        if n.get("classesStart"):
            kind = KIND["class"]
        elif n.get("isAscendancyStart"):
            kind = KIND["asc_start"]
        elif n.get("isJewelSocket"):
            kind = KIND["socket"]
        elif n.get("isKeystone"):
            kind = KIND["keystone"]
        elif n.get("isNotable"):
            kind = KIND["notable"]
        elif n.get("isAttribute"):
            kind = KIND["attribute"]
        else:
            kind = KIND["normal"]
        pos[nid] = (x, y)
        e = [nid, round(x), round(y), kind, text_id(n.get("name") or "", seq(n.get("stats")))]
        asc = n.get("ascendancyName")
        e.append(asc_names.index(asc) + 1 if asc else 0)
        e.append(n.get("stringId") or "")
        e.append(sprite(n.get("icon")))
        # "+5 to any Attribute": the amount a chosen attribute gets.
        amount = 0
        if n.get("isAttribute"):
            for opt in seq(n.get("options")):
                m = re.match(r"\+(\d+) to ", (seq(opt.get("stats")) or [""])[0])
                if m:
                    amount = int(m.group(1))
                    break
        e.append(amount)
        out_nodes.append(e)

    edges = set()
    for nid, n in nodes.items():
        if not isinstance(n, dict) or nid not in pos or n.get("classesStart"):
            continue
        for c in seq(n.get("connections")):
            other = c.get("id")
            on = nodes.get(other)
            if other not in pos or other == nid or not isinstance(on, dict) or on.get("classesStart"):
                continue
            if n.get("ascendancyName") != on.get("ascendancyName"):
                continue
            # Stored from the lower id; the arc direction flips with the order.
            a, b, orbit = (nid, other, c.get("orbit", 0)) if nid < other else (other, nid, -c.get("orbit", 0))
            edges.add((a, b, orbit))
    # One edge per pair (both sides may list the connection).
    seen, out_edges = set(), []
    for a, b, orbit in sorted(edges):
        if (a, b) in seen:
            continue
        seen.add((a, b))
        out_edges.append([a, b, orbit])

    return {
        "version": version,
        "radii": radii,
        "classes": classes,
        "ascendancies": asc_names,
        "texts": texts,
        "nodes": out_nodes,
        "edges": out_edges,
        "bounds": [round(t["min_x"]), round(t["min_y"]), round(t["max_x"]), round(t["max_y"])],
        "sprites": {
            "skills": {"size": list(webp_size(os.path.join(src, "src", "TreeData", version, "skills.webp"))), "rects": rects},
            "frame": {"size": list(webp_size(os.path.join(src, "src", "TreeData", version, "frame.webp"))), "named": frames},
            "attr_icons": attr_icons,
        },
    }


def quests(src):
    """Quest rewards Path of Building keeps in its configuration (`Data/QuestRewards.lua`,
    the entries with `useConfig`): a fixed stat, or a choice between options. The
    configuration key is `quest<Description><Area><Info>`."""
    out = []
    for q in seq(read_lua_return(os.path.join(src, "src", "Data", "QuestRewards.lua"))):
        if q.get("useConfig") is not True:
            continue
        clean = lambda text: "\n".join(l.strip() for l in text.splitlines() if l.strip())
        e = {"a": q["Act"], "d": q["Description"], "area": q["Area"], "info": q["Info"]}
        if q.get("Options"):
            e["opts"] = [clean(o) for o in seq(q["Options"])]
        elif q.get("Stat"):
            e["stat"] = clean(q["Stat"])
        else:
            continue
        out.append(e)
    return out


def runes(src):
    """Rune / soul core / idol name → the modifier lines it gives, over every kind of
    item it fits (`Data/ModRunes.lua`). Tells which socketed item a line comes from."""
    out = {}
    for name, slots in read_lua_return(os.path.join(src, "src", "Data", "ModRunes.lua")).items():
        lines = []
        for slot in slots.values():
            for line in seq(slot):
                for part in str(line).splitlines():
                    if part.strip() and part.strip() not in lines:
                        lines.append(part.strip())
        if lines:
            out[name] = lines
    return dict(sorted(out.items()))


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    args = sys.argv[1:]
    src, out = args[0], args[1]
    folder = os.path.join(src, "src", "TreeData")
    versions = sorted(
        (v for v in os.listdir(folder) if re.fullmatch(r"\d+_\d+", v)),
        key=lambda v: tuple(int(x) for x in v.split("_")),
    )
    version = args[2] if len(args) > 2 else versions[-1]
    os.makedirs(out, exist_ok=True)
    for name, data in (("gems.json", gems(src)), ("tree.json", tree(src, version)), ("quests.json", quests(src)),
                       ("runes.json", runes(src))):
        path = os.path.join(out, name)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
        print(f"{path}: {os.path.getsize(path):,} bytes")


if __name__ == "__main__":
    main()
