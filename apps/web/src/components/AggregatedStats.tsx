import { aggregatedFlightStats } from "@/lib/ai-support";
import { Badge, Empty, Section, Stat } from "@/components/ui";

/** Statistiques agrégées et anonymisées produites par l'IA instructeur (instructeurs et admins). */
export default async function AggregatedStats() {
  const s = await aggregatedFlightStats();
  const max = Math.max(1, ...s.distribution.map((d) => d.n));

  return (
    <div className="space-y-8">
      <div className="grid gap-4 sm:grid-cols-4">
        <Stat label="Vols analysés" value={s.totalVols} />
        <Stat label="Alertes DANGER" value={s.parGravite.DANGER} />
        <Stat label="Alertes ATTENTION" value={s.parGravite.ATTENTION} />
        <Stat label="Alertes INFO" value={s.parGravite.INFO} />
      </div>

      <Section title="Taux de réussite et erreurs fréquentes par exercice">
        {s.parExercice.length === 0 ? (
          <Empty>Pas encore de vol terminé.</Empty>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[560px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Exercice</th>
                  <th>Vols</th>
                  <th>Réussite</th>
                  <th>Erreurs les plus fréquentes</th>
                </tr>
              </thead>
              <tbody>
                {s.parExercice.map((e) => (
                  <tr key={e.exercise} className="border-t border-black/10 align-top dark:border-white/10">
                    <td className="py-2">{e.label}</td>
                    <td>{e.vols}</td>
                    <td>
                      <Badge tone={e.tauxReussitePct >= 70 ? "green" : e.tauxReussitePct >= 40 ? "amber" : "red"}>{e.tauxReussitePct} %</Badge>
                    </td>
                    <td className="text-xs">{e.erreursFrequentes.map((x) => `${x.label} (${x.n})`).join(", ") || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="text-xs text-black/50 dark:text-white/50">Réussite = vol évalué « bien » ou « moyen » par l&apos;IA (aucune compétence « à améliorer »).</p>
      </Section>

      <Section title="Distribution des alertes par catégorie">
        {s.distribution.length === 0 ? (
          <Empty>Aucune alerte enregistrée.</Empty>
        ) : (
          <div className="space-y-1.5">
            {s.distribution.map((d) => (
              <div key={d.type} className="grid grid-cols-[180px_1fr_40px] items-center gap-2 text-sm">
                <span className="truncate">{d.label}</span>
                <div className="h-3 rounded bg-black/5 dark:bg-white/10">
                  <div className="h-3 rounded bg-blue-600" style={{ width: `${(d.n / max) * 100}%` }} />
                </div>
                <span className="text-right tabular-nums">{d.n}</span>
              </div>
            ))}
          </div>
        )}
      </Section>
    </div>
  );
}
