import Link from "next/link";
import Icon, { type IconName } from "@/components/Icon";

/** Composants de présentation partagés, identité « APV Flight Academy » (serveur). */

export const inputClass =
  "w-full rounded-lg border border-[#282f38] bg-[#171b21] px-3 py-2.5 text-sm text-slate-100 placeholder:text-slate-500 outline-none transition-colors focus:border-teal-400/70 focus:ring-2 focus:ring-teal-400/15";
export const labelClass = "text-xs font-semibold text-slate-300";
export const btnPrimary =
  "inline-flex items-center justify-center gap-2 rounded-lg bg-[#00d0bf] px-4 py-2.5 text-sm font-semibold text-[#06231f] transition-colors hover:bg-[#00b8a8] disabled:opacity-50";
export const btnSecondary =
  "inline-flex items-center justify-center gap-2 rounded-lg border border-[#282f38] bg-[#1a1e24] px-4 py-2.5 text-sm font-medium text-slate-200 transition-colors hover:bg-[#222830] disabled:opacity-50";
export const btnAmber =
  "inline-flex items-center justify-center gap-2 rounded-lg bg-[#00d0bf] px-4 py-2.5 text-sm font-semibold text-[#06231f] transition-colors hover:bg-[#00b8a8] disabled:opacity-50";
export const btnDanger =
  "inline-flex items-center justify-center gap-2 rounded-lg border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-sm font-semibold text-red-300 transition-colors hover:bg-red-500/15 disabled:opacity-50";
export const btnSuccess =
  "inline-flex items-center justify-center gap-2 rounded-lg bg-emerald-600 px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-emerald-500 disabled:opacity-50";
export const btnSmall =
  "inline-flex items-center justify-center gap-1.5 rounded-md border border-[#282f38] bg-[#1a1e24] px-2.5 py-1.5 text-xs font-medium text-slate-300 transition-colors hover:bg-[#222830] hover:text-white";

export function Card({ children, className = "", highlight }: { children: React.ReactNode; className?: string; highlight?: Tone }) {
  const border = highlight ? HIGHLIGHT_BORDER[highlight] : "border-[#282f38]";
  return <div className={`rounded-xl border ${border} bg-[#1a1e24] p-5 ${className}`}>{children}</div>;
}

/** Panneau principal des tableaux de bord. */
export function HeroCard({ children, className = "" }: { children: React.ReactNode; className?: string }) {
  return <div className={`rounded-xl border border-[#282f38] bg-[#1a1e24] p-5 sm:p-6 ${className}`}>{children}</div>;
}

export function PageHeader({
  title,
  subtitle,
  back,
  actions,
  icon,
  kicker,
}: {
  title: string;
  subtitle?: React.ReactNode;
  back?: { href: string; label: string };
  actions?: React.ReactNode;
  icon?: IconName;
  kicker?: string;
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-3">
      <div>
        {back && (
          <Link href={back.href} className="mb-1 inline-flex items-center gap-1 text-sm font-medium text-teal-400 hover:text-teal-300">
            ← {back.label}
          </Link>
        )}
        {kicker && <p className="mb-1 text-sm font-medium text-teal-400">{kicker}</p>}
        <h1 className="flex items-center gap-2.5 text-2xl font-bold tracking-tight text-white sm:text-3xl">
          {icon && <Icon name={icon} size={24} className="text-teal-400" />}
          {title}
        </h1>
        {subtitle && <p className="mt-1 text-sm text-slate-400">{subtitle}</p>}
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2 print:hidden">{actions}</div>}
    </div>
  );
}

const TONES = {
  gray: "bg-[#222830] text-slate-300 border-[#3a4454]",
  blue: "bg-teal-400/10 text-teal-300 border-teal-400/20",
  green: "bg-emerald-500/10 text-emerald-300 border-emerald-500/20",
  amber: "bg-amber-500/10 text-amber-300 border-amber-500/20",
  red: "bg-red-500/10 text-red-300 border-red-500/20",
  purple: "bg-violet-500/10 text-violet-300 border-violet-500/20",
};
export type Tone = keyof typeof TONES;

const HIGHLIGHT_BORDER: Record<Tone, string> = {
  gray: "border-slate-700",
  blue: "border-teal-400/30",
  green: "border-emerald-500/30",
  amber: "border-amber-500/30",
  red: "border-red-500/30",
  purple: "border-violet-500/30",
};

export function Badge({ children, tone = "gray" }: { children: React.ReactNode; tone?: Tone }) {
  return (
    <span className={`inline-block whitespace-nowrap rounded-md border px-2 py-0.5 text-xs font-medium ${TONES[tone]}`}>
      {children}
    </span>
  );
}

