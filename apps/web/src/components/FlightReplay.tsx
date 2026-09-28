"use client";

import { useEffect, useMemo, useState } from "react";
import Instruments from "@/components/Instruments";
import type { TelemetryPoint } from "@/lib/flight-simulation";
import { alertLabel } from "@/lib/referentiel";
import { formatClock } from "@/lib/format";

/**
 * Rejeu du vol à partir de la télémétrie enregistrée (FDR) : instruments,
 * alertes et marqueurs synchronisés, lecture / pause / avance / retour.
 * La vidéo synchronisée viendra avec l'enregistrement du flux WebRTC du
 * simulateur (non disponible dans le MVP).
 */
export default function FlightReplay({
  samples,
  alerts,
  markers,
}: {
  samples: TelemetryPoint[];
  alerts: Array<{ t: number; severity: string; type: string; message: string }>;
  markers: Array<{ t: number; content: string }>;
}) {
  const duration = samples.at(-1)?.t ?? 0;
  const [t, setT] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(4);

  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    const id = setInterval(() => {
      const now = performance.now();
      setT((cur) => {
        const next = cur + ((now - last) / 1000) * speed;
        if (next >= duration) {
          setPlaying(false);
          return duration;
        }
        return next;
      });
      last = now;
    }, 100);
    return () => clearInterval(id);
  }, [playing, speed, duration]);

  const point = useMemo(() => {
    let lo = 0;
    let hi = samples.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (samples[mid].t <= t) lo = mid;
      else hi = mid - 1;
    }
    return samples[lo];
  }, [samples, t]);

  if (samples.length < 2) return null;
  const nearAlert = alerts.filter((a) => a.t <= t && t - a.t < 8).at(-1);
  const nearMarker = markers.filter((m) => m.t <= t && t - m.t < 8).at(-1);

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <button type="button" onClick={() => setT((v) => Math.max(0, v - 15))} className="rounded border border-black/10 px-2 py-1 dark:border-white/10" aria-label="Reculer de 15 secondes">
          ⏪ 15 s
        </button>
        <button
          type="button"
          onClick={() => {
            if (t >= duration) setT(0);
            setPlaying((p) => !p);
          }}
          className="rounded bg-blue-600 px-3 py-1 text-white"
        >
          {playing ? "⏸ Pause" : "▶ Lecture"}
        </button>
        <button type="button" onClick={() => setT((v) => Math.min(duration, v + 15))} className="rounded border border-black/10 px-2 py-1 dark:border-white/10" aria-label="Avancer de 15 secondes">
          15 s ⏩
        </button>
        <select value={speed} onChange={(e) => setSpeed(Number(e.target.value))} className="rounded border border-black/10 bg-transparent px-2 py-1 dark:border-white/10" aria-label="Vitesse de lecture">
          {[1, 2, 4, 10].map((s) => (
            <option key={s} value={s}>
              × {s}
            </option>
          ))}
        </select>
        <span className="font-mono">
          {formatClock(t)} / {formatClock(duration)}
        </span>
      </div>
      <input type="range" min={0} max={duration} step={0.5} value={t} onChange={(e) => setT(Number(e.target.value))} className="w-full accent-blue-600" aria-label="Position dans le vol" />
      {nearAlert && (
        <p className={`rounded px-3 py-1.5 text-sm ${nearAlert.severity === "DANGER" ? "bg-red-600 text-white" : nearAlert.severity === "ATTENTION" ? "bg-amber-500 text-black" : "bg-blue-600 text-white"}`}>
          {alertLabel(nearAlert.type)} — {nearAlert.message}
        </p>
      )}
      {nearMarker && <p className="rounded bg-purple-600 px-3 py-1.5 text-sm text-white">🧑‍✈️ {nearMarker.content}</p>}
      <Instruments p={point} />
    </div>
  );
}
