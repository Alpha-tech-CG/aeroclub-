"use client";

import { useEffect, useState } from "react";
import { initialControls } from "@/lib/flight-model";
import { connectedGamepadName, DEFAULT_CALIBRATION, InputManager, type ControlMode } from "@/components/flight/input";

/**
 * Commandes de l'instructeur en double commande (mode streaming) : quand il a
 * pris les commandes, son clavier ou son joystick pilote l'avion via le pont de
 * session (20 Hz). Sans commande reçue, le pont stabilise l'avion.
 */
export default function InstructorControls({ controlUrl, active }: { controlUrl: string; active: boolean }) {
  const [mode, setMode] = useState<ControlMode>("CLAVIER");
  const [pad, setPad] = useState<string | null>(null);
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    if (!active) return;
    const input = new InputManager(mode, DEFAULT_CALIBRATION, { ...initialControls(), mixture: 1, throttle: 0.75 });
    input.attach();
    const socket = new WebSocket(controlUrl);
    socket.onopen = () => setConnected(true);
    socket.onclose = () => setConnected(false);
    let last = performance.now();
    const id = setInterval(() => {
      const now = performance.now();
      const c = input.poll((now - last) / 1000);
      last = now;
      setPad(connectedGamepadName());
      if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify(c));
    }, 50);
    return () => {
      clearInterval(id);
      socket.close();
      input.detach();
    };
  }, [active, mode, controlUrl]);

  if (!active) return null;
  return (
    <div className="space-y-2 rounded-2xl border border-purple-500/40 p-3 text-xs">
      <p className="font-semibold text-purple-300">Vos commandes {connected ? "🟢" : "🔴"}</p>
      <div className="flex gap-2">
        {(["CLAVIER", "JOYSTICK"] as const).map((m) => (
          <label key={m} className="flex items-center gap-1">
            <input type="radio" checked={mode === m} onChange={() => setMode(m)} /> {m === "CLAVIER" ? "Clavier" : "Joystick"}
          </label>
        ))}
      </div>
      {mode === "JOYSTICK" && <p>{pad ?? "Aucun joystick détecté : appuyez sur un bouton."}</p>}
      {mode === "CLAVIER" && <p>Flèches = manche, A/E = palonnier, Page↑/Page↓ = gaz, F/V = volets, B = freins. Gardez le focus sur cette page (pas dans l&apos;image).</p>}
    </div>
  );
}
