"""Draws the pictures of the Animation page with the engine's real shaders, into app/Assets/clips/:
<style>.jpg (film strip), <style>.still.jpg (one frame of it) and 1.jpg, 2.jpg, 3.jpg (the plain desktops).

    python tools/make_clips.py [--sheet out.png]

A film strip is FRAMES pictures of W x H in COLS columns, at a constant speed (see Clip in app/Controls/Clip.cs). Needs Pillow and a release build of the engine.
"""
import json, os, subprocess, sys, tempfile
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H, FRAMES, COLS, S = 320, 180, 64, 8, 4
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
STILL = {"curtain": 0.24}  # the moment that shows the style best
LOOKS = [((59, 91, 219), (116, 143, 252)), ((190, 75, 219), (240, 101, 149)), ((9, 146, 104), (99, 230, 190))]

PLACES = [[(26, 24, 150, 96), (150, 52, 140, 92)], [(40, 30, 240, 112)], [(22, 28, 118, 112), (150, 28, 148, 52), (150, 88, 148, 52)]]

def wallpaper(n):
    a, b = LOOKS[n]
    im = Image.linear_gradient("L").resize((W * S, H * S)).rotate(-25, expand=False, resample=Image.BICUBIC)
    return Image.composite(Image.new("RGB", im.size, b), Image.new("RGB", im.size, a), im)

def windows(im, n, a):
    d = ImageDraw.Draw(im, "RGBA")
    for x, y, w, h in PLACES[n]:
        d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + h) * S], 6 * S, fill=(250, 250, 252, 235))
        d.rounded_rectangle([x * S, y * S, (x + w) * S, (y + 11) * S], 6 * S, fill=(228, 230, 238, 255))
        for i in range(3): d.rounded_rectangle([(x + 10) * S, (y + 22 + i * 11) * S, (x + w * (0.8 - i * 0.17)) * S, (y + 26 + i * 11) * S], 2 * S, fill=(*a, 90))

def taskbar(im):
    d = ImageDraw.Draw(im, "RGBA")
    d.rectangle([0, (H - 13) * S, W * S, H * S], fill=(20, 22, 34, 190))
    for i in range(5): d.rounded_rectangle([(W / 2 - 32 + i * 13) * S, (H - 10) * S, (W / 2 - 25 + i * 13) * S, (H - 3) * S], 2 * S, fill=(255, 255, 255, 220))

def desktop(n):
    a = LOOKS[n][0]; im = wallpaper(n)
    # a couple of windows and a taskbar, so depth and distortion can be read
    windows(im, n, a); taskbar(im)
    f = ImageFont.truetype("segoeuib.ttf", 46 * S)
    ImageDraw.Draw(im).text((W / 2 * S, H / 2 * S), str(n + 1), font=f, anchor="mm", fill=(255, 255, 255, 255), stroke_width=3 * S, stroke_fill=(*a, 255))
    return im.resize((W, H), Image.LANCZOS)

def shared(n):
    """One wallpaper for all desktops, for the styles where only the windows move."""
    im = wallpaper(0)
    if n is not None: windows(im, n, LOOKS[n][0])
    taskbar(im)
    return im.resize((W, H), Image.LANCZOS)

# ---- the overview, with made-up programs ----
APPS = {  # name: (title, accent colour, kind)
    "code": ("main.rs - Editor", (86, 156, 214), "code"), "web": ("Travel ideas - Browser", (255, 146, 43), "web"), "mail": ("Mail - Inbox", (51, 154, 240), "list"),
    "chat": ("Team chat", (151, 117, 250), "chat"), "music": ("Evening mix - Music", (32, 201, 151), "grid"), "term": ("Terminal", (173, 181, 189), "term"),
    "photo": ("Photos", (240, 101, 149), "grid"), "notes": ("Notes - Ideas", (250, 176, 5), "list"), "cal": ("Calendar", (255, 107, 107), "grid"),
}
SET = [  # workspace, app, x, y, w, h as fractions of the screen; x None = minimized (w, h of its last picture, if there is one)
    (0, "term", .56, .50, .40, .38), (0, "code", .04, .06, .60, .80), (0, "photo", None, 0, .46, .58), (0, "music", None, 0, .48, .66), (0, "cal", None, 0, 0, 0), (0, "web", None, 0, .8, .8),
    (1, "web", 0, 0, 1, .955), (2, "chat", .06, .08, .40, .78), (2, "mail", .48, .12, .46, .72), (3, "music", .10, .12, .48, .66), (3, "photo", .46, .28, .46, .58), (4, "notes", .22, .14, .54, .68),
]

