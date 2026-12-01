# Pungkas brand assets

The mark is **Satu Tarikan**: one continuous ribbon. It starts as the short arm
of a check, turns at the vertex, and the long arm sweeps up and curls into a
timer ring. The ring opens where the arm arrives, so the silhouette is a single
flow rather than a check with a separate circle.

Four colours run along the ribbon, warm to cool: coral, amber, periwinkle,
azure. The order is coral, amber, periwinkle, azure because amber meets azure
through green; routing the blend through periwinkle keeps the transition clean.

Everything here is true vector. The SVG is the master and every PNG, ICO entry
and ICNS entry is rasterised from it.

## Files

| File | Use |
| --- | --- |
| `pungkas-icon.svg` | Master, light tile. Use for print, web, and further exports. |
| `pungkas-icon-dark.svg` | Dark tile variant for dark backgrounds and dark taskbars. |
| `pungkas-icon-mono.svg` | One-colour variant. Uses `currentColor`, so CSS can tint it. |
| `pungkas.ico` | Windows executable, shortcut, and window icon (16-256 px). |
| `pungkas.icns` | macOS app bundle icon (16-1024 px). |
| `png/light/pungkas-*.png` | Light PNG set, 16 px to 1024 px. |
| `png/dark/pungkas-*.png` | Dark PNG set, 16 px to 1024 px. |
| `png/mono/pungkas-*.png` | Monochrome PNG set, 16 px to 1024 px. |
| `pungkas-icon-256.png`, `-512.png`, `-1024.png` | Light previews kept at the folder root. |

Copies for the app and the mock live in `assets/icon/`, `crates/app/assets/`,
and `docs/mock/favicon.png`.

## Palette

| Role | Value |
| --- | --- |
| Tile, top | `#2A63C8` |
| Tile, middle | `#0B2E77` |
| Tile, bottom | `#04164A` |
| Tile hairline | `#FFFFFF` at 13% |
| Coral | `#FF6A4D` |
| Amber | `#FFC21A` |
| Periwinkle | `#A99BE8` |
| Azure | `#4FA8FF` |

The dark tile uses `#123B7A` to `#020A22` and lifts each ribbon colour one step
(`#FF7C60`, `#FFD24D`, `#BDB2F0`, `#6FBBFF`).

## Geometry

- Canvas 1024 × 1024, tile radius 224, inner hairline inset 18 px.
- Ribbon stroke 84 px, rounded caps and joins, scaled to 0.92 about the optical
  centre at (512, 500). The centre sits 12 px above the geometric middle
  because the ring makes the mark top-heavy.
- The ribbon is one `path` with one `linearGradient` (`gradientUnits` in user
  space) so nothing is faked with filters or stacked copies.
- The check vertex is the lowest point of the mark; the ring opening faces the
  vertex so the two halves read as one gesture.

## Small sizes

The 16 px and 20 px exports are the hard case. The check and the ring both stay
visible, but the ring's hole closes into a solid head, which still reads as a
tick with a curl. Nothing is redrawn per size: every PNG is a LANCZOS
downsample of the same 1024 px render, so the shape never drifts between sizes.

For a strict one-colour context use `pungkas-icon-mono.svg`. It is the same
single stroke, so it tints cleanly on light or dark surfaces.

## Regenerating

`tools/build_brand.py` holds the geometry as plain numbers. There is no
tracing step and no raster input.

```sh
python3 tools/build_brand.py   # writes SVGs, PNGs, ICO, ICNS and copies
python3 tools/verify_brand.py  # checks sizes, formats and the ICNS table
```

Both scripts need Pillow and CairoSVG (`pip install pillow cairosvg`). The
output is deterministic: the same script produces the same pixels.

## Design rules

- Keep it one stroke. Do not split the ribbon into a check plus a ring, and do
  not add end caps or a second colour pass.
- Keep the ring opening at the vertex. Closing the loop turns the mark into a
  letter.
- Keep the warm-to-cool order. Coral and amber belong on the check, azure on
  the ring; periwinkle is the bridge.
- Keep the tile radius at 224/1024 and the hairline at 8 px inset 18 px.
- Do not reduce the stroke below 80 px or above 90 px at 1024. Thinner loses
  the ring at 16 px; thicker closes the hole at 48 px.
