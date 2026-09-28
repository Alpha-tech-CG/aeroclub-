import { usageStats } from "@/lib/usage-stats";
import { formatMoney } from "@/lib/format";
import { Section, Stat } from "@/components/ui";

export default async function UsageStats() {
  const s = await usageStats();
  const maxWeek = Math.max(1, ...s.weekly.map((w) => w.n));
  const maxViews = Math.max(1, ...s.mostViewed.map((m) => m.views));

  return (
    <div className="space-y-8">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Élèves inscrits" value={s.students} hint={`${s.instructors} instructeur(s), ${s.admins} admin(s)`} />
        <Stat label="Vols (7 jours)" value={s.flights7} hint={`${s.flights30} sur 30 jours · ${s.flightsAll} au total`} />
        <Stat label="Chiffre d'affaires (30 j)" value={formatMoney(s.revenue30Cents)} />
        <Stat label="Modules consultés" value={s.mostViewed.reduce((a, m) => a + m.views, 0)} hint="consultations au total" />
      </div>

      <div className="grid gap-8 lg:grid-cols-3">
        <Section title="Vols par semaine">
          <div className="flex h-32 items-end gap-1.5" role="img" aria-label="Nombre de vols par semaine sur 8 semaines">
            {s.weekly.map((w) => (
              <div key={w.label} className="flex flex-1 flex-col items-center gap-1 text-[10px]">
                <span className="tabular-nums">{w.n}</span>
                <div className="w-full rounded-t bg-blue-600" style={{ height: `${(w.n / maxWeek) * 90 + 2}px` }} />
                <span className="text-black/50 dark:text-white/50">{w.label}</span>
              </div>
            ))}
          </div>
        </Section>

        <Section title="Modules les plus consultés">
          <div className="space-y-1.5 text-sm">
            {s.mostViewed.map((m) => (
              <div key={m.title} className="grid grid-cols-[1fr_80px_32px] items-center gap-2">
                <span className="truncate">{m.title}</span>
                <div className="h-2 rounded bg-black/5 dark:bg-white/10">
                  <div className="h-2 rounded bg-blue-600" style={{ width: `${(m.views / maxViews) * 100}%` }} />
                </div>
                <span className="text-right tabular-nums">{m.views}</span>
              </div>
            ))}
          </div>
        </Section>

        <Section title="Taux de réussite aux QCM">
          <ul className="space-y-1 text-sm">
            {s.qcmSuccess.map((q) => (
              <li key={q.title} className="flex justify-between gap-2">
                <span className="truncate">{q.title}</span>
                <span className="tabular-nums">{q.successPct === null ? "—" : `${q.successPct} % (${q.attempts})`}</span>
              </li>
            ))}
          </ul>
        </Section>
      </div>
    </div>
  );
}
