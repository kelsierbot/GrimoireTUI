#!/usr/bin/env python3
"""The desk walking through every theme, for the README: the pictures that
tools/screenshots.py painted into <painted>/themes, one after the other, with
the theme's name underneath.

    python3 tools/themes_film.py <painted> assets/screenshots/themes.webp
"""
import json, os, sys
from PIL import Image, ImageDraw, ImageFont
from screenshots import SIZE, font_file

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FOOT = 40  # the strip under the window, for the name


def main():
    painted, out = sys.argv[1], sys.argv[2]
    themes = json.load(open(os.path.join(ROOT, "site/src/themes.json"), encoding="utf-8"))
    # Rainbow first: it is the still that shows before the film starts.
    themes.sort(key=lambda t: t["name"] != "Rainbow")
    plain = ImageFont.truetype(font_file("Adwaita Mono:style=Regular") or font_file("monospace"), SIZE + 5)
    bold = ImageFont.truetype(font_file("Adwaita Mono:style=Bold") or font_file("monospace"), SIZE + 5)
    frames = []
    for t in themes:
        img = Image.open(os.path.join(painted, "themes", f"{t['slug']}.png")).convert("RGB")
        page = Image.new("RGB", (img.width, img.height + FOOT), img.getpixel((2, img.height - 2)))
        page.paste(img, (0, 0))
        d = ImageDraw.Draw(page)
        right, y = img.width - 48, img.height - 14
        x = right - d.textlength(t["name"], font=bold)
        d.text((x, y), t["name"], font=bold, fill="#ff6ec7" if t["name"] == "Rainbow" else t["accent"])
        lead = "F9 · theme  "
        d.text((x - d.textlength(lead, font=plain), y), lead, font=plain, fill="#8a8a96")
        frames.append(page)
    frames[0].save(out, save_all=True, append_images=frames[1:], loop=0, quality=82, method=6,
                   duration=[2600] + [1700] * (len(frames) - 1))
    print(f"{out}: {len(frames)} themes, {os.path.getsize(out) // 1024} KB, {frames[0].size}")


if __name__ == "__main__":
    main()
