export const SITE = "https://hyprdows.vercel.app";
export const REPO = "https://github.com/rafiferdos/hyprdows";
export const DOWNLOAD = `${REPO}/releases/latest/download/Hyprdows-Setup.exe`;

export const TITLE = "Hyprdows: 3D Alt+Tab and virtual desktops for Windows 11";
export const DESCRIPTION =
  "Replace Alt+Tab on Windows 11 with 13 animated 3D carousels, jump to any virtual desktop with Win+1 to 9, and see every workspace at once. Free and open source.";

// light: the lamp of the section, a class in globals.css
export const sections = [
  { id: "top", name: "Start", light: "violet" },
  { id: "carousels", name: "Carousels", light: "violet" },
  { id: "overview", name: "Overview", light: "magenta" },
  { id: "desktops", name: "Desktops", light: "orange" },
  { id: "install", name: "Install", light: "teal" },
  { id: "questions", name: "Questions", light: "plum" },
  { id: "author", name: "Author", light: "teal" },
];

export const AUTHOR = {
  name: "Rafi Ferdos",
  about: "MERN stack developer from Dhaka, Bangladesh. Builds web apps with TypeScript and Next.js. Hyprdows is free: a star on GitHub is the nicest way to say it helps you.",
  github: "https://github.com/rafiferdos",
  portfolio: "https://rafiferdos.vercel.app/",
};
// the same portrait under five lights: public/author/<id>.webp
export const lights = [
  { id: "teal", name: "Teal light" },
  { id: "magenta", name: "Magenta light" },
  { id: "orange", name: "Orange light" },
  { id: "plum", name: "Plum light" },
  { id: "violet", name: "Violet light" },
];

export const sounds = [
  { id: "detent", name: "Detent", desc: "A soft notch per desktop, then a warm thock" },
  { id: "swoosh", name: "Swoosh", desc: "Air rushing past, timed to the slide" },
  { id: "deep", name: "Deep sweep", desc: "A low swell that rolls across and settles" },
  { id: "paper", name: "Paper", desc: "A sheet turned over, then laid down" },
  { id: "key", name: "Key press", desc: "One crisp key, down and up" },
  { id: "wood", name: "Wood knock", desc: "A knuckle on a table" },
  { id: "switch", name: "Light switch", desc: "Click-clack" },
  { id: "notes", name: "Notes", desc: "Every desktop has its own note" },
  { id: "glass", name: "Glass", desc: "Bright bell ticks, shimmering landing" },
  { id: "droplet", name: "Droplet", desc: "A drop into still water" },
  { id: "pebble", name: "Pebble", desc: "Tiny pops that fall in pitch" },
  { id: "air", name: "Air", desc: "Short, fine puffs of air" },
];

export const questions = [
  { q: "Can I replace Alt+Tab in Windows 11?", a: "Yes. Turn on “Alt+Tab opens the carousel” and pick one of 13 looks. It shows the windows of all virtual desktops, and a quick tap still jumps to the last window. Turn it off and Windows’ own Alt+Tab is back at once." },
  { q: "How do I switch virtual desktops with Win+number?", a: "Install Hyprdows and press Win+1 to Win+9. Windows itself has no shortcut for going to a certain desktop, only Ctrl+Win+arrow for the next one. Win+Shift+number takes the active window along." },
  { q: "Is there something like Hyprland for Windows?", a: "Hyprdows brings Hyprland’s workspace feel to Windows 11: numbered workspaces, animated switching, a workspace overview and a scratchpad. It works on top of Windows’ own virtual desktops and does not replace the window manager." },
  { q: "Is it a tiling window manager?", a: "No. It switches workspaces and moves windows between them, but does not arrange windows on the screen. For tiling, look at komorebi or GlazeWM, and give Win+number to only one of the two programs." },
  { q: "Is there something like Flip 3D or Cover Flow?", a: "Time Tunnel is close to Flip 3D from Windows Vista and 7, and Covers to Cover Flow. Both are among the 13 carousels." },
  { q: "Will it fight with PowerToys, AutoHotkey or Windows Terminal?", a: "It claims only the exact combinations you bind. On first start it looks for shortcuts that are already taken and lets you keep yours, keep theirs, or take a free alternative." },
  { q: "What about games and several monitors?", a: "In front of a fullscreen game Hyprdows steps aside and Windows’ own Alt+Tab appears. Transitions, the overview and the carousel are drawn on the main monitor. It has been tested with one monitor so far, and HDR displays fall back to Windows’ own animation." },
  { q: "Is it free, and does it send anything anywhere?", a: "It is free and open source under the MIT licence. It has no network code, no account and no telemetry. Window pictures for the overview stay in memory and are never saved." },
];
