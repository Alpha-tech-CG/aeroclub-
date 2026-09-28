"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import Instruments from "@/components/Instruments";
import { AlertTracker, evaluateRules, guidance, type RuleAlert, type TelemetryPoint } from "@/lib/flight-simulation";
import { initialControls, initialState, instructorStabilize, step, toTelemetry, type AircraftState, type Controls } from "@/lib/flight-model";
import { alertLabel } from "@/lib/referentiel";
import { formatClock } from "@/lib/format";
import { beginFlightAction, endFlightAction, getPreparationStatusAction, pushTelemetryAction } from "@/actions/flight-actions";
import {
  connectedGamepadName,
  DEFAULT_CALIBRATION,
  InputManager,
  requestTiltPermission,
  type Calibration,
  type ControlMode,
} from "@/components/flight/input";
import { beep, speak, unlockAudio } from "@/components/flight/audio";
import StreamCockpit from "@/components/flight/StreamCockpit";
import AudioLink from "@/components/flight/AudioLink";

type Props = {
  flightId: string;
  initialStatus: "PREPARATION" | "EN_COURS";
  exercise: string;
  exerciseLabel: string;
  exerciseConsigne: string;
  conditions: string;
  slotEndsAt: string | null;
  autoEnd: boolean;
  lastSample: TelemetryPoint | null;
  savedControlMode: string | null;
  assisted: boolean;
  demoMode: boolean;
  stream: { streamUrl: string; controlUrl: string | null } | null;
  iceServers: RTCIceServer[];
  instructorName: string | null;
};

type Prefs = { mode: ControlMode; calibration: Calibration; assisted: boolean; sound: boolean; voice: boolean };

const PREFS_KEY = "apv_prefs_commandes";

function loadPrefs(savedMode: string | null, assisted: boolean): Prefs {
  const base: Prefs = { mode: (savedMode as ControlMode) ?? "CLAVIER", calibration: DEFAULT_CALIBRATION, assisted, sound: true, voice: false };
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (raw) return { ...base, ...JSON.parse(raw), ...(savedMode ? { mode: savedMode } : {}) };
  } catch {
    // stockage indisponible (navigation privée) : valeurs par défaut
  }
  return base;
}

function savePrefs(p: Prefs) {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(p));
  } catch {
    // ignoré
  }
}

export default function FlightSession(props: Props) {
  const [stage, setStage] = useState<"PREPARATION" | "CONFIG" | "VOL">(props.initialStatus === "EN_COURS" ? "VOL" : "PREPARATION");
  const [prefs, setPrefs] = useState<Prefs | null>(null);
  const [stream, setStream] = useState(props.stream);
  const onReady = useCallback((urls: { streamUrl: string | null; controlUrl: string | null }) => {
    if (urls.streamUrl) setStream({ streamUrl: urls.streamUrl, controlUrl: urls.controlUrl });
    setStage("CONFIG");
  }, []);

  useEffect(() => {
    // Préférences lues après le montage (localStorage n'existe pas côté serveur)
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setPrefs(loadPrefs(props.savedControlMode, props.assisted));
  }, [props.savedControlMode, props.assisted]);

  if (!prefs) return null;
  if (stage === "PREPARATION") return <Preparation flightId={props.flightId} demoMode={props.demoMode} onReady={onReady} />;
  if (stage === "CONFIG")
    return (
      <ControlsSetup
        props={props}
        streaming={Boolean(stream)}
        prefs={prefs}
        onChange={(p) => {
          setPrefs(p);
          savePrefs(p);
        }}
        onStart={() => setStage("VOL")}
      />
    );
  if (stream) {
    return (
      <StreamCockpit
        flightId={props.flightId}
        streamUrl={stream.streamUrl}
        controlUrl={stream.controlUrl}
        exercise={props.exercise}
        exerciseLabel={props.exerciseLabel}
        conditions={props.conditions}
        slotEndsAt={props.slotEndsAt}
        autoEnd={props.autoEnd}
        prefs={prefs}
        iceServers={props.iceServers}
        instructorName={props.instructorName}
      />
    );
  }
  return <Cockpit props={props} prefs={prefs} />;
}

