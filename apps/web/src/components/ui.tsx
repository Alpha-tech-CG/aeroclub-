import Link from "next/link";

/** Petits composants de présentation partagés (serveur). */

export const inputClass =
  "w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm outline-none focus:border-blue-600 dark:border-white/10";
export const labelClass = "text-sm font-medium";
export const btnPrimary =
  "inline-flex items-center justify-center rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50";
export const btnSecondary =
  "inline-flex items-center justify-center rounded-md border border-black/10 px-4 py-2 text-sm hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10 disabled:opacity-50";
export const btnDanger =
  "inline-flex items-center justify-center rounded-md bg-red-600 px-4 py-2 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50";
export const btnSmall =
  "inline-flex items-center justify-center rounded-md border border-black/10 px-2.5 py-1 text-xs hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10";

export function Card({ children, className = "" }: { children: React.ReactNode; className?: string }) {
  return <div className={`rounded-lg border border-black/10 p-5 dark:border-white/10 ${className}`}>{children}</div>;
}

export function PageHeader({
  title,
  subtitle,
  back,
  actions,
}: {
  title: string;
  subtitle?: React.ReactNode;
  back?: { href: string; label: string };
  actions?: React.ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-3">
      <div>
        {back && (
          <Link href={back.href} className="text-sm text-blue-600 hover:underline">
            ← {back.label}
          </Link>
        )}
        <h1 className="mt-1 text-2xl font-bold">{title}</h1>
        {subtitle && <p className="text-sm text-black/60 dark:text-white/60">{subtitle}</p>}
      </div>
      {actions && <div className="flex flex-wrap gap-2 print:hidden">{actions}</div>}
    </div>
  );
}

const TONES = {
  gray: "bg-black/10 text-black/70 dark:bg-white/10 dark:text-white/70",
  blue: "bg-blue-500/15 text-blue-700 dark:text-blue-300",
  green: "bg-green-500/15 text-green-700 dark:text-green-300",
  amber: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  red: "bg-red-500/15 text-red-700 dark:text-red-300",
};
export type Tone = keyof typeof TONES;

export function Badge({ children, tone = "gray" }: { children: React.ReactNode; tone?: Tone }) {
  return <span className={`inline-block whitespace-nowrap rounded-full px-2.5 py-0.5 text-xs font-medium ${TONES[tone]}`}>{children}</span>;
}

export function Stat({ label, value, hint }: { label: string; value: React.ReactNode; hint?: React.ReactNode }) {
  return (
    <div className="rounded-lg border border-black/10 p-4 dark:border-white/10">
      <p className="text-xs uppercase text-black/50 dark:text-white/50">{label}</p>
      <p className="mt-1 text-2xl font-semibold tabular-nums">{value}</p>
      {hint && <div className="text-sm text-black/60 dark:text-white/60">{hint}</div>}
    </div>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <p className="text-sm text-black/60 dark:text-white/60">{children}</p>;
}

export function Notice({ tone = "blue", children }: { tone?: Tone; children: React.ReactNode }) {
  const border: Record<Tone, string> = {
    gray: "border-black/10 bg-black/5 dark:border-white/10 dark:bg-white/5",
    blue: "border-blue-500/30 bg-blue-500/5",
    green: "border-green-500/30 bg-green-500/5",
    amber: "border-amber-500/30 bg-amber-500/5",
    red: "border-red-500/30 bg-red-500/5",
  };
  return <div className={`rounded-lg border p-4 text-sm ${border[tone]}`}>{children}</div>;
}

export function Section({ title, children, actions }: { title: string; children: React.ReactNode; actions?: React.ReactNode }) {
  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-semibold">{title}</h2>
        {actions}
      </div>
      {children}
    </section>
  );
}

export function Row({ children, href }: { children: React.ReactNode; href?: string }) {
  const cls =
    "flex flex-wrap items-center justify-between gap-2 rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10";
  return href ? (
    <Link href={href} className={`${cls} hover:border-blue-600`}>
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
  DANGER: "border-red-500/30 bg-red-500/5 text-red-700 dark:text-red-300",
  ATTENTION: "border-amber-500/30 bg-amber-500/5 text-amber-700 dark:text-amber-300",
  INFO: "border-blue-500/30 bg-blue-500/5 text-blue-700 dark:text-blue-300",
};
