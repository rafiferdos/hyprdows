// Names and texts from engine/presets/*.json. The clips are drawn with: python tools/make_clips.py --web website/public/clips <part>
export type Preset = { id: string; name: string; desc: string };

export const carousels: Preset[] = [
  { id: "ring", name: "Ring", desc: "Windows stand in a circle around you." },
  { id: "covers", name: "Covers", desc: "One flat in front, the rest leaning at both sides." },
  { id: "tunnel", name: "Time Tunnel", desc: "A queue into the distance. The front one flies past you." },
  { id: "fan", name: "Card Fan", desc: "A hand of cards. The chosen one jumps up." },
  { id: "deck", name: "Deck", desc: "A pile. The top card is thrown to the bottom." },
  { id: "helix", name: "Helix", desc: "A spiral staircase around a column of light." },
  { id: "globe", name: "Globe", desc: "Windows circle a planet." },
  { id: "vortex", name: "Vortex", desc: "They spiral out of a black hole." },
  { id: "constellation", name: "Constellation", desc: "Scattered among stars. The camera flies from one to the next." },
  { id: "ferris", name: "Ferris Wheel", desc: "A big wheel that turns from bottom to top." },
  { id: "panorama", name: "Panorama", desc: "You stand inside a curved wall of windows." },
  { id: "gallery", name: "Gallery", desc: "A corridor with windows on both walls." },
  { id: "domino", name: "Domino", desc: "A standing row. The front one tips over." },
];

export const transitions: Preset[] = [
  { id: "glide", name: "Windows glide", desc: "Wallpaper and taskbar stand still, as in Hyprland." },
  { id: "cube", name: "Cube", desc: "Desktops on the sides of a turning cube." },
  { id: "liquid", name: "Liquid", desc: "A thick, glossy wave pours over the screen." },
  { id: "ripple", name: "Water ripple", desc: "A drop lands at your pointer and the rings uncover the next desktop." },
  { id: "curtain", name: "Curtain", desc: "Five full-screen bars rise in sequence, then open upwards on the next desktop." },
  { id: "cards", name: "Card deck", desc: "Step back, see the desktops as cards, step into the next." },
  { id: "glass", name: "Ribbed glass", desc: "A pane of ribbed glass sweeps across and leaves the next desktop behind." },
  { id: "iris", name: "Circle reveal", desc: "The next desktop opens in a circle from your pointer." },
  { id: "zoom", name: "Zoom", desc: "Fly into the next desktop, or back out of it." },
  { id: "parallax", name: "Parallax", desc: "The next desktop glides over the old one, which moves slower and dims." },
  { id: "whip", name: "Whip", desc: "A fast camera pan, streaked with motion blur." },
  { id: "glidevert", name: "Windows glide up", desc: "Only the windows move, stacked vertically, as in niri." },
  { id: "slide", name: "Slide", desc: "Whole desktops side by side. 1 to 3 flies past 2." },
  { id: "slidevert", name: "Slide up", desc: "The same slide, stacked vertically." },
  { id: "slidefade", name: "Slide and fade", desc: "A short nudge sideways while the next desktop fades in." },
  { id: "fade", name: "Fade", desc: "One desktop dissolves into the next. The calmest one." },
];
