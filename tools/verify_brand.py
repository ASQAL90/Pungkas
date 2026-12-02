#!/usr/bin/env python3
"""Sanity-check the generated Pungkas brand package."""

from __future__ import annotations

import struct
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256, 512, 1024]


def main() -> int:
    problems = []

    for name in ("pungkas-icon.svg", "pungkas-icon-dark.svg", "pungkas-icon-mono.svg"):
        text = (BRAND / name).read_text()
        if "<image" in text or "base64" in text:
            problems.append(f"{name}: contains raster data")
        if "viewBox=\"0 0 1024 1024\"" not in text:
            problems.append(f"{name}: unexpected viewBox")
        print(f"{name:24s} {len(text):6d} bytes")

    for variant in ("light", "dark", "mono"):
        for size in SIZES:
            path = BRAND / "png" / variant / f"pungkas-{size}.png"
            if not path.is_file():
                problems.append(f"missing {path}")
                continue
            im = Image.open(path)
            if im.size != (size, size):
                problems.append(f"{path}: {im.size}, expected {(size, size)}")
            if im.mode != "RGBA":
                problems.append(f"{path}: mode {im.mode}, expected RGBA")
        print(f"png/{variant:5s} ok")

    ico = Image.open(BRAND / "pungkas.ico")
    print("ico sizes", sorted(ico.info.get("sizes", [])))
    if (256, 256) not in ico.info.get("sizes", set()):
        problems.append("ico: missing 256x256")

    data = (BRAND / "pungkas.icns").read_bytes()
    if data[:4] != b"icns":
        problems.append("icns: bad magic")
    total = struct.unpack(">I", data[4:8])[0]
    if total != len(data):
        problems.append(f"icns: length {total} != {len(data)}")
    pos = 8
    kinds = []
    while pos < len(data):
        kind = data[pos : pos + 4].decode("ascii")
        length = struct.unpack(">I", data[pos + 4 : pos + 8])[0]
        kinds.append(kind)
        pos += length
    print("icns types", kinds)
    for required in ("ic07", "ic08", "ic09", "ic10"):
        if required not in kinds:
            problems.append(f"icns: missing {required}")

    raw = (ROOT / "crates" / "app" / "assets" / "icon-256.rgba").read_bytes()
    if len(raw) != 256 * 256 * 4:
        problems.append(f"icon-256.rgba: {len(raw)} bytes")

    mono = (ROOT / "crates" / "app" / "assets" / "icon-mono-128.rgba").read_bytes()
    if len(mono) != 128 * 128 * 4:
        problems.append(f"icon-mono-128.rgba: {len(mono)} bytes")

    if problems:
        print("\nPROBLEMS")
        for item in problems:
            print(" -", item)
        return 1
    print("\nbrand package ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
