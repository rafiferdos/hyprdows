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
/** Whether things may move by themselves. */
export const useMotionOn = () => useSyncExternalStore(subscribe, playing, () => true);

/** A film from public/clips. It loads and plays only while it is on screen. small: there is a lighter one for phones. onEnded: play it once. */
export function Clip({ name, label, still = false, small = false, onEnded, className }: { name: string; label: string; still?: boolean; small?: boolean; onEnded?: () => void; className?: string }) {
  const ref = useRef<HTMLVideoElement>(null);
  const on = useMotionOn();

  useEffect(() => {
    const video = ref.current;
    if (!video) return;
    if (!on) {
      video.pause();
      return;
    }
    // play() rejects when the browser saves power or the clip is replaced; the poster stays, which is fine.
    const seen = new IntersectionObserver(([e]) => (e.isIntersecting ? void video.play().catch(() => {}) : video.pause()), { threshold: 0.15 });
    if (video.ended) void video.play().catch(() => {}); // it was played once, and now it is to go on
    seen.observe(video);
    return () => seen.disconnect();
  }, [on]);

  return (
    <video
      ref={ref}
      src={small ? undefined : `/clips/${name}.mp4`}
      poster={`/clips/${name}${still && !on ? "-still" : ""}.webp`}
      width={1280}
      height={720}
      muted
      loop={!onEnded}
      onEnded={onEnded}
      playsInline
      preload="none"
      aria-label={label}
      className={cn("block h-auto w-full", className)}
    >
      {small && (
        <>
          <source src={`/clips/${name}-s.mp4`} media="(max-width: 767px)" type="video/mp4" />
          <source src={`/clips/${name}.mp4`} type="video/mp4" />
        </>
      )}
    </video>
  );
}

export function PlayPause({ className }: { className?: string }) {
  const on = useMotionOn();
  const Icon = on ? Pause : Play;
  return (
    <button
      type="button"
      aria-label={on ? "Pause all motion" : "Play all motion"}
      onClick={() => {
        choice = !on;
        document.documentElement.classList.toggle("calm", on);
        listeners.forEach((f) => f());
      }}
      className={cn("grid size-10 place-items-center rounded-full bg-black/55 text-white backdrop-blur-sm transition-colors hover:bg-black/85", className)}
    >
      <Icon aria-hidden className="size-4" fill="currentColor" strokeWidth={0} />
    </button>
  );
}

/** A picture or film with the section's lamp behind it. No stacking context of its own: the lamp lies behind all text of the page (main is isolated). */
export function Stage({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <div className={cn("relative", className)}>
      <div aria-hidden className="lamp lamp-on -inset-x-[26%] -inset-y-[62%]" />
      <div className="relative aspect-video overflow-hidden rounded-stage bg-black shadow-[0_40px_80px_-30px_#000,0_0_0_1px_color-mix(in_oklab,var(--light)_55%,transparent)]">
        {children}
        <PlayPause className="absolute right-3 bottom-3" />
      </div>
    </div>
  );
}
