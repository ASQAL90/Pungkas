#!/usr/bin/env python3
"""Build the Pungkas brand package from the hand-built Satu Tarikan master.

The mark is one continuous ribbon. It starts as the short arm of a check,
turns at the vertex, and the long arm sweeps up and curls into a timer ring
whose opening sits where the arm enters. Four colours run along the ribbon:
coral, amber, azure, periwinkle.

Geometry lives here as plain numbers, so the SVG is the master and every PNG,
ICO and ICNS entry is derived from it. No tracing, no raster input.

Outputs:
  assets/brand/pungkas-icon.svg          light master
  assets/brand/pungkas-icon-dark.svg     dark tile variant
  assets/brand/pungkas-icon-mono.svg     currentColor variant
  assets/brand/pungkas-icon-{256,512,1024}.png
  assets/brand/png/{light,dark,mono}/pungkas-{16..1024}.png
  assets/brand/pungkas.ico
  assets/brand/pungkas.icns
  assets/icon/icon-*.png, pungkas.ico, pungkas.icns, pungkas.svg
  crates/app/assets/pungkas.ico, icon-256.rgba, icon-mono-128.rgba
  docs/mock/favicon.png
"""

from __future__ import annotations

import io
import struct
from pathlib import Path

import cairosvg
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256, 512, 1024]

# One ribbon: check, then the long arm curls into a 3/4 ring. The ring opens
# where the arm arrives, so the stroke reads as one flow rather than a check
# plus a separate circle.
GLYPH = (
    "M 252 500 L 440 700 L 700 415 "
    "C 790 320 838 196 745 146 "
    "C 645 94 505 190 494 314 "
    "C 483 414 512 476 552 488"
)
STROKE = 84
# Breathing room between the ribbon and the tile edge.
SCALE = 0.92

# The stops run coral, amber, periwinkle, azure. Amber to azure directly
# blends through green, so the ribbon passes through periwinkle instead: the
# warm check meets the cool ring over a pale violet, and no olive band appears.
LIGHT = {
    "tile": [("#2A63C8", 0.0), ("#0B2E77", 0.55), ("#04164A", 1.0)],
    "flow": ["#FF6A4D", "#FFC21A", "#A99BE8", "#4FA8FF"],
    "hairline": 0.13,
}
DARK = {
    "tile": [("#123B7A", 0.0), ("#071F52", 0.55), ("#020A22", 1.0)],
    "flow": ["#FF7C60", "#FFD24D", "#BDB2F0", "#6FBBFF"],
    "hairline": 0.10,
}

# Optical centre. The ring makes the mark top-heavy, so it sits a little above
# the geometric middle of the tile.
CENTRE = (512.0, 500.0)


def glyph_bbox() -> tuple[float, float, float, float]:
    """Render the stroke on its own and read the alpha bounds."""
    doc = (
        '<?xml version="1.0" encoding="UTF-8"?>'
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" '
        'viewBox="0 0 1024 1024">'
        f'<path d="{GLYPH}" fill="none" stroke="#000000" stroke-width="{STROKE}" '
        'stroke-linecap="round" stroke-linejoin="round"/></svg>'
    )
    png = cairosvg.svg2png(bytestring=doc.encode(), output_width=1024, output_height=1024)
    alpha = Image.open(io.BytesIO(png)).convert("RGBA").getchannel("A")
    return alpha.getbbox()


def placement() -> tuple[float, float]:
    """Translate the glyph so its bounds sit on the optical centre."""
    left, top, right, bottom = glyph_bbox()
    dx = CENTRE[0] - (left + right) / 2.0
    dy = CENTRE[1] - (top + bottom) / 2.0
    return round(dx, 1), round(dy, 1)


def glyph_transform() -> str:
    """One transform: centre the glyph, then scale it about the optical centre."""
    dx, dy = placement()
    cx, cy = CENTRE
    tx = round(dx + cx * (1.0 - SCALE), 1)
    ty = round(dy + cy * (1.0 - SCALE), 1)
    return f"translate({tx} {ty}) scale({SCALE})"


def tile_defs(scheme: dict) -> str:
    stops = "".join(
        f'<stop offset="{offset:g}" stop-color="{colour}"/>'
        for colour, offset in scheme["tile"]
    )
    flow = scheme["flow"]
    return f"""
    <linearGradient id="tile" x1="0" y1="0" x2="0.92" y2="1">
      {stops}
    </linearGradient>
    <linearGradient id="flow" gradientUnits="userSpaceOnUse"
                    x1="320" y1="730" x2="690" y2="190">
      <stop offset="0" stop-color="{flow[0]}"/>
      <stop offset="0.30" stop-color="{flow[1]}"/>
      <stop offset="0.58" stop-color="{flow[2]}"/>
      <stop offset="1" stop-color="{flow[3]}"/>
    </linearGradient>"""


def icon_svg(dark: bool) -> str:
    scheme = DARK if dark else LIGHT
    tone = "Dark" if dark else "Light"
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"
     viewBox="0 0 1024 1024" role="img" aria-labelledby="title desc">
  <title id="title">Pungkas</title>
  <desc id="desc">{tone} app icon. One continuous ribbon: a check whose long arm
  curls into a timer ring, coloured coral, amber, periwinkle and azure.</desc>
  <defs>{tile_defs(scheme)}
  </defs>
  <rect width="1024" height="1024" rx="224" fill="url(#tile)"/>
  <rect x="18" y="18" width="988" height="988" rx="208" fill="none"
        stroke="#FFFFFF" stroke-opacity="{scheme['hairline']:g}" stroke-width="8"/>
  <g transform="{glyph_transform()}">
    <path d="{GLYPH}" fill="none" stroke="url(#flow)" stroke-width="{STROKE}"
          stroke-linecap="round" stroke-linejoin="round"/>
  </g>
