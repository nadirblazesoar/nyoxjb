#!/usr/bin/env python3
# 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
"""Builds crates/valtrix-expedition/data from a RuneHelper checkout (MIT,
https://github.com/Denzeriko/RuneHelper):

    python tools/expedition_data.py <RuneHelper folder>

* rewards.tsv.gz: the rewards of the Expedition "Runeshape Combinations" panel with the
  quantities they come in and their names in every client language (game texts (c)
  Grinding Gear Games; Traditional Chinese comes from our own game_text.tsv.gz);
* models.bin.gz: RuneHelper's text models (a small convolutional line reader, one per
  client language) with the weights rounded to 8 bits, one scale per filter.
Standard library only; files of the checkout are only read as data.
"""

import gzip
import json
import struct
import sys
from array import array
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
OUT = REPO / "crates" / "valtrix-expedition" / "data"
GAME_TEXT = REPO / "crates" / "valtrix-poe-data" / "data" / "l10n" / "game_text.tsv.gz"
# The column order of the crate's `GameLang`.
LANGS = ["en", "ru", "de", "fr", "es", "pt", "ko", "ja", "zh-Hant", "th"]
MODELS = [l for l in LANGS if l != "zh-Hant"]


def chinese_names():
    out = {}
    for line in gzip.decompress(GAME_TEXT.read_bytes()).decode("utf-8").splitlines():
        cells = line.split("\t")
        if cells[0] == "n" and len(cells) > 9:
            out.setdefault(cells[1], cells[9])
    return out


def rewards(root):
    combos = json.loads((root / "RuneHelper/resources/combinations.json").read_text("utf-8"))["combinations"]
    zh = chinese_names()
    rows = {}
    for c in combos:
        en, count = c["output"], int(c["count"])
        if en.startswith("5x "):
            en, count = en[3:], 5
        row = rows.setdefault(en, {"q": set(), "kind": c["category"], "names": {}})
        row["q"].add(count)
        for lang, name in c.get("names", {}).items():
            if name:
                row["names"].setdefault(lang, name)
        if zh.get(en):
            row["names"]["zh-Hant"] = zh[en]
    lines = []
    for en in sorted(rows):
        r = rows[en]
        names = [en] + [r["names"].get(l, "").replace("\t", " ") for l in LANGS[1:]]
        lines.append("\t".join([r["kind"], ",".join(map(str, sorted(r["q"])))] + names))
    return ("\n".join(lines) + "\n").encode("utf-8")


def packed_model(data):
    """RHOCR3 (float weights) -> the same header, 8-bit weights with one scale per filter."""
    assert data[:8] == b"RHOCR3\0\0"
    pos = 8

    def u32(n=1):
        nonlocal pos
        v = struct.unpack_from(f"<{n}I", data, pos)
        pos += 4 * n
        return v

    out = bytearray()
    height, symbols = u32(2)
    start = pos
    for _ in range(symbols):
        pos += 1 + data[pos]
    out += struct.pack("<II", height, symbols) + data[start:pos]
    (layers,) = u32()
    out += struct.pack("<I", layers)
    for _ in range(layers):
        head = u32(9)
        outputs, inputs, kh, kw = head[:4]
        out += struct.pack("<9I", *head)
        per = inputs * kh * kw
        w = array("f", data[pos : pos + 4 * outputs * per])
        pos += 4 * outputs * per
        bias = data[pos : pos + 4 * outputs]
        pos += 4 * outputs
        for o in range(outputs):
            f = w[o * per : (o + 1) * per]
            scale = max(max(abs(v) for v in f), 1e-9) / 127
            out += struct.pack("<f", scale) + array("b", (round(v / scale) for v in f)).tobytes()
        out += bias
    assert pos == len(data)
    return bytes(out)


def main():
    root = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "rewards.tsv.gz").write_bytes(gzip.compress(rewards(root), 9, mtime=0))
    models = bytearray()
    for lang in MODELS:
        name = "text_model.bin" if lang == "en" else f"text_model_{lang}.bin"
        m = packed_model((root / "RuneHelper/resources" / name).read_bytes())
        models += struct.pack("<I", len(m)) + m
    (OUT / "models.bin.gz").write_bytes(gzip.compress(bytes(models), 9, mtime=0))
    (OUT / "LICENSE-RuneHelper").write_bytes((root / "LICENSE.txt").read_bytes())
    for f in sorted(OUT.iterdir()):
        print(f.name, f.stat().st_size)


if __name__ == "__main__":
    main()
