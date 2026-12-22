"""Writes engine/presets/curves.json: the animation curve presets shared by the engine and the app.

Bezier presets can be edited in the app's curve editor. The others are sampled, because one cubic bezier can overshoot
once at most: a spring, a bounce or a wind-up needs more turns than that.
"""
import json, math, os

N = 100
def spring(t, freq=2.6, decay=8):
    # damped oscillation, faded so that it rests at exactly 1
    return 1 - math.exp(-decay * t) * math.cos(2 * math.pi * freq * t) * (1 - t ** 3)
def bounce(t):
    # falls onto the edge at 45 % of the time, then two smaller hops
    for start, end, h in ((0.45, 0.78, 0.22), (0.78, 1.0, 0.07)):
        if start <= t <= end:
            u = (t - start) / (end - start)
            return 1 - h * 4 * u * (1 - u)
    return (t / 0.45) ** 2.2
def anticipate(t):
    # leans back 9 %, then shoots off and settles
    if t < 0.32: return -0.09 * math.sin(math.pi / 2 * (t / 0.32)) ** 2
    u = (t - 0.32) / 0.68
    return -0.09 + 1.09 * (1 - (1 - u) ** 3.6)

P = [
    ("hyprland", "Hyprland", "Quick start, soft landing. The classic.", 320, dict(bezier=[0.23, 1, 0.32, 1])),
    ("snappy", "Snappy", "There almost before you let go of the key.", 110, dict(bezier=[0.3, 0.6, 0.5, 1])),
    ("smooth", "Smooth", "Eases in and out, like a slow breath.", 540, dict(bezier=[0.4, 0, 0.2, 1])),
    ("cinematic", "Cinematic", "Slow, sudden, slow: all the speed is in the middle.", 700, dict(bezier=[0.76, 0, 0.24, 1])),
    ("glide", "Glide", "A long, weightless drift to the end.", 900, dict(bezier=[0.16, 1, 0.3, 1])),
    ("overshoot", "Overshoot", "Slides past the edge, then settles back.", 460, dict(bezier=[0.3, 1.65, 0.5, 1])),
    ("spring", "Spring", "Swings around the end a few times.", 800, dict(f=spring)),
    ("bounce", "Bounce", "Drops onto the edge and hops twice.", 700, dict(f=bounce)),
    ("anticipate", "Anticipate", "Leans back first, then shoots off.", 560, dict(f=anticipate)),
    ("linear", "Linear", "One constant speed.", 300, dict(bezier=[0, 0, 1, 1])),
]
out = []
for id_, name, desc, ms, c in P:
    e = dict(id=id_, name=name, desc=desc, ms=ms)
    if "bezier" in c: e["bezier"] = c["bezier"]
    else:
        e["points"] = [round(c["f"](i / N), 4) for i in range(N + 1)]
        e["points"][0], e["points"][-1] = 0, 1
    out.append(e)
path = os.path.join(os.path.dirname(__file__), "..", "engine", "presets", "curves.json")
with open(path, "w", newline="\n") as f:
    f.write("[\n" + ",\n".join("  " + json.dumps(e) for e in out) + "\n]\n")