def program(name, w, h):
    title, c, kind = APPS[name]; dark = kind in ("code", "term", "chat"); k = max(1, h / 700)
    im = Image.new("RGB", (w, h), (30, 31, 38) if dark else (250, 250, 252)); d = ImageDraw.Draw(im, "RGBA"); ink = (255, 255, 255) if dark else (30, 32, 40)
    top = int(40 * k); d.rectangle([0, 0, w, top], fill=(22, 23, 29) if dark else (236, 238, 243))
    d.text((16 * k, top / 2), title, font=ImageFont.truetype("segoeui.ttf", int(15 * k)), anchor="lm", fill=(*ink, 210))
    import random; r = random.Random(name)
    if kind in ("code", "term"):
        for i in range(int((h - top) / (24 * k)) - 1):
            x = (28 + r.choice([0, 0, 24, 48])) * k; y = top + (18 + i * 24) * k
            for _ in range(r.randint(1, 4)): l = r.randint(30, 150) * k; d.rounded_rectangle([x, y, x + l, y + 9 * k], 4 * k, fill=(*r.choice([c, (206, 145, 120), (181, 206, 168), (212, 212, 212)]), 210)); x += l + 12 * k
    elif kind == "web":
        d.rectangle([0, top, w, top + h * .42], fill=(*c, 255)); d.ellipse([w * .62, top - h * .1, w * .98, top + h * .5], fill=(255, 212, 59, 255)); d.polygon([(0, top + h * .42), (w * .3, top + h * .16), (w * .6, top + h * .42)], fill=(92, 60, 100, 255)); d.polygon([(w * .3, top + h * .42), (w * .62, top + h * .22), (w, top + h * .42)], fill=(64, 45, 84, 255))
        for i in range(4): x = w * (.06 + i * .225); d.rounded_rectangle([x, top + h * .5, x + w * .2, top + h * .82], 12 * k, fill=(232, 236, 242, 255)); d.rounded_rectangle([x, top + h * .84, x + w * .15, top + h * .86], 5 * k, fill=(60, 64, 76, 200))
    elif kind == "grid":
        n = 4; s = (w - 20 * k) / n
        for i in range(12): x, y = 20 * k + (i % n) * s, top + 20 * k + (i // n) * s * .8; f = r.uniform(.5, 1.05); d.rounded_rectangle([x, y, x + s - 18 * k, y + s * .8 - 18 * k], 10 * k, fill=(*[min(255, int(v * f)) for v in c], 255))
    else:
        for i in range(int((h - top) / (62 * k))):
            y = top + (18 + i * 62) * k; right = kind == "chat" and i % 3 == 1; x = w * .42 if right else 20 * k
            d.ellipse([x, y, x + 36 * k, y + 36 * k], fill=(*c, 255 if i % 2 else 170)); d.rounded_rectangle([x + 50 * k, y + 4 * k, x + (50 + r.randint(120, 320)) * k, y + 14 * k], 5 * k, fill=(*ink, 200)); d.rounded_rectangle([x + 50 * k, y + 22 * k, x + (50 + r.randint(180, 420)) * k, y + 30 * k], 4 * k, fill=(*ink, 90))
    return im

def raw(path, im): open(path, "wb").write(im.convert("RGBA").tobytes("raw", "BGRA"))

def overview(t, w, h, wall):
    """Write the input of --render-overview into the folder t."""
    raw(os.path.join(t, "0.bgra"), wall); first = wall.copy(); wins = []
    for n in APPS:
        i = Image.new("RGBA", (256, 256)); d = ImageDraw.Draw(i); d.rounded_rectangle([16, 16, 240, 240], 56, fill=(*APPS[n][1], 255)); d.text((128, 124), n[0].upper(), font=ImageFont.truetype("segoeuib.ttf", 140), anchor="mm", fill="white")
        i = i.resize((64, 64), Image.LANCZOS); px = i.convert("RGBa"); open(os.path.join(t, n + ".icon"), "wb").write(Image.merge("RGBA", px.split()).tobytes("raw", "BGRA"))
    for k, (desk, app, x, y, ww, hh) in enumerate(SET):
        small = x is None; at = [0, 0, 1, 1] if small else [x, y, ww, hh]; pw, ph = round(ww * w), round(hh * h)
        if pw: raw(os.path.join(t, f"w{k}.bgra"), program(app, pw, ph))
        wins.append(dict(desk=desk, at=at, small=small, title=APPS[app][0], exe=app + ".exe", icon=app + ".icon", pic=f"w{k}.bgra", size=[pw, ph]))
    for k, x in reversed(list(enumerate(wins))):
        if x["desk"] == 0 and not x["small"]:
            im = program(SET[k][1], *x["size"]); m = Image.new("L", im.size); ImageDraw.Draw(m).rounded_rectangle([0, 0, im.width - 1, im.height - 1], max(3, h // 135), fill=255); first.paste(im, (round(x["at"][0] * w), round(x["at"][1] * h)), m)
    d = ImageDraw.Draw(first, "RGBA"); d.rectangle([0, h * .955, w, h], fill=(20, 22, 34, 205))
    raw(os.path.join(t, "1.bgra"), first)
    json.dump(dict(names=["", "Web", "Talk", "", ""], windows=wins, icon_size=64), open(os.path.join(t, "overview.json"), "w"))

def hills(w, h):
    """A calm landscape as wallpaper."""
    im = Image.linear_gradient("L").resize((w, h)); im = Image.composite(Image.new("RGB", (w, h), (255, 170, 120)), Image.new("RGB", (w, h), (70, 60, 140)), im); d = ImageDraw.Draw(im); import math
    d.ellipse([w * .62, h * .28, w * .74, h * .28 + w * .12], fill=(255, 226, 180))
    for j, c in enumerate([(120, 74, 140), (82, 56, 120), (48, 38, 92), (26, 24, 62)]):
        d.polygon([(0, h)] + [(x, h * (.55 + j * .1) + math.sin(x / w * (5 + j * 2) + j * 1.7) * h * .06) for x in range(0, w + 8, 8)] + [(w, h)], fill=c)
    return im

ENGINE = os.path.join(root, "engine", "target", "release", "hyprdows-engine.exe")
if "--overview" in sys.argv:  # large pictures of the overview, for the README: --overview <folder> [frames]
    to = sys.argv[sys.argv.index("--overview") + 1]; os.makedirs(to, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        overview(t, 1920, 1080, hills(1920, 1080)); print(subprocess.run([ENGINE, "--render-overview", t, t, "1920", "1080", sys.argv[sys.argv.index("--overview") + 2] if len(sys.argv) > sys.argv.index("--overview") + 2 else "9"], check=True, capture_output=True, text=True).stdout)
        for f in sorted(os.listdir(t)):
            if f.startswith(("still-", "ov-")):
                b = open(os.path.join(t, f), "rb").read(); n = 1920 * 1080 * 4
                for k in range(len(b) // n): Image.frombytes("RGBA", (1920, 1080), b[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB").save(os.path.join(to, f"{f[:-5]}{'' if f.startswith('still') else f'-{k}'}.png"))
    sys.exit()

out = os.path.join(root, "app", "Assets", "clips"); os.makedirs(out, exist_ok=True)
with tempfile.TemporaryDirectory() as t:
    for i in range(3):
        im = desktop(i); im.save(os.path.join(out, f"{i + 1}.jpg"), quality=90)
        raw(os.path.join(t, f"{i + 1}.bgra"), im)
    for i in range(4): raw(os.path.join(t, f"s{i}.bgra"), shared(i - 1 if i else None))
    json.dump([[[x, y, x + w, y + h] for x, y, w, h in p] for p in PLACES], open(os.path.join(t, "windows.json"), "w"))
    subprocess.run([ENGINE, "--render-clips", t, t, str(W), str(H), str(FRAMES)], check=True)
    rows = []
    for f in sorted(os.listdir(t)):
        name = f[:-5]
        if name in ("1", "2", "3", "s0", "s1", "s2", "s3") or not f.endswith(".bgra"): continue
        px = open(os.path.join(t, f), "rb").read(); n = W * H * 4
        fr = [Image.frombytes("RGBA", (W, H), px[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB") for k in range(FRAMES)]
        strip = Image.new("RGB", (W * COLS, H * -(-FRAMES // COLS)))
        for k, im in enumerate(fr): strip.paste(im, (k % COLS * W, k // COLS * H))
        strip.save(os.path.join(out, name + ".jpg"), quality=80, optimize=True)
        fr[int(FRAMES * STILL.get(name, 0.42))].save(os.path.join(out, name + ".still.jpg"), quality=88)
        rows.append((name, [fr[k] for k in (0, 12, 22, 32, 42, 56)]))
    # the overview: drawn large and made smaller, so its outlines survive
    with tempfile.TemporaryDirectory() as o:
        w, h = W * 3, H * 3; overview(o, w, h, hills(w, h)); subprocess.run([ENGINE, "--render-overview", o, o, str(w), str(h), str(FRAMES)], check=True)
        for f in sorted(f for f in os.listdir(o) if f.startswith(("ov-", "still-orbit.", "still-grid."))):
            px = open(os.path.join(o, f), "rb").read(); n = w * h * 4
            fr = [Image.frombytes("RGBA", (w, h), px[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB").resize((W, H), Image.LANCZOS) for k in range(len(px) // n)]
            if len(fr) == 1: fr[0].save(os.path.join(out, f"ov-{f[6:-5]}.still.jpg"), quality=90); continue
            strip = Image.new("RGB", (W * COLS, H * -(-FRAMES // COLS)))
            for k, im in enumerate(fr): strip.paste(im, (k % COLS * W, k // COLS * H))
            strip.save(os.path.join(out, f[:-5] + ".jpg"), quality=80, optimize=True); fr[FRAMES * 45 // 100].save(os.path.join(out, f[:-5] + ".still.jpg"), quality=88)
            rows.append((f[:-5], [fr[k] for k in (0, 12, 22, 32, 42, 56)]))
    if "--sheet" in sys.argv:
        sheet = Image.new("RGB", (W * 6, (H + 4) * len(rows)))
        for y, (name, ims) in enumerate(rows):
            for x, im in enumerate(ims): sheet.paste(im, (x * W, y * (H + 4)))
            ImageDraw.Draw(sheet).text((6, y * (H + 4) + 4), name, fill="yellow", font=ImageFont.truetype("segoeuib.ttf", 20), stroke_width=2, stroke_fill="black")
        sheet.save(sys.argv[sys.argv.index("--sheet") + 1])
