import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { IndicatorState } from "../api";

const BARS = 7;

export function Indicator() {
  const [status, setStatus] = useState<IndicatorState>({ state: "listening", message: "Listening" });
  const [level, setLevel] = useState(0);
  const [fading, setFading] = useState(false);
  const smooth = useRef(0);

  useEffect(() => {
    const offState = listen<IndicatorState>("indicator-state", (e) => {
      setFading(false);
      setStatus(e.payload);
      if (e.payload.state !== "listening" && e.payload.state !== "hands_free") setLevel(0);
    });
    const offLevel = listen<number>("audio-level", (e) => {
      // Rise quickly, fall gently.
      const v = e.payload;
      smooth.current = v > smooth.current ? v : smooth.current * 0.7 + v * 0.3;
      setLevel(smooth.current);
    });
    // The backend fades the pill out before hiding it (see indicator.rs, FADE).
    const offFade = listen("indicator-fade", () => setFading(true));
    return () => {
      offState.then((f) => f());
      offLevel.then((f) => f());
      offFade.then((f) => f());
    };
  }, []);

  const live = status.state === "listening" || status.state === "hands_free";
  const accent =
    status.state === "error" ? "bg-red-400" : status.state === "done" ? "bg-emerald-400" : "bg-amber-400";

  return (
    <div
      className={`flex h-screen w-screen items-center justify-center p-1 ${
        fading ? "opacity-0 transition-opacity duration-300" : "opacity-100"
      }`}
    >
      <div
        role="status"
        aria-live="polite"
        className="flex h-11 max-w-full items-center gap-3 rounded-full border border-white/10 bg-[#10201e]/90 px-4 text-sm text-white shadow-lg"
      >
        <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${accent} ${live ? "animate-pulse" : ""}`} />
        {live ? (
          <span className="flex h-5 items-end gap-[3px]" aria-hidden="true">
            {Array.from({ length: BARS }, (_, i) => {
              const centre = 1 - Math.abs(i - (BARS - 1) / 2) / ((BARS - 1) / 2);
              const h = 3 + level * 17 * (0.45 + 0.55 * centre);
              return <span key={i} className="w-[3px] rounded-full bg-amber-300" style={{ height: `${h}px` }} />;
            })}
          </span>
        ) : status.state === "processing" ? (
          <span className="flex gap-1" aria-hidden="true">
            {[0, 1, 2].map((i) => (
              <span
                key={i}
                className="h-1.5 w-1.5 animate-bounce rounded-full bg-teal-300"
                style={{ animationDelay: `${i * 120}ms` }}
              />
            ))}
          </span>
        ) : null}
        <span className="truncate">{status.message}</span>
      </div>
    </div>
  );
}
