"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { guidance, type TelemetryPoint } from "@/lib/flight-simulation";
import { initialControls, type Controls } from "@/lib/flight-model";
import { alertLabel, FLIGHT_PHASES } from "@/lib/referentiel";
import { formatClock } from "@/lib/format";
import { endFlightAction, pushTelemetryAction } from "@/actions/flight-actions";
import { InputManager, type Calibration, type ControlMode } from "@/components/flight/input";
import { beep, speak } from "@/components/flight/audio";
import AudioLink from "@/components/flight/AudioLink";

type Live = NonNullable<Awaited<ReturnType<typeof pushTelemetryAction>>>;

/**
 * Cockpit en streaming (modes docker/ovh) : le flux vidéo WebRTC du conteneur
 * FlightGear + Selkies est affiché dans la page. Clavier, souris et joystick
 * passent directement par Selkies ; l'inclinaison du téléphone et les commandes
 * à l'écran passent par le WebSocket du pont de session. Les alertes viennent
 * du moteur de règles de la plateforme (télémétrie envoyée par le pont).
 */
export default function StreamCockpit({
  flightId,
  streamUrl,
  controlUrl,
  exercise,
  exerciseLabel,
  conditions,
  slotEndsAt,
  autoEnd,
  prefs,
  iceServers,
  instructorName,
}: {
  flightId: string;
  streamUrl: string;
  controlUrl: string | null;
  exercise: string;
  exerciseLabel: string;
  conditions: string;
  slotEndsAt: string | null;
  autoEnd: boolean;
  prefs: { mode: ControlMode; calibration: Calibration; assisted: boolean; sound: boolean; voice: boolean };
  iceServers: RTCIceServer[];
  instructorName: string | null;
}) {
  const router = useRouter();
  const formRef = useRef<HTMLFormElement>(null);
  const reasonRef = useRef<HTMLInputElement>(null);
  const inputRef = useRef<InputManager | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const seenAlerts = useRef<Set<string> | null>(null);
  const endingRef = useRef(false);
  const [live, setLive] = useState<Live | null>(null);
  const [ws, setWs] = useState<"connecte" | "deconnecte">("deconnecte");
  const [remaining, setRemaining] = useState<number | null>(null);

  const endFlight = useCallback((reason: "ELEVE" | "FIN_CRENEAU") => {
    if (endingRef.current) return;
    endingRef.current = true;
    if (reasonRef.current) reasonRef.current.value = reason;
    formRef.current?.requestSubmit();
  }, []);

  // État du vol (alertes, instructeur, fin) toutes les 1,5 s
  useEffect(() => {
    let stop = false;
    const slotEnd = slotEndsAt ? new Date(slotEndsAt).getTime() : null;
    const tick = async () => {
      try {
        const res = await pushTelemetryAction(flightId, []);
        if (stop || !res) return;
        if (res.status === "TERMINE") return router.push(`/eleve/vol/${flightId}/debriefing`);
        // Alertes nouvelles : bip + voix (la première lecture ne sonne pas)
        const fresh = seenAlerts.current ? res.alerts.filter((a) => !seenAlerts.current!.has(a.id)) : [];
        seenAlerts.current = new Set(res.alerts.map((a) => a.id));
        const worst = fresh.find((a) => a.severity === "DANGER") ?? fresh.find((a) => a.severity === "ATTENTION") ?? fresh[0];
        if (worst && prefs.sound) beep(worst.severity);
        if (worst && prefs.voice && worst.severity !== "INFO") speak(alertLabel(worst.type));
        setLive(res);
        if (slotEnd !== null) {
          setRemaining((slotEnd - Date.now()) / 1000);
          if (autoEnd && Date.now() > slotEnd) return endFlight("FIN_CRENEAU");
        }
      } catch {
        // réseau instable : on réessaie
      }
      if (!stop) setTimeout(tick, 1500);
    };
    void tick();
    return () => {
      stop = true;
    };
  }, [flightId, router, prefs.sound, prefs.voice, slotEndsAt, autoEnd, endFlight]);

  // Commandes vers le pont : inclinaison du téléphone (20 Hz) et commandes à l'écran
  useEffect(() => {
    if (!controlUrl) return;
    const input = new InputManager(prefs.mode, prefs.calibration, initialControls());
    input.attach();
    inputRef.current = input;
    let socket: WebSocket | null = null;
    let retry: ReturnType<typeof setTimeout> | null = null;
    const connect = () => {
      socket = new WebSocket(controlUrl);
      wsRef.current = socket;
      socket.onopen = () => setWs("connecte");
      socket.onclose = () => {
        setWs("deconnecte");
        retry = setTimeout(connect, 2000);
      };
    };
    connect();
    let last = performance.now();
    // On n'envoie que ce qui change : sinon on écraserait les gaz ou les volets réglés au clavier / joystick via Selkies
    const sent: Record<string, number> = { ...initialControls() };
    const id = setInterval(() => {
      const now = performance.now();
      const c = input.poll((now - last) / 1000);
      last = now;
      if (socket?.readyState !== WebSocket.OPEN) return;
      const keys: Array<keyof Controls> = ["throttle", "flaps", "mixture", "brakes", ...(prefs.mode === "INCLINAISON" ? (["elevator", "aileron", "rudder"] as const) : [])];
      const msg: Record<string, number> = {};
      for (const k of keys) {
        if (Math.abs(c[k] - sent[k]) > 0.005) msg[k] = sent[k] = c[k];
      }
      if (Object.keys(msg).length > 0) socket.send(JSON.stringify(msg));
    }, 50);
    return () => {
      clearInterval(id);
      if (retry) clearTimeout(retry);
      if (socket) {
        socket.onclose = null;
        socket.close();
      }
      input.detach();
    };
  }, [controlUrl, prefs.mode, prefs.calibration]);

  const sample = live?.sample as TelemetryPoint | null | undefined;
  const latest = live?.alerts[0];
  const banner = latest && sample && sample.t - latest.t < 6 ? latest : null;

  return (
    <div className="space-y-3">
      {live?.instructorControl && (
        <div className="rounded-lg bg-purple-600 px-4 py-3 text-center text-sm font-semibold text-white">
          🧑‍✈️ {live.instructorName ?? "L'instructeur"} a pris les commandes — vos commandes sont neutralisées.
        </div>
      )}
      {!live?.instructorControl && live?.instructorName && (
        <div className="rounded-lg border border-purple-500/40 bg-purple-500/5 px-4 py-2 text-sm">
          🧑‍✈️ {live.instructorName} suit votre vol ({live.instructorMode === "DOUBLE_COMMANDE" ? "double commande" : "observation"}).
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-[1fr_300px]">
        <div className="space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
            <span className="font-mono">
              ⏱ {formatClock(sample?.t ?? 0)}
              {remaining !== null && remaining > 0 && <span className="text-black/50 dark:text-white/50"> · fin du créneau dans {formatClock(remaining)}</span>}
            </span>
            <span className="text-xs text-black/50 dark:text-white/50">
              {exerciseLabel} · {conditions}
            </span>
          </div>
          {banner && (
            <div
              role="alert"
              className={`rounded-lg px-4 py-2 text-sm font-semibold ${banner.severity === "DANGER" ? "animate-pulse bg-red-600 text-white" : banner.severity === "ATTENTION" ? "bg-amber-500 text-black" : "bg-blue-600 text-white"}`}
            >
              {alertLabel(banner.type)} — {banner.message}
            </div>
          )}
          <div className="relative aspect-video w-full overflow-hidden rounded-lg bg-black">
            <iframe
              src={streamUrl}
              title="Simulateur de vol"
              className="absolute inset-0 h-full w-full"
              allow="autoplay; fullscreen; gamepad; clipboard-read; clipboard-write"
              allowFullScreen
            />
          </div>
          <p className="text-xs text-black/50 dark:text-white/50">
            Cliquez dans l&apos;image pour que le clavier et le joystick agissent sur l&apos;avion. Plein écran : double-clic dans l&apos;image.
          </p>
          {prefs.assisted && sample && (
            <div className="rounded-lg border border-blue-500/30 bg-blue-500/5 px-4 py-2 text-sm">
              🎓 <strong>Consigne :</strong> {guidance(exercise, sample)}
            </div>
          )}
          {controlUrl && (
            <div className="flex flex-wrap items-center gap-2 rounded-lg border border-black/10 p-3 text-sm dark:border-white/10">
              <span className="text-xs">{ws === "connecte" ? "🟢 Commandes" : "🔴 Commandes (reconnexion…)"}</span>
              <label className="flex flex-1 items-center gap-2">
                Gaz
                <input type="range" min={0} max={100} defaultValue={0} onChange={(e) => inputRef.current?.setThrottle(Number(e.target.value) / 100)} className="flex-1 accent-blue-600" aria-label="Manette des gaz" />
              </label>
              <button type="button" onClick={() => inputRef.current?.flaps(1)} className="rounded border border-black/10 px-2 py-1 dark:border-white/10">
                Volets +
              </button>
              <button type="button" onClick={() => inputRef.current?.flaps(-1)} className="rounded border border-black/10 px-2 py-1 dark:border-white/10">
                Volets −
              </button>
              <button type="button" onClick={() => inputRef.current?.toggleMixture()} className="rounded border border-black/10 px-2 py-1 dark:border-white/10">
                Mélange
              </button>
              <button
                type="button"
                onPointerDown={() => inputRef.current?.setBrakes(true)}
                onPointerUp={() => inputRef.current?.setBrakes(false)}
                onPointerLeave={() => inputRef.current?.setBrakes(false)}
                className="rounded border border-black/10 px-2 py-1 dark:border-white/10"
              >
                Freins (maintenir)
              </button>
            </div>
          )}
        </div>

        <aside className="space-y-3 text-sm">
          {sample && (
            <div className="grid grid-cols-2 gap-2 rounded-lg border border-black/10 p-3 font-mono text-xs dark:border-white/10">
              <span>Vitesse {sample.iasKt.toFixed(0)} kt</span>
              <span>Hauteur {sample.altitudeFt.toFixed(0)} ft</span>
              <span>Vario {sample.vsFpm.toFixed(0)} ft/min</span>
              <span>Inclin. {sample.rollDeg.toFixed(0)}°</span>
              <span className="col-span-2 text-center uppercase opacity-60">{FLIGHT_PHASES[sample.phase] ?? sample.phase}</span>
            </div>
          )}
          <div className="rounded-lg border border-black/10 p-3 dark:border-white/10">
            <p className="mb-2 text-xs font-semibold uppercase text-black/50 dark:text-white/50">Alertes de l&apos;IA instructeur</p>
            {!live || live.alerts.length === 0 ? (
              <p className="text-xs text-black/50 dark:text-white/50">Aucune alerte pour l&apos;instant.</p>
            ) : (
              <ul className="max-h-56 space-y-1 overflow-y-auto text-xs">
                {live.alerts.map((a) => (
                  <li key={a.id} className={a.severity === "DANGER" ? "text-red-600" : a.severity === "ATTENTION" ? "text-amber-600" : "text-blue-600"}>
                    <span className="font-mono opacity-70">{formatClock(a.t)}</span> {alertLabel(a.type)}
                  </li>
                ))}
              </ul>
            )}
          </div>
          {live && live.comments.length > 0 && (
            <div className="rounded-lg border border-purple-500/30 p-3">
              <p className="mb-2 text-xs font-semibold uppercase text-purple-600">Messages de l&apos;instructeur</p>
              <ul className="space-y-1 text-xs">
                {live.comments.map((c) => (
                  <li key={c.id}>
                    <span className="font-mono opacity-70">{formatClock(c.t ?? 0)}</span> {c.content}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {instructorName && <AudioLink flightId={flightId} role="ELEVE" iceServers={iceServers} otherName={instructorName} />}
        </aside>
      </div>

      <form ref={formRef} action={endFlightAction} className="flex justify-end">
        <input type="hidden" name="flightId" value={flightId} />
        <input ref={reasonRef} type="hidden" name="reason" value="ELEVE" />
        <button
          type="button"
          onClick={() => {
            if (window.confirm("Terminer le vol et passer au débriefing ?")) endFlight("ELEVE");
          }}
          className="rounded-md bg-red-600 px-5 py-2.5 text-sm font-medium text-white hover:bg-red-700"
        >
          Terminer le vol
        </button>
      </form>
    </div>
  );
}
