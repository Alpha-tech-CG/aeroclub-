import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { studentProgress } from "@/lib/progress";
import { parseAiReport, EVALUATION_LABEL } from "@/lib/debrief";
import {
  addObjectiveAction,
  addStudentNoteAction,
  setObjectiveStatusAction,
  suggestObjectivesAction,
  validateProgressionStepAction,
} from "@/actions/instructor-actions";
import { fmtDate, fmtDateTime, formatDuration } from "@/lib/format";
import { EVALUATION_TONE, PROGRESSION_STATUS, USER_STATUS } from "@/lib/labels";
import { exerciseLabel, skillLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSecondary, btnSmall, Card, Empty, inputClass, PageHeader, Row, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SkillPanel from "@/components/SkillPanel";

export default async function StudentProfilePage({ params }: { params: Promise<{ studentId: string }> }) {
  const { studentId } = await params;
  const student = await prisma.user.findUnique({ where: { id: studentId }, include: { assignedInstructor: true } });
  if (!student || student.role !== "ELEVE") notFound();
  const back = `/instructeur/eleves/${studentId}`;

  const [p, steps, flights, notes, objectives] = await Promise.all([
    studentProgress(studentId),
    prisma.progressionStep.findMany({ where: { userId: studentId, status: "FAIT" } }),
    prisma.flight.findMany({
      where: { userId: studentId },
      orderBy: { createdAt: "desc" },
      include: { _count: { select: { alerts: true } } },
    }),
    prisma.studentNote.findMany({ where: { studentId }, orderBy: { createdAt: "desc" }, include: { author: { select: { name: true } } } }),
    prisma.objective.findMany({ where: { studentId }, orderBy: { createdAt: "desc" }, include: { author: { select: { name: true } } } }),
  ]);
  const stepBySlug = new Map(steps.map((s) => [s.stepKey, s]));

  return (
    <div className="space-y-10">
      <PageHeader
        title={student.name}
        back={{ href: "/instructeur/eleves", label: "Élèves" }}
        subtitle={
          <>
            {student.email}
            {student.phone && ` · ${student.phone}`} · inscrit(e) le {fmtDate.format(student.createdAt)} · id {student.id}
            {student.assignedInstructor && ` · référent : ${student.assignedInstructor.name}`}
          </>
        }
        actions={<Badge tone={USER_STATUS[student.status].tone}>{USER_STATUS[student.status].label}</Badge>}
      />

      <div className="grid gap-4 sm:grid-cols-4">
        <Stat label="Théorie" value={`${p.parcoursPct} %`} hint={`${p.modulesDone}/${p.modulesTotal} modules`} />
        <Stat label="QCM" value={`${p.quizPassed}/${p.quizTotal}`} hint={`${p.quizFailedAttempts} échec(s)`} />
        <Stat label="Heures de vol" value={formatDuration(p.flightSeconds)} hint={`${p.flightCount} vol(s)`} />
        <Stat label="Étapes clés" value={`${p.skillsValidated}/${p.skillsTotal}`} />
      </div>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Théorie : modules et QCM">
          <div className="space-y-2">
            {p.modules.map((m) => {
              const step = stepBySlug.get(m.slug);
              return (
                <Row key={m.id}>
                  <span>
                    {m.title}
                    <span className="block text-xs text-black/50 dark:text-white/50">
                      {m.attempts > 0 ? `${m.attempts} tentative(s), ${m.failed} échouée(s), meilleur ${m.bestScore} %` : "QCM non tenté"}
                    </span>
                  </span>
                  <span className="flex items-center gap-2">
                    <Badge tone={PROGRESSION_STATUS[m.status].tone}>{PROGRESSION_STATUS[m.status].label}</Badge>
                    {step && (
                      <form action={validateProgressionStepAction}>
                        <input type="hidden" name="stepId" value={step.id} />
                        <input type="hidden" name="back" value={back} />
                        <SubmitButton className={btnSmall}>Valider</SubmitButton>
                      </form>
                    )}
                  </span>
                </Row>
              );
            })}
          </div>
        </Section>

        <Section title="Étapes clés pratiques">
          <SkillPanel studentId={studentId} skills={p.skills} back={back} />
        </Section>
      </div>

      <Section title="Historique des vols">
        {flights.length === 0 ? (
          <Empty>Aucun vol.</Empty>
        ) : (
          <div className="space-y-2">
            {flights.map((f) => {
              const report = parseAiReport(f.aiReport);
              const dur = f.startedAt && f.endedAt ? (f.endedAt.getTime() - f.startedAt.getTime()) / 1000 : 0;
              return (
                <Row key={f.id} href={f.status === "TERMINE" ? `/instructeur/vols/${f.id}` : f.status === "EN_COURS" ? `/instructeur/live/${f.id}` : undefined}>
                  <span>
                    {fmtDateTime.format(f.startedAt ?? f.createdAt)} · {exerciseLabel(f.exercise)} · {formatDuration(dur)}
                  </span>
                  <span className="flex flex-wrap items-center gap-2 text-xs">
                    {f._count.alerts} alerte(s)
                    {report && <Badge tone={EVALUATION_TONE[report.evaluationGlobale]}>{EVALUATION_LABEL[report.evaluationGlobale]}</Badge>}
                    {f.status === "TERMINE" && <Badge tone={f.reviewedAt ? "green" : "amber"}>{f.reviewedAt ? "Revu" : "À valider"}</Badge>}
                    {f.status !== "TERMINE" && <Badge tone="green">{f.status}</Badge>}
                  </span>
                </Row>
              );
            })}
          </div>
        )}
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Objectifs pédagogiques">
          <form action={addObjectiveAction} className="flex flex-wrap gap-2">
            <input type="hidden" name="studentId" value={studentId} />
            <input type="hidden" name="back" value={back} />
            <input name="text" required placeholder="Ex. : tenir 1000 ft ± 100 en vent arrière" className={`${inputClass} flex-1`} />
            <select name="horizon" className="rounded-md border border-black/10 bg-transparent px-2 text-sm dark:border-white/10">
              <option value="COURT">Court terme</option>
              <option value="MOYEN">Moyen terme</option>
            </select>
            <SubmitButton className={btnPrimary}>Ajouter</SubmitButton>
          </form>
          <form action={suggestObjectivesAction}>
            <input type="hidden" name="studentId" value={studentId} />
            <input type="hidden" name="back" value={back} />
            <SubmitButton className={btnSmall}>🤖 Demander des suggestions à l&apos;IA</SubmitButton>
          </form>
          {objectives.length === 0 ? (
            <Empty>Aucun objectif.</Empty>
          ) : (
            <ul className="space-y-2 text-sm">
              {objectives.map((o) => (
                <li key={o.id} className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-black/10 px-3 py-2 dark:border-white/10">
                  <span>
                    {o.text}
                    <span className="block text-xs text-black/50 dark:text-white/50">
                      {o.horizon === "COURT" ? "Court terme" : "Moyen terme"} · {o.status === "SUGGERE" ? "suggéré par l'IA" : o.author?.name} · {fmtDate.format(o.createdAt)}
                    </span>
                  </span>
                  <span className="flex items-center gap-1">
                    <Badge tone={o.status === "ATTEINT" ? "green" : o.status === "SUGGERE" ? "blue" : o.status === "ABANDONNE" ? "gray" : "amber"}>
                      {{ SUGGERE: "Suggéré", ACTIF: "Actif", ATTEINT: "Atteint", ABANDONNE: "Abandonné" }[o.status]}
                    </Badge>
                    {(o.status === "SUGGERE" ? ["ACTIF", "ABANDONNE"] : o.status === "ACTIF" ? ["ATTEINT", "ABANDONNE"] : []).map((st) => (
                      <form key={st} action={setObjectiveStatusAction}>
                        <input type="hidden" name="objectiveId" value={o.id} />
                        <input type="hidden" name="status" value={st} />
                        <input type="hidden" name="back" value={back} />
                        <SubmitButton className={btnSmall}>{{ ACTIF: "Accepter", ATTEINT: "Atteint", ABANDONNE: o.status === "SUGGERE" ? "Écarter" : "Abandonner" }[st]}</SubmitButton>
                      </form>
                    ))}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </Section>

        <Section title="Notes internes et signalements">
          <form action={addStudentNoteAction} className="space-y-2">
            <input type="hidden" name="studentId" value={studentId} />
            <input type="hidden" name="back" value={back} />
            <textarea name="content" required rows={3} placeholder="Visible uniquement par les instructeurs et les administrateurs." className={inputClass} />
            <div className="flex flex-wrap items-center gap-3 text-sm">
              <select name="kind" className="rounded-md border border-black/10 bg-transparent px-2 py-1.5 dark:border-white/10">
                <option value="NOTE">Note interne</option>
                <option value="SIGNALEMENT">Signalement</option>
              </select>
              <select name="severity" className="rounded-md border border-black/10 bg-transparent px-2 py-1.5 dark:border-white/10">
                <option value="COMPORTEMENT">Comportement</option>
                <option value="SECURITE">Sécurité</option>
              </select>
              <label className="flex items-center gap-1">
                <input type="checkbox" name="notifyAdmin" /> Notifier l&apos;administration
              </label>
              <SubmitButton className={btnSecondary}>Enregistrer</SubmitButton>
            </div>
          </form>
          {notes.length === 0 ? (
            <Empty>Aucune note.</Empty>
          ) : (
            <ul className="space-y-2 text-sm">
              {notes.map((n) => (
                <li key={n.id}>
                  <Card className={n.kind === "SIGNALEMENT" ? "border-red-500/40 bg-red-500/5" : ""}>
                    <p className="mb-1 text-xs text-black/50 dark:text-white/50">
                      {n.kind === "SIGNALEMENT" && <Badge tone="red">Signalement {n.severity === "SECURITE" ? "sécurité" : "comportement"}</Badge>}{" "}
                      {fmtDateTime.format(n.createdAt)} · {n.author?.name ?? "—"}
                    </p>
                    <p className="whitespace-pre-line">{n.content}</p>
                  </Card>
                </li>
              ))}
            </ul>
          )}
        </Section>
      </div>

      <Section title="Historique des validations et évaluations">
        {p.validations.length === 0 ? (
          <Empty>Aucune validation pour le moment.</Empty>
        ) : (
          <ul className="space-y-1 text-sm">
            {p.validations.map((v) => (
              <li key={v.id}>
                {fmtDateTime.format(v.createdAt)} — {v.validated ? "✅ validée" : "↩️ invalidée"} : <strong>{skillLabel(v.skillKey)}</strong> par{" "}
                {v.instructor?.name ?? "—"}
                {v.comment && ` (${v.comment})`}
                {v.flightId && (
                  <Link href={`/instructeur/vols/${v.flightId}`} className="ml-1 text-blue-600 hover:underline">
                    vol
                  </Link>
                )}
              </li>
            ))}
          </ul>
        )}
      </Section>
    </div>
  );
}
