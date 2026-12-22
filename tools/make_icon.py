"""Writes the Hyprdows icon files: two staggered desktops joined by a sliding bar (reads as an H).

Run from the repo root: python tools/make_icon.py  (needs Pillow), then rebuild engine/icon.res:
rc /nologo /fo engine/icon.res engine/icon.rc
"""
from PIL import Image, ImageDraw

TEAL, CORAL, CLEAR = (16, 163, 150, 255), (255, 122, 69, 255), (0, 0, 0, 0)
SS = 4  # supersampling
LARGE = ((36, 16, 104, 204), (152, 52, 220, 240), (60, 104, 196, 152))  # 256-unit: left, right, bar
SMALL = ((2, 1, 6, 13), (10, 3, 14, 15), (4, 6, 12, 10))  # 16-unit, pixel-snapped for tiny sizes


def render(size, small=None):
    small = size <= 24 if small is None else small
    unit, (left, right, bar) = (16, SMALL) if small else (256, LARGE)
    k = size * SS / unit

    def box(b, grow=0):
        return [(b[0] - grow) * k, (b[1] - grow) * k, (b[2] + grow) * k - 1, (b[3] + grow) * k - 1]

    img = Image.new("RGBA", (size * SS, size * SS), CLEAR)
    d = ImageDraw.Draw(img)
    for pane in (left, right):
        d.rounded_rectangle(box(pane), (1 if small else 22) * k, fill=TEAL)
    if not small:  # a transparent gap makes the bar read as a separate, moving piece
        d.rounded_rectangle(box(bar, 10), 34 * k, fill=CLEAR)
    d.rounded_rectangle(box(bar), (1 if small else 24) * k, fill=CORAL)
    return img.resize((size, size), Image.BOX if small else Image.LANCZOS)


if __name__ == "__main__":
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    images = [render(s) for s in sizes]
    images[-1].save("app/Assets/Hyprdows.ico", sizes=[(s, s) for s in sizes], append_images=images[:-1])
    render(32, small=True).save("app/Assets/icon.png")  # title bar: exactly the 16 px drawing at 100 % scale
    render(256).save("docs/img/icon.png")

    ico = Image.open("app/Assets/Hyprdows.ico")
    for s in sizes:  # each frame must be its own drawing, not a shrunk copy of the large one
        assert ico.ico.getimage((s, s)).convert("RGBA").tobytes() == render(s).tobytes(), s
