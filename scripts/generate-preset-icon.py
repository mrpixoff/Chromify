#!/usr/bin/env python3
"""Generates the built-in minimalist Chrome icon preset (1024x1024 PNG)."""
from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
SCALE = 4
CANVAS = SIZE * SCALE
CENTER = CANVAS // 2
OUT = Path(__file__).resolve().parent.parent / "public" / "presets" / "chrome-minimal.png"


def gradient_background() -> Image.Image:
    image = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    pixels = image.load()
    for y in range(CANVAS):
        t = y / (CANVAS - 1)
        top = (33, 37, 45)
        bottom = (18, 20, 25)
        color = tuple(round(a + (b - a) * t) for a, b in zip(top, bottom))
        for x in range(CANVAS):
            # A soft highlight in the top-left keeps the preset from reading flat.
            dx = (x - CENTER) / CANVAS
            dy = (y - CENTER) / CANVAS
            glow = max(0.0, 1.0 - math.hypot(dx + 0.18, dy + 0.22) * 2.1) * 10
            pixels[x, y] = (
                min(255, color[0] + round(glow)),
                min(255, color[1] + round(glow)),
                min(255, color[2] + round(glow)),
                255,
            )
    return image


def main() -> None:
    image = gradient_background()
    draw = ImageDraw.Draw(image)

    radius = 270 * SCALE
    ring = 52 * SCALE
    box = (CENTER - radius, CENTER - radius, CENTER + radius, CENTER + radius)

    # A white "C" with a deliberate opening at the right, plus a blue dot.
    draw.arc(box, start=38, end=322, fill=(247, 249, 252, 255), width=ring)
    for angle in (38, 322):
        radians = math.radians(angle)
        cx = CENTER + math.cos(radians) * radius
        cy = CENTER + math.sin(radians) * radius
        draw.ellipse(
            (cx - ring / 2, cy - ring / 2, cx + ring / 2, cy + ring / 2),
            fill=(247, 249, 252, 255),
        )

    dot = 30 * SCALE
    draw.ellipse(
        (CENTER + radius - dot, CENTER - dot, CENTER + radius + dot, CENTER + dot),
        fill=(10, 132, 255, 255),
    )

    # A small inner counterweight: a blue disc with a white core.
    inner = 88 * SCALE
    draw.ellipse(
        (CENTER - inner, CENTER - inner, CENTER + inner, CENTER + inner),
        fill=(10, 132, 255, 255),
    )
    core = 38 * SCALE
    draw.ellipse(
        (CENTER - core, CENTER - core, CENTER + core, CENTER + core),
        fill=(247, 249, 252, 255),
    )

    OUT.parent.mkdir(parents=True, exist_ok=True)
    image.resize((SIZE, SIZE), Image.LANCZOS).save(OUT, "PNG")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
