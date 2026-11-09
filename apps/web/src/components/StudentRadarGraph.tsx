import Link from "next/link";
import type { StudentProgress } from "@/lib/progress";

type RouteModule = Pick<StudentProgress["modules"][number], "slug" | "title" | "status">;
type Waypoint = RouteModule & { index: number; x: number; y: number; complete: boolean; locked: boolean };

const DESTINATION = { x: 612, y: 104 };

function isComplete(module: RouteModule) {
  return module.status === "FAIT" || module.status === "VALIDE_INSTRUCTEUR";
}

function makeWaypoints(modules: RouteModule[], lockedSlugs: Set<string>): Waypoint[] {
  const start = { x: 84, y: 410 };
  const end = { x: DESTINATION.x - 44, y: DESTINATION.y + 37 };

  return modules.map((module, index) => {
    const t = (index + 1) / (modules.length + 1);
    const curve = Math.sin(t * Math.PI) * 31;
    return {
      ...module,
      index,
      x: start.x + (end.x - start.x) * t + curve,
      y: start.y + (end.y - start.y) * t - curve * 0.55,
      complete: isComplete(module),
      locked: lockedSlugs.has(module.slug),
    };
  });
}

export function StudentRadarPreview({ progress }: { progress: number }) {
  return (
    <Link
      href="/eleve/holygraph"
      className="student-radar-preview group flex items-center justify-between gap-4 overflow-hidden rounded-2xl border border-cyan-300/25 p-5 transition hover:border-cyan-200/50 hover:brightness-110"
      aria-label={`Ouvrir la carte Holy Graph, ${progress} pour cent du parcours accompli`}
    >
      <div className="relative z-10 min-w-0">
        <p className="text-[10px] font-bold uppercase tracking-[0.2em] text-cyan-200">Holy Graph · Carte PPL(A)</p>
        <h2 className="mt-1 text-xl font-bold text-white">Votre route vers la licence</h2>
        <p className="mt-1 text-sm text-slate-300">Suivez votre itinéraire et vos prochaines étapes sur la carte.</p>
        <span className="mt-3 inline-flex items-center gap-2 text-sm font-semibold text-cyan-200 group-hover:underline">
          Ouvrir la carte <span aria-hidden>→</span>
        </span>
      </div>
      <svg viewBox="0 0 130 100" className="relative z-10 h-24 w-32 shrink-0" aria-hidden>
        <rect x="4" y="5" width="122" height="90" rx="10" fill="#102b2a" fillOpacity=".9" stroke="#5b9b91" strokeOpacity=".5" />
        <path d="M4 27 42 14l31 12 53-13v29L94 55 60 44 4 61zm0 48 32-18 31 12 59-20v30L83 91 41 77 4 90z" fill="#173932" stroke="#5c8066" strokeOpacity=".48" />
        <path d="M10 78 32 66l24 7 20-21 20 3 23-31" fill="none" stroke="#d45bce" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
        <path d="m73 52 23 3 23-31" fill="none" stroke="#f08bea" strokeWidth="2.2" strokeDasharray="3 4" />
        <circle cx="32" cy="66" r="3" fill="#72edc5" stroke="#08231d" />
        <circle cx="76" cy="52" r="3.5" fill="#f08bea" stroke="#351d3c" />
        <circle cx="118" cy="24" r="4" fill="#ffd46e" stroke="#3a3020" />
        <path d="m70 49 7-6 2 8-8 1z" fill="#fff5d2" stroke="#d45bce" />
        <path d="M109 16h14m-7-7v14" stroke="#d7ebde" strokeOpacity=".7" />
      </svg>
    </Link>
  );
}

