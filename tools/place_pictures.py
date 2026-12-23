#!/usr/bin/env python3
"""Puts the painted pictures where the README and the site look for them.

    python3 tools/place_pictures.py <painted>

<painted> holds what tools/screenshots.py painted, plus themes.webp from
tools/themes_film.py and demo.webp and demo.gif from tools/demo.py. The site
gets smaller WebP copies, and the picture that a shared link shows.
"""
import glob, os, shutil, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
README = ("welcome desk rainbow custom focus menu progress goals files board new-book help spelling "
          "history export conflicts pomodoros visualizers manuscript paperback").split()
SITE = ("welcome menu progress goals files board history export focus help manuscript paperback "
        "conflicts pomodoros visualizers").split()


def webp(src, dst):
    """A WebP of `src`: without any loss when that costs next to nothing."""
    img = Image.open(src).convert("RGB")
    img.save(dst, quality=86, method=6)
    img.save(dst + ".whole", "WEBP", lossless=True, method=6)
    if os.path.getsize(dst + ".whole") < os.path.getsize(dst) * 1.15:
        os.replace(dst + ".whole", dst)
    else:
        os.remove(dst + ".whole")
    return os.path.getsize(dst)


def link_picture(rainbow, dst):
    """What a shared link shows, 1200 by 630: the desk in Rainbow, as large as
    it can stand, cut at the bottom so its words can be read."""
    desk = Image.open(rainbow).convert("RGB")
    scale = 0.85
    page = desk.crop((2, 0, 3, desk.height)).resize((1200, round(desk.height * scale))).crop((0, 0, 1200, 630))
    desk = desk.resize((round(desk.width * scale), round(desk.height * scale)), Image.LANCZOS)
    page.paste(desk.crop((0, 0, desk.width, 630)), ((1200 - desk.width) // 2, 0))
    page.save(dst, optimize=True)


def main():
    painted = sys.argv[1]
    here = lambda *way: os.path.join(ROOT, *way)
    for name in README:
        shutil.copyfile(os.path.join(painted, f"{name}.png"), here("assets/screenshots", f"{name}.png"))
    shutil.copyfile(os.path.join(painted, "themes.webp"), here("assets/screenshots/themes.webp"))
    for end in ("webp", "gif"):
        shutil.copyfile(os.path.join(painted, f"demo.{end}"), here("assets/readme", f"demo.{end}"))
    shutil.copyfile(os.path.join(painted, "demo.webp"), here("site/public/shots/demo.webp"))
    size = sum(webp(os.path.join(painted, f"{name}.png"), here("site/public/shots", f"{name}.webp")) for name in SITE)
    for src in sorted(glob.glob(os.path.join(painted, "themes", "*.png"))):
        name = os.path.splitext(os.path.basename(src))[0]
        size += webp(src, here("site/public/shots/themes", f"{name}.webp"))
    link_picture(os.path.join(painted, "rainbow.png"), here("site/public/og.png"))
    print(f"placed; the site's pictures weigh {size // 1024} KB")


if __name__ == "__main__":
    main()
