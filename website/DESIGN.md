---
name: Hyprdows website
colors:
  background: "#050507"
  foreground: "#f5f5f7"
  muted-foreground: "#a9abb6"
  card: "#121318"
  primary: "#ff7a45"
  teal: { light: "#00c2ba", tint: "#5fe6de" }
  violet: { light: "#6b25ff", tint: "#bda6ff" }
  magenta: { light: "#ec1295", tint: "#ff8acb" }
  orange: { light: "#ff6a00", tint: "#ffa766" }
  plum: { light: "#a3107a", tint: "#ef9ad2" }
typography:
  family: Mona Sans (variable, width axis)
  display: { width: 116%, weight: 600, tracking: -0.035em, leading: 1.04 }
rounded: { stage: "clamp(0.75rem, 1.4vw, 1.25rem)", key: 0.24em }
---

# One subject, and the light behind it changes

A photo studio with the lamps off. The world comes from the author's portrait, which exists under five coloured lights. Tokens live in `app/globals.css`.

- **Light.** Every section has one lamp: a class (`teal`, `violet`, `magenta`, `orange`, `plum`) sets `--light` for the lamp and `--tint` for text and black-on-colour. Never two lamps in one section. `lamp` draws it, with `img/haze.webp` in the air; `lamp-on` switches it on by arriving.
- **Orange `#ff7a45` is Download** and nothing else.
- **Keys.** `key` is a backlit keycap sized by the text around it. `data-down="true"` is pressed. Use it for real keys, step numbers and the sound pads.
- **Type.** One family. Headlines use the wide cut (`display`), chosen names in a list widen.
- **Subject.** Films, screenshots and the portrait are the only pictures. They sit in front of the lamp with a thin rim of its colour. No icon cards, no gradients in text.
- **Motion.** The headline's keys play the film; the light spreads through the smoke behind the author. The person's own pixels never move. Everything else is a plain crossfade. One switch pauses all of it, and reduced motion shows stills.
- **Films** come from the app's engine (`tools/make_clips.py --web`), the programs in them from `tools/windows/windows.html`. No people, brands or real data in them.
