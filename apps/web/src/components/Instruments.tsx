"use client";

import type { TelemetryPoint } from "@/lib/flight-simulation";
import { C172 } from "@/lib/flight-simulation";
import { FLIGHT_PHASES } from "@/lib/referentiel";

/** Instruments de bord « six pack » simplifiés, en SVG. */

const R = 46;

function polar(angleDeg: number, r: number) {
  const a = ((angleDeg - 90) * Math.PI) / 180;
  // Arrondi : évite un écart d'hydratation (trigonométrie serveur/navigateur au dernier chiffre près)
  const round = (v: number) => Math.round(v * 100) / 100;
  return [round(50 + r * Math.cos(a)), round(50 + r * Math.sin(a))];
}

function arc(fromDeg: number, toDeg: number, r: number) {
  const [x1, y1] = polar(fromDeg, r);
  const [x2, y2] = polar(toDeg, r);
  const large = toDeg - fromDeg > 180 ? 1 : 0;
  return `M ${x1} ${y1} A ${r} ${r} 0 ${large} 1 ${x2} ${y2}`;
}

function Dial({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col items-center">
      <svg viewBox="0 0 100 100" className="h-auto w-full max-w-[140px]">
        <circle cx="50" cy="50" r="49" fill="#111" stroke="#444" strokeWidth="1.5" />
        {children}
      </svg>
      <span className="mt-1 text-[10px] uppercase tracking-wide text-white/60">{label}</span>
    </div>
  );
}

function Needle({ angle, length = 38, color = "white" }: { angle: number; length?: number; color?: string }) {
  const [x, y] = polar(angle, length);
  return (
    <>
      <line x1="50" y1="50" x2={x} y2={y} stroke={color} strokeWidth="2.5" strokeLinecap="round" />
      <circle cx="50" cy="50" r="3" fill={color} />
    </>
  );
}

function Ticks({ count, from = 0, to = 360, major = 1 }: { count: number; from?: number; to?: number; major?: number }) {
  return (
    <>
      {Array.from({ length: count + 1 }, (_, i) => {
        const a = from + ((to - from) * i) / count;
        const [x1, y1] = polar(a, R - (i % major === 0 ? 7 : 4));
        const [x2, y2] = polar(a, R - 1);
        return <line key={i} x1={x1} y1={y1} x2={x2} y2={y2} stroke="white" strokeWidth={i % major === 0 ? 1.2 : 0.6} />;
      })}
    </>
  );
}

function Airspeed({ ias }: { ias: number }) {
  // 0 → 200 kt sur 320°
  const angle = (v: number) => 20 + (Math.min(200, Math.max(0, v)) / 200) * 320;
  const [vneX1, vneY1] = polar(angle(C172.VNE_KT), R - 10);
  const [vneX2, vneY2] = polar(angle(C172.VNE_KT), R - 1);
  return (
    <Dial label="Vitesse (kt)">
      <path d={arc(angle(C172.VS0_KT), angle(C172.VFE_KT), R - 3)} stroke="white" strokeWidth="3" fill="none" />
      <path d={arc(angle(C172.VS1_KT), angle(C172.VNO_KT), R - 7)} stroke="#16a34a" strokeWidth="3" fill="none" />
      <path d={arc(angle(C172.VNO_KT), angle(C172.VNE_KT), R - 7)} stroke="#eab308" strokeWidth="3" fill="none" />
      <line x1={vneX1} y1={vneY1} x2={vneX2} y2={vneY2} stroke="#dc2626" strokeWidth="2" />
      <Ticks count={20} from={20} to={340} major={2} />
      <text x="50" y="72" textAnchor="middle" fill="white" fontSize="11" fontFamily="monospace">{ias.toFixed(0)}</text>
      <Needle angle={angle(ias)} />
    </Dial>
  );
}

function Attitude({ pitch, roll }: { pitch: number; roll: number }) {
  const offset = Math.max(-30, Math.min(30, pitch)) * 1.3;
  return (
    <Dial label="Horizon artificiel">
      <defs>
        <clipPath id="ai-clip">
          <circle cx="50" cy="50" r="44" />
        </clipPath>
      </defs>
      <g clipPath="url(#ai-clip)">
        <g transform={`rotate(${-roll} 50 50) translate(0 ${offset})`}>
          <rect x="-50" y="-100" width="200" height="150" fill="#2563eb" />
          <rect x="-50" y="50" width="200" height="150" fill="#92400e" />
          <line x1="-50" y1="50" x2="150" y2="50" stroke="white" strokeWidth="1" />
          {[-20, -10, 10, 20].map((p) => (
            <line key={p} x1={p % 20 === 0 ? 38 : 43} x2={p % 20 === 0 ? 62 : 57} y1={50 - p * 1.3} y2={50 - p * 1.3} stroke="white" strokeWidth="0.8" />
          ))}
        </g>
      </g>
      <path d="M 28 50 L 44 50 L 50 56 L 56 50 L 72 50" stroke="#facc15" strokeWidth="2.5" fill="none" />
      <text x="50" y="92" textAnchor="middle" fill="white" fontSize="7" fontFamily="monospace">
        {pitch.toFixed(0)}° / {roll.toFixed(0)}°
      </text>
    </Dial>
  );
}

