"use client";

import Image from "next/image";
import { useEffect, useRef, useState } from "react";
import { Clip, Stage } from "@/components/clip";
import { cn } from "@/lib/utils";

const Key = ({ children }: { children: React.ReactNode }) => <kbd className="key">{children}</kbd>;

const steps = [
  { keys: ["Win", "Tab"], text: "Your desktop steps back and the others appear around it, their windows still moving.", film: "ov-zoom", alt: "The desktop shrinks into the middle of the screen while four other workspaces appear around it" },
  { keys: ["Win", "Tab", "Tab"], text: "Fly into the active one. Its windows leave their places and form your carousel. The mouse wheel zooms, all the way in or back out.", film: "ov-ring", alt: "Flying into a workspace: its windows leave their places, form a ring that turns and zooms, and fly back out" },
  { title: "Start typing", text: "The window you mean comes forward, whichever desktop it is on.", picture: "ov-search", alt: "Typing mail in the overview brings up the workspace with the mail window" },
  { title: "Drag a window", text: "Drop it on the workspace where it belongs. Here in the light theme.", picture: "ov-drag", alt: "The overview as a grid in the light theme, a window is being dragged from workspace 1 to workspace 3" },
];

/** The stage stands still while the steps scroll past it. */
export function Overview() {
  const [now, setNow] = useState(0);
  const list = useRef<HTMLOListElement>(null);

  useEffect(() => {
    const seen = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && setNow(Number((e.target as HTMLElement).dataset.i))), { rootMargin: matchMedia("(min-width: 1024px)").matches ? "-50% 0px -50% 0px" : "-68% 0px -32% 0px" });
    list.current?.querySelectorAll("li").forEach((li) => seen.observe(li));
    return () => seen.disconnect();
  }, []);

  return (
    <div className="grid lg:grid-cols-[1fr_minmax(0,2.1fr)] lg:gap-20">
      {/* sticky makes a layer of its own, so the texts beside it are lifted over its lamp */}
      <div className="max-lg:[&_.lamp]:opacity-40 sticky top-3 z-10 self-start lg:top-[max(4rem,calc(50svh-19vw))] lg:order-2">
        <Stage>
          {steps.map((s, i) => (
            <div key={s.alt} aria-hidden={i !== now} className={cn("absolute inset-0 transition-[opacity,scale] duration-500 ease-out motion-reduce:transition-none", i === now ? "opacity-100" : "scale-[1.04] opacity-0")}>
              {s.film ? (
                (i === now || i === now + 1) && <Clip name={s.film} still label={s.alt} />
              ) : (
                <Image src={`/clips/${s.picture}.webp`} alt={s.alt} width={1280} height={720} unoptimized className="h-auto w-full" />
              )}
            </div>
          ))}
        </Stage>
      </div>
      <ol ref={list} className="lg:relative lg:z-20">
        {steps.map((s, i) => (
          <li key={s.alt} data-i={i} className="flex min-h-[46svh] flex-col justify-end pb-[12svh] lg:min-h-[72svh] lg:justify-center lg:pb-0">
            <h3 className={cn("text-3xl font-semibold tracking-tight transition-colors duration-500", i !== now && "text-muted-foreground")}>
              {s.keys ? s.keys.map((k, j) => <span key={j}>{j > 0 && " "}<Key>{k}</Key></span>) : s.title}
            </h3>
            <p className={cn("mt-5 max-w-[26rem] text-lg leading-relaxed transition-colors duration-500", i === now ? "text-foreground" : "text-muted-foreground")}>{s.text}</p>
          </li>
        ))}
      </ol>
    </div>
  );
}
