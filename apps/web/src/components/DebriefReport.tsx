import Link from "next/link";
import type { AiReport } from "@/lib/debrief";
import { EVALUATION_LABEL } from "@/lib/debrief";
import { EVALUATION_TONE } from "@/lib/labels";
import { exerciseLabel } from "@/lib/referentiel";
import { formatClock } from "@/lib/format";
import { Badge, Card, Section, SEVERITY_BOX } from "@/components/ui";

/** Débriefing structuré de l'IA instructeur (partagé élève / instructeur). */
export default function DebriefReport({
  report,
  moduleTitles,
  linkModules,
}: {
  report: AiReport;
  moduleTitles: Record<string, string>;
  linkModules: boolean;
}) {
  const moduleLink = (slug: string) =>
    linkModules ? (
      <Link href={`/eleve/cours/${slug}`} className="text-blue-600 hover:underline">
        {moduleTitles[slug] ?? slug}
      </Link>
    ) : (
      <span>{moduleTitles[slug] ?? slug}</span>
    );

  return (
    <div className="space-y-8">
      <div className="grid gap-4 md:grid-cols-2">
        <Card className="space-y-2 border-green-500/30 bg-green-500/5 text-sm">
          <h3 className="font-semibold">✅ Points forts</h3>
          <ul className="list-disc space-y-1 pl-5">
            {report.pointsForts.map((p, i) => (
              <li key={i}>{p}</li>
            ))}
          </ul>
        </Card>
        <Card className="space-y-2 border-amber-500/30 bg-amber-500/5 text-sm">
          <h3 className="font-semibold">🎯 Erreurs et axes d&apos;amélioration</h3>
          {report.axesAmelioration.length === 0 ? (
            <p>Aucun écart détecté par le moteur de règles.</p>
          ) : (
            <ul className="list-disc space-y-1 pl-5">
              {report.axesAmelioration.map((p, i) => (
                <li key={i}>{p}</li>
              ))}
            </ul>
          )}
        </Card>
      </div>

      {report.explications.length > 0 && (
        <Section title="Explications pédagogiques">
          <div className="space-y-2">
            {report.explications.map((e) => (
              <Card key={e.type} className="text-sm">
                <p className="font-medium">{e.label}</p>
                <p className="mt-1">{e.conseil}</p>
                <p className="mt-1 text-xs text-black/60 dark:text-white/60">À revoir : module {moduleLink(e.moduleSlug)}</p>
              </Card>
            ))}
          </div>
        </Section>
      )}

      <Section title="Recommandations de l'IA">
        <Card className="space-y-2 text-sm">
          {report.recommandations.modules.length > 0 && (
            <p>
              📘 Modules de théorie à revoir :{" "}
              {report.recommandations.modules.map((slug, i) => (
                <span key={slug}>
                  {i > 0 && ", "}
                  {moduleLink(slug)}
                </span>
              ))}
            </p>
          )}
          <p>✈️ Exercices à refaire : {report.recommandations.exercices.map(exerciseLabel).join(", ")}</p>
          <ul className="list-disc space-y-1 pl-5">
            {report.recommandations.conseils.map((c, i) => (
              <li key={i}>{c}</li>
            ))}
          </ul>
        </Card>
      </Section>

      <Section title="Fiche de progression automatique">
        <div className="overflow-x-auto">
          <table className="w-full min-w-[480px] text-sm">
            <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
              <tr>
                <th className="py-2">Compétence travaillée</th>
                <th>Évaluation</th>
                <th>Détail</th>
              </tr>
            </thead>
            <tbody>
              {report.competences.map((c) => (
                <tr key={c.nom} className="border-t border-black/10 dark:border-white/10">
                  <td className="py-2">{c.nom}</td>
                  <td>
                    <Badge tone={EVALUATION_TONE[c.evaluation]}>{EVALUATION_LABEL[c.evaluation]}</Badge>
                  </td>
                  <td className="text-black/70 dark:text-white/70">{c.commentaire}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="text-sm">
          {report.comparaison.volsPrecedents === 0
            ? "Premier vol analysé : il servira de référence pour mesurer votre progression."
            : `Comparaison avec vos ${report.comparaison.volsPrecedents} vol(s) précédent(s) : ${report.comparaison.alertesCeVol} alerte(s) contre ${report.comparaison.alertesMoyennesAvant?.toFixed(1)} en moyenne — ${
                report.comparaison.tendance === "PROGRES" ? "en progrès 📈" : report.comparaison.tendance === "REGRESSION" ? "en recul 📉" : "stable"
              }.`}
          {report.erreursRecurrentes.length > 0 && " Des erreurs se répètent d'un vol à l'autre : concentrez-vous dessus."}
        </p>
      </Section>

      {report.chronologie.length > 0 && (
        <Section title="Chronologie du vol">
          <ol className="max-h-80 space-y-1 overflow-y-auto text-sm">
            {report.chronologie.map((c, i) => (
              <li key={i} className={c.severity ? `rounded border px-2 py-1 ${SEVERITY_BOX[c.severity]}` : "px-2 text-black/60 dark:text-white/60"}>
                <span className="font-mono text-xs opacity-70">{formatClock(c.t)}</span> {c.label}
              </li>
            ))}
          </ol>
        </Section>
      )}
    </div>
  );
}