function Altimeter({ alt }: { alt: number }) {
  const hundreds = ((alt % 1000) / 1000) * 360;
  const thousands = ((alt % 10000) / 10000) * 360;
  return (
    <Dial label="Altitude (ft QFE)">
      <Ticks count={50} major={5} />
      {Array.from({ length: 10 }, (_, i) => {
        const [x, y] = polar(i * 36, R - 14);
        return (
          <text key={i} x={x} y={y + 3} textAnchor="middle" fill="white" fontSize="8">
            {i}
          </text>
        );
      })}
      <text x="50" y="72" textAnchor="middle" fill="white" fontSize="10" fontFamily="monospace">{Math.round(alt)}</text>
      <Needle angle={thousands} length={24} />
      <Needle angle={hundreds} length={38} />
    </Dial>
  );
}

function VerticalSpeed({ vs }: { vs: number }) {
  // -2000 → +2000 ft/min, 0 à 9 h
  const clamped = Math.max(-2000, Math.min(2000, vs));
  const angle = 270 + (clamped / 2000) * 170;
  return (
    <Dial label="Variomètre (ft/min)">
      <Ticks count={20} from={100} to={440} major={5} />
      <text x="50" y="72" textAnchor="middle" fill="white" fontSize="10" fontFamily="monospace">{Math.round(vs)}</text>
      <Needle angle={angle} />
    </Dial>
  );
}

function Heading({ hdg }: { hdg: number }) {
  return (
    <Dial label="Cap">
      <g transform={`rotate(${-hdg} 50 50)`}>
        <Ticks count={36} major={3} />
        {["N", "3", "6", "E", "12", "15", "S", "21", "24", "O", "30", "33"].map((l, i) => {
          const [x, y] = polar(i * 30, R - 14);
          return (
            <text key={l} x={x} y={y + 3} textAnchor="middle" fill={l.length === 1 && isNaN(Number(l)) ? "#facc15" : "white"} fontSize="8" transform={`rotate(${i * 30} ${x} ${y})`}>
              {l}
            </text>
          );
        })}
      </g>
      <path d="M 50 30 L 46 60 L 50 56 L 54 60 Z" fill="#f97316" />
      <text x="50" y="80" textAnchor="middle" fill="white" fontSize="9" fontFamily="monospace">{String(Math.round(hdg)).padStart(3, "0")}°</text>
    </Dial>
  );
}

function Tachometer({ rpm }: { rpm: number }) {
  const angle = (v: number) => 220 + (Math.min(3500, v) / 3500) * 280 - 360;
  return (
    <Dial label="Compte-tours (tr/min)">
      <path d={arc(angle(2100) + 360, angle(2700) + 360, R - 5)} stroke="#16a34a" strokeWidth="3" fill="none" />
      <Ticks count={14} from={-140} to={140} major={2} />
      <text x="50" y="72" textAnchor="middle" fill="white" fontSize="10" fontFamily="monospace">{Math.round(rpm)}</text>
      <Needle angle={angle(rpm)} />
    </Dial>
  );
}

function Bar({ label, value, display }: { label: string; value: number; display: string }) {
  return (
    <div className="text-[10px] text-white/70">
      <div className="flex justify-between">
        <span>{label}</span>
        <span className="font-mono">{display}</span>
      </div>
      <div className="mt-0.5 h-1.5 rounded bg-white/10">
        <div className="h-1.5 rounded bg-sky-400" style={{ width: `${Math.max(0, Math.min(1, value)) * 100}%` }} />
      </div>
    </div>
  );
}

export default function Instruments({ p }: { p: TelemetryPoint }) {
  return (
    <div className="rounded-lg bg-neutral-900 p-3 text-white">
      <div className="grid grid-cols-3 gap-2">
        <Airspeed ias={p.iasKt} />
        <Attitude pitch={p.pitchDeg} roll={p.rollDeg} />
        <Altimeter alt={p.altitudeFt} />
        <Tachometer rpm={p.rpm} />
        <Heading hdg={p.headingDeg} />
        <VerticalSpeed vs={p.vsFpm} />
      </div>
      <div className="mt-3 grid grid-cols-2 gap-x-4 gap-y-1 sm:grid-cols-4">
        <Bar label="Gaz" value={p.throttle} display={`${Math.round(p.throttle * 100)} %`} />
        <Bar label="Volets" value={p.flaps} display={`${Math.round(p.flaps * 30)}°`} />
        <Bar label="Mélange" value={p.mixture} display={p.mixture >= 0.9 ? "Plein riche" : `${Math.round(p.mixture * 100)} %`} />
        <Bar label="Incidence" value={p.aoaDeg / 20} display={`${p.aoaDeg.toFixed(1)}°`} />
      </div>
      <p className="mt-2 text-center text-[10px] uppercase tracking-widest text-white/50">Phase : {FLIGHT_PHASES[p.phase] ?? p.phase}</p>
    </div>
  );
}
