"""Draws the pictures of the Animation page with the engine's real shaders, into app/Assets/clips/:
<style>.jpg (film strip), <style>.still.jpg (one frame of it) and 1.jpg, 2.jpg, 3.jpg (the plain desktops).

    python tools/make_clips.py [--sheet out.png]

A film strip is FRAMES pictures of W x H in COLS columns, at a constant speed (see Clip in app/Controls/Clip.cs). Needs Pillow and a release build of the engine.
"""
import os, subprocess, sys, tempfile
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H, FRAMES, COLS, S = 320, 180, 64, 8, 4
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
STILL = {"curtain": 0.24}  # the moment that shows the style best
LOOKS = [((59, 91, 219), (116, 143, 252)), ((190, 75, 219), (240, 101, 149)), ((9, 146, 104), (99, 230, 190))]

def desktop(n):
    a, b = LOOKS[n]
    im = Image.linear_gradient("L").resize((W * S, H * S)).rotate(-25, expand=False, resample=Image.BICUBIC)
    im = Image.composite(Image.new("RGB", im.size, b), Image.new("RGB", im.size, a), im)
    d = ImageDraw.Draw(im, "RGBA")
    # a couple of windows and a taskbar, so depth and distortion can be read
    for x, y, w, h in ([(26, 24, 150, 96), (150, 52, 140, 92)], [(40, 30, 240, 112)], [(22, 28, 118, 112), (150, 28, 148, 52), (150, 88, 148, 52)])[n]:
        d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], 6 * S, fill=(250, 250, 252, 235))
        d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + 11) * S], 6 * S, fill=(228, 230, 238, 255))
        for i in range(3): d.rounded_rectangle([(x + 10) * S, (y + 22 + i * 11) * S, (x + w * (0.8 - i * 0.17)) * S, (y + 26 + i * 11) * S], 2 * S, fill=(*a, 90))
    d.rectangle([0, (H - 13) * S, W * S, H * S], fill=(20, 22, 34, 190))
    for i in range(5): d.rounded_rectangle([(W / 2 - 32 + i * 13) * S, (H - 10) * S, (W / 2 - 25 + i * 13) * S, (H - 3) * S], 2 * S, fill=(255, 255, 255, 220))
    f = ImageFont.truetype("segoeuib.ttf", 46 * S)
    d.text((W / 2 * S, H / 2 * S), str(n + 1), font=f, anchor="mm", fill=(255, 255, 255, 255), stroke_width=3 * S, stroke_fill=(*a, 255))
    return im.resize((W, H), Image.LANCZOS)

out = os.path.join(root, "app", "Assets", "clips"); os.makedirs(out, exist_ok=True)
with tempfile.TemporaryDirectory() as t:
    for i in range(3):
        im = desktop(i); im.save(os.path.join(out, f"{i + 1}.jpg"), quality=90)
        open(os.path.join(t, f"{i + 1}.bgra"), "wb").write(im.convert("RGBA").tobytes("raw", "BGRA"))
    subprocess.run([os.path.join(root, "engine", "target", "release", "hyprdows-engine.exe"), "--render-clips", t, t, str(W), str(H), str(FRAMES)], check=True)
    rows = []
    for f in sorted(os.listdir(t)):
        name = f[:-5]
        if name in "123": continue
        raw = open(os.path.join(t, f), "rb").read(); n = W * H * 4
        fr = [Image.frombytes("RGBA", (W, H), raw[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB") for k in range(FRAMES)]
        strip = Image.new("RGB", (W * COLS, H * -(-FRAMES // COLS)))
        for k, im in enumerate(fr): strip.paste(im, (k % COLS * W, k // COLS * H))
        strip.save(os.path.join(out, name + ".jpg"), quality=80, optimize=True)
        fr[int(FRAMES * STILL.get(name, 0.42))].save(os.path.join(out, name + ".still.jpg"), quality=88)
        rows.append((name, [fr[k] for k in (0, 12, 22, 32, 42, 56)]))
    if "--sheet" in sys.argv:
        sheet = Image.new("RGB", (W * 6, (H + 4) * len(rows)))
        for y, (name, ims) in enumerate(rows):
            for x, im in enumerate(ims): sheet.paste(im, (x * W, y * (H + 4)))
            ImageDraw.Draw(sheet).text((6, y * (H + 4) + 4), name, fill="yellow", font=ImageFont.truetype("segoeuib.ttf", 20), stroke_width=2, stroke_fill="black")
        sheet.save(sys.argv[sys.argv.index("--sheet") + 1])
