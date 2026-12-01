"""Render design mocks for four Pungkas icon directions.

This script is exploratory. It does not touch the approved brand assets; it
writes preview PNGs to ``docs/mock/icons`` so the direction can be chosen
before a clean vector master is hand-built.

Run: ``python3 tools/icon_mocks.py``
"""

from __future__ import annotations

import math
from pathlib import Path

import cairosvg
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "mock" / "icons"
CACHE = Path.home() / ".cache" / "pungkas-logs" / "icon-mocks"

LIGHT_BG = "#F4EFE6"
DARK_BG = "#14161C"
MONO_BG = "#7C7F86"

CORAL = "#FF6A4D"
AMBER = "#FFC21A"
AZURE = "#4FA8FF"
PERI = "#A99BE8"
CREAM = "#FFF7E6"

FONT_REG = "/system/fonts/DroidSans.ttf"
FONT_BOLD = "/system/fonts/DroidSans-Bold.ttf"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(FONT_BOLD if bold else FONT_REG, size)


def polar(cx: float, cy: float, radius: float, degrees: float) -> tuple[float, float]:
    angle = math.radians(degrees)
    return cx + radius * math.cos(angle), cy + radius * math.sin(angle)


def arc(cx: float, cy: float, radius: float, start: float, end: float) -> str:
    """Clockwise SVG arc in a y-down coordinate system."""
    x0, y0 = polar(cx, cy, radius, start)
    x1, y1 = polar(cx, cy, radius, end)
    sweep = (end - start) % 360
    large = 1 if sweep > 180 else 0
    return (
        f"M {x0:.1f} {y0:.1f} "
        f"A {radius:.1f} {radius:.1f} 0 {large} 1 {x1:.1f} {y1:.1f}"
    )


def defs() -> str:
    return """
  <defs>
    <linearGradient id="tile" x1="0" y1="0" x2="0.92" y2="1">
      <stop offset="0" stop-color="#2A63C8"/>
      <stop offset="0.55" stop-color="#0B2E77"/>
      <stop offset="1" stop-color="#04164A"/>
    </linearGradient>
    <linearGradient id="tileDark" x1="0" y1="0" x2="0.92" y2="1">
      <stop offset="0" stop-color="#123B7A"/>
      <stop offset="0.55" stop-color="#071F52"/>
      <stop offset="1" stop-color="#020A22"/>
    </linearGradient>
    <linearGradient id="cream" x1="200" y1="180" x2="820" y2="840" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFDF5"/>
      <stop offset="1" stop-color="#FFE7BE"/>
    </linearGradient>
    <linearGradient id="flow" x1="320" y1="730" x2="690" y2="190" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FF6A4D"/>
      <stop offset="0.30" stop-color="#FFC21A"/>
      <stop offset="0.58" stop-color="#A99BE8"/>
      <stop offset="1" stop-color="#4FA8FF"/>
    </linearGradient>
  </defs>
"""


def tile(dark: bool) -> str:
    gradient = "tileDark" if dark else "tile"
    return (
        f'<rect x="0" y="0" width="1024" height="1024" rx="224" fill="url(#{gradient})"/>'
        '<rect x="18" y="18" width="988" height="988" rx="208" fill="none" '
        'stroke="#FFFFFF" stroke-opacity="0.13" stroke-width="8"/>'
    )


def notches(inner: float, outer: float, width: float, mono: bool) -> str:
    if mono:
        return ""
    colors = [CORAL, AMBER, AZURE, PERI]
    parts = []
    for angle, color in zip((0, 90, 180, 270), colors):
        x0, y0 = polar(512, 512, inner, angle)
        x1, y1 = polar(512, 512, outer, angle)
        parts.append(
            f'<line x1="{x0:.1f}" y1="{y0:.1f}" x2="{x1:.1f}" y2="{y1:.1f}" '
            f'stroke="{color}" stroke-width="{width}" stroke-linecap="round"/>'
        )
    return "".join(parts)


def glyph_cincin(mono: bool) -> str:
    ink = "#FFFFFF" if mono else "url(#cream)"
    # A timer ring with a gap at the top-right. The check sits inside the ring
    # and its tip points at the gap, so the eye reads one motion: time runs,
    # then the task is finished.
    ring = arc(512, 512, 250, -20, -50)
    check = "M 330 520 L 470 680 L 730 400"
    segments = ""
    if not mono:
        for center, color in zip(
            (60, 150, 240, 300), (CORAL, AMBER, AZURE, PERI)
        ):
            segments += (
                f'<path d="{arc(512, 512, 250, center - 9, center + 9)}" fill="none" '
                f'stroke="{color}" stroke-width="90" stroke-linecap="butt"/>'
            )
    return (
        f'<path d="{ring}" fill="none" stroke="{ink}" stroke-width="90" '
        'stroke-linecap="round"/>'
        + segments
        + f'<path d="{check}" fill="none" stroke="{ink}" stroke-width="86" '
        'stroke-linecap="round" stroke-linejoin="round"/>'
    )