// ---------------------------------------------------------------------------
// 1. Préparation de la session (orchestrateur)
// ---------------------------------------------------------------------------

const STEPS = [
  { key: "FILE_ATTENTE", label: "Attribution d'une place sur un serveur GPU" },
  { key: "ALLUMAGE", label: "Allumage de l'instance GPU" },
  { key: "CONTENEUR", label: "Lancement du conteneur simulateur (FlightGear + streaming)" },
  { key: "PRETE", label: "Session prête" },
];

function Preparation({
  flightId,
  demoMode,
  onReady,
}: {
  flightId: string;
  demoMode: boolean;
  onReady: (urls: { streamUrl: string | null; controlUrl: string | null }) => void;
}) {
  const [stageKey, setStageKey] = useState("FILE_ATTENTE");
  const [error, setError] = useState(false);

  useEffect(() => {
    let stop = false;
    const tick = async () => {
      try {
        const res = await getPreparationStatusAction(flightId);
        if (stop) return;
        if (res.stage === "ERREUR") return setError(true);
        setStageKey(res.stage);
        if (res.stage === "PRETE") {
          setTimeout(() => onReady({ streamUrl: res.streamUrl, controlUrl: res.controlUrl }), 600);
          return;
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
  }, [flightId, onReady]);

  const current = STEPS.findIndex((s) => s.key === stageKey);
  return (
    <div className="mx-auto max-w-md space-y-4 rounded-lg border border-black/10 p-6 text-center dark:border-white/10">
      <div className="mx-auto h-10 w-10 animate-spin rounded-full border-4 border-blue-600 border-t-transparent" />
      <h2 className="text-lg font-semibold">Session en cours de préparation…</h2>
      <ol className="space-y-2 text-left text-sm">
        {STEPS.map((s, i) => (
          <li key={s.key} className={i <= current ? "" : "opacity-40"}>
            {i < current || stageKey === "PRETE" ? "✅" : i === current ? "⏳" : "○"} {s.label}
          </li>
        ))}
      </ol>
      {stageKey === "FILE_ATTENTE" && (
        <p className="text-sm">Tous les simulateurs sont occupés : votre session démarre dès qu&apos;une place se libère.</p>
      )}
      {stageKey === "ALLUMAGE" && !demoMode && <p className="text-sm">L&apos;allumage d&apos;un serveur GPU prend quelques minutes.</p>}
      {demoMode && (
        <p className="text-xs text-black/50 dark:text-white/50">
          Mode démo : l&apos;orchestrateur applique les règles d&apos;allocation GPU mais n&apos;allume pas de vraie machine.
        </p>
      )}
      {error && <p className="text-sm text-red-600">Impossible de préparer la session. Rechargez la page.</p>}
    </div>
  );
}

// ---------------------------------------------------------------------------
// 2. Configuration et test des commandes
// ---------------------------------------------------------------------------

const MODES: Array<{ key: ControlMode; label: string; help: string }> = [
  { key: "CLAVIER", label: "Clavier / souris", help: "Flèches = manche (↓ tirer, ↑ pousser), A/E = palonnier, Page↑/Page↓ ou +/- = gaz, F/V = volets, B = freins, M = mélange, T/G = compensateur." },
  { key: "JOYSTICK", label: "Joystick / manette USB", help: "Branchez le périphérique puis appuyez sur un bouton pour qu'il soit détecté. Axe 1 = tangage, axe 0 = roulis, axe 2 = gaz." },
  { key: "INCLINAISON", label: "Inclinaison du téléphone", help: "Tenez le téléphone à plat devant vous, touchez « Calibrer », puis inclinez-le pour piloter. Gaz, volets et freins à l'écran." },
];

function ControlsSetup({
  props,
  streaming,
  prefs,
  onChange,
  onStart,
}: {
  props: Props;
  streaming: boolean;
  prefs: Prefs;
  onChange: (p: Prefs) => void;
  onStart: () => void;
}) {
  const inputRef = useRef<InputManager | null>(null);
  const [live, setLive] = useState<Controls>(initialControls());
  const [pad, setPad] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const input = new InputManager(prefs.mode, prefs.calibration, initialControls());
    input.attach();
    inputRef.current = input;
    let last = performance.now();
    const id = setInterval(() => {
      const now = performance.now();
      setLive({ ...input.poll((now - last) / 1000) });
      last = now;
      setPad(connectedGamepadName());
    }, 100);
    return () => {
      clearInterval(id);
      input.detach();
    };
  }, [prefs.mode, prefs.calibration]);

  const calibrate = async () => {
    if (prefs.mode === "INCLINAISON" && !(await requestTiltPermission())) {
      setError("L'accès à l'orientation de l'appareil a été refusé.");
      return;
    }
    setTimeout(() => {
      const calibration = inputRef.current?.calibrate();
      if (calibration) onChange({ ...prefs, calibration });
    }, 300);
  };

  const start = async () => {
    unlockAudio();
    setStarting(true);
    const res = await beginFlightAction(props.flightId, prefs.mode, prefs.assisted);
    if (res.ok) onStart();
    else {
      setError("La session n'est pas encore prête, réessayez dans quelques secondes.");
      setStarting(false);
    }
  };

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <div className="space-y-4">
        <h2 className="text-lg font-semibold">Configurer vos commandes</h2>
        {streaming && (
          <p className="rounded-md bg-blue-500/10 p-2 text-xs">
            Simulateur connecté : le clavier, la souris et le joystick agissent directement sur FlightGear (cliquez dans l&apos;image du
            simulateur). L&apos;inclinaison du téléphone et les commandes à l&apos;écran passent par la plateforme.
          </p>
        )}
        <div className="space-y-2">
          {MODES.map((m) => (
            <label key={m.key} className={`block rounded-md border p-3 text-sm ${prefs.mode === m.key ? "border-blue-600 bg-blue-500/5" : "border-black/10 dark:border-white/10"}`}>
              <span className="flex items-center gap-2 font-medium">
                <input type="radio" name="mode" checked={prefs.mode === m.key} onChange={() => onChange({ ...prefs, mode: m.key })} className="accent-blue-600" />
                {m.label}
              </span>
              <span className="mt-1 block text-xs text-black/60 dark:text-white/60">{m.help}</span>
            </label>
          ))}
        </div>
        <div className="space-y-2 text-sm">
          <label className="flex items-center gap-2">
            <input type="checkbox" checked={prefs.calibration.invertPitch} onChange={(e) => onChange({ ...prefs, calibration: { ...prefs.calibration, invertPitch: e.target.checked } })} />
            Inverser l&apos;axe de tangage
          </label>
          <label className="flex items-center gap-2">
            <input type="checkbox" checked={prefs.assisted} onChange={(e) => onChange({ ...prefs, assisted: e.target.checked })} />
            Mode assisté (consignes contextuelles pendant le vol)
          </label>
          <label className="flex items-center gap-2">
            <input type="checkbox" checked={prefs.sound} onChange={(e) => onChange({ ...prefs, sound: e.target.checked })} />
            Alertes sonores (bips)
          </label>
          <label className="flex items-center gap-2">
            <input type="checkbox" checked={prefs.voice} onChange={(e) => onChange({ ...prefs, voice: e.target.checked })} />
            Messages vocaux de l&apos;IA instructeur
          </label>
        </div>
      </div>

      <div className="space-y-4">
        <h2 className="text-lg font-semibold">Tester et calibrer</h2>
        <div className="space-y-2 rounded-lg border border-black/10 p-4 text-sm dark:border-white/10">
          {prefs.mode === "JOYSTICK" && <p>{pad ? `🎮 Détecté : ${pad}` : "Aucun périphérique détecté : appuyez sur un bouton du joystick."}</p>}
          <AxisBar label="Tangage (manche)" value={live.elevator} />
          <AxisBar label="Roulis (manche)" value={live.aileron} />
          <AxisBar label="Lacet (palonnier)" value={live.rudder} />
          <AxisBar label="Gaz" value={live.throttle * 2 - 1} display={`${Math.round(live.throttle * 100)} %`} />
          <p className="text-xs">
            Volets {Math.round(live.flaps * 30)}° · Mélange {live.mixture >= 0.9 ? "plein riche" : "appauvri"} · Freins {live.brakes ? "serrés" : "desserrés"}
          </p>
          {prefs.mode !== "CLAVIER" && (
            <button type="button" onClick={calibrate} className="rounded-md border border-black/10 px-3 py-1.5 text-xs hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10">
              Calibrer (position actuelle = neutre)
            </button>
          )}
        </div>
        <div className="rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">
          <p className="font-medium">
            Exercice : {props.exerciseLabel} · {props.conditions}
          </p>
          <p className="mt-1">{props.exerciseConsigne}</p>
        </div>
        {error && <p className="text-sm text-red-600">{error}</p>}
        <button type="button" disabled={starting} onClick={start} className="w-full rounded-md bg-blue-600 px-4 py-3 text-sm font-semibold text-white hover:bg-blue-700 disabled:opacity-50">
          {starting ? "Connexion au simulateur…" : "Démarrer le vol"}
        </button>
      </div>
    </div>
  );
}

