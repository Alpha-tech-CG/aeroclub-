import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { studentProgress } from "@/lib/progress";
import { fmtDate, fmtDateTime, formatDuration } from "@/lib/format";
import { NOTE_CATEGORY } from "@/lib/labels";
import { exerciseLabel, skillLabel } from "@/lib/referentiel";
import { Badge, Empty, PageHeader, Section, Stat } from "@/components/ui";
import { PrintButton } from "@/components/client-ui";

export default async function CarnetPage() {
  const user = (await getCurrentUser())!;
  const [p, flights, comments, objectives] = await Promise.all([
    studentProgress(user.id),
    prisma.flight.findMany({
      where: { userId: user.id, status: "TERMINE" },
      orderBy: { startedAt: "asc" },
      include: { instructor: { select: { name: true } }, _count: { select: { alerts: true } } },
    }),
    prisma.debriefNote.findMany({
      where: { authorType: "INSTRUCTEUR", category: { not: "MARQUEUR" }, flight: { userId: user.id } },
      orderBy: { createdAt: "desc" },
      include: { author: { select: { name: true } } },
      take: 30,
    }),
    prisma.objective.findMany({ where: { studentId: user.id, status: { in: ["ACTIF", "ATTEINT"] } }, orderBy: { createdAt: "desc" } }),
  ]);

  return (
    <div className="space-y-8">
      <PageHeader
        title="Carnet de progression"
        subtitle={`${user.name} · inscrit(e) le ${fmtDate.format(user.createdAt)} · édité le ${fmtDate.format(new Date())}`}
        actions={<PrintButton />}
      />

      <div className="grid gap-4 sm:grid-cols-4">
        <Stat label="Heures de vol" value={formatDuration(p.flightSeconds)} />
        <Stat label="Vols effectués" value={p.flightCount} />
        <Stat label="Compétences validées" value={`${p.skillsValidated}/${p.skillsTotal}`} />
        <Stat label="Théorie" value={`${p.parcoursPct} %`} hint={`${p.quizPassed}/${p.quizTotal} QCM`} />
      </div>

      <Section title="Compétences validées par un instructeur">
        {p.skills.filter((s) => s.latest?.validated).length === 0 ? (
          <Empty>Aucune compétence validée pour le moment.</Empty>
        ) : (
          <ul className="space-y-1 text-sm">
            {p.skills
              .filter((s) => s.latest?.validated)
              .map((s) => (
                <li key={s.key}>
                  ✅ <strong>{skillLabel(s.key)}</strong> — le {fmtDate.format(s.latest!.createdAt)} par {s.latest!.instructor?.name ?? "un instructeur"}
                  {s.latest!.comment && <span className="text-black/60 dark:text-white/60"> : {s.latest!.comment}</span>}
                </li>
              ))}
          </ul>
        )}
      </Section>

      {objectives.length > 0 && (
        <Section title="Objectifs pédagogiques">
          <ul className="space-y-1 text-sm">
            {objectives.map((o) => (
              <li key={o.id}>
                {o.status === "ATTEINT" ? "✅" : "🎯"} {o.text} <span className="text-xs opacity-60">({o.horizon === "COURT" ? "court terme" : "moyen terme"})</span>
              </li>
            ))}
          </ul>
        </Section>
      )}

      <Section title="Journal des vols">
        {flights.length === 0 ? (
          <Empty>Aucun vol.</Empty>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[560px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Date</th>
                  <th>Exercice</th>
                  <th>Durée</th>
                  <th>Instructeur</th>
                  <th>Alertes</th>
                </tr>
              </thead>
              <tbody>
                {flights.map((f) => (
                  <tr key={f.id} className="border-t border-black/10 dark:border-white/10">
                    <td className="py-1.5">{f.startedAt && fmtDateTime.format(f.startedAt)}</td>
                    <td>{exerciseLabel(f.exercise)}</td>
                    <td>{formatDuration(f.startedAt && f.endedAt ? (f.endedAt.getTime() - f.startedAt.getTime()) / 1000 : 0)}</td>
                    <td>{f.instructor?.name ?? "—"}</td>
                    <td>{f._count.alerts}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Section>

      <Section title="Commentaires et remarques des instructeurs">
        {comments.length === 0 ? (
          <Empty>Aucun commentaire pour le moment.</Empty>
        ) : (
          <ul className="space-y-2 text-sm">
            {comments.map((c) => (
              <li key={c.id} className="rounded-md border border-black/10 p-3 dark:border-white/10">
                <p className="mb-1 flex flex-wrap items-center gap-2 text-xs text-black/50 dark:text-white/50">
                  <Badge tone={NOTE_CATEGORY[c.category]?.tone}>{NOTE_CATEGORY[c.category]?.label ?? c.category}</Badge>
                  {fmtDate.format(c.createdAt)} · {c.author?.name}
                </p>
                <p className="whitespace-pre-line">{c.content}</p>
              </li>
            ))}
          </ul>
        )}
      </Section>

      <p className="text-xs text-black/50 dark:text-white/50">
        Académie de Pilotage Virtuelle — préparation au pilotage. Ce carnet n&apos;a pas de valeur réglementaire : les heures de simulateur ne
        comptent pas pour une licence PPL/LAPL.
      </p>
    </div>
  );
}
