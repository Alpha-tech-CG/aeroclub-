"use client";

import { useEffect, useState } from "react";

/**
 * Cockpit de démonstration.
 *
 * En production, cette zone affiche le flux vidéo WebRTC (Selkies-GStreamer)
 * provenant du conteneur FlightGear sur l'instance GPU, et capture les
 * commandes clavier/joystick/inclinaison pour les injecter dans la
 * simulation (voir CONTEXTE_ARCHITECTURE.md §5.3). Sans instance GPU
 * connectée, on affiche ici un indicateur de session pour que le parcours
 * élève → vol → débriefing reste testable de bout en bout.
 */
export default function FlightCockpit({ startedAt }: { startedAt: string }) {
  const [elapsedS, setElapsedS] = useState(0);

  useEffect(() => {
    const start = new Date(startedAt).getTime();
    const interval = setInterval(() => {
      setElapsedS(Math.floor((Date.now() - start) / 1000));
    }, 1000);
    return () => clearInterval(interval);
  }, [startedAt]);

  const minutes = String(Math.floor(elapsedS / 60)).padStart(2, "0");
  const seconds = String(elapsedS % 60).padStart(2, "0");

  return (
    <div className="relative flex aspect-video w-full items-center justify-center overflow-hidden rounded-lg bg-neutral-900 text-white">
      <div className="absolute inset-0 bg-[radial-gradient(circle_at_50%_30%,rgba(59,130,246,0.25),transparent_60%)]" />
      <div className="relative text-center">
        <p className="text-xs uppercase tracking-widest text-white/50">Session simulateur — Cessna 172</p>
        <p className="mt-2 font-mono text-4xl tabular-nums">
          {minutes}:{seconds}
        </p>
        <p className="mt-2 flex items-center justify-center gap-2 text-sm text-green-400">
          <span className="h-2 w-2 animate-pulse rounded-full bg-green-400" />
          Flux vidéo simulé (démo MVP — instance GPU non connectée)
        </p>
      </div>
    </div>
  );
}
