import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { studentProgress } from "@/lib/progress";
import { formatDuration } from "@/lib/format";
import { PROGRESSION_STATUS } from "@/lib/labels";
import { exerciseLabel, skillLabel } from "@/lib/referentiel";
import { Badge, Notice, Row, Section, Stat } from "@/components/ui";

export default async function ProgressionPage() {
  const user = (await getCurrentUser())!;
  const p = await studentProgress(user.id);

  return (
    <div className="space-y-10">
      <div>
        <h1 className="text-2xl font-bold">Fiche de progression</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          Seul un instructeur humain qualifié peut valider une étape officiellement. Les heures de simulateur ne comptent pas pour une licence.
        </p>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Parcours PPL/LAPL" value={`${p.parcoursPct} %`} hint={`${p.modulesDone}/${p.modulesTotal} modules`} />
        <Stat label="QCM réussis" value={`${p.quizPassed}/${p.quizTotal}`} hint={`${p.quizFailedAttempts} tentative(s) échouée(s)`} />
        <Stat label="Heures de vol" value={formatDuration(p.flightSeconds)} hint={`${p.flightCount} vol(s)`} />
        <Stat label="Étapes clés" value={`${p.skillsValidated}/${p.skillsTotal}`} hint="validées par un instructeur" />
      </div>
      {p.hasLibre && <p className="text-sm">Modules libres : {p.librePct} % complétés.</p>}

      <Section title="Conditions de réussite du parcours">
        <Notice tone={p.allConditionsMet ? "green" : "gray"}>
          {p.allConditionsMet
            ? "🎉 Toutes les conditions définies par l'académie sont remplies : parlez-en à votre instructeur pour la suite (ATO/DTO partenaire)."
            : "Conditions fixées par l'académie pour terminer le parcours de préparation :"}
          <ul className="mt-2 space-y-1">
            {p.conditions.map((c) => (
              <li key={c.label}>
                {c.ok ? "✅" : "⬜"} {c.label} <span className="text-xs opacity-70">({c.value})</span>
              </li>
            ))}
          </ul>
        </Notice>
      </Section>

      <Section title="Modules de théorie et QCM">
        <div className="space-y-2">
          {p.modules.map((m) => (
            <Row key={m.id} href={`/eleve/cours/${m.slug}`}>
              <span>
                {m.title}
                {m.attempts > 0 && (
                  <span className="text-xs text-black/50 dark:text-white/50">
                    {" "}
                    · meilleur score {m.bestScore} % · {m.attempts} tentative(s)
                  </span>
                )}
              </span>
              <Badge tone={PROGRESSION_STATUS[m.status].tone}>{PROGRESSION_STATUS[m.status].label}</Badge>
            </Row>
          ))}
        </div>
      </Section>

      <Section title="Étapes clés (validées par un instructeur)">
        <div className="grid gap-2 sm:grid-cols-2">
          {p.skills.map((s) => (
            <Row key={s.key}>
              <span>{skillLabel(s.key)}</span>
              {s.latest ? (
                <Badge tone={s.latest.validated ? "green" : "amber"}>{s.latest.validated ? "Validée" : "À retravailler"}</Badge>
              ) : (
                <Badge>Non évaluée</Badge>
              )}
            </Row>
          ))}
        </div>
      </Section>

      <Section title="Vols par exercice">
        {p.flightCount === 0 ? (
          <p className="text-sm text-black/60 dark:text-white/60">Aucun vol terminé pour le moment.</p>
        ) : (
          <ul className="text-sm">
            {Object.entries(p.flightsByExercise).map(([ex, n]) => (
              <li key={ex}>
                {exerciseLabel(ex)} : {n} vol(s)
              </li>
            ))}
          </ul>
        )}
        <Link href="/eleve/vols" className="text-sm text-blue-600 hover:underline">
          Historique des débriefings →
        </Link>
      </Section>
    </div>
  );
}