function AxisBar({ label, value, display }: { label: string; value: number; display?: string }) {
  const pct = ((Math.max(-1, Math.min(1, value)) + 1) / 2) * 100;
  return (
    <div>
      <div className="flex justify-between text-xs">
        <span>{label}</span>
        <span className="font-mono">{display ?? value.toFixed(2)}</span>
      </div>
      <div className="relative h-2 rounded bg-black/10 dark:bg-white/10">
        <div className="absolute top-0 h-2 w-0.5 bg-black/40 dark:bg-white/40" style={{ left: "50%" }} />
        <div className="absolute top-[-2px] h-3 w-1.5 rounded bg-blue-600" style={{ left: `calc(${pct}% - 3px)` }} />
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// 3. Cockpit : simulation, alertes temps réel, envoi de la télémétrie
// ---------------------------------------------------------------------------

type ServerState = Awaited<ReturnType<typeof pushTelemetryAction>>;

function stateFromSample(p: TelemetryPoint): AircraftState {
  return {
    ...initialState(),
    t: p.t,
    lat: p.lat,
    lon: p.lon,
    altitudeFt: p.altitudeFt,
    iasKt: p.iasKt,
    headingDeg: p.headingDeg,
    pitchDeg: p.pitchDeg,
    rollDeg: p.rollDeg,
    vsFpm: p.vsFpm,
    aoaDeg: p.aoaDeg,
    rpm: p.rpm,
    onGround: p.altitudeFt <= 1,
  };
}

function Cockpit({ props, prefs }: { props: Props; prefs: Prefs }) {
  const router = useRouter();
  const formRef = useRef<HTMLFormElement>(null);
  const reasonRef = useRef<HTMLInputElement>(null);
  const inputRef = useRef<InputManager | null>(null);
  const stateRef = useRef<AircraftState>(props.lastSample ? stateFromSample(props.lastSample) : initialState());
  const bufferRef = useRef<TelemetryPoint[]>([]);
  const prevPointRef = useRef<TelemetryPoint | undefined>(props.lastSample ?? undefined);
  const trackerRef = useRef(new AlertTracker(12));
  const serverRef = useRef<ServerState | null>(null);
  const endingRef = useRef(false);

  const [point, setPoint] = useState<TelemetryPoint>(() =>
    toTelemetry(props.lastSample ? stateFromSample(props.lastSample) : initialState(), initialControls())
  );
  const [remaining, setRemaining] = useState<number | null>(null);
  const [alerts, setAlerts] = useState<RuleAlert[]>([]);
  const [server, setServer] = useState<ServerState | null>(null);
  const [track, setTrack] = useState<Array<[number, number]>>([]);
  const [offline, setOffline] = useState(false);

  const flush = useCallback(async () => {
    const batch = bufferRef.current;
    bufferRef.current = [];
    try {
      const res = await pushTelemetryAction(props.flightId, batch);
      serverRef.current = res;
      setServer(res);
      setOffline(false);
      return res;
    } catch {
      // Connexion instable (3G) : on remet les échantillons en file pour le prochain envoi
      bufferRef.current = [...batch, ...bufferRef.current].slice(-600);
      setOffline(true);
      return null;
    }
  }, [props.flightId]);

  const endFlight = useCallback(
    async (reason: "ELEVE" | "FIN_CRENEAU") => {
      if (endingRef.current) return;
      endingRef.current = true;
      await flush();
      if (reasonRef.current) reasonRef.current.value = reason;
      formRef.current?.requestSubmit();
    },
    [flush]
  );

  // Boucle de simulation (~60 i/s), échantillonnage 2 Hz, affichage 10 Hz
  useEffect(() => {
    const controls = initialControls();
    if (props.lastSample) Object.assign(controls, { throttle: props.lastSample.throttle, flaps: props.lastSample.flaps, mixture: props.lastSample.mixture });
    const input = new InputManager(prefs.mode, prefs.calibration, controls);
    input.attach();
    inputRef.current = input;

    const slotEnd = props.slotEndsAt ? new Date(props.slotEndsAt).getTime() : null;
    let raf = 0;
    let last = performance.now();
    let sampleAcc = 0;
    let uiAcc = 0;
    // Échantillon de télémétrie (2 Hz) : moteur de règles local pour l'alerte immédiate, mise en file pour la plateforme
    const record = (c: Controls) => {
      const p = toTelemetry(stateRef.current, c);
      bufferRef.current.push(p);
      const fresh = trackerRef.current.filter(evaluateRules(p, prevPointRef.current));
      prevPointRef.current = p;
      if (fresh.length > 0) {
        setAlerts((a) => [...fresh.reverse(), ...a].slice(0, 30));
        const worst = fresh.find((a) => a.severity === "DANGER") ?? fresh.find((a) => a.severity === "ATTENTION") ?? fresh[0];
        if (prefs.sound) beep(worst.severity);
        if (prefs.voice && worst.severity !== "INFO") speak(alertLabel(worst.type));
      }
      setTrack((tr) => [...tr, [p.lon, p.lat] as [number, number]].slice(-400));
    };

    const loop = (now: number) => {
      // Temps réel même à faible fréquence d'affichage (téléphone d'entrée de gamme) :
      // intégration par sous-pas de 50 ms ; au-delà d'1 s d'écart (onglet masqué), la simulation se met en pause.
      const frameDt = Math.min(1, (now - last) / 1000);
      last = now;
      let c = input.poll(frameDt);
      for (let remainingDt = frameDt; remainingDt > 1e-6; ) {
        const h = Math.min(0.05, remainingDt);
        if (serverRef.current?.instructorControl) c = instructorStabilize(stateRef.current, c);
        stateRef.current = step(stateRef.current, c, h);
        remainingDt -= h;
        sampleAcc += h;
        if (sampleAcc >= 0.5) {
          sampleAcc -= 0.5;
          record(c);
        }
      }

      uiAcc += frameDt;
      if (uiAcc >= 0.1) {
        uiAcc = 0;
        setPoint(toTelemetry(stateRef.current, c));
        if (slotEnd !== null) setRemaining((slotEnd - Date.now()) / 1000);
      }
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => {
      cancelAnimationFrame(raf);
      input.detach();
    };
  }, [prefs, props.lastSample, props.slotEndsAt]);

  // Envoi de la télémétrie toutes les 2 s + état renvoyé par la plateforme
  useEffect(() => {
    let stop = false;
    const loop = async () => {
      if (stop) return;
      const res = await flush();
      if (res?.status === "TERMINE") {
        router.push(`/eleve/vol/${props.flightId}/debriefing`);
        return;
      }
      if (props.autoEnd && props.slotEndsAt && Date.now() > new Date(props.slotEndsAt).getTime()) {
        void endFlight("FIN_CRENEAU");
        return;
      }
      setTimeout(loop, 2000);
    };
    const id = setTimeout(loop, 2000);
    return () => {
      stop = true;
      clearTimeout(id);
    };
  }, [flush, endFlight, router, props.flightId, props.autoEnd, props.slotEndsAt]);

  const latest = alerts[0];
  const recentDanger = latest && point.t - latest.t < 6 ? latest : null;
  return (
    <div className="space-y-4">
      {server?.instructorControl && (
        <div className="rounded-lg bg-purple-600 px-4 py-3 text-center text-sm font-semibold text-white">
          🧑‍✈️ {server.instructorName ?? "L'instructeur"} a pris les commandes — vos commandes sont désactivées.
        </div>
      )}
      {!server?.instructorControl && server?.instructorName && (
        <div className="rounded-lg border border-purple-500/40 bg-purple-500/5 px-4 py-2 text-sm">
          🧑‍✈️ {server.instructorName} suit votre vol ({server.instructorMode === "DOUBLE_COMMANDE" ? "double commande" : "observation"}).
        </div>
      )}
      {offline && <div className="rounded-lg bg-amber-500/15 px-4 py-2 text-sm">Connexion instable : la télémétrie sera renvoyée dès le retour du réseau.</div>}

      <div className="grid gap-4 lg:grid-cols-[1fr_320px]">
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
            <span className="font-mono">
              ⏱ {formatClock(point.t)}
              {remaining !== null && remaining > 0 && <span className="text-black/50 dark:text-white/50"> · fin du créneau dans {formatClock(remaining)}</span>}
            </span>
            <span className="text-xs text-black/50 dark:text-white/50">
              {props.exerciseLabel} · {props.conditions}
            </span>
          </div>

          {recentDanger && (
            <div
              className={`rounded-lg px-4 py-3 text-sm font-semibold ${
                recentDanger.severity === "DANGER" ? "animate-pulse bg-red-600 text-white" : recentDanger.severity === "ATTENTION" ? "bg-amber-500 text-black" : "bg-blue-600 text-white"
              }`}
              role="alert"
            >
              {recentDanger.severity === "DANGER" ? "⛔" : recentDanger.severity === "ATTENTION" ? "⚠️" : "ℹ️"} {alertLabel(recentDanger.type)} — {recentDanger.message}
            </div>
          )}

          <Instruments p={point} />

          {prefs.assisted && (
            <div className="rounded-lg border border-blue-500/30 bg-blue-500/5 px-4 py-2 text-sm">
              🎓 <strong>Consigne :</strong> {guidance(props.exercise, point)}
            </div>
          )}

          <div className="flex flex-wrap items-center gap-2 rounded-lg border border-black/10 p-3 text-sm dark:border-white/10">
            <label className="flex flex-1 items-center gap-2">
              Gaz
              <input
                type="range"
                min={0}
                max={100}
                value={Math.round(point.throttle * 100)}
                onChange={(e) => inputRef.current?.setThrottle(Number(e.target.value) / 100)}
                className="flex-1 accent-blue-600"
                aria-label="Manette des gaz"
              />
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
        </div>

        <aside className="space-y-3">
          <MiniMap track={track} heading={point.headingDeg} />
          <div className="rounded-lg border border-black/10 p-3 dark:border-white/10">
            <p className="mb-2 text-xs font-semibold uppercase text-black/50 dark:text-white/50">Alertes de l&apos;IA instructeur</p>
            {alerts.length === 0 ? (
              <p className="text-xs text-black/50 dark:text-white/50">Aucune alerte pour l&apos;instant.</p>
            ) : (
              <ul className="max-h-56 space-y-1 overflow-y-auto text-xs">
                {alerts.map((a, i) => (
                  <li key={i} className={a.severity === "DANGER" ? "text-red-600" : a.severity === "ATTENTION" ? "text-amber-600" : "text-blue-600"}>
                    <span className="font-mono opacity-70">{formatClock(a.t)}</span> {alertLabel(a.type)}
                  </li>
                ))}
              </ul>
            )}
          </div>
          {server && server.comments.length > 0 && (
            <div className="rounded-lg border border-purple-500/30 p-3">
              <p className="mb-2 text-xs font-semibold uppercase text-purple-600">Messages de l&apos;instructeur</p>
              <ul className="space-y-1 text-xs">
                {server.comments.map((c) => (
                  <li key={c.id}>
                    <span className="font-mono opacity-70">{formatClock(c.t ?? 0)}</span> {c.content}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {server?.instructorName && (
            <AudioLink flightId={props.flightId} role="ELEVE" iceServers={props.iceServers} otherName={server.instructorName} />
          )}
          <p className="text-[11px] text-black/50 dark:text-white/50">
            Démo MVP : modèle de vol simplifié exécuté dans votre navigateur, à la place du flux vidéo WebRTC du simulateur FlightGear (non connecté).
          </p>
        </aside>
      </div>

      <form ref={formRef} action={endFlightAction} className="flex justify-end">
        <input type="hidden" name="flightId" value={props.flightId} />
        <input ref={reasonRef} type="hidden" name="reason" value="ELEVE" />
        <button
          type="button"
          onClick={() => {
            if (window.confirm("Terminer le vol et passer au débriefing ?")) void endFlight("ELEVE");
          }}
          className="rounded-md bg-red-600 px-5 py-2.5 text-sm font-medium text-white hover:bg-red-700"
        >
          Terminer le vol
        </button>
      </form>
    </div>
  );
}

/** Carte de situation : piste de Maya-Maya et trace du vol. */
function MiniMap({ track, heading }: { track: Array<[number, number]>; heading: number }) {
  const center: [number, number] = [15.253, -4.2517];
  const scale = 4000; // pixels par degré (~3 km pour 100 px)
  const project = ([lon, lat]: [number, number]) => [100 + (lon - center[0]) * scale, 100 - (lat - center[1]) * scale];
  const rw = 230 * (Math.PI / 180);
  const half = 0.0147; // ~1,6 km / 2 en degrés
  const [x1, y1] = project([center[0] - Math.sin(rw) * half, center[1] - Math.cos(rw) * half]);
  const [x2, y2] = project([center[0] + Math.sin(rw) * half, center[1] + Math.cos(rw) * half]);
  const last = track.at(-1);
  const [px, py] = last ? project(last) : project(center);

  return (
    <div className="rounded-lg border border-black/10 p-2 dark:border-white/10">
      <p className="mb-1 text-xs font-semibold uppercase text-black/50 dark:text-white/50">Carte — FCBB Brazzaville</p>
      <svg viewBox="0 0 200 200" className="h-auto w-full rounded bg-green-900/10">
        <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="#555" strokeWidth="5" strokeLinecap="round" />
        <text x={x2 + 4} y={y2} fontSize="8" className="fill-black/60 dark:fill-white/60">
          23
        </text>
        <polyline fill="none" stroke="#2563eb" strokeWidth="1.5" points={track.map((p) => project(p).join(",")).join(" ")} />
        <g transform={`translate(${px} ${py}) rotate(${heading})`}>
          <path d="M 0 -6 L 4 5 L 0 3 L -4 5 Z" fill="#f97316" />
        </g>
      </svg>
    </div>
  );
}
