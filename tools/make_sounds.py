"""Cuts the recorded sound packs in engine/sounds/ out of Kenney's CC0 packs (kenney.nl).

    python -I tools/make_sounds.py <folder with the unpacked packs> <ffmpeg.exe>

Sources: RPG Audio, UI Audio (both via opengameart.org), Impact Sounds. All CC0 1.0.
"""
import array, glob, os, subprocess, sys, wave
SR = 48000
src, ff = sys.argv[1:3]
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "engine", "sounds"); os.makedirs(out, exist_ok=True)

# name: [(file, start ms, length ms, gain, placed at ms)]
CUTS = {
    "key-tick": [("click5.wav", 4, 28, 1, 0)],
    "key-land": [("click3.wav", 23, 45, 1, 0), ("click5.wav", 4, 28, .35, 72)],      # press, then the quieter release
    "wood-tick": [("impact_wood_light_004.ogg", 0, 90, 1, 0)],
    "wood-land": [("impact_wood_medium_002.ogg", 0, 170, 1, 0)],
    "switch-tick": [("switch28.wav", 58, 50, 1, 0)],
    "switch-land": [("switch38.wav", 34, 260, 1, 0)],
    "paper-go": [("bookFlip2.ogg", 36, 330, 1, 0)],
    "paper-land": [("bookPlace1.ogg", 50, 170, 1, 0)],
}

def load(name):
    f = glob.glob(os.path.join(glob.escape(src), "**", name), recursive=True)[0]
    a = array.array("f"); a.frombytes(subprocess.run([ff, "-v", "error", "-i", f, "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout)
    return a

for name, parts in CUTS.items():
    n = max(int((at + ln) * SR / 1000) for _, _, ln, _, at in parts); mix = [0.0] * (n * 2)
    for f, start, ln, g, at in parts:
        x = load(f); o, s, m = (int(v * SR / 1000) for v in (at, start, ln)); pk = max(map(abs, x))
        for i in range(min(m, len(x) // 2 - s)):
            fade = min(1, i / 24, (m - i) / (SR * .012))  # 0.5 ms in, 12 ms out
            for c in (0, 1): mix[(o + i) * 2 + c] += x[(s + i) * 2 + c] / pk * g * fade
    pk = max(map(abs, mix))
    with wave.open(os.path.join(out, name + ".wav"), "wb") as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(array.array("h", (int(v / pk * 29000) for v in mix)).tobytes())
    print(name, f"{n * 1000 // SR} ms")
