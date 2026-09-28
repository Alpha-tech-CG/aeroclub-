/**
 * Courbes de télémétrie (SVG rendu côté serveur, aucun JavaScript client) :
 * altitude, vitesse indiquée, assiette/inclinaison, puissance moteur.
 * Légères pour rester utilisables en 3G/4G.
 */

type Sample = { t: number; altitudeFt: number; iasKt: number; pitchDeg: number; rollDeg: number; rpm: number };
type Marker = { t: number; label: string; color: string };

const W = 640;
const H = 150;
const PAD = { l: 44, r: 8, t: 10, b: 22 };

function Chart({
  title,
  unit,
  series,
  duration,
  markers,
}: {
  title: string;
  unit: string;
  series: Array<{ name: string; color: string; points: Array<[number, number]> }>;
  duration: number;
  markers: Marker[];
}) {
  const all = series.flatMap((s) => s.points.map((p) => p[1]));
  let min = Math.min(...all);
  let max = Math.max(...all);
  if (!isFinite(min) || !isFinite(max)) return null;
  if (max - min < 1) {
    max += 1;
    min -= 1;
  }
  const x = (t: number) => PAD.l + (t / Math.max(1, duration)) * (W - PAD.l - PAD.r);
  const y = (v: number) => PAD.t + (1 - (v - min) / (max - min)) * (H - PAD.t - PAD.b);
  const ticks = [min, (min + max) / 2, max];
  const timeTicks = [0, 0.25, 0.5, 0.75, 1].map((f) => f * duration);

  return (
    <figure className="rounded-lg border border-black/10 p-3 dark:border-white/10">
      <figcaption className="mb-1 flex flex-wrap items-center gap-3 text-xs font-medium">
        {title} <span className="font-normal text-black/50 dark:text-white/50">({unit})</span>
        {series.length > 1 &&
          series.map((s) => (
            <span key={s.name} className="flex items-center gap-1 font-normal">
              <span className="inline-block h-0.5 w-3" style={{ background: s.color }} /> {s.name}
            </span>
          ))}
      </figcaption>
      <svg viewBox={`0 0 ${W} ${H}`} className="h-auto w-full" role="img" aria-label={`${title} en fonction du temps`}>
        {ticks.map((v) => (
          <g key={v}>
            <line x1={PAD.l} x2={W - PAD.r} y1={y(v)} y2={y(v)} className="stroke-black/10 dark:stroke-white/10" />
            <text x={PAD.l - 4} y={y(v) + 3} textAnchor="end" className="fill-black/50 text-[10px] dark:fill-white/50">
              {Math.round(v)}
            </text>
          </g>
        ))}
        {timeTicks.map((t) => (
          <text key={t} x={x(t)} y={H - 6} textAnchor="middle" className="fill-black/50 text-[10px] dark:fill-white/50">
            {Math.floor(t / 60)}:{String(Math.round(t % 60)).padStart(2, "0")}
          </text>
        ))}
        {min < 0 && max > 0 && <line x1={PAD.l} x2={W - PAD.r} y1={y(0)} y2={y(0)} className="stroke-black/30 dark:stroke-white/30" strokeDasharray="3 3" />}
        {markers.map((m, i) => (
          <line key={i} x1={x(m.t)} x2={x(m.t)} y1={PAD.t} y2={H - PAD.b} stroke={m.color} strokeOpacity={0.5}>
            <title>{m.label}</title>
          </line>
        ))}
        {series.map((s) => (
          <polyline
            key={s.name}
            fill="none"
            stroke={s.color}
            strokeWidth={1.6}
            points={s.points.map(([t, v]) => `${x(t).toFixed(1)},${y(v).toFixed(1)}`).join(" ")}
          />
        ))}
      </svg>
    </figure>
  );
}

/** Réduit le nombre de points (1 sur n) pour garder un SVG léger. */
function downsample<T>(arr: T[], max = 300) {
  if (arr.length <= max) return arr;
  const step = Math.ceil(arr.length / max);
  return arr.filter((_, i) => i % step === 0 || i === arr.length - 1);
}

export default function TelemetryCharts({
  samples,
  alerts = [],
  notes = [],
}: {
  samples: Sample[];
  alerts?: Array<{ t: number; severity: string; message: string }>;
  notes?: Array<{ t: number | null; content: string }>;
}) {
  if (samples.length < 2) return <p className="text-sm text-black/60 dark:text-white/60">Pas assez de télémétrie pour tracer les courbes.</p>;
  const pts = downsample(samples);
  const duration = samples.at(-1)!.t;
  const markers: Marker[] = [
    ...alerts.map((a) => ({ t: a.t, label: a.message, color: a.severity === "DANGER" ? "#dc2626" : a.severity === "ATTENTION" ? "#d97706" : "#2563eb" })),
    ...notes.filter((n) => n.t !== null).map((n) => ({ t: n.t as number, label: `Instructeur : ${n.content}`, color: "#16a34a" })),
  ];

  return (
    <div className="grid gap-3 md:grid-cols-2">
      <Chart title="Altitude" unit="ft QFE" duration={duration} markers={markers} series={[{ name: "Altitude", color: "#2563eb", points: pts.map((p) => [p.t, p.altitudeFt]) }]} />
      <Chart title="Vitesse indiquée" unit="kt" duration={duration} markers={markers} series={[{ name: "Vitesse", color: "#7c3aed", points: pts.map((p) => [p.t, p.iasKt]) }]} />
      <Chart
        title="Assiette et inclinaison"
        unit="°"
        duration={duration}
        markers={markers}
        series={[
          { name: "Assiette", color: "#059669", points: pts.map((p) => [p.t, p.pitchDeg]) },
          { name: "Inclinaison", color: "#ea580c", points: pts.map((p) => [p.t, p.rollDeg]) },
        ]}
      />
      <Chart title="Puissance moteur" unit="tr/min" duration={duration} markers={markers} series={[{ name: "Régime", color: "#0891b2", points: pts.map((p) => [p.t, p.rpm]) }]} />
      {markers.length > 0 && (
        <p className="text-xs text-black/50 md:col-span-2 dark:text-white/50">
          Traits verticaux : alertes de l&apos;IA (rouge = danger, orange = attention, bleu = info) et marqueurs de l&apos;instructeur (vert). Survolez-les pour le détail.
        </p>
      )}
    </div>
  );
}
