"use client";

import { useEffect, useRef, useState } from "react";
import { sounds } from "@/lib/site";
import { cn } from "@/lib/utils";

/** Twelve keys. Each plays its sound, and the light crosses the key as the sound crosses the room. */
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
    <ul className="grid grid-cols-2 gap-2.5 text-[2rem] sm:grid-cols-3 sm:gap-3 lg:grid-cols-6">
      {sounds.map((s) => (
        <li key={s.id}>
          <button type="button" onClick={() => play(s.id)} data-down={now === s.id} className={cn("key relative flex h-full min-h-32 w-full flex-col justify-end overflow-hidden px-4 pt-4 pb-4 text-left hover:bg-[#1d1e25]", now === s.id && "bg-[#1d1e25]")}>
            {now === s.id && <span aria-hidden className="absolute inset-0 animate-[travel_700ms_ease-in-out_both] bg-linear-to-r from-transparent via-light to-transparent opacity-80 motion-reduce:hidden" />}
            <span className="relative block text-lg font-semibold text-foreground">
              <span className="sr-only">Play </span>
              {s.name}
            </span>
            <span className="relative mt-1.5 block text-sm leading-snug text-[#b9bbc6]">{s.desc}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}