const STAT_ACCENT: Record<Tone, { icon: string; bar: string; hover: string }> = {
  blue: { icon: "text-teal-300", bar: "from-teal-500 to-teal-300", hover: "hover:border-teal-400/30" },
  green: { icon: "text-emerald-400", bar: "from-emerald-600 to-emerald-400", hover: "hover:border-emerald-500/30" },
  amber: { icon: "text-amber-400", bar: "from-amber-500 to-amber-300", hover: "hover:border-amber-500/30" },
  purple: { icon: "text-violet-400", bar: "from-violet-600 to-violet-400", hover: "hover:border-violet-500/30" },
  red: { icon: "text-red-400", bar: "from-red-600 to-red-400", hover: "hover:border-red-500/30" },
  gray: { icon: "text-slate-400", bar: "from-slate-500 to-slate-300", hover: "hover:border-slate-600" },
};

/** Tuile chiffrée (chiffre en police mono, icône, barre de progression facultative). */
export function Stat({
  label,
  value,
  hint,
  icon,
  tone = "blue",
  progress,
}: {
  label: string;
  value: React.ReactNode;
  hint?: React.ReactNode;
  icon?: IconName;
  tone?: Tone;
  progress?: number;
}) {
  const a = STAT_ACCENT[tone];
  return (
    <div className={`rounded-lg border border-[#282f38] bg-[#171b21] p-3.5 transition-colors ${a.hover}`}>
      <div className="flex items-center justify-between text-slate-400">
        <span className="text-[10px] font-bold uppercase tracking-wider">{label}</span>
        {icon && <Icon name={icon} className={a.icon} />}
      </div>
      <p className="mt-1.5 text-xl font-semibold text-white sm:text-2xl">{value}</p>
      {hint && <div className="mt-0.5 text-xs text-slate-400">{hint}</div>}
      {progress !== undefined && <ProgressBar value={progress} tone={tone} className="mt-3" />}
    </div>
  );
}

export function ProgressBar({ value, tone = "blue", className = "" }: { value: number; tone?: Tone; className?: string }) {
  return (
    <div className={`h-1.5 w-full overflow-hidden rounded-full bg-[#282f38] ${className}`}>
      <div className={`h-full rounded-full bg-gradient-to-r ${STAT_ACCENT[tone].bar}`} style={{ width: `${Math.max(0, Math.min(100, value))}%` }} />
    </div>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <p className="text-sm text-slate-400">{children}</p>;
}

export function Notice({ tone = "blue", children }: { tone?: Tone; children: React.ReactNode }) {
  const box: Record<Tone, string> = {
    gray: "border-[#282f38] bg-[#171b21] text-slate-300",
    blue: "border-teal-400/20 bg-teal-400/5 text-slate-200",
    green: "border-emerald-500/30 bg-emerald-500/5 text-slate-200",
    amber: "border-amber-500/30 bg-amber-500/5 text-slate-200",
    red: "border-red-500/30 bg-red-500/5 text-slate-200",
    purple: "border-violet-500/20 bg-violet-500/5 text-slate-200",
  };
  return <div className={`rounded-lg border p-4 text-sm ${box[tone]}`}>{children}</div>;
}

export function Section({ title, children, actions, icon }: { title: string; children: React.ReactNode; actions?: React.ReactNode; icon?: IconName }) {
  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="flex items-center gap-2 text-lg font-semibold text-white">
          {icon && <Icon name={icon} size={19} className="text-teal-400" />}
          {title}
        </h2>
        {actions}
      </div>
      {children}
    </section>
  );
}

export function Row({ children, href }: { children: React.ReactNode; href?: string }) {
  const cls =
    "flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#282f38] bg-[#1a1e24] px-4 py-3 text-sm transition-colors";
  return href ? (
    <Link href={href} className={`${cls} hover:border-teal-400/30`}>
      {children}
    </Link>
  ) : (
    <div className={cls}>{children}</div>
  );
}

/** Message de retour après une action (paramètre ?ok= / ?erreur= dans l'URL). */
export function FlashMessage({ ok, erreur, messages }: { ok?: string; erreur?: string; messages?: Record<string, string> }) {
  if (!ok && !erreur) return null;
  const key = (erreur ?? ok) as string;
  const text = messages?.[key] ?? key.replace(/_/g, " ");
  return <Notice tone={erreur ? "red" : "green"}>{text}</Notice>;
}

export const SEVERITY_TONE: Record<string, Tone> = { DANGER: "red", ATTENTION: "amber", INFO: "blue" };
export const SEVERITY_BOX: Record<string, string> = {
  DANGER: "border-red-500/30 bg-red-500/10 text-red-300",
  ATTENTION: "border-amber-500/30 bg-amber-500/10 text-amber-200",
  INFO: "border-sky-500/30 bg-sky-500/10 text-sky-200",
};
