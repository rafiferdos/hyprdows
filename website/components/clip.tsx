"use client";

import { Pause, Play } from "lucide-react";
import { useEffect, useRef, useSyncExternalStore } from "react";
import { cn } from "@/lib/utils";

// One switch for all clips: pausing one is a wish for a calm page. Until it is used, the system's "reduce motion" decides.
let choice: boolean | null = null;
const listeners = new Set<() => void>();
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)");
function subscribe(f: () => void) {
  const m = reduced();
  listeners.add(f);
  m.addEventListener("change", f);
  return () => {
    listeners.delete(f);
    m.removeEventListener("change", f);
  };
}
const playing = () => choice ?? !reduced().matches;

/** A film from public/clips. It loads and plays only while it is on screen. */
export function Clip({ name, label, still = false, className }: { name: string; label: string; still?: boolean; className?: string }) {
  const ref = useRef<HTMLVideoElement>(null);
  const on = useSyncExternalStore(subscribe, playing, () => true);

  useEffect(() => {
    const video = ref.current;
    if (!video) return;
    if (!on) {
      video.pause();
      return;
    }
    // play() rejects when the browser saves power or the clip is replaced; the poster stays, which is fine.
    const seen = new IntersectionObserver(([e]) => (e.isIntersecting ? void video.play().catch(() => {}) : video.pause()), { threshold: 0.15 });
    seen.observe(video);
    return () => seen.disconnect();
  }, [on]);

  return (
    <video
      ref={ref}
      src={`/clips/${name}.mp4`}
      poster={`/clips/${name}${still && !on ? "-still" : ""}.webp`}
      width={1280}
      height={720}
      muted
      loop
      playsInline
      preload="none"
      aria-label={label}
      className={cn("block h-auto w-full", className)}
    />
  );
}

export function PlayPause({ className }: { className?: string }) {
  const on = useSyncExternalStore(subscribe, playing, () => true);
  const Icon = on ? Pause : Play;
  return (
    <button
      type="button"
      aria-label={on ? "Pause all clips" : "Play all clips"}
      onClick={() => {
        choice = !on;
        listeners.forEach((f) => f());
      }}
      className={cn("absolute right-3 bottom-3 grid size-10 place-items-center rounded-full bg-black/55 text-white backdrop-blur-sm transition-colors hover:bg-black/80 focus-visible:outline-white", className)}
    >
      <Icon aria-hidden className="size-4" fill="currentColor" strokeWidth={0} />
    </button>
  );
}

/** The dark screen a clip is shown on. */
export function Stage({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <div className={cn("relative aspect-video overflow-hidden rounded-stage bg-[#0b0b14] shadow-[0_30px_60px_-30px_rgb(8_40_40/0.45)]", className)}>
      {children}
      <PlayPause />
    </div>
  );
}
