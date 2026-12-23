"use client";

import { AnimatePresence, motion } from "motion/react";
import Image from "next/image";
import { useState } from "react";
import { Clip, Stage, useMotionOn } from "@/components/clip";
import { EASE_OUT } from "@/lib/ease";
import type { Preset } from "@/lib/presets";
import { cn } from "@/lib/utils";

/** A film and the names to choose it by, as a list beside it or as a contact sheet below it. Plays through all of them until one is chosen. */
export function Picker({ items, prefix, label, sheet = false }: { items: Preset[]; prefix: string; label: string; sheet?: boolean }) {
  const [id, setId] = useState(items[0].id);
  const [chosen, setChosen] = useState(false);
  const on = useMotionOn();
  const at = items.findIndex((p) => p.id === id);
  const now = items[at];
  const panel = `${prefix}-panel`;

  function keys(e: React.KeyboardEvent) {
    const to = { ArrowRight: at + 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    const p = items[(to + items.length) % items.length];
    setChosen(true);
    setId(p.id);
    document.getElementById(`${prefix}-${p.id}`)?.focus();
  }

  const list = (
    <div role="tablist" aria-label={label} aria-orientation={sheet ? "horizontal" : "vertical"} onKeyDown={keys} className={sheet ? "grid grid-cols-4 gap-x-2 gap-y-4 sm:gap-x-3 lg:grid-cols-8" : "grid grid-cols-2 gap-x-6 sm:grid-cols-3 lg:block"}>
      {items.map((p) => {
        const active = p.id === id;
        return (
          <button
            key={p.id}
            id={`${prefix}-${p.id}`}
            type="button"
            role="tab"
            aria-selected={active}
            aria-controls={panel}
            tabIndex={active ? 0 : -1}
            onClick={() => {
              setChosen(true);
              setId(p.id);
            }}
            // the picture is there before the click
            onPointerEnter={() => {
              new window.Image().src = `/clips/${prefix}-${p.id}.webp`;
            }}
            className={cn("group block text-left", !sheet && "w-full py-[0.3rem] text-xl leading-8 transition-[color,font-stretch,font-weight] duration-300 lg:text-[clamp(1.25rem,1.75vw,1.6rem)]", !sheet && (active ? "font-semibold text-foreground [font-stretch:118%]" : "text-muted-foreground hover:text-foreground"))}
          >
            {sheet ? (
              <>
                <Image
                  src={`/clips/${prefix}-${p.id}-thumb.webp`}
                  alt=""
                  width={320}
                  height={180}
                  unoptimized
                  className={cn("aspect-video w-full rounded-md object-cover transition-[opacity,box-shadow] duration-300", active ? "shadow-[0_0_0_2px_var(--tint)]" : "opacity-70 group-hover:opacity-100")}
                />
                <span className={cn("mt-2 block text-xs leading-snug sm:text-sm", active ? "font-semibold text-foreground" : "text-muted-foreground group-hover:text-foreground")}>{p.name}</span>
              </>
            ) : (
              p.name
            )}
          </button>
        );
      })}
    </div>
  );

  return (
    <div className={sheet ? "grid gap-10" : "grid gap-10 lg:grid-cols-[1fr_minmax(12rem,18rem)] lg:gap-16"}>
      <div id={panel} role="tabpanel" aria-label={`${now.name}. ${now.desc}`}>
        <Stage>
          <AnimatePresence initial={false}>
            <motion.div key={id} className="absolute inset-0" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0, transition: { delay: 0.3, duration: 0 } }} transition={{ duration: 0.3, ease: EASE_OUT }}>
              <Clip name={`${prefix}-${id}`} still={sheet} label={`${label}: ${now.name}. ${now.desc}`} onEnded={chosen || !on ? undefined : () => setId(items[(at + 1) % items.length].id)} />
            </motion.div>
          </AnimatePresence>
        </Stage>
        <p className="mt-6 min-h-[3.5em] max-w-[44rem] text-lg leading-relaxed sm:min-h-0">
          <span className="font-semibold">{now.name}.</span> <span className="text-muted-foreground">{now.desc}</span>
        </p>
      </div>
      {list}
    </div>
  );
}
