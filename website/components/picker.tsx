"use client";

import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { Clip, Stage } from "@/components/clip";
import { Tabs, TabsList, TabsTrigger } from "@/components/motion/tabs";
import { EASE_OUT } from "@/lib/ease";
import type { Preset } from "@/lib/presets";

/** A large clip and the names to choose it by. */
export function Picker({ items, first, prefix, label, still }: { items: Preset[]; first: string; prefix: string; label: string; still?: boolean }) {
  const [id, setId] = useState(first);
  const now = items.find((p) => p.id === id) ?? items[0];
  const panel = `${prefix}-panel`;
  return (
    <div>
      <div id={panel} role="tabpanel" aria-label={`${now.name}. ${now.desc}`}>
        <Stage>
          <AnimatePresence initial={false}>
            <motion.div key={id} className="absolute inset-0" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.25, ease: EASE_OUT }}>
              <Clip name={`${prefix}-${id}`} still={still} label={`${label}: ${now.name}. ${now.desc}`} />
            </motion.div>
          </AnimatePresence>
        </Stage>
        <p className="mt-5 text-center text-lg">
          <span className="font-semibold">{now.name}.</span> <span className="text-muted-foreground">{now.desc}</span>
        </p>
      </div>
      <Tabs value={id} onValueChange={setId} className="mt-5">
        <TabsList aria-label={label} className="md:w-full md:flex-wrap md:justify-center md:bg-transparent">
          {items.map((p) => (
            <TabsTrigger
              key={p.id}
              value={p.id}
              aria-controls={panel}
              className="min-h-10"
              // the picture is there before the click
              onPointerEnter={() => {
                new Image().src = `/clips/${prefix}-${p.id}.webp`;
              }}
            >
              {p.name}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
    </div>
  );
}
