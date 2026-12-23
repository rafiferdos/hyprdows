"use client";

import { Download } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Clip, PlayPause } from "@/components/clip";
import { ButtonLink } from "@/components/motion/button/base";
import { DOWNLOAD, REPO } from "@/lib/site";
import { cn } from "@/lib/utils";

// hero.mp4 is four looks of 130 pictures each, 60 a second (see tools/make_clips.py). The windows leave at picture 26.
const LOOK = 130 / 60;
const LIGHTS = ["violet", "orange", "teal", "magenta"]; // globe, vortex, helix, fan

/** The film, and a headline whose keys play it. */
export function Hero() {
  const ref = useRef<HTMLElement>(null);
  const [look, setLook] = useState(0);
  const [down, setDown] = useState(false);

  useEffect(() => {
    const video = ref.current?.querySelector("video");
    if (!video) return;
    let id = 0;
    const tick = () => {
      const t = video.currentTime / LOOK;
      setLook(Math.floor(t) % 4);
      setDown(t % 1 > 0.15 && t % 1 < 0.32);
      id = requestAnimationFrame(tick);
    };
    const go = () => {
      cancelAnimationFrame(id);
      tick();
    };
    const stop = () => {
      cancelAnimationFrame(id);
      setDown(false);
    };
    if (!video.paused) go();
    video.addEventListener("playing", go);
    video.addEventListener("pause", stop);
    return () => {
      stop();
      video.removeEventListener("playing", go);
      video.removeEventListener("pause", stop);
    };
  }, []);

  async function next() {
    const video = ref.current?.querySelector("video");
    if (!video) return;
    const to = (look + 1) % 4;
    if (!video.readyState) {
      // nothing plays by itself here, so the film is not loaded yet
      video.preload = "auto";
      video.load();
      await new Promise((r) => video.addEventListener("loadedmetadata", r, { once: true }));
    }
    video.currentTime = to * LOOK + (video.paused ? 0.1 : 0.35); // at rest, or where the key goes down
    setLook(to);
  }

  return (
    <section ref={ref} id="top" className={cn("relative isolate flex min-h-[max(100svh,36rem)] flex-col justify-end overflow-clip pb-28 md:pb-24", LIGHTS[look])}>
      {LIGHTS.map((l, i) => (
        <div key={l} aria-hidden className={cn("absolute inset-0 -z-20 mask-[linear-gradient(#000_78%,transparent)] transition-opacity duration-700", l, i !== look && "opacity-0")}>
          <div className="lamp haze -inset-x-[10%] top-[30%] -bottom-[25%]" />
        </div>
      ))}
      <Clip
        name="hero"
        small
        label="Pressing Alt+Tab with Hyprdows: open windows circle a planet, spiral out of a black hole, climb a helix and fan out like a hand of cards"
        className="film h-(--film) absolute top-0 left-1/2 -z-10 w-auto max-w-none -translate-x-1/2"
      />
      <div className="wrap-page">
        <h1 className="display text-[clamp(2.5rem,11.4vw,5rem)] md:text-[clamp(3rem,6.35vw,6rem)]">
          <span className="whitespace-nowrap">
            <kbd className="key" data-down="true">
              Alt
            </kbd>
            <span className="mx-[0.1em] font-light text-muted-foreground">+</span>
            <button type="button" className="key" data-down={down} onClick={next} title="Show the next carousel">
              Tab
            </button>
            <span className="ml-[0.06em]">,</span>
          </span>{" "}
          <span className="whitespace-nowrap">but beautiful.</span>
        </h1>
        <div className="mt-6 flex flex-col gap-6 md:mt-7 lg:flex-row lg:items-center lg:justify-between">
          <p className="max-w-[34rem] text-lg leading-relaxed text-[#d3d4dc]">Your windows come to the front in 3D, any desktop is one key away, and every workspace fits on one screen. Free and open source, for Windows 11.</p>
          <div className="flex shrink-0 flex-wrap items-center gap-3">
            <ButtonLink href={DOWNLOAD} size="lg">
              <Download aria-hidden className="size-4" /> Download
            </ButtonLink>
            <ButtonLink href={REPO} size="lg" variant="outline" className="max-[23rem]:hidden">
              View on GitHub
            </ButtonLink>
            <PlayPause className="max-md:absolute max-md:top-20 max-md:right-5" />
          </div>
        </div>
      </div>
    </section>
  );
}
