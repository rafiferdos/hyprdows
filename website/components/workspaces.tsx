"use client";

import { Keyboard, KeyboardOff } from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { SPRING_LAYOUT } from "@/lib/ease";
import { sections } from "@/lib/site";
import { cn } from "@/lib/utils";

/** The menu: the sections are workspaces, and a number key goes there, as Win+number does in Hyprdows. */
export function Workspaces() {
  const [now, setNow] = useState(sections[0].id);
  const [keys, setKeys] = useState(true);
  const reduce = useReducedMotion();

  useEffect(() => {
    // the section that crosses the middle of the window
    const seen = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && setNow(e.target.id)), { rootMargin: "-50% 0px -50% 0px" });
    sections.forEach((s) => {
      const el = document.getElementById(s.id);
      if (el) seen.observe(el);
    });
    return () => seen.disconnect();
  }, []);

  useEffect(() => {
    if (!keys) return;
    const press = (e: KeyboardEvent) => {
      const s = /^[1-9]$/.test(e.key) ? sections[Number(e.key) - 1] : undefined;
      if (!s || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.repeat) return;
      if (e.target instanceof HTMLElement && e.target.closest("input, textarea, select, [contenteditable]")) return;
      location.hash = s.id;
      document.getElementById(s.id)?.scrollIntoView(); // also when the address already names it
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [keys]);

  const Icon = keys ? Keyboard : KeyboardOff;
  return (
    <nav aria-label="Sections" className="fixed inset-x-0 bottom-[max(1rem,env(safe-area-inset-bottom))] z-40 flex justify-center px-3 print:hidden">
      <motion.div layoutRoot className="flex items-center gap-0.5 rounded-full bg-[#121318]/85 p-1 shadow-[0_0_0_1px_rgb(255_255_255/0.13),0_16px_40px_-10px_#000] backdrop-blur-md">
        {sections.map((s, i) => {
          const active = now === s.id;
          return (
            <a
              key={s.id}
              href={`#${s.id}`}
              aria-label={`${i + 1} ${s.name}`}
              aria-current={active ? "location" : undefined}
              title={s.name}
              className={cn("relative flex h-10 min-w-9 items-center justify-center rounded-full px-2.5 text-sm font-medium tabular-nums transition-colors sm:min-w-10 sm:px-3", s.light, active ? "text-black" : "text-muted-foreground hover:text-foreground")}
            >
              {active && <motion.span layoutId="workspace" className="absolute inset-0 bg-tint" style={{ borderRadius: 999 }} transition={reduce ? { duration: 0 } : SPRING_LAYOUT} />}
              <span className="relative">{i + 1}</span>{" "}
              {active && <span className="relative ml-2 whitespace-nowrap max-[23rem]:hidden">{s.name}</span>}
            </a>
          );
        })}
        <button
          type="button"
          aria-pressed={keys}
          aria-label="Number keys go to a section"
          title={keys ? "Number keys are on" : "Number keys are off"}
          onClick={() => setKeys(!keys)}
          className="ml-1 hidden size-10 place-items-center rounded-full text-muted-foreground transition-colors hover:text-foreground md:grid"
        >
          <Icon aria-hidden className="size-4" />
        </button>
      </motion.div>
    </nav>
  );
}
