"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import Instruments from "@/components/Instruments";
import {
  addLiveMarkerAction,
  getLiveStateAction,
  leaveFlightAction,
  setInstructorControlAction,
  setInstructorModeAction,
  terminateFlightAction,
} from "@/actions/instructor-actions";
import type { TelemetryPoint } from "@/lib/flight-simulation";
import { alertLabel } from "@/lib/referentiel";
import { formatClock } from "@/lib/format";
import { beep } from "@/components/flight/audio";
import AudioLink from "@/components/flight/AudioLink";
import InstructorControls from "@/components/flight/InstructorControls";

type LiveState = NonNullable<Awaited<ReturnType<typeof getLiveStateAction>>>;

/**
 * Double commande — vue instructeur.
 *
 * Mode streaming : l'instructeur voit le même flux vidéo que l'élève (jeton
 * instructeur) et, quand il a pris les commandes, pilote avec son clavier ou son
 * joystick (commandes injectées dans FlightGear par le pont de session).
 * Mode démo : instruments et alertes relayés par la plateforme (~2 s de retard),
 * la prise de commandes stabilise l'avion dans le navigateur de l'élève.
 * Dans les deux cas : audio instructeur ↔ élève en WebRTC.
 */
export default function LiveFlight({
  flightId,
  studentName,
  streamUrl,
  controlUrl,
  iceServers,
}: {
  flightId: string;
  studentName: string;
  streamUrl: string | null;
  controlUrl: string | null;
  iceServers: RTCIceServer[];
}) {
  const [state, setState] = useState<LiveState | null>(null);
  const [marker, setMarker] = useState("");
  const [busy, setBusy] = useState(false);
  const [lastAlertId, setLastAlertId] = useState<string | null>(null);

  useEffect(() => {
    let stop = false;
    const tick = async () => {
      try {
        const s = await getLiveStateAction(flightId);
        if (stop) return;
        if (s) setState(s);
      } catch {
        // réseau instable : on réessaie
      }
      if (!stop) setTimeout(tick, 1500);
    };
    void tick();
    return () => {
      stop = true;
    };
  }, [flightId]);

  const newest = state?.alerts[0];
  useEffect(() => {
    if (newest && newest.id !== lastAlertId) {
      if (lastAlertId !== null && newest.severity !== "INFO") beep(newest.severity);
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setLastAlertId(newest.id);
    }
  }, [newest, lastAlertId]);

  if (!state) return <p className="text-sm">Connexion au vol…</p>;

  if (state.status === "TERMINE") {
    return (
      <div className="rounded-lg border border-black/10 p-6 text-center dark:border-white/10">
        <p>Le vol est terminé.</p>
        <Link href={`/instructeur/vols/${flightId}`} className="text-blue-600 hover:underline">
          Ouvrir le débriefing
        </Link>
      </div>
    );
  }

  const run = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    await fn();
    const s = await getLiveStateAction(flightId);
    if (s) setState(s);
    setBusy(false);
  };

  const sample = state.sample as TelemetryPoint | null;

  return (
    <div className="grid gap-4 lg:grid-cols-[1fr_340px]">
      <div className="space-y-3">
        {state.instructorControl && (
          <div className="rounded-lg bg-purple-600 px-4 py-2 text-center text-sm font-semibold text-white">
            Vous avez les commandes — {studentName} voit l&apos;indication « l&apos;instructeur a pris les commandes ».
          </div>
        )}
        {streamUrl && state.status === "EN_COURS" && (
          <div className="relative aspect-video w-full overflow-hidden rounded-lg bg-black">
            <iframe src={streamUrl} title="Simulateur de l'élève" className="absolute inset-0 h-full w-full" allow="autoplay; fullscreen" allowFullScreen />
          </div>
        )}
        {state.status === "PREPARATION" || !sample ? (
          <p className="rounded-lg border border-black/10 p-6 text-center text-sm dark:border-white/10">
            L&apos;élève prépare sa session (configuration des commandes)…
          </p>
        ) : (
          <>
            <p className="font-mono text-sm">⏱ {formatClock(sample.t)}</p>
            <Instruments p={sample} />
          </>
        )}
        {!streamUrl && (
          <p className="text-xs text-black/50 dark:text-white/50">
            Mode démo : instruments relayés par la plateforme (quelques secondes de retard) ; le flux vidéo s&apos;affiche ici quand le simulateur
            tourne sur un serveur GPU.
          </p>
        )}
      </div>

      <aside className="space-y-4 text-sm">
        <div className="space-y-2 rounded-lg border border-black/10 p-3 dark:border-white/10">
          <p className="text-xs font-semibold uppercase text-black/50 dark:text-white/50">Mode</p>
          <div className="flex gap-2">
            {(["OBSERVATION", "DOUBLE_COMMANDE"] as const).map((m) => (
              <button
                key={m}
                type="button"
                disabled={busy}
                onClick={() => run(() => setInstructorModeAction(flightId, m))}
                className={`flex-1 rounded-md px-2 py-1.5 ${state.instructorMode === m ? "bg-blue-600 text-white" : "border border-black/10 dark:border-white/10"}`}
              >
                {m === "OBSERVATION" ? "Observation" : "Double commande"}
              </button>
            ))}
          </div>
          <button
            type="button"
            disabled={busy || state.instructorMode !== "DOUBLE_COMMANDE"}
            onClick={() => run(() => setInstructorControlAction(flightId, !state.instructorControl))}
            className="w-full rounded-md bg-purple-600 px-3 py-2 font-semibold text-white disabled:opacity-40"
          >
            {state.instructorControl ? "Rendre les commandes à l'élève" : "Prendre les commandes"}
          </button>
          <p className="text-xs text-black/50 dark:text-white/50">
            En double commande, « Prendre les commandes » neutralise les commandes de l&apos;élève
            {controlUrl ? " : vous pilotez avec votre clavier ou joystick (sinon l'avion est stabilisé)." : " et stabilise l'avion (ailes à plat, palier)."}
          </p>
        </div>

        {controlUrl && <InstructorControls controlUrl={controlUrl} active={state.instructorControl} />}
        <AudioLink flightId={flightId} role="INSTRUCTEUR" iceServers={iceServers} otherName={studentName} />

        <form
          className="space-y-2 rounded-lg border border-black/10 p-3 dark:border-white/10"
          onSubmit={(e) => {
            e.preventDefault();
            const text = marker;
            setMarker("");
            void run(() => addLiveMarkerAction(flightId, text));
          }}
        >
          <p className="text-xs font-semibold uppercase text-black/50 dark:text-white/50">Annoter le vol</p>
          <input
            value={marker}
            onChange={(e) => setMarker(e.target.value)}
            required
            maxLength={300}
            placeholder="Ex. : ici, vitesse trop élevée"
            className="w-full rounded-md border border-black/10 bg-transparent px-2 py-1.5 dark:border-white/10"
          />
          <button type="submit" disabled={busy} className="rounded-md bg-blue-600 px-3 py-1.5 text-white disabled:opacity-50">
            Ajouter un marqueur
          </button>
          {state.markers.length > 0 && (
            <ul className="max-h-32 space-y-1 overflow-y-auto text-xs">
              {state.markers.map((m) => (
                <li key={m.id}>
                  <span className="font-mono opacity-70">{formatClock(m.t ?? 0)}</span> {m.content}
                </li>
              ))}
            </ul>
          )}
        </form>

        <div className="rounded-lg border border-black/10 p-3 dark:border-white/10">
          <p className="mb-2 text-xs font-semibold uppercase text-black/50 dark:text-white/50">Alertes de l&apos;IA</p>
          {state.alerts.length === 0 ? (
            <p className="text-xs text-black/50 dark:text-white/50">Aucune alerte.</p>
          ) : (
            <ul className="space-y-1 text-xs">
              {state.alerts.map((a) => (
                <li key={a.id} className={a.severity === "DANGER" ? "text-red-600" : a.severity === "ATTENTION" ? "text-amber-600" : "text-blue-600"}>
                  <span className="font-mono opacity-70">{formatClock(a.t)}</span> {alertLabel(a.type)}
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex flex-col gap-2">
          <form action={leaveFlightAction}>
            <input type="hidden" name="flightId" value={flightId} />
            <button className="w-full rounded-md border border-black/10 px-3 py-2 hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10">
              Quitter la session (l&apos;élève continue)
            </button>
          </form>
          <form
            action={terminateFlightAction}
            onSubmit={(e) => {
              if (!window.confirm(`Terminer le vol de ${studentName} maintenant ?`)) e.preventDefault();
            }}
          >
            <input type="hidden" name="flightId" value={flightId} />
            <button className="w-full rounded-md bg-red-600 px-3 py-2 font-medium text-white hover:bg-red-700">Terminer le vol pour l&apos;élève</button>
          </form>
        </div>
      </aside>
    </div>
  );
}
