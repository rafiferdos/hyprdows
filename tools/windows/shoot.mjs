// Pictures of windows.html for the films, as png: save them as webp for make_clips.py. Needs playwright-core and Chrome.
import { chromium } from "playwright-core";
const here = new URL("./", import.meta.url);
const b = await chromium.launch({ channel: "chrome" });
const p = await b.newPage({ deviceScaleFactor: 1.5, viewport: { width: 1600, height: 1000 } });
await p.goto(new URL("windows.html", here).href);
for (const w of await p.$$(".win")) await w.screenshot({ path: decodeURIComponent(new URL(`${await w.getAttribute("id")}.png`, here).pathname).slice(1) });
await b.close();
