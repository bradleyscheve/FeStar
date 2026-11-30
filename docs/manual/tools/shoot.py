#!/usr/bin/env python3
"""Drive FeStar on a virtual display and take annotated screenshots.

The manual's pictures come from this script. Start FeStar on display :77 with
the demo data, then run for example:

    shoot.py click 70 15          # click at x, y
    shoot.py type "RR Lyr"        # type text
    shoot.py key Return
    shoot.py snap 03-menu "circle:70,15,16 arrow:200,60,110,30 num:1,70,40"

Marks (positions in screen pixels):
    circle:x,y,r      a red ring
    rect:x,y,w,h      a red rectangle
    arrow:x1,y1,x2,y2 a red arrow pointing at x2,y2
    num:n,x,y         a red badge with the step number n
"""
import math
import os
import subprocess
import sys
import time

from PIL import Image, ImageDraw, ImageFont

DISPLAY = os.environ.get("SHOOT_DISPLAY", ":77")
ENV = dict(os.environ, DISPLAY=DISPLAY)
OUT = os.path.join(os.path.dirname(__file__), "..", "images")
RED = (235, 40, 40)


def xdo(*args):
    subprocess.run(["xdotool", *map(str, args)], env=ENV, check=True)


def click(x, y, button=1, settle=0.6):
    xdo("mousemove", x, y)
    time.sleep(0.15)
    xdo("click", button)
    time.sleep(settle)


def drag(x1, y1, x2, y2):
    xdo("mousemove", x1, y1)
    time.sleep(0.2)
    xdo("mousedown", 1)
    steps = 12
    for i in range(1, steps + 1):
        xdo("mousemove", int(x1 + (x2 - x1) * i / steps), int(y1 + (y2 - y1) * i / steps))
        time.sleep(0.05)
    xdo("mouseup", 1)
    time.sleep(0.8)


def type_text(text):
    xdo("type", "--delay", 40, text)
    time.sleep(0.4)


def key(name):
    xdo("key", name)
    time.sleep(0.5)


def grab():
    path = "/tmp/shoot-raw.png"
    subprocess.run(["import", "-window", "root", path], env=ENV, check=True)
    return Image.open(path).convert("RGB")


def font(size):
    for f in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    return ImageFont.load_default()


def annotate(img, marks):
    d = ImageDraw.Draw(img)
    for m in marks.split():
        kind, _, rest = m.partition(":")
        v = [float(x) for x in rest.split(",")] if kind != "num" else None
        if kind == "circle":
            x, y, r = v
            d.ellipse([x - r, y - r, x + r, y + r], outline=RED, width=4)
        elif kind == "rect":
            x, y, w, h = v
            d.rectangle([x, y, x + w, y + h], outline=RED, width=4)
        elif kind == "arrow":
            x1, y1, x2, y2 = v
            d.line([x1, y1, x2, y2], fill=RED, width=4)
            a = math.atan2(y2 - y1, x2 - x1)
            for s in (-0.45, 0.45):
                d.line([x2, y2, x2 - 16 * math.cos(a + s), y2 - 16 * math.sin(a + s)], fill=RED, width=4)
        elif kind == "num":
            n, x, y = rest.split(",")
            x, y = float(x), float(y)
            d.ellipse([x - 13, y - 13, x + 13, y + 13], fill=RED, outline=(255, 255, 255), width=2)
            d.text((x, y), n, fill=(255, 255, 255), font=font(16), anchor="mm")
    return img


def snap(name, marks=""):
    img = annotate(grab(), marks)
    path = os.path.join(OUT, name + ".png")
    img.save(path, optimize=True)
    print("saved", os.path.normpath(path))


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "click":
        for i in range(0, len(args), 2):
            click(int(args[i]), int(args[i + 1]))
    elif cmd == "drag":
        drag(*map(int, args))
    elif cmd == "type":
        type_text(args[0])
    elif cmd == "key":
        key(args[0])
    elif cmd == "raw":
        grab().save(args[0] if args else "/tmp/cur.png")
    elif cmd == "snap":
        snap(args[0], args[1] if len(args) > 1 else "")
    else:
        sys.exit(__doc__)
