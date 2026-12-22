"""Draws the pictures of the Animation page with the engine's real shaders, into app/Assets/clips/:
<style>.jpg (film strip), <style>.still.jpg (one frame of it) and 1.jpg, 2.jpg, 3.jpg (the plain desktops).

    python tools/make_clips.py [--sheet out.png | --readme | --readme-carousels | --web website/public/clips carousels]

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

SKIES = [  # top, bottom, sun, four hills
    ((70, 60, 140), (255, 170, 120), (255, 226, 180), [(120, 74, 140), (82, 56, 120), (48, 38, 92), (26, 24, 62)]),
    ((18, 60, 98), (118, 214, 196), (226, 255, 240), [(44, 130, 140), (28, 98, 118), (18, 66, 90), (10, 38, 60)]),
    ((96, 34, 92), (255, 142, 122), (255, 214, 160), [(190, 72, 104), (142, 48, 96), (92, 32, 78), (48, 20, 54)]),
]

def hills(w, h, sky=0):
    """A calm landscape as wallpaper."""
    top, low, sun, hill = SKIES[sky]
    im = Image.linear_gradient("L").resize((w, h)); im = Image.composite(Image.new("RGB", (w, h), low), Image.new("RGB", (w, h), top), im); d = ImageDraw.Draw(im); import math
    d.ellipse([w * .62, h * .28, w * .74, h * .28 + w * .12], fill=sun)
    for j, c in enumerate(hill):
        d.polygon([(0, h)] + [(x, h * (.55 + j * .1) + math.sin(x / w * (5 + j * 2) + j * 1.7) * h * .06) for x in range(0, w + 8, 8)] + [(w, h)], fill=c)
    return im

def full(desk, w, h, sky, windows=True):
    """A whole screen: wallpaper, the windows of a workspace from SET, taskbar. Returns it and where the windows are."""
    im = hills(w, h, sky).convert("RGBA"); at = []; r = max(3, h // 90)
    for dk, app, x, y, ww, hh in reversed(SET if windows else []):
        if dk != desk or x is None: continue
        x, y, ww, hh = round(x * w), round(y * h), round(ww * w), round(hh * h); at.insert(0, [x, y, x + ww, y + hh])
        s = Image.new("L", im.size); ImageDraw.Draw(s).rounded_rectangle([x, y + h // 90, x + ww, y + hh + h // 90], r, fill=150); im.paste((0, 0, 0, 255), (0, 0), s.filter(ImageFilter.GaussianBlur(h / 55)))
        m = Image.new("L", (ww * 2, hh * 2)); ImageDraw.Draw(m).rounded_rectangle([0, 0, ww * 2 - 1, hh * 2 - 1], r * 2, fill=255); im.paste(program(app, ww, hh), (x, y), m.resize((ww, hh), Image.LANCZOS))
    top = round(h * .955); bar = im.crop((0, top, w, h)).filter(ImageFilter.GaussianBlur(h / 30)); im.paste(Image.blend(bar.convert("RGB"), Image.new("RGB", bar.size, (20, 20, 34)), .62), (0, top)); d = ImageDraw.Draw(im)
    s = (h - top) * .62; x = w / 2 - len(APPS) * s * .75
    for n in APPS: d.rounded_rectangle([x, top + (h - top - s) / 2, x + s, top + (h - top + s) / 2], s * .25, fill=APPS[n][1]); d.text((x + s / 2, top + (h - top) / 2), n[0].upper(), font=ImageFont.truetype("segoeuib.ttf", max(6, int(s * .62))), anchor="mm", fill="white"); x += s * 1.5
    return im.convert("RGB"), at

def screens(t, w, h):
    """Write the input of --render-clips into the folder t."""
    places = []
    for i, dk in enumerate([0, 2, 3]): raw(os.path.join(t, f"{i + 1}.bgra"), full(dk, w, h, i)[0]); im, at = full(dk, w, h, 0); raw(os.path.join(t, f"s{i + 1}.bgra"), im); places.append(at)
    raw(os.path.join(t, "s0.bgra"), full(0, w, h, 0, False)[0]); json.dump(places, open(os.path.join(t, "windows.json"), "w"))

def film(w, h, frames, only=""):
    """The engine's transitions over full screens of made-up programs: {style: frames at a constant speed}."""
    with tempfile.TemporaryDirectory() as t:
        screens(t, w, h)
        o = os.path.join(t, "out"); os.mkdir(o); subprocess.run([ENGINE, "--render-clips", t, o, str(w), str(h), str(frames), only], check=True); n = w * h * 4; r = {}
        for f in os.listdir(o): px = open(os.path.join(o, f), "rb").read(); r[f[:-5]] = [Image.frombytes("RGBA", (w, h), px[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB") for k in range(frames)]
        return r

def presets(name): return {p["id"]: p for p in json.load(open(os.path.join(root, "engine", "presets", name), encoding="utf-8"))}

def ease(c, t):
    """The value of a curve preset, as in engine/src/curves.rs."""
    if t <= 0 or t >= 1: return float(t >= 1)
    if "points" in c and c["points"]: x = t * (len(c["points"]) - 1); i = int(x); p = c["points"]; return p[i] + (p[min(i + 1, len(p) - 1)] - p[i]) * (x - i)
    x1, y1, x2, y2 = c["bezier"]; lo, hi = 0., 1.
    b = lambda a, z, s: 3 * a * s * (1 - s) ** 2 + 3 * z * s * s * (1 - s) + s ** 3
    for _ in range(40): m = (lo + hi) / 2; lo, hi = (m, hi) if b(x1, x2, m) < t else (lo, m)
    return b(y1, y2, lo)

def frame(st, fr, c, t):
    """The picture of a film at time t of the transition (see app/Controls/Clip.cs)."""
    k = 2 if st["pass"] else 1; e = t if st["id"] == "curtain" else ease(c, t); n = len(fr) - 1
    first, last = (5 / 63 * n, 51 / 63 * n) if st["past"] else (0, n)
    at = e if e < 0 else 1 + (e - 1) / k if e > 1 and k > 1 else e
    return fr[max(0, min(n, round(first + at * (last - first))))]

def gif(path, frames, colours, sample):
    """frames: (picture, ms). One palette for all, so nothing flickers."""
    w, h = frames[0][0].size; m = Image.new("RGB", (w, h * len(sample)))
    for i, k in enumerate(sample): m.paste(frames[k][0], (0, i * h))
    pal = m.quantize(colours, method=Image.MEDIANCUT, dither=0); out_ = [f.quantize(palette=pal, dither=0) for f, _ in frames]
    out_[0].save(path, save_all=True, append_images=out_[1:], duration=[d for _, d in frames], loop=0, optimize=True); print(path, len(frames), "frames", os.path.getsize(path) // 1024, "KB")

def keycaps(im, keys):
    """The keys that are pressed, at the bottom."""
    w, h = im.size; s = 4; f = ImageFont.truetype("segoeuib.ttf", 17 * s); d0 = ImageDraw.Draw(im); ws = [max(38 * s, d0.textlength(k, font=f) + 26 * s) for k in keys]; gap = 26 * s; tw = int(sum(ws) + gap * (len(keys) - 1) + 28 * s); th = 58 * s
    p = Image.new("RGBA", (tw, th)); d = ImageDraw.Draw(p); d.rounded_rectangle([0, 0, tw - 1, th - 1], 18 * s, fill=(14, 13, 28, 205), outline=(255, 255, 255, 46), width=s); x = 14 * s
    for i, (k, kw) in enumerate(zip(keys, ws)):
        if i: d.text((x - gap / 2, th / 2), "+", font=f, anchor="mm", fill=(255, 255, 255, 170))
        d.rounded_rectangle([x, 12 * s, x + kw, 47 * s], 8 * s, fill=(170, 172, 190, 255)); d.rounded_rectangle([x, 10 * s, x + kw, 43 * s], 8 * s, fill=(250, 250, 253, 255)); d.text((x + kw / 2, 26 * s), k, font=f, anchor="mm", fill=(24, 24, 38, 255)); x += kw + gap
    p = p.resize((tw // s, th // s), Image.LANCZOS); im = im.copy(); im.paste(p, ((w - p.width) // 2, int(h * .955) - p.height - 14), p); return im

def readme():
    """docs/img/hero.gif (Win+4 and back) and transitions.gif (all styles at once)."""
    styles, curves = presets("styles.json"), presets("curves.json"); img = os.path.join(root, "docs", "img"); S = (860, 484)
    fr = [f.resize(S, Image.LANCZOS) for f in film(1280, 720, 253, "glide")["glide"]]; st, c = styles["glide"], curves["hyprland"]; seq = []
    at = lambda t: frame(st, fr, c, t); n = 30
    seq += [(at(0), 700), (keycaps(at(0), ["Win", "4"]), 420)] + [(keycaps(at(i / n), ["Win", "4"]), 20) for i in range(1, n + 1)] + [(keycaps(at(1), ["Win", "4"]), 350), (at(1), 800), (keycaps(at(1), ["Win", "2"]), 420)]
    a, z, q = 5 / 63 * 252, 51 / 63 * 252, len(seq); seq += [(keycaps(fr[round(z - ease(c, i / n) * (z - a))], ["Win", "2"]), 20) for i in range(1, n + 1)] + [(keycaps(at(0), ["Win", "2"]), 350)]
    gif(os.path.join(img, "hero.gif"), seq, 200, [0, 8, 20, 33, q + 6])
    films = film(480, 270, 64); W, H, G, L = 234, 132, 8, 22; f = ImageFont.truetype("segoeuisb.ttf" if os.path.exists("C:/Windows/Fonts/segoeuisb.ttf") else "segoeuib.ttf", 13)
    small = {k: [i.resize((W, H), Image.LANCZOS) for i in v] for k, v in films.items()}; order = ["glide", "glidevert", "curtain", "cards", "cube", "iris", "liquid", "ripple", "glass", "whip", "parallax", "zoom", "slide", "slidevert", "slidefade", "fade"]
    def sheet(ms, back):
        im = Image.new("RGB", (4 * W + 5 * G, 4 * (H + L) + 5 * G), (13, 12, 28)); d = ImageDraw.Draw(im)
        for i, k in enumerate(order):
            s = styles[k]; t = min(1, ms / (s["ms"] * (1.35 if s["pass"] else 1))); p = frame(s, small[k], curves[s["curve"]], t)
            if back:  # the same way again, seen from the end
                e = t if k == "curtain" else ease(curves[s["curve"]], t); n_ = len(small[k]) - 1; a, z = (5, 51) if s["past"] else (0, n_); p = small[k][max(0, min(n_, round(z - e * (z - a))))]
            x, y = G + i % 4 * (W + G), G + i // 4 * (H + L + G); im.paste(p, (x, y)); d.text((x + W / 2, y + H + L / 2), s["name"], font=f, anchor="mm", fill=(226, 226, 242))
        return im
    end = 1120; steps = list(range(40, end + 1, 40)); seq = [(sheet(0, False), 700)] + [(sheet(m, False), 40) for m in steps] + [(sheet(end, False), 800)] + [(sheet(m, True), 40) for m in steps]
    gif(os.path.join(img, "transitions.gif"), seq, 200, [0, 4, 8, 14, 29, 40])

ENGINE = os.path.join(root, "engine", "target", "release", "hyprdows-engine.exe")
def carousels(w, h, frames, only="", light=False):
    """Alt+Tab over made-up windows: {still-<id>, turn-<id>, car-<id>: pictures}."""
    with tempfile.TemporaryDirectory() as t:
        overview(t, w, h, hills(w, h)); o = os.path.join(t, "out"); os.mkdir(o)
        print(subprocess.run([ENGINE, "--render-carousels", t, o, str(w), str(h), str(frames), only, "light" if light else ""], check=True, capture_output=True, text=True).stdout); r = {}; n = w * h * 4
        for f in sorted(os.listdir(o)): b = open(os.path.join(o, f), "rb").read(); r[f[:-5]] = [Image.frombytes("RGBA", (w, h), b[k * n:(k + 1) * n], "raw", "BGRA").convert("RGB") for k in range(len(b) // n)]
        return r

if "--carousels" in sys.argv:  # large pictures of every carousel: --carousels <folder> [light]
    to = sys.argv[sys.argv.index("--carousels") + 1]; os.makedirs(to, exist_ok=True)
    for k, v in carousels(1920, 1080, 0, light="light" in sys.argv).items(): v[0].save(os.path.join(to, k + ".png"))
    sys.exit()
def readme_carousels():
    """docs/img/alt-tab.gif (four carousels one after another) and carousels.gif (all at once)."""
    img = os.path.join(root, "docs", "img"); S = (860, 484); names = {c["id"]: c for c in json.load(open(os.path.join(root, "engine", "presets", "carousels.json"), encoding="utf-8"))}; seq = []
    for k in ("globe", "vortex", "helix", "fan"):
        fr = [f.resize(S, Image.LANCZOS) for f in carousels(1280, 720, 96, k)["car-" + k]]  # 2.4 s: one window on, and back
        keys = lambda im: keycaps(im, ["Alt", "Tab"])
        seq += [(keys(fr[0]), 350)] + [(keys(f), 40) for f in fr[1:34:2]] + [(fr[40], 450)]
    gif(os.path.join(img, "alt-tab.gif"), seq, 200, [0, 9, 19, 28, 38, 47, 57, 66])
    films = carousels(960, 540, 64); W, H, G, L = 186, 105, 8, 22; f = ImageFont.truetype("segoeuib.ttf", 13); rows = [[k for k in names if names[k]["group"] == g] for g in ("Classic", "Space", "Places")]
    small = {k: [i.resize((W, H), Image.LANCZOS) for i in films["car-" + k]] for k in names}
    def sheet(j):
        im = Image.new("RGB", (5 * W + 6 * G, 3 * (H + L) + 4 * G), (13, 12, 28)); d = ImageDraw.Draw(im)
        for y, row in enumerate(rows):
            x0 = (im.width - len(row) * W - (len(row) - 1) * G) // 2
            for x, k in enumerate(row): at = (x0 + x * (W + G), G + y * (H + L + G)); im.paste(small[k][j], at); d.text((at[0] + W / 2, at[1] + H + L / 2), names[k]["name"], font=f, anchor="mm", fill=(226, 226, 242))
        return im
    gif(os.path.join(img, "carousels.gif"), [(sheet(j), 40) for j in range(0, 28)] + [(sheet(29), 700)] + [(sheet(j), 40) for j in range(32, 60)] + [(sheet(63), 700)], 220, [0, 6, 12, 28, 34, 45])

def web(to, part):
    """The videos of the website, 60 pictures a second: --web <folder> carousels|transitions|overview|hero [id,id...]. Needs ffmpeg on the PATH."""
    os.makedirs(to, exist_ok=True); only = sys.argv[sys.argv.index("--web") + 3].split(",") if len(sys.argv) > sys.argv.index("--web") + 3 else None
    def video(name, reels, seq, w, h, crf, calm=None):
        """seq: (reel, picture) or (reel, picture, other reel, other picture, how much of the other). Read one by one, never a whole film in memory. calm: the picture for people who want no motion."""
        n = w * h * 4; files = [open(r, "rb") for r in reels]; still = None
        get = lambda r, k: (files[r].seek(k * n), files[r].read(n))[1]
        x = subprocess.Popen(["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "bgra", "-s", f"{w}x{h}", "-r", "60", "-i", "-", "-an", "-c:v", "libx264", "-preset", "slow", "-crf", str(crf), "-pix_fmt", "yuv420p", "-threads", "4", "-movflags", "+faststart", os.path.join(to, name + ".mp4")], stdin=subprocess.PIPE)
        for q in seq:
            px = get(*q[:2])
            if len(q) > 2: px = Image.blend(Image.frombytes("RGBA", (w, h), px), Image.frombytes("RGBA", (w, h), get(*q[2:4])), q[4]).tobytes()
            still = still or px; x.stdin.write(px)
        if calm is not None: Image.frombytes("RGBA", (w, h), get(0, calm), "raw", "BGRA").convert("RGB").save(os.path.join(to, name + "-still.webp"), quality=82, method=6)
        x.stdin.close(); [f.close() for f in files]; assert x.wait() == 0, name
        Image.frombytes("RGBA", (w, h), still, "raw", "BGRA").convert("RGB").resize((1280, 720), Image.LANCZOS).save(os.path.join(to, name + ".webp"), quality=75, method=6); print(name, len(seq), "pictures", os.path.getsize(os.path.join(to, name + ".mp4")) // 1024, "KB", flush=True)
    def run(kind, t, w, h, frames, *more): o = os.path.join(t, "out"); os.makedirs(o, exist_ok=True); subprocess.run([ENGINE, kind, t, o, str(w), str(h), str(frames), *more], check=True, stdout=subprocess.DEVNULL); return o
    with tempfile.TemporaryDirectory() as t:
        if part == "carousels":  # one window on, and back
            w, h = 1280, 720; overview(t, w, h, hills(w, h))
            for k in only or presets("carousels.json"):
                f = os.path.join(run("--render-carousels", t, w, h, 144, k), f"car-{k}.bgra")
                video("car-" + k, [f], [(0, i) for i in [0] * 30 + list(range(72)) + [71] * 12 + list(range(72, 144))], w, h, 25); os.remove(f)
        if part == "hero":
            w, h = 1600, 900; overview(t, w, h, hills(w, h)); reels = []; seq = []; fade = 18
            for k in ("globe", "vortex", "helix", "fan"): reels.append(os.path.join(run("--render-carousels", t, w, h, 144, k), f"car-{k}.bgra"))
            for i in range(4): seq += [(i, 0)] * 26 + [(i, j) for j in range(72)] + [(i, 71)] * 14 + [(i, 71, (i + 1) % 4, 0, (j + 1) / fade) for j in range(fade)]
            video("hero", reels, seq, w, h, 25)
        if part == "transitions":  # from desktop to desktop with its own curve and time, and the same way back
            w, h = 1280, 720; screens(t, w, h); curves = presets("curves.json"); N = 253
            for k, st in presets("styles.json").items():
                if only and k not in only: continue
                f = os.path.join(run("--render-clips", t, w, h, N, k), k + ".bgra"); c = curves[st["curve"]]; n = round(st["ms"] * (1.35 if st["pass"] else 1) * 60 / 1000); a, z = (5 / 63 * (N - 1), 51 / 63 * (N - 1)) if st["past"] else (0, N - 1)
                go = [frame(st, range(N), c, i / n) for i in range(n + 1)]; back = [max(0, min(N - 1, round(z - (v - a)))) for v in go]
                video("tr-" + k, [f], [(0, i) for i in [go[0]] * 45 + go + [go[-1]] * 45 + back], w, h, 25, round(a + (z - a) * STILL.get(k, 0.42))); os.remove(f)
        if part == "overview":
            w, h, N = 1280, 720, 300; overview(t, w, h, hills(w, h)); o = run("--render-overview", t, w, h, N); c = presets("curves.json")["hyprland"]; go = [max(0, min(N - 1, round(ease(c, i / 36) * (N - 1)))) for i in range(37)]
            video("ov-zoom", [os.path.join(o, "ov-zoom.bgra")], [(0, i) for i in [0] * 50 + go + [N - 1] * 90 + go[::-1]], w, h, 24, N - 1)
            video("ov-ring", [os.path.join(o, "ov-ring.bgra")], [(0, i) for i in range(N)], w, h, 25, N // 5)

if "--web" in sys.argv: web(*sys.argv[sys.argv.index("--web") + 1:][:2]); sys.exit()
if "--readme-carousels" in sys.argv: readme_carousels(); sys.exit()
if "--readme" in sys.argv: readme(); sys.exit()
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
    # Alt+Tab with every carousel: one window on and back again
    for k, v in carousels(W * 3, H * 3, FRAMES).items():
        if not k.startswith("car-"): continue
        fr = [im.resize((W, H), Image.LANCZOS) for im in v]; strip = Image.new("RGB", (W * COLS, H * -(-FRAMES // COLS)))
        for j, im in enumerate(fr): strip.paste(im, (j % COLS * W, j // COLS * H))
        strip.save(os.path.join(out, k + ".jpg"), quality=76, optimize=True); fr[0].save(os.path.join(out, k + ".still.jpg"), quality=88)
    if "--sheet" in sys.argv:
        sheet = Image.new("RGB", (W * 6, (H + 4) * len(rows)))
        for y, (name, ims) in enumerate(rows):
            for x, im in enumerate(ims): sheet.paste(im, (x * W, y * (H + 4)))
            ImageDraw.Draw(sheet).text((6, y * (H + 4) + 4), name, fill="yellow", font=ImageFont.truetype("segoeuib.ttf", 20), stroke_width=2, stroke_fill="black")
        sheet.save(sys.argv[sys.argv.index("--sheet") + 1])
