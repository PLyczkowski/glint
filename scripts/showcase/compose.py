"""Composite raw Light and Dark Slate captures onto a dark grey background with layered drop shadows."""

from __future__ import annotations

import argparse
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_LIGHT = ROOT / ".tmp" / "showcase" / "light_raw.png"
DEFAULT_DARK = ROOT / ".tmp" / "showcase" / "dark_raw.png"
DEFAULT_OUT = ROOT / "screenshots" / "showcase.png"

# Dark grey studio background so both the Light and Dark windows pop cleanly.
BG_COLOR = (30, 32, 36, 255)


def rounded_mask(size: tuple[int, int], radius: int, scale: int = 4) -> Image.Image:
    w, h = size
    hi = Image.new("L", (w * scale, h * scale), 0)
    draw = ImageDraw.Draw(hi)
    draw.rounded_rectangle(
        (0, 0, w * scale - 1, h * scale - 1),
        radius=radius * scale,
        fill=255,
    )
    return hi.resize((w, h), Image.Resampling.LANCZOS)


def prepare_window(img_path: Path, radius: int, border_rgba: tuple[int, int, int, int]) -> Image.Image:
    im = Image.open(img_path).convert("RGBA")
    # Crop Windows 10's 8 px invisible DWM resize border on left, right, and bottom.
    im = im.crop((8, 0, im.width - 8, im.height - 8))
    w, h = im.size
    mask = rounded_mask((w, h), radius)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.paste(im, (0, 0), mask)

    border_hi_scale = 4
    bw, bh = w * border_hi_scale, h * border_hi_scale
    border_layer = Image.new("RGBA", (bw, bh), (0, 0, 0, 0))
    bdraw = ImageDraw.Draw(border_layer)
    bdraw.rounded_rectangle(
        (border_hi_scale // 2, border_hi_scale // 2, bw - border_hi_scale // 2 - 1, bh - border_hi_scale // 2 - 1),
        radius=radius * border_hi_scale,
        outline=border_rgba,
        width=border_hi_scale,
    )
    border_img = border_layer.resize((w, h), Image.Resampling.LANCZOS)
    return Image.alpha_composite(out, border_img)


def add_layered_shadow(
    canvas: Image.Image,
    pos: tuple[int, int],
    win_size: tuple[int, int],
    radius: int,
    layers: list[tuple[int, int, int, int]],
) -> None:
    """layers: list of (dx, dy, blur_radius, alpha)."""
    x, y = pos
    w, h = win_size
    mask = rounded_mask((w, h), radius)
    for dx, dy, blur, alpha in layers:
        pad = blur * 3 + 8
        shadow = Image.new("RGBA", (w + pad * 2, h + pad * 2), (0, 0, 0, 0))
        fill = Image.new("RGBA", (w, h), (0, 0, 0, alpha))
        shadow.paste(fill, (pad, pad), mask)
        shadow = shadow.filter(ImageFilter.GaussianBlur(blur))
        canvas.alpha_composite(shadow, (x - pad + dx, y - pad + dy))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--light", type=Path, default=DEFAULT_LIGHT)
    parser.add_argument("--dark", type=Path, default=DEFAULT_DARK)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = parser.parse_args()

    radius = 10
    light_win = prepare_window(args.light, radius, border_rgba=(215, 222, 232, 180))
    dark_win = prepare_window(args.dark, radius, border_rgba=(105, 114, 128, 175))

    lw, lh = light_win.size
    dw, dh = dark_win.size

    # Light window behind (top-left), Dark window in front (offset right and down).
    margin_left, margin_top = 72, 56
    offset_x, offset_y = 160, 148
    margin_right, margin_bottom = 88, 92

    cw = margin_left + offset_x + dw + margin_right
    ch = margin_top + offset_y + dh + margin_bottom
    canvas = Image.new("RGBA", (cw, ch), BG_COLOR)

    light_pos = (margin_left, margin_top)
    dark_pos = (margin_left + offset_x, margin_top + offset_y)

    add_layered_shadow(
        canvas,
        light_pos,
        (lw, lh),
        radius,
        layers=[(0, 6, 14, 95), (0, 22, 36, 120)],
    )
    canvas.alpha_composite(light_win, light_pos)

    add_layered_shadow(
        canvas,
        dark_pos,
        (dw, dh),
        radius,
        layers=[(0, 4, 10, 125), (0, 18, 30, 155), (0, 36, 52, 125)],
    )
    canvas.alpha_composite(dark_win, dark_pos)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    canvas.convert("RGB").save(args.out, format="PNG", optimize=True)
    print(f"Saved showcase ({cw} x {ch}) -> {args.out}")


if __name__ == "__main__":
    main()