</svg>
"""


def mono_svg() -> str:
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"
     viewBox="0 0 1024 1024" role="img" aria-labelledby="title desc"
     color="#FFFFFF">
  <title id="title">Pungkas</title>
  <desc id="desc">One-colour Pungkas mark. The ribbon is a single stroke, so it
  can be tinted with currentColor.</desc>
  <g transform="{glyph_transform()}">
    <path d="{GLYPH}" fill="none" stroke="currentColor" stroke-width="{STROKE}"
          stroke-linecap="round" stroke-linejoin="round"/>
  </g>
</svg>
"""


def render_set(doc: str, mono: bool) -> dict[int, bytes]:
    """Rasterise once at 1024, then downsample with a good filter."""
    if mono:
        doc = doc.replace("currentColor", "#FFFFFF")
    full = cairosvg.svg2png(bytestring=doc.encode(), output_width=1024, output_height=1024)
    img = Image.open(io.BytesIO(full)).convert("RGBA")
    out: dict[int, bytes] = {}
    for size in SIZES:
        buf = io.BytesIO()
        img.resize((size, size), Image.LANCZOS).save(buf, format="PNG", optimize=True)
        out[size] = buf.getvalue()
    return out


def dib_entry(img: Image.Image) -> bytes:
    """Classic 32-bit BMP icon entry with the AND mask Windows expects."""
    w, h = img.size
    pixels = img.load()
    rows = []
    for y in range(h - 1, -1, -1):
        row = bytearray()
        for x in range(w):
            r, g, b, a = pixels[x, y]
            row += bytes((b, g, r, a))
        rows.append(bytes(row))
    xor = b"".join(rows)
    mask_row = ((w + 31) // 32) * 4
    and_mask = b"\x00" * (mask_row * h)
    header = struct.pack(
        "<IiiHHIIiiII",
        40,
        w,
        h * 2,
        1,
        32,
        0,
        len(xor) + len(and_mask),
        0,
        0,
        0,
        0,
    )
    return header + xor + and_mask


def write_ico(path: Path, pngs: dict[int, bytes]) -> None:
    """BMP entries up to 64 px, PNG entries above, like Windows ships them."""
    entries: list[tuple[int, bytes, bool]] = []
    for size in (16, 20, 24, 32, 40, 48, 64):
        img = Image.open(io.BytesIO(pngs[size])).convert("RGBA")
        entries.append((size, dib_entry(img), False))
    for size in (128, 256):
        entries.append((size, pngs[size], True))

    offset = 6 + 16 * len(entries)
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    payload = bytearray()
    for size, data, _ in entries:
        dim = 0 if size >= 256 else size
        out += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        payload += data
    path.write_bytes(bytes(out + payload))


def write_icns(path: Path, pngs: dict[int, bytes]) -> None:
    entries = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic13", 256),
        (b"ic14", 512),
    ]
    body = b""
    for kind, size in entries:
        data = pngs[size]
        body += kind + struct.pack(">I", len(data) + 8) + data
    path.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def main() -> None:
    BRAND.mkdir(parents=True, exist_ok=True)
    variants = {
        "light": ("pungkas-icon.svg", icon_svg(False), False),
        "dark": ("pungkas-icon-dark.svg", icon_svg(True), False),
        "mono": ("pungkas-icon-mono.svg", mono_svg(), True),
    }

    pngs: dict[str, dict[int, bytes]] = {}
    for variant, (name, doc, mono) in variants.items():
        (BRAND / name).write_text(doc)
        pngs[variant] = render_set(doc, mono)
        out_dir = BRAND / "png" / variant
        out_dir.mkdir(parents=True, exist_ok=True)
        for size, data in pngs[variant].items():
            (out_dir / f"pungkas-{size}.png").write_bytes(data)
        if variant == "light":
            for size in (256, 512, 1024):
                (BRAND / f"pungkas-icon-{size}.png").write_bytes(pngs[variant][size])
        print(f"wrote {name} and {len(SIZES)} pngs")

    ico_path = BRAND / "pungkas.ico"
    write_ico(ico_path, pngs["light"])
    icns_path = BRAND / "pungkas.icns"
    write_icns(icns_path, pngs["light"])
    print("wrote pungkas.ico and pungkas.icns")

    icon_dir = ROOT / "assets" / "icon"
    icon_dir.mkdir(parents=True, exist_ok=True)
    for size in SIZES:
        (icon_dir / f"icon-{size}.png").write_bytes(pngs["light"][size])
    (icon_dir / "pungkas.ico").write_bytes(ico_path.read_bytes())
    (icon_dir / "pungkas.icns").write_bytes(icns_path.read_bytes())
    (icon_dir / "pungkas.svg").write_text((BRAND / "pungkas-icon.svg").read_text())

    app_assets = ROOT / "crates" / "app" / "assets"
    app_assets.mkdir(parents=True, exist_ok=True)
    (app_assets / "pungkas.ico").write_bytes(ico_path.read_bytes())
    icon256 = Image.open(io.BytesIO(pngs["light"][256])).convert("RGBA")
    (app_assets / "icon-256.rgba").write_bytes(icon256.tobytes())
    # One-colour ribbon for the title bar. White pixels keep the alpha shape;
    # egui tints the texture with the current theme ink.
    mono128 = Image.open(io.BytesIO(pngs["mono"][128])).convert("RGBA")
    (app_assets / "icon-mono-128.rgba").write_bytes(mono128.tobytes())

    mock = ROOT / "docs" / "mock"
    if mock.is_dir():
        (mock / "favicon.png").write_bytes(pngs["light"][256])

    print("synced assets/icon, crates/app/assets and the mock favicon")


if __name__ == "__main__":
    main()