def glyph_lembar(mono: bool, dark: bool) -> str:
    note_fill = "#FFFFFF" if mono else "url(#cream)"
    fold_fill = "#FFFFFF" if mono else "#F2BE3C"
    fold_opacity = ' fill-opacity="0.62"' if mono else ""
    check_color = "#FFFFFF" if mono else ("#061A44" if dark else "#0A2A6E")
    tabs = ""
    if not mono:
        for y, color in zip((470, 540, 610, 680), (CORAL, AMBER, AZURE, PERI)):
            tabs += (
                f'<rect x="742" y="{y}" width="66" height="48" rx="16" fill="{color}"/>'
            )
    timer = (
        f'<path d="{arc(700, 310, 42, 120, 330)}" fill="none" stroke="#B9780E" '
        'stroke-width="13" stroke-linecap="round"/>'
    )
    return (
        f'<rect x="250" y="230" width="520" height="560" rx="38" fill="{note_fill}"/>'
        f'<path d="M 770 230 L 770 430 L 570 230 Z" fill="{fold_fill}"{fold_opacity}/>'
        '<path d="M 570 230 L 770 430" fill="none" stroke="#C98B16" stroke-width="9" '
        'stroke-opacity="0.55"/>'
        + timer
        + f'<path d="M 350 540 L 480 670 L 680 430" fill="none" stroke="{check_color}" '
        'stroke-width="94" stroke-linecap="round" stroke-linejoin="round"/>'
        + tabs
    )


def glyph_tarikan(mono: bool) -> str:
    ink = "#FFFFFF" if mono else "url(#flow)"
    # One continuous ribbon: check at the bottom, long arm sweeps up and curls
    # into a timer ring whose opening faces the vertex. Same geometry as the
    # master in tools/build_brand.py.
    path = (
        "M 252 500 L 440 700 L 700 415 "
        "C 790 320 838 196 745 146 "
        "C 645 94 505 190 494 314 "
        "C 483 414 512 476 552 488"
    )
    return (
        '<g transform="translate(29 124.5) scale(0.92)">'
        f'<path d="{path}" fill="none" stroke="{ink}" stroke-width="84" '
        'stroke-linecap="round" stroke-linejoin="round"/></g>'
    )


def glyph_monogram(mono: bool) -> str:
    ink = "#FFFFFF" if mono else "url(#cream)"
    # A clear vertical stem plus a bowl with a timer gap on the right. Four
    # colour segments on the bowl carry the priority scale.
    bowl_top = arc(360, 430, 150, -90, -6)
    bowl_bottom = arc(360, 430, 150, 6, 90)
    stem = "M 360 760 L 360 280"
    segments = ""
    if not mono:
        for center, color in zip((-72, -38, 38, 72), (CORAL, AMBER, AZURE, PERI)):
            segments += (
                f'<path d="{arc(360, 430, 150, center - 5, center + 5)}" fill="none" '
                f'stroke="{color}" stroke-width="102" stroke-linecap="butt"/>'
            )
    return (
        f'<path d="{stem}" fill="none" stroke="{ink}" stroke-width="100" '
        'stroke-linecap="round"/>'
        f'<path d="{bowl_top}" fill="none" stroke="{ink}" stroke-width="100" '
        'stroke-linecap="round"/>'
        f'<path d="{bowl_bottom}" fill="none" stroke="{ink}" stroke-width="100" '
        'stroke-linecap="round"/>'
        + segments
    )


DIRECTIONS = {
    "cincin": ("Cincin Pungkas", glyph_cincin),
    "lembar": ("Lembar Lipat", glyph_lembar),
    "tarikan": ("Satu Tarikan", glyph_tarikan),
    "monogram": ("Monogram P", glyph_monogram),
}


def svg(direction: str, variant: str) -> str:
    _, glyph = DIRECTIONS[direction]
    mono = variant == "mono"
    dark = variant == "dark"
    body = tile(dark) if not mono else ""
    if direction == "lembar":
        body += glyph_lembar(mono, dark)
    else:
        body += glyph(mono)
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" '
        f'viewBox="0 0 1024 1024">{defs()}{body}</svg>'
    )


