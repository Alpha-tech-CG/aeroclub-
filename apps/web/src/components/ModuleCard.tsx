import Link from "next/link";
import Icon, { type IconName } from "@/components/Icon";
import { btnPrimary, btnSecondary } from "@/components/ui";

const MODULE_ICON: Record<string, IconName> = {
  "principes-du-vol": "wind-bold",
  "instruments-de-base": "compass-bold",
  "effets-primaires-des-commandes": "plain-2-bold",
  "circuit-aerodrome": "radar-bold",
  "decollage-atterrissage": "plain-bold",
};

const STYLES = {
  blue: { card: "border-sky-500/40 hover:border-sky-400", pill: "bg-sky-950/75 text-sky-300 border-sky-400/40", icon: "bg-sky-950/75 border-sky-400/30 text-sky-300", bar: "from-sky-600 to-sky-400", text: "text-sky-400" },
  amber: { card: "border-amber-500/30 hover:border-amber-400", pill: "bg-amber-950/75 text-amber-200 border-amber-400/40", icon: "bg-amber-950/75 border-amber-400/30 text-amber-300", bar: "from-amber-500 to-amber-300", text: "text-amber-300" },
  green: { card: "border-slate-700 hover:border-emerald-500/40", pill: "bg-emerald-950/75 text-emerald-300 border-emerald-400/40", icon: "bg-emerald-950/75 border-emerald-400/30 text-emerald-300", bar: "from-emerald-600 to-emerald-400", text: "text-emerald-400" },
  gray: { card: "border-slate-700 hover:border-slate-600", pill: "bg-slate-950/75 text-slate-200 border-slate-500/50", icon: "bg-slate-950/75 border-slate-500/40 text-slate-200", bar: "from-slate-600 to-slate-400", text: "text-slate-300" },
};

export type ModuleCardData = {
  id: string;
  slug: string;
  title: string;
  summary: string;
  status: string;
  hasQuiz: boolean;
  bestScore: number | null;
  attempts: number;
};

/** Carte d'un module de théorie avec une image aéronautique d'ambiance. */
export default function ModuleCard({ m, index, locked = false }: { m: ModuleCardData; index: number; locked?: boolean }) {
  const validated = m.status === "FAIT" || m.status === "VALIDE_INSTRUCTEUR";
  const qcmReady = m.status === "LU" && m.hasQuiz;
  const tone = locked ? "gray" : validated ? "green" : qcmReady ? "amber" : m.status === "EN_COURS" ? "blue" : "gray";
  const s = STYLES[tone];
  const pct = validated || m.status === "LU" ? 100 : m.status === "EN_COURS" ? 50 : 0;
  const barValue = validated && m.bestScore !== null ? m.bestScore : pct;
  const status = locked
    ? "Verrouillé"
    : validated
      ? `Validé${m.bestScore !== null ? ` (${m.bestScore}%)` : ""}`
      : qcmReady
        ? "QCM débloqué"
        : m.status === "EN_COURS"
          ? "En cours"
          : "À commencer";
  const imagePositions = ["50% 45%", "28% 54%", "72% 48%", "50% 70%"];

  return (
    <div className={`group flex flex-col overflow-hidden rounded-3xl border bg-[#1a1e24] shadow-xl transition-all duration-300 ${s.card}`}>
      <div
        aria-hidden="true"
        className="module-card-visual relative flex h-36 items-end justify-between px-5 pb-4 pt-5"
        style={{ backgroundPosition: `center, center, ${imagePositions[index % imagePositions.length]}` }}
      >
        <span className="absolute left-5 top-4 z-10 text-[9px] font-semibold uppercase tracking-[0.18em] text-white/75">
          Flight training · PPL(A)
        </span>
        <span className={`relative z-10 rounded-full border px-3 py-1 text-[10px] font-bold uppercase tracking-wider backdrop-blur-md ${s.pill}`}>
          Module {String(index + 1).padStart(2, "0")} · {status}
        </span>
        <span className={`relative z-10 flex size-10 items-center justify-center rounded-xl border backdrop-blur-md ${s.icon}`}>
          <Icon name={locked ? "lock-keyhole-bold" : (MODULE_ICON[m.slug] ?? "book-2-bold")} size={20} />
        </span>
      </div>
      <div className="flex flex-1 flex-col gap-4 p-5">
        <div className="space-y-2">
          <h3 className="text-lg font-bold leading-snug text-white">{m.title}</h3>
          <p className="line-clamp-2 text-sm leading-relaxed text-slate-400">{m.summary}</p>
        </div>
        <div className="mt-auto space-y-1.5">
          <div className="flex justify-between text-xs">
            <span className="text-slate-400">{validated ? "Score QCM" : "Progression"}</span>
            <span className={`font-mono font-bold ${s.text}`}>{barValue}%</span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-slate-900">
            <div className={`h-full rounded-full bg-gradient-to-r ${s.bar}`} style={{ width: `${barValue}%` }} />
          </div>
        </div>
        <div className="flex min-h-11 items-center justify-between gap-2 border-t border-[#282f38] pt-3">
          <span className="text-[11px] text-slate-400">
            {locked ? (
              "Réussissez le QCM précédent"
            ) : validated ? (
              <span className="flex items-center gap-1.5 font-medium text-emerald-400">
                <Icon name="check-circle-bold" /> {m.status === "VALIDE_INSTRUCTEUR" ? "Validé par l'instructeur" : "QCM réussi"}
              </span>
            ) : m.attempts > 0 ? (
              `${m.attempts} tentative(s) · meilleur ${m.bestScore}%`
            ) : m.hasQuiz ? (
              "Cours + QCM"
            ) : (
              "Cours"
            )}
          </span>
          {locked ? null : validated ? (
            <Link href={`/eleve/cours/${m.slug}`} className={btnSecondary}>
              Revoir
            </Link>
          ) : qcmReady ? (
            <Link
              href={`/eleve/cours/${m.slug}/qcm`}
              className="inline-flex items-center gap-1.5 rounded-xl bg-amber-500 px-4 py-2.5 text-xs font-bold text-white shadow-md shadow-amber-500/20 hover:bg-amber-600"
            >
              Passer le QCM <Icon name="pen-bold" size={14} />
            </Link>
          ) : (
            <Link href={`/eleve/cours/${m.slug}`} className={btnPrimary}>
              {m.status === "EN_COURS" ? "Continuer" : "Commencer"} <Icon name="arrow-right-linear" size={14} />
            </Link>
          )}
        </div>
      </div>
    </div>
  );
}
