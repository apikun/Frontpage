#!/usr/bin/env python3
"""Generate the toolbar icons that KompoZer's classic theme lacks, in matching style:
24x24, flat gray-blue strokes (#3a3a38 strokes, #3e6fa8 blue accent), transparent bg."""
from PIL import Image, ImageDraw, ImageFont
import os

OUT = "/home/z/my-project/kompozer-mobile/assets/icons/gen"
os.makedirs(OUT, exist_ok=True)
S = 24  # canvas
FONT = "/home/z/my-project/kompozer-mobile/assets/fonts/LiberationSans-Bold.ttf"
INK = (58, 58, 56, 255)       # dark ink
BLUE = (62, 111, 168, 255)    # KompoZer blue accent
GRAY = (120, 120, 118, 255)

def canvas():
    return Image.new("RGBA", (S, S), (0, 0, 0, 0))

def lines(d, xs, y0, y1, w=2):
    for x in xs:
        d.line([(x, y0), (x, y1)], fill=INK, width=w)

def save(img, name):
    img.save(os.path.join(OUT, name + ".png"))

f22 = ImageFont.truetype(FONT, 20)
f16 = ImageFont.truetype(FONT, 16)

# --- bold / italic / underline / strike: letter glyphs ---
img = canvas(); d = ImageDraw.Draw(img)
d.text((6, 1), "B", font=f22, fill=INK); save(img, "bold")
img = canvas(); d = ImageDraw.Draw(img)
d.text((9, 1), "I", font=f22, fill=INK); save(img, "italic")
img = canvas(); d = ImageDraw.Draw(img)
d.text((5, 1), "U", font=f22, fill=INK)
d.line([(5, 21), (19, 21)], fill=INK, width=2); save(img, "underline")
img = canvas(); d = ImageDraw.Draw(img)
d.text((4, 1), "S", font=f22, fill=INK)
d.line([(4, 12), (20, 12)], fill=(200, 60, 40, 255), width=2); save(img, "strike")
img = canvas(); d = ImageDraw.Draw(img)
d.text((6, -2), "B", font=f16, fill=INK); d.text((13, 9), "A", font=f16, fill=INK); save(img, "sub")
img = canvas(); d = ImageDraw.Draw(img)
d.text((6, 9), "A", font=f16, fill=INK); d.text((13, -2), "B", font=f16, fill=INK); save(img, "sup")

# --- text color: letter A with colored bar ---
img = canvas(); d = ImageDraw.Draw(img)
d.text((5, 0), "A", font=f22, fill=INK)
d.rectangle([4, 20, 20, 23], fill=BLUE); save(img, "textcolor")

# --- lists ---
for name, numbers in (("ul", False), ("ol", True)):
    img = canvas(); d = ImageDraw.Draw(img)
    y = 4
    for i in range(3):
        if numbers:
            d.text((2, y - 4), str(i + 1), font=f16, fill=BLUE)
        else:
            d.ellipse([3, y + 1, 8, y + 6], fill=BLUE)
        d.line([(12, y + 3), (22, y + 3)], fill=INK, width=2)
        y += 7
    save(img, name)

# --- indent / outdent: lines + arrow ---
for name, right in (("indent", True), ("outdent", False)):
    img = canvas(); d = ImageDraw.Draw(img)
    d.line([(3, 5), (21, 5)], fill=INK, width=2)
    d.line([(3, 12), (13, 12)], fill=INK, width=2)
    d.line([(3, 19), (21, 19)], fill=INK, width=2)
    y = 12
    if right:
        d.line([(14, y), (19, y)], fill=BLUE, width=2)
        d.polygon([(19, y - 3), (22, y), (19, y + 3)], fill=BLUE)
    else:
        d.line([(5, y), (10, y)], fill=BLUE, width=2)
        d.polygon([(5, y - 3), (2, y), (5, y + 3)], fill=BLUE)
    save(img, name)

# --- alignment ---
for name, mode in (("alignl", "l"), ("alignc", "c"), ("alignr", "r")):
    img = canvas(); d = ImageDraw.Draw(img)
    y = 5
    for w in (18, 12, 18, 12):
        if mode == "l":   d.line([(3, y), (3 + w, y)], fill=INK, width=2)
        elif mode == "r": d.line([(21 - w, y), (21, y)], fill=INK, width=2)
        else:             d.line([(12 - w // 2, y), (12 + w // 2, y)], fill=INK, width=2)
        y += 6
    save(img, name)

# --- source code icon: angle brackets ---
img = canvas(); d = ImageDraw.Draw(img)
d.line([(8, 6), (4, 12), (8, 18)], fill=BLUE, width=2)
d.line([(16, 6), (20, 12), (16, 18)], fill=BLUE, width=2)
d.line([(13, 5), (11, 19)], fill=INK, width=2)
save(img, "source")

# --- gear (preferences) ---
img = canvas(); d = ImageDraw.Draw(img)
d.ellipse([7, 7, 17, 17], outline=INK, width=2)
d.ellipse([10, 10, 14, 14], fill=INK)
import math
for a in range(0, 360, 45):
    x0 = 12 + 7 * math.cos(math.radians(a)); y0 = 12 + 7 * math.sin(math.radians(a))
    x1 = 12 + 10 * math.cos(math.radians(a)); y1 = 12 + 10 * math.sin(math.radians(a))
    d.line([(x0, y0), (x1, y1)], fill=INK, width=2)
save(img, "gear")

# --- help ---
img = canvas(); d = ImageDraw.Draw(img)
d.ellipse([2, 2, 22, 22], outline=BLUE, width=2)
d.text((9, 3), "?", font=f22, fill=BLUE); save(img, "help")

# --- hamburger menu ---
img = canvas(); d = ImageDraw.Draw(img)
for y in (5, 11, 17):
    d.line([(3, y), (21, y)], fill=INK, width=3)
save(img, "menu")

print("generated:", sorted(os.listdir(OUT)))
