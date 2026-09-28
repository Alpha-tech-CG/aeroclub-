import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { EVALUATION_LABEL, parseAiReport } from "@/lib/debrief";
import { downsample, toTelemetryPoint } from "@/lib/telemetry";
import { fmtDateTime, formatClock, formatDuration } from "@/lib/format";
import { EVALUATION_TONE, NOTE_CATEGORY } from "@/lib/labels";
import { exerciseLabel, skillLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSecondary, Card, Empty, Notice, PageHeader, Section, Stat } from "@/components/ui";
import TelemetryCharts from "@/components/TelemetryCharts";
import FlightReplay from "@/components/FlightReplay";
import DebriefReport from "@/components/DebriefReport";

export default async function DebriefingPage({ params }: { params: Promise<{ flightId: string }> }) {
  const user = (await getCurrentUser())!;
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({
    where: { id: flightId },
    include: {
      telemetry: { orderBy: { t: "asc" } },
      alerts: { orderBy: { t: "asc" } },
      debriefNotes: { orderBy: { createdAt: "asc" }, include: { author: true } },
      instructor: true,
    },
  });
  if (!flight) notFound();
  if (flight.userId !== user.id) redirect("/eleve/vols");
  if (flight.status !== "TERMINE") redirect(`/eleve/vol/${flightId}`);

  const [modules, validations] = await Promise.all([
    prisma.module.findMany({ select: { slug: true, title: true } }),
    prisma.skillValidation.findMany({ where: { flightId }, include: { instructor: { select: { name: true } } } }),
  ]);
  const moduleTitles = Object.fromEntries(modules.map((m) => [m.slug, m.title]));
  const report = parseAiReport(flight.aiReport);
  const aiNote = flight.debriefNotes.find((n) => n.authorType === "IA");
  const instructorNotes = flight.debriefNotes.filter((n) => n.authorType === "INSTRUCTEUR");
  const points = flight.telemetry.map(toTelemetryPoint);
  const durationS = flight.startedAt && flight.endedAt ? (flight.endedAt.getTime() - flight.startedAt.getTime()) / 1000 : (points.at(-1)?.t ?? 0);

  return (
    <div className="max-w-5xl space-y-10">
      <PageHeader
        title="Débriefing de vol"
        back={{ href: "/eleve/vols", label: "Mes vols" }}
        subtitle={
          <>
            {exerciseLabel(flight.exercise)} · {flight.aircraft} · {flight.startedAt && fmtDateTime.format(flight.startedAt)} · {flight.weather} · {flight.runway}
          </>
        }
        actions={
          report && <Badge tone={EVALUATION_TONE[report.evaluationGlobale]}>Évaluation IA : {EVALUATION_LABEL[report.evaluationGlobale]}</Badge>
        }
      />

      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <Stat label="Durée" value={formatDuration(durationS)} />
        <Stat label="Altitude max" value={`${report?.resume.altitudeMaxFt ?? 0} ft`} />
        <Stat label="Vitesse max" value={`${report?.resume.vitesseMaxKt ?? 0} kt`} />
        <Stat label="Alertes IA" value={flight.alerts.length} />
      </div>

      {flight.reviewedAt ? (
        <Notice tone="green">✔ Débriefing revu par {flight.instructor?.name ?? "votre instructeur"} le {fmtDateTime.format(flight.reviewedAt)}.</Notice>
      ) : (
        <Notice tone="gray">En attente de revue par un instructeur humain : seul un instructeur qualifié peut valider une étape de progression.</Notice>
      )}
      {flight.endedBy === "INSTRUCTEUR" && <Notice tone="amber">Ce vol a été terminé par l&apos;instructeur.</Notice>}

      {report ? (
        <DebriefReport report={report} moduleTitles={moduleTitles} linkModules />
      ) : (
        aiNote && <div className="whitespace-pre-line rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">{aiNote.content}</div>
      )}

      <Section title="Télémétrie du vol">
        <TelemetryCharts samples={points} alerts={flight.alerts} notes={instructorNotes} />
      </Section>

      <Section title="Rejeu du vol">
        <FlightReplay
          samples={downsample(points)}
          alerts={flight.alerts.map((a) => ({ t: a.t, severity: a.severity, type: a.type, message: a.message }))}
          markers={instructorNotes.filter((n) => n.t !== null).map((n) => ({ t: n.t as number, content: n.content }))}
        />
      </Section>

      <Section title={`Commentaires de l'instructeur${flight.instructor ? ` (${flight.instructor.name})` : ""}`}>
        {instructorNotes.length === 0 ? (
          <Empty>Pas encore de commentaire d&apos;instructeur pour ce vol.</Empty>
        ) : (
          <div className="space-y-2">
            {instructorNotes.map((n) => (
              <Card key={n.id} className="text-sm">
                <p className="mb-1 flex flex-wrap items-center gap-2 text-xs text-black/50 dark:text-white/50">
                  <Badge tone={NOTE_CATEGORY[n.category]?.tone ?? "gray"}>{NOTE_CATEGORY[n.category]?.label ?? n.category}</Badge>
                  {n.t !== null && <span className="font-mono">à {formatClock(n.t)}</span>}
                  {n.author?.name}
                </p>
                <p className="whitespace-pre-line">{n.content}</p>
              </Card>
            ))}
          </div>
        )}
      </Section>

      {validations.length > 0 && (
        <Section title="Étapes clés évaluées sur ce vol">
          <ul className="space-y-1 text-sm">
            {validations.map((v) => (
              <li key={v.id}>
                {v.validated ? "✅" : "↩️"} {skillLabel(v.skillKey)} — {v.validated ? "validée" : "à retravailler"} par {v.instructor?.name}
                {v.comment && ` : ${v.comment}`}
              </li>
            ))}
          </ul>
        </Section>
      )}

      <div className="flex flex-wrap gap-3">
        <Link href="/eleve/carnet" className={btnPrimary}>
          Mon carnet de progression
        </Link>
        <Link href="/eleve/reservation" className={btnSecondary}>
          Réserver le prochain vol
        </Link>
      </div>
    </div>
  );
}
