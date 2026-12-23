"use client";

import { ArrowUpRight } from "lucide-react";
import Image from "next/image";
import { useEffect, useRef, useState } from "react";
import { PlayPause, useMotionOn } from "@/components/clip";
import { ButtonLink } from "@/components/motion/button/base";
import { AUTHOR, lights } from "@/lib/site";
import { smoke, type Smoke } from "@/lib/smoke";
import { cn } from "@/lib/utils";

const photo = (id: string) => `/author/${id}.webp`;

/** One portrait, and the light behind it changes. */
export function Author() {
  const ref = useRef<HTMLElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const film = useRef<Smoke | null>(null);
  const [at, setAt] = useState(0);
  const [seen, setSeen] = useState(false);
  const [live, setLive] = useState(false); // the canvas has something to show
  const on = useMotionOn();
  const now = lights[at];

  useEffect(() => {
    const o = new IntersectionObserver(([e]) => setSeen(e.isIntersecting), { rootMargin: "200px 0px" });
    if (ref.current) o.observe(ref.current);
    return () => o.disconnect();
  }, []);

  // the photos are loaded when the section comes near, and only where things may move
  useEffect(() => {
    if (!seen || !on || film.current || !canvas.current) return;
    film.current = smoke(canvas.current, "/author/matte.webp");
  }, [seen, on]);
  useEffect(() => () => film.current?.free(), []);

  useEffect(() => {
    film.current?.show(photo(now.id)).then(() => setLive(true), () => {});
  }, [now.id, seen, on]);
  useEffect(() => film.current?.run(seen && on), [seen, on]);

  useEffect(() => {
    if (!seen || !on) return;
    const t = setTimeout(() => setAt((at + 1) % lights.length), 4600);
    return () => clearTimeout(t);
  }, [at, seen, on]);

  return (
    <section ref={ref} id="author" className={cn("relative isolate flex min-h-[max(100svh,40rem)] flex-col justify-end overflow-clip pb-28 md:pb-10", now.id)}>
      {lights.map((l, i) => (
        <div key={l.id} aria-hidden className={cn("absolute inset-0 -z-20 mask-[linear-gradient(#000_78%,transparent)] transition-opacity duration-[1900ms]", l.id, i !== at && "opacity-0")}>
          <div className="lamp haze -inset-x-[12%] top-[2%] -bottom-[8%] opacity-75" />
        </div>
      ))}
      <div className="absolute top-0 left-1/2 -z-10 aspect-square w-[max(100%,34rem)] -translate-x-1/2 mask-[linear-gradient(#000_70%,transparent_94%)] md:w-[min(100svh,100%)]">
        <div className="size-full mask-[linear-gradient(90deg,transparent,#000_26%,#000_74%,transparent)]">
          <Image src={photo(now.id)} alt={`${AUTHOR.name}, smiling, in a black shirt in front of coloured smoke`} width={1254} height={1254} unoptimized className="size-full" />
          <canvas ref={canvas} width={940} height={940} aria-hidden className={cn("absolute inset-0 size-full mask-[linear-gradient(90deg,transparent,#000_26%,#000_74%,transparent)]", !live && "invisible")} />
        </div>
      </div>
      <div className="wrap-page">
        <h2 className="display text-[clamp(2.5rem,11.4vw,5rem)] md:text-[clamp(3rem,6.35vw,6rem)]">Made by {AUTHOR.name}</h2>
        <div className="mt-6 flex flex-col gap-7 lg:flex-row lg:items-end lg:justify-between">
          <div>
            <p className="max-w-[34rem] text-lg leading-relaxed text-[#d3d4dc]">{AUTHOR.about}</p>
            <div className="mt-5 flex flex-wrap gap-3">
              <ButtonLink href={AUTHOR.github} variant="outline">
                GitHub <ArrowUpRight aria-hidden className="size-4" />
              </ButtonLink>
              <ButtonLink href={AUTHOR.portfolio} variant="outline">
                Portfolio <ArrowUpRight aria-hidden className="size-4" />
              </ButtonLink>
            </div>
          </div>
          <div role="group" aria-label="Light behind the portrait" className="flex items-center">
            {lights.map((l, i) => (
              <button key={l.id} type="button" aria-label={l.name} aria-pressed={i === at} title={l.name} onClick={() => setAt(i)} className={cn("group grid size-11 place-items-center rounded-full", l.id)}>
                <span className={cn("size-6 rounded-full bg-light transition-[scale,box-shadow] duration-300", i === at ? "scale-110 shadow-[0_0_0_3px_var(--background),0_0_0_5px_#fff]" : "group-hover:scale-110")} />
              </button>
            ))}
            <PlayPause className="ml-2 bg-white/10 hover:bg-white/20" />
          </div>
        </div>
      </div>
    </section>
  );
}