def render(direction: str, variant: str) -> Image.Image:
    png = cairosvg.svg2png(bytestring=svg(direction, variant).encode(), output_width=1024)
    return Image.open(__import__("io").BytesIO(png)).convert("RGBA")


def resize(image: Image.Image, size: int) -> Image.Image:
    return image.resize((size, size), Image.LANCZOS)


def paste_icon(canvas: Image.Image, icon: Image.Image, x: int, y: int, size: int) -> None:
    small = resize(icon, size)
    canvas.alpha_composite(small, (x, y))


def sheet(direction: str) -> Image.Image:
    title, _ = DIRECTIONS[direction]
    light = render(direction, "light")
    dark = render(direction, "dark")
    mono = render(direction, "mono")

    width, height = 1500, 1010
    canvas = Image.new("RGBA", (width, height), LIGHT_BG)
    draw = ImageDraw.Draw(canvas)
    draw.text((54, 34), title, font=font(38, True), fill="#1A2233")
    draw.text(
        (56, 84),
        "One-flow mark for priority and Pomodoro. Mocks only.",
        font=font(19),
        fill="#5C6370",
    )

    # Light row.
    paste_icon(canvas, light, 56, 130, 384)
    paste_icon(canvas, light, 486, 194, 256)
    paste_icon(canvas, light, 786, 258, 128)
    for i, size in enumerate((64, 32, 24, 16)):
        paste_icon(canvas, light, 956 + i * 78, 290 + (64 - size) // 2, size)
    draw.text((56, 526), "Light", font=font(20, True), fill="#1A2233")

    # Dark row.
    draw.rounded_rectangle((40, 562, width - 40, 846), radius=28, fill=DARK_BG)
    paste_icon(canvas, dark, 56, 566, 272)
    paste_icon(canvas, dark, 366, 598, 208)
    paste_icon(canvas, dark, 610, 638, 128)
    for i, size in enumerate((64, 32, 24, 16)):
        paste_icon(canvas, dark, 780 + i * 78, 670 + (64 - size) // 2, size)
    draw.text((56, 850), "Dark", font=font(20, True), fill="#1A2233")

    # Mono row.
    draw.rounded_rectangle((40, 890, width - 40, 980), radius=20, fill=MONO_BG)
    paste_icon(canvas, mono, 70, 900, 64)
    paste_icon(canvas, mono, 170, 912, 40)
    paste_icon(canvas, mono, 246, 918, 28)
    paste_icon(canvas, mono, 304, 924, 20)
    paste_icon(canvas, mono, 350, 928, 16)
    draw.text((410, 918), "Mono", font=font(18, True), fill="#FFFFFF")

    return canvas


def overview() -> Image.Image:
    width, height = 1600, 900
    canvas = Image.new("RGBA", (width, height), "#ECE6DA")
    draw = ImageDraw.Draw(canvas)
    draw.text((50, 34), "Pungkas icon directions", font=font(40, True), fill="#1A2233")
    draw.text(
        (52, 86),
        "Four one-flow concepts. Light, dark, and small-size behaviour.",
        font=font(20),
        fill="#5C6370",
    )

    column_width = 370
    for index, (key, (title, _)) in enumerate(DIRECTIONS.items()):
        x = 50 + index * column_width
        draw.rounded_rectangle(
            (x, 140, x + 340, 860), radius=24, fill="#F8F3E9", outline="#D8CFBE", width=2
        )
        draw.text((x + 20, 158), title, font=font(23, True), fill="#1A2233")
        light = render(key, "light")
        dark = render(key, "dark")
        draw.text((x + 20, 196), "Light", font=font(15, True), fill="#5C6370")
        paste_icon(canvas, light, x + 42, 218, 256)
        draw.text((x + 20, 492), "Dark", font=font(15, True), fill="#5C6370")
        paste_icon(canvas, dark, x + 42, 514, 256)

        small = render(key, "light")
        for i, size in enumerate((32, 24, 16)):
            paste_icon(canvas, small, x + 24 + i * 46, 812 - size, size)
        draw.text((x + 20, 824), "32 / 24 / 16 px", font=font(15), fill="#5C6370")

    return canvas


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    for direction in DIRECTIONS:
        image = sheet(direction)
        image.save(OUT / f"{direction}.png")
        image.save(CACHE / f"{direction}.png")
        print("wrote", OUT / f"{direction}.png")
    image = overview()
    image.save(OUT / "overview.png")
    image.save(CACHE / "overview.png")
    print("wrote", OUT / "overview.png")


if __name__ == "__main__":
    main()
