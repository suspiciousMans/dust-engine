#!/usr/bin/env python3
"""Generates the Android launcher icon, TV/handheld banner and splash art.
usage: make-art.py dreamscape|phosphor   (run from the repo root; writes android/app/src/main/res)"""
import os, random, sys
from PIL import Image, ImageDraw, ImageFont

game = sys.argv[1]
RES = "android-nightwick/app/src/main/res"

def px(img, scale):  # crisp pixel-art upscale
    return img.resize((img.width * scale, img.height * scale), Image.NEAREST)

def text_px(txt, size, color):
    f = ImageFont.load_default(size=size)
    box = f.getbbox(txt)
    im = Image.new("RGBA", (box[2] + 2, box[3] + 2), (0, 0, 0, 0))
    ImageDraw.Draw(im).text((0, 0), txt, font=f, fill=color)
    return im

def stars(im, n, colors, seed):
    r = random.Random(seed); d = ImageDraw.Draw(im)
    for _ in range(n):
        d.point((r.randrange(im.width), r.randrange(im.height)), fill=r.choice(colors))

if game == "dreamscape":
    BG, NAME = (6, 4, 18, 255), "DREAMSCAPE"
    def eye(size):  # 24x14 pixel eye, drawn then scaled
        e = Image.new("RGBA", (24, 14), (0, 0, 0, 0)); d = ImageDraw.Draw(e)
        white, dark, iris, glow = (240, 236, 255, 255), (20, 12, 40, 255), (130, 20, 230, 255), (190, 110, 255, 255)
        for x in range(24):
            h = int(6 * (1 - ((x - 11.5) / 12) ** 2) ** 0.7 + 0.5)
            d.line([(x, 7 - h), (x, 6 + h)], fill=dark)
            d.point((x, 7 - h), fill=white); d.point((x, 6 + h), fill=white)
        d.ellipse([8, 2, 15, 11], fill=iris); d.ellipse([10, 4, 13, 9], fill=glow)
        d.rectangle([11, 3, 12, 10], fill=(10, 0, 20, 255)); d.point((10, 3), fill=white)
        return e
    def art(w, h, eye_w):
        im = Image.new("RGBA", (w, h), BG); stars(im, w * h // 900, [(90, 90, 200, 255), (200, 80, 160, 255), (80, 200, 170, 255), (240, 200, 90, 255)], 3)
        e = eye(0); s = max(1, eye_w // 24); e = px(e, s)
        im.alpha_composite(e, ((w - e.width) // 2, (h - e.height) // 2 - h // 12))
        return im
elif game == "nightwick":
    BG, NAME = (4, 6, 18, 255), "NIGHTWICK"
    AMB, HI, POST = (255, 176, 64, 255), (255, 232, 150, 255), (70, 90, 170, 255)
    def lamp():  # 32x32: a gas lamp post with its flame lit
        t = Image.new("RGBA", (32, 32), (0, 0, 0, 0)); d = ImageDraw.Draw(t)
        d.ellipse([6, 2, 25, 21], fill=(120, 70, 20, 255))
        d.ellipse([9, 5, 22, 18], fill=AMB); d.ellipse([12, 8, 19, 15], fill=HI)
        d.rectangle([10, 19, 21, 21], fill=POST); d.rectangle([14, 21, 17, 29], fill=POST)
        d.rectangle([10, 29, 21, 31], fill=POST); d.rectangle([8, 1, 23, 2], fill=POST)
        return t
    def art(w, h, eye_w):
        im = Image.new("RGBA", (w, h), BG); stars(im, w * h // 1500, [(40, 50, 110, 255), (120, 140, 220, 255)], 9)
        s = lamp().resize((eye_w, eye_w), Image.NEAREST)
        im.alpha_composite(s, ((w - eye_w) // 2, (h - eye_w) // 2)); return im
elif game == "graft":
    BG, NAME = (4, 10, 2, 255), "GRAFT"
    MID_, BRI_, DIM_, PINK = (141, 189, 71, 255), (220, 255, 130, 255), (44, 66, 20, 255), (255, 111, 166, 255)
    def tree():  # 32x32: a trunk with a grafted joint, two crowns, one pink heart
        t = Image.new("RGBA", (32, 32), (0, 0, 0, 0)); d = ImageDraw.Draw(t)
        d.rectangle([14, 16, 17, 30], fill=MID_)
        d.line([(15, 18), (6, 10)], fill=MID_, width=2); d.line([(16, 18), (26, 8)], fill=MID_, width=2)
        d.rectangle([13, 17, 18, 19], fill=BRI_)           # the graft: bright splice
        for cx, cy in [(5, 7), (27, 5), (16, 9)]:
            d.ellipse([cx - 4, cy - 4, cx + 4, cy + 4], fill=DIM_, outline=MID_)
        d.rectangle([15, 7, 16, 8], fill=PINK); d.rectangle([14, 6, 14, 7], fill=PINK); d.rectangle([17, 6, 17, 7], fill=PINK)
        d.line([(8, 30), (23, 30)], fill=BRI_)
        return t
    def art(w, h, eye_w):
        im = Image.new("RGBA", (w, h), BG); stars(im, w * h // 1500, [(44, 66, 20, 255), (141, 189, 71, 255)], 7)
        s = tree().resize((eye_w, eye_w), Image.NEAREST)
        im.alpha_composite(s, ((w - eye_w) // 2, (h - eye_w) // 2)); return im
else:
    BG, NAME = (2, 12, 6, 255), "PHOSPHOR"
    base = Image.open("games/phosphor/assets/phosphor_256.png").convert("RGBA")
    def art(w, h, eye_w):
        im = Image.new("RGBA", (w, h), BG); stars(im, w * h // 1200, [(30, 120, 60, 255), (80, 220, 120, 255)], 5)
        s = base.resize((eye_w, eye_w), Image.NEAREST)
        im.alpha_composite(s, ((w - eye_w) // 2, (h - eye_w) // 2)); return im

os.makedirs(RES + "/drawable-nodpi", exist_ok=True)
# legacy square icons
for name, size in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
    d = f"{RES}/mipmap-{name}"; os.makedirs(d, exist_ok=True)
    art(size * 4, size * 4, size * 3 if game == "dreamscape" else size * 4).resize((size, size), Image.LANCZOS).save(d + "/ic_launcher.png")
# adaptive icon: 108dp layers, art kept inside the central 66dp
os.makedirs(RES + "/mipmap-anydpi-v26", exist_ok=True)
fg = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
a = art(264, 264, 240 if game == "dreamscape" else 240); fg.alpha_composite(a, (84, 84)); fg.save(RES + "/drawable-nodpi/ic_launcher_fg.png")
Image.new("RGBA", (432, 432), BG).save(RES + "/drawable-nodpi/ic_launcher_bg.png")
open(RES + "/mipmap-anydpi-v26/ic_launcher.xml", "w").write(
    '<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
    '    <background android:drawable="@drawable/ic_launcher_bg"/>\n    <foreground android:drawable="@drawable/ic_launcher_fg"/>\n</adaptive-icon>\n')
# banner (launchers that show landscape tiles) 640x360, and a 1280x720 splash/hero
for fn, (w, h) in {"banner.png": (640, 360), "splash.png": (1280, 720)}.items():
    im = art(w, h, int(w * (0.28 if game == "dreamscape" else 0.30)))
    t = text_px(NAME, 14, (235, 230, 255, 255) if game == "dreamscape" else (255, 220, 140, 255) if game == "nightwick" else (220, 255, 130, 255) if game == "graft" else (110, 255, 150, 255))
    k = max(2, w // 200)
    t = px(t, k); im.alpha_composite(t, ((w - t.width) // 2, int(h * 0.72)))
    im.save(f"{RES}/drawable-nodpi/{fn}")
    if fn == "banner.png": pass
print("art written for", game)