export default function StudentRadarGraph({
  modules,
  progress,
  lockedSlugs,
}: {
  modules: RouteModule[];
  progress: number;
  lockedSlugs: Set<string>;
}) {
  const points = makeWaypoints(modules, lockedSlugs);
  const completedCount = points.filter((point) => point.complete).length;
  const activeIndex = points.findIndex((point) => !point.complete && !point.locked);
  const route = [...points.map((point) => `${point.x} ${point.y}`), `${DESTINATION.x} ${DESTINATION.y}`];
  const routePath = route.map((point, index) => `${index ? "L" : "M"}${point}`).join(" ");
  const flownRoute = points.filter((point) => point.complete).map((point) => `${point.x} ${point.y}`);
  const flownPath = flownRoute.map((point, index) => `${index ? "L" : "M"}${point}`).join(" ");
  const ownship = activeIndex >= 0 ? points[activeIndex] : points.at(-1);
  const target = ownship ? points[ownship.index + 1] ?? DESTINATION : DESTINATION;
  const heading = ownship ? Math.atan2(target.y - ownship.y, target.x - ownship.x) * 180 / Math.PI + 90 : 0;
  const nextModule = activeIndex >= 0 ? points[activeIndex] : null;
  const safeProgress = Math.max(0, Math.min(100, progress));

  return (
    <section className="overflow-hidden rounded-2xl border border-[#33433a] bg-[#0b1512] shadow-[0_24px_70px_rgb(0_0_0/0.3)]">
      <header className="flex flex-wrap items-end justify-between gap-4 border-b border-white/[0.07] px-5 py-5 sm:px-7">
        <div>
          <p className="text-[10px] font-bold uppercase tracking-[0.22em] text-fuchsia-300">Holy Graph · Carte de navigation</p>
          <h1 className="mt-1 text-2xl font-bold tracking-tight text-white sm:text-3xl">Votre route vers la licence</h1>
          <p className="mt-1 max-w-2xl text-sm text-slate-400">
            Suivez les balises de votre parcours PPL(A), comme sur un écran de navigation de cockpit. Chaque étape validée vous rapproche de la destination.
          </p>
        </div>
        <div className="flex items-center gap-3 rounded-xl border border-fuchsia-300/15 bg-fuchsia-300/[0.06] px-4 py-2.5">
          <span className="relative flex size-2.5">
            <span className="absolute inline-flex size-full animate-ping rounded-full bg-fuchsia-300 opacity-40" />
            <span className="relative inline-flex size-2.5 rounded-full bg-fuchsia-300" />
          </span>
          <div>
            <p className="text-[9px] font-semibold uppercase tracking-widest text-slate-500">Plan de vol</p>
            <p className="font-mono text-sm font-bold text-fuchsia-200">{safeProgress}% · {completedCount}/{points.length} balises</p>
          </div>
        </div>
      </header>

      <div className="grid gap-5 p-4 sm:p-6 lg:grid-cols-[minmax(0,1fr)_270px]">
        <div className="student-map-stage overflow-hidden rounded-2xl border border-lime-100/10">
          <svg
            viewBox="0 0 700 500"
            className="block h-auto w-full"
            role="img"
            aria-label={`Carte de navigation Holy Graph PPL(A), ${safeProgress} pour cent du trajet accompli`}
          >
            <defs>
              <linearGradient id="map-background" x2="0" y2="1">
                <stop stopColor="#183d39" />
                <stop offset="1" stopColor="#102c2d" />
              </linearGradient>
              <linearGradient id="map-route-gradient" x1="0" y1="1" x2="1" y2="0">
                <stop stopColor="#d451c7" />
                <stop offset="1" stopColor="#ff9aed" />
              </linearGradient>
              <linearGradient id="map-river-gradient" x1="0" y1="0" x2="1" y2="1">
                <stop stopColor="#236a78" />
                <stop offset=".5" stopColor="#398594" />
                <stop offset="1" stopColor="#245d71" />
              </linearGradient>
              <filter id="map-glow" x="-100%" y="-100%" width="300%" height="300%">
                <feGaussianBlur stdDeviation="3.5" result="blur" />
                <feMerge><feMergeNode in="blur" /><feMergeNode in="SourceGraphic" /></feMerge>
              </filter>
              <clipPath id="map-clip"><rect width="700" height="500" rx="16" /></clipPath>
              <pattern id="map-grid" width="70" height="62.5" patternUnits="userSpaceOnUse">
                <path d="M70 0H0V62.5" fill="none" stroke="#d6e6b9" strokeOpacity=".12" strokeWidth=".8" />
              </pattern>
            </defs>

            <g clipPath="url(#map-clip)">
              <rect width="700" height="500" fill="url(#map-background)" />
              <path d="M-30 70 75 28l86 28 91-34 84 39 97-16 73 37 114-39 110 30v73l-85 39-70-19-94 41-66-40-92 27-85-43-115 26-83-38z" fill="#1c443c" stroke="#6c875a" strokeOpacity=".48" />
              <path d="m-20 325 102-36 82 25 93-55 75 36 86-43 86 49 85-34 126 44v140H-20z" fill="#1a4035" stroke="#607f53" strokeOpacity=".5" />
              <path d="M-40 178c83 28 111-44 198-18s110 57 178 23 116-51 183-11 105 33 231-12" fill="none" stroke="url(#map-river-gradient)" strokeWidth="27" opacity=".76" />
              <path d="M-40 178c83 28 111-44 198-18s110 57 178 23 116-51 183-11 105 33 231-12" fill="none" stroke="#74b4b5" strokeOpacity=".35" strokeWidth="1.3" />
              <g fill="none" stroke="#b3bc70" strokeOpacity=".28" strokeWidth="1.3">
                <path d="M-8 103q62-44 122-5t115-7 126 8 124-6 127 14 116-23" />
                <path d="M-12 115q62-44 122-5t115-7 126 8 124-6 127 14 116-23" />
                <path d="M-8 355q62-44 122-5t115-7 126 8 124-6 127 14 116-23" />
                <path d="M-12 367q62-44 122-5t115-7 126 8 124-6 127 14 116-23" />
              </g>
              <g fill="none" stroke="#d7d0aa" strokeOpacity=".56" strokeWidth="2">
                <path d="M-20 424 98 384l72 18 90-61 95 19 71-56 91 24 74-44 130 5" />
                <path d="M82-20 117 75l-19 58 38 65-30 83 37 72-25 54 31 120" />
                <path d="M628-18 576 59l21 65-44 46 19 80-50 61 34 68-24 79" />
              </g>
              <path d="M410 500 390 412 411 350 385 296 407 230 382 177 404 115 390 0" fill="none" stroke="#d6bd70" strokeOpacity=".75" strokeWidth="2.2" strokeDasharray="8 6" />
              <path d="M25 288 103 253 163 272 238 221 301 238 371 183 441 195 505 153 578 166 679 115" fill="none" stroke="#83a66f" strokeOpacity=".55" strokeWidth="1.2" strokeDasharray="4 5" />
              <rect width="700" height="500" fill="url(#map-grid)" />
              <g fill="#d3dbb0" fontFamily="monospace" fontSize="8" letterSpacing="1.2" opacity=".78">
                <text x="41" y="122">MAYA-MAYA</text>
                <text x="533" y="92">BRAZZAVILLE</text>
                <text x="88" y="346">POOL</text>
                <text x="566" y="347">KINKALA</text>
                <text x="254" y="84">N&apos;DJILI FIR</text>
                <text x="548" y="426">RIVER CONGO</text>
              </g>

              <path d={routePath} fill="none" stroke="#241224" strokeOpacity=".92" strokeWidth="10" strokeLinecap="round" strokeLinejoin="round" />
              <path d={routePath} fill="none" stroke="#e571db" strokeOpacity=".82" strokeWidth="4" strokeDasharray="9 7" strokeLinecap="round" strokeLinejoin="round" />
              {flownPath && <path d={flownPath} fill="none" stroke="url(#map-route-gradient)" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" filter="url(#map-glow)" />}

              {points.map((point) => {
                const current = point.index === activeIndex;
                const color = point.complete ? "#80edc1" : point.locked ? "#84928a" : "#f084e6";
                return (
                  <g key={point.slug}>
                    {current && <circle cx={point.x} cy={point.y} r="14" fill={color} fillOpacity=".17" />}
                    <circle cx={point.x} cy={point.y} r={current ? 8 : 6} fill={point.locked ? "#28352f" : color} stroke="#f7e8ec" strokeOpacity=".8" strokeWidth="1.4" filter={current || point.complete ? "url(#map-glow)" : undefined} />
                    {point.complete && <path d={`m${point.x - 2.5} ${point.y} 1.8 1.8 3.5-4`} fill="none" stroke="#05251d" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />}
                    <text x={point.x + 10} y={point.y - 9} textAnchor="start" fill="#fff2f9" stroke="#13211d" strokeWidth="3" paintOrder="stroke" fontFamily="monospace" fontSize="9" fontWeight="bold">
                      WPT {String(point.index + 1).padStart(2, "0")}
                    </text>
                  </g>
                );
              })}

              {ownship && (
                <g transform={`translate(${ownship.x} ${ownship.y}) rotate(${heading})`} filter="url(#map-glow)">
                  <circle r="18" fill="#fae3ff" fillOpacity=".11" />
                  <path d="M0-13 3-2 12 5 11 8 3 5 2 13-2 13-3 5-11 8-12 5-3-2Z" fill="#fff4ce" stroke="#c840c3" strokeWidth="2" />
                </g>
              )}

              <g transform={`translate(${DESTINATION.x} ${DESTINATION.y})`} filter="url(#map-glow)">
                <circle r="17" fill="#f4c85c" fillOpacity=".16" />
                <path d="M-12-2H12M-9-7H9M-8 3H8M-5 8H5" stroke="#ffe49a" strokeWidth="2" strokeLinecap="round" />
                <circle r="4" fill="#ffe49a" />
                <text x="20" y="-8" fill="#fff0bc" stroke="#10221d" strokeWidth="3" paintOrder="stroke" fontFamily="monospace" fontSize="9" fontWeight="bold">DEST · APV</text>
              </g>

              <g transform="translate(648 69)">
                <circle r="22" fill="#0a1718" fillOpacity=".78" stroke="#cfdfca" strokeOpacity=".38" />
                <path d="M0-16 5 2 0-1-5 2Z" fill="#f7f5dc" />
                <text y="-26" textAnchor="middle" fill="#f7f5dc" fontFamily="monospace" fontSize="8" fontWeight="bold">N</text>
              </g>
              <g transform="translate(22 22)">
                <rect width="148" height="25" rx="5" fill="#081312" fillOpacity=".8" stroke="#d4e0c2" strokeOpacity=".25" />
                <text x="10" y="16" fill="#e8f2db" fontFamily="monospace" fontSize="9" letterSpacing="1">PARCOURS · {safeProgress}%</text>
              </g>
              <g transform="translate(565 22)">
                <rect width="112" height="25" rx="5" fill="#081312" fillOpacity=".8" stroke="#d4e0c2" strokeOpacity=".25" />
                <text x="56" y="16" textAnchor="middle" fill="#e8f2db" fontFamily="monospace" fontSize="9" letterSpacing="1">MAP · PPL(A)</text>
              </g>
              <path d="M22 462h656" stroke="#d3e3ca" strokeOpacity=".18" />
              <text x="28" y="482" fill="#d4e0c2" fontFamily="monospace" fontSize="8" letterSpacing="1">FPL · BRAZZAVILLE (FCBB) → DESTINATION PPL(A)</text>
              <text x="672" y="482" textAnchor="end" fill="#d4e0c2" fontFamily="monospace" fontSize="8" letterSpacing="1">{safeProgress}%</text>
            </g>
          </svg>
        </div>

        <aside className="flex flex-col gap-4">
          <div className="rounded-2xl border border-white/[0.08] bg-white/[0.025] p-4">
            <p className="text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">Légende de la carte</p>
            <ul className="mt-4 space-y-3 text-xs">
              <li className="flex items-center gap-2.5"><span className="size-2.5 rounded-full bg-emerald-300 shadow-[0_0_10px_#4ade8080]" /><span className="text-slate-300">Balise franchie</span></li>
              <li className="flex items-center gap-2.5"><span className="size-2.5 rounded-full bg-fuchsia-300 shadow-[0_0_10px_#e879f980]" /><span className="text-slate-300">Prochaine balise</span></li>
              <li className="flex items-center gap-2.5"><span className="size-2.5 rounded-full border border-slate-500 bg-slate-800" /><span className="text-slate-400">Balise à venir / verrouillée</span></li>
              <li className="flex items-center gap-2.5"><span className="size-2.5 rotate-45 bg-amber-200" /><span className="text-slate-300">Destination de formation</span></li>
            </ul>
          </div>

          <div className="rounded-2xl border border-white/[0.08] bg-white/[0.025] p-4">
            <div className="flex items-baseline justify-between">
              <p className="text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">Itinéraire accompli</p>
              <p className="font-mono text-lg font-bold text-fuchsia-200">{safeProgress}%</p>
            </div>
            <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-black/40">
              <div className="h-full rounded-full bg-gradient-to-r from-fuchsia-500 to-amber-200" style={{ width: `${safeProgress}%` }} />
            </div>
            <p className="mt-3 text-xs leading-relaxed text-slate-400">
              {nextModule ? `Prochaine balise : ${nextModule.title}.` : "Toutes les balises théoriques sont franchies."}
            </p>
          </div>

          <div className="rounded-2xl border border-white/[0.08] bg-white/[0.025] p-4">
            <p className="text-[10px] font-bold uppercase tracking-[0.18em] text-slate-500">Prochaine balise</p>
            <h2 className="mt-2 text-lg font-bold text-white">{nextModule?.title ?? "Vol avec instructeur"}</h2>
            <p className="mt-1 text-xs leading-relaxed text-slate-400">
              {nextModule ? "Ouvrez cette balise pour poursuivre votre parcours théorique." : "Votre progression théorique est complète. Consultez votre fiche de progression."}
            </p>
            {nextModule ? (
              <Link href={`/eleve/cours/${nextModule.slug}`} className="mt-4 inline-flex rounded-lg bg-[#00d0bf] px-3.5 py-2 text-xs font-bold text-[#06231f] transition hover:bg-[#00b8a8]">
                Continuer le parcours →
              </Link>
            ) : (
              <Link href="/eleve/progression" className="mt-4 inline-flex rounded-lg bg-[#00d0bf] px-3.5 py-2 text-xs font-bold text-[#06231f] transition hover:bg-[#00b8a8]">
                Voir ma progression →
              </Link>
            )}
          </div>
        </aside>
      </div>

      <section className="border-t border-white/[0.07] px-5 py-5 sm:px-7">
        <div className="mb-3 flex flex-wrap items-baseline justify-between gap-2">
          <h2 className="text-sm font-bold text-white">Balises de votre itinéraire</h2>
          <p className="text-[10px] text-slate-500">Sélectionnez une balise pour ouvrir le cours correspondant.</p>
        </div>
        <ol className="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-5">
          {points.map((point) => {
            const current = point.index === activeIndex;
            const className = `flex min-h-[58px] items-center gap-3 rounded-xl border px-3 py-2 transition-colors ${
              point.complete
                ? "border-emerald-400/20 bg-emerald-400/[0.05]"
                : current
                  ? "border-fuchsia-300/35 bg-fuchsia-300/[0.07]"
                  : "border-white/[0.07] bg-black/10"
            } ${point.locked ? "cursor-not-allowed opacity-55" : "hover:border-fuchsia-200/40"}`;
            const content = (
              <>
                <span className={`flex size-7 shrink-0 items-center justify-center rounded-full text-[10px] font-bold ${
                  point.complete ? "bg-emerald-400/15 text-emerald-300" : current ? "bg-fuchsia-300/15 text-fuchsia-200" : "bg-slate-700/60 text-slate-300"
                }`}>
                  {point.locked ? "×" : point.complete ? "✓" : String(point.index + 1).padStart(2, "0")}
                </span>
                <span className="min-w-0">
                  <span className="block truncate text-xs font-medium text-slate-200">{point.title}</span>
                  <span className="mt-0.5 block text-[9px] uppercase tracking-wider text-slate-500">
                    {point.complete ? "Balise franchie" : point.locked ? "Balise verrouillée" : current ? "Position actuelle" : "À venir"}
                  </span>
                </span>
              </>
            );

            return (
              <li key={point.slug}>
                {point.locked ? (
                  <div className={className} aria-disabled="true" title="Réussissez le QCM précédent pour débloquer cette étape">{content}</div>
                ) : (
                  <Link href={`/eleve/cours/${point.slug}`} className={className}>{content}</Link>
                )}
              </li>
            );
          })}
          <li>
            <div className="flex min-h-[58px] items-center gap-3 rounded-xl border border-amber-200/20 bg-amber-200/[0.04] px-3 py-2">
              <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-amber-200/10 text-amber-200">✦</span>
              <span>
                <span className="block text-xs font-medium text-amber-100">Destination</span>
                <span className="mt-0.5 block text-[9px] uppercase tracking-wider text-slate-500">Validation instructeur</span>
              </span>
            </div>
          </li>
        </ol>
      </section>
    </section>
  );
}
