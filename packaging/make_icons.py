#!/usr/bin/env python3
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent / "icons"
OUT.mkdir(parents=True, exist_ok=True)
SIZE = 512
BG = (26, 41, 50, 255)
BORDER = (46, 65, 72, 255)
CREAM = (242, 237, 227, 255)
BLUE = (138, 180, 255, 255)
GOLD = (255, 230, 168, 255)
MINT = (147, 232, 184, 255)

base = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
d = ImageDraw.Draw(base)
d.rounded_rectangle((18, 18, SIZE - 18, SIZE - 18), radius=104, fill=BG, outline=BORDER, width=8)
# danmaku bars
for y, width, color in [(150, 300, BLUE), (232, 360, GOLD), (314, 250, MINT)]:
    d.rounded_rectangle((96, y, 96 + width, y + 36), radius=18, fill=color)
font = ImageFont.truetype("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 210)
text = "B"
box = d.textbbox((0, 0), text, font=font)
tw, th = box[2] - box[0], box[3] - box[1]
d.text(((SIZE - tw) / 2 - box[0], 372 - th / 2 - box[1]), text, font=font, fill=CREAM)
for size in (16, 24, 32, 48, 64, 128, 256, 512):
    base.resize((size, size), Image.LANCZOS).save(OUT / f"bas-workbench-{size}.png")
print("icons written")
