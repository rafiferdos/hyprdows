"use client";

import { Play, Volume2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { SharedLayoutBg } from "@/components/motion/shared-layout-bg";
import { sounds } from "@/lib/site";

export function Sounds() {
  const audio = useRef<HTMLAudioElement | null>(null);
  const [now, setNow] = useState<string | null>(null);
  useEffect(() => () => audio.current?.pause(), []);

  function play(id: string) {
    audio.current?.pause();
    const a = new Audio(`/sounds/${id}.mp3`);
    audio.current = a;
    const done = () => audio.current === a && setNow(null);
    a.onended = done;
    a.onerror = done;
    setNow(id);
    a.play().catch(done);
  }

  return (
    <SharedLayoutBg as="ul" inset={0} pillClassName="rounded-xl bg-card" className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3">
      {sounds.map((s) => {
        const Icon = now === s.id ? Volume2 : Play;
        return (
          <li key={s.id}>
            <button type="button" onClick={() => play(s.id)} className="flex w-full items-center gap-4 rounded-xl px-4 py-3.5 text-left">
              <Icon aria-hidden className="size-4 shrink-0 text-teal" fill={now === s.id ? "none" : "currentColor"} strokeWidth={now === s.id ? 2 : 0} />
              <span className="min-w-0">
                <span className="block font-medium">
                  <span className="sr-only">Play </span>
                  {s.name}
                </span>
                <span className="block text-sm text-muted-foreground">{s.desc}</span>
              </span>
            </button>
          </li>
        );
      })}
    </SharedLayoutBg>
  );
}
