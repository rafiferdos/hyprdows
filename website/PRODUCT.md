# Product

<!-- impeccable:product-schema 1 -->

Written from the repository, not from an interview.

## Platform

web

## Users
People on Windows 11 24H2 or newer who keep many windows and several desktops open: developers, keyboard users, and people who have seen Hyprland or niri on Linux and want that feel without leaving Windows. They find the page from a search or a GitHub link, mostly on a desktop computer, sometimes on a phone.

## Product Purpose
Hyprdows replaces Alt+Tab with animated 3D carousels, jumps to any virtual desktop with Win+1 to 9, and shows every workspace on one screen. The page succeeds when a visitor sees it move, understands which keys do it, and downloads the setup file.

## Positioning
It turns Windows' own virtual desktops into places you travel between. It works on top of them and does not replace the window manager.

## Operating Context
The product is used with two keys and lasts a second or two each time. It only makes sense in motion.

## Capabilities and Constraints
- 13 carousels, 16 desktop transitions, 12 stereo sound packs, workspace overview with search and drag, scratchpad, app rules.
- Windows 11 24H2 or newer. Drawn on the main monitor. Tested with one monitor. HDR falls back to Windows' animation.
- The setup file is about 65 MB and unsigned, so Windows SmartScreen warns once.
- The page is one static Next.js page; every push to `main` publishes it. No cookies, no third-party requests.

## Brand Commitments
- Name: Hyprdows. Icon: `public/img/icon.png` (teal and orange).
- The page shows its author with a photo as well as a name. The same portrait exists under five coloured lights, which may change over time.
- beUI components are the base for controls.
- Modern, minimal, elegant; plain words.

## Evidence on Hand
- 32 films drawn by the app's own engine (`public/clips`), 12 sound samples, screenshots of the overview and the setup page.
- No testimonials, user numbers, awards or press. Do not invent any.

## Product Principles
1. Show it moving before describing it.
2. Name the keys: the visitor should leave knowing what to press.
3. Say the limits plainly, next to the promise.
4. Nothing runs, sounds or loads until it is looked at or asked for.

## Accessibility & Inclusion
Keyboard use throughout, reduced motion shows stills, text contrast at least 4.5:1, one switch pauses all motion.
