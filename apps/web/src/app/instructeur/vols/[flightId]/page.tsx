import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { studentProgress } from "@/lib/progress";
import { EVALUATION_LABEL, parseAiReport } from "@/lib/debrief";
import { downsample, toTelemetryPoint } from "@/lib/telemetry";
import { addDebriefCommentAction, markFlightReviewedAction } from "@/actions/instructor-actions";
import { fmtDateTime, formatClock, formatDuration } from "@/lib/format";
import { EVALUATION_TONE, NOTE_CATEGORY } from "@/lib/labels";
import { exerciseLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, Card, inputClass, Notice, PageHeader, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import TelemetryCharts from "@/components/TelemetryCharts";
import FlightReplay from "@/components/FlightReplay";
import DebriefReport from "@/components/DebriefReport";
import SkillPanel from "@/components/SkillPanel";

export default async function InstructorFlightPage({ params }: { params: Promise<{ flightId: string }> }) {
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({
    where: { id: flightId },
    include: {
      user: true,
      instructor: true,
      alerts: { orderBy: { t: "asc" } },
      debriefNotes: { orderBy: { createdAt: "asc" }, include: { author: true } },
      telemetry: { orderBy: { t: "asc" } },
    },
  });
  if (!flight) notFound();

  const [progress, modules] = await Promise.all([
    studentProgress(flight.userId),
    prisma.module.findMany({ select: { slug: true, title: true } }),
  ]);
  const report = parseAiReport(flight.aiReport);
  const aiNote = flight.debriefNotes.find((n) => n.authorType === "IA");
  const instructorNotes = flight.debriefNotes.filter((n) => n.authorType === "INSTRUCTEUR");
  const points = flight.telemetry.map(toTelemetryPoint);
  const durationS = flight.startedAt && flight.endedAt ? (flight.endedAt.getTime() - flight.startedAt.getTime()) / 1000 : 0;
  const back = `/instructeur/vols/${flightId}`;
  const prefill = aiNote?.content.replace(/^\(Vol de démonstration[^\n]*\n\n/, "") ?? "";

  return (
    <div className="max-w-5xl space-y-10">
      <PageHeader
        title={`Vol de ${flight.user.name}`}
        back={{ href: "/instructeur/vols", label: "Vols à valider" }}
        subtitle={
          <>
            {exerciseLabel(flight.exercise)} · {flight.startedAt && fmtDateTime.format(flight.startedAt)} · {formatDuration(durationS)} · {flight.weather} ·{" "}
            <Link href={`/instructeur/eleves/${flight.userId}`} className="text-blue-600 hover:underline">
              fiche élève
            </Link>
          </>
        }
        actions={report && <Badge tone={EVALUATION_TONE[report.evaluationGlobale]}>IA : {EVALUATION_LABEL[report.evaluationGlobale]}</Badge>}
      />

      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <Stat label="Alertes" value={flight.alerts.length} />
        <Stat label="Dont DANGER" value={flight.alerts.filter((a) => a.severity === "DANGER").length} />
        <Stat label="Altitude max" value={`${report?.resume.altitudeMaxFt ?? 0} ft`} />
        <Stat label="Terminé par" value={flight.endedBy === "INSTRUCTEUR" ? "Instructeur" : flight.endedBy === "FIN_CRENEAU" ? "Fin créneau" : "Élève"} />
      </div>

      {flight.reviewedAt ? (
        <Notice tone="green">Débriefing revu par {flight.instructor?.name} le {fmtDateTime.format(flight.reviewedAt)}.</Notice>
      ) : (
        <form action={markFlightReviewedAction}>
          <input type="hidden" name="flightId" value={flight.id} />
          <Notice tone="amber">
            <span className="mr-3">Ce débriefing n&apos;a pas encore été revu par un instructeur.</span>
            <SubmitButton className={btnPrimary}>Marquer comme revu et validé</SubmitButton>
          </Notice>
        </form>
      )}

      <Section title="Vos commentaires pour l'élève">
        {instructorNotes.map((n) => (
          <Card key={n.id} className="text-sm">
            <p className="mb-1 flex flex-wrap items-center gap-2 text-xs text-black/50 dark:text-white/50">
              <Badge tone={NOTE_CATEGORY[n.category]?.tone}>{NOTE_CATEGORY[n.category]?.label ?? n.category}</Badge>
              {n.t !== null && <span className="font-mono">à {formatClock(n.t)}</span>}
              {n.author?.name} · {fmtDateTime.format(n.createdAt)}
            </p>
            <p className="whitespace-pre-line">{n.content}</p>
          </Card>
        ))}
        <form action={addDebriefCommentAction} className="space-y-2">
          <input type="hidden" name="flightId" value={flight.id} />
          <textarea name="content" required rows={8} defaultValue={instructorNotes.length === 0 ? prefill : ""} className={inputClass} />
          <p className="text-xs text-black/50 dark:text-white/50">
            {instructorNotes.length === 0 ? "Pré-rempli avec le débriefing de l'IA : annotez-le et modifiez-le avant d'envoyer." : ""}
          </p>
          <div className="flex flex-wrap gap-2">
            <select name="category" className="rounded-md border border-black/10 bg-transparent px-2 py-2 text-sm dark:border-white/10">
              <option value="GENERAL">Commentaire général</option>
              <option value="POINT_FORT">Point fort</option>
              <option value="A_AMELIORER">Point à améliorer</option>
              <option value="RECOMMANDATION">Recommandation</option>
            </select>
            <SubmitButton className={btnPrimary}>Publier pour l&apos;élève</SubmitButton>
          </div>
        </form>
      </Section>

      <Section title="Étapes clés de l'élève">
        <SkillPanel studentId={flight.userId} skills={progress.skills} back={back} flightId={flight.id} />
      </Section>

      <Section title="Débriefing automatique de l'IA">
        {report ? (
          <DebriefReport report={report} moduleTitles={Object.fromEntries(modules.map((m) => [m.slug, m.title]))} linkModules={false} />
        ) : (
          <div className="whitespace-pre-line rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">{aiNote?.content}</div>
        )}
      </Section>

      <Section title="Télémétrie">
        <TelemetryCharts samples={points} alerts={flight.alerts} notes={instructorNotes} />
      </Section>

      <Section title="Rejeu">
        <FlightReplay
          samples={downsample(points)}
          alerts={flight.alerts.map((a) => ({ t: a.t, severity: a.severity, type: a.type, message: a.message }))}
          markers={instructorNotes.filter((n) => n.t !== null).map((n) => ({ t: n.t as number, content: n.content }))}
        />
      </Section>
    </div>
  );
}
