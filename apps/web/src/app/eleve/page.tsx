import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { studentProgress } from "@/lib/progress";
import { fmtLongDateTime, formatDuration } from "@/lib/format";
import { exerciseLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSecondary, Card, Empty, Row, Section, Stat } from "@/components/ui";

export default async function EleveDashboardPage() {
  const user = (await getCurrentUser())!;

  const [progress, upcoming, lastFlight, objectives, unread] = await Promise.all([
    studentProgress(user.id),
    prisma.booking.findMany({
      where: { userId: user.id, status: { in: ["EN_ATTENTE_PAIEMENT", "PAYE"] } },
      include: { slot: { include: { instructor: true } }, flight: true },
      orderBy: { slot: { startsAt: "asc" } },
      take: 3,
    }),
    prisma.flight.findFirst({ where: { userId: user.id, status: "TERMINE" }, orderBy: { endedAt: "desc" }, include: { alerts: true } }),
    prisma.objective.findMany({ where: { studentId: user.id, status: "ACTIF" }, orderBy: { createdAt: "desc" }, take: 3 }),
    prisma.notification.count({ where: { userId: user.id, readAt: null } }),
  ]);

  const nextModule = progress.modules.find((m) => m.status !== "FAIT" && m.status !== "VALIDE_INSTRUCTEUR");

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold">Bonjour {user.name.split(" ")[0]} 👋</h1>
        <p className="text-black/60 dark:text-white/60">Voici où vous en êtes dans votre parcours.</p>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Parcours PPL/LAPL" value={`${progress.parcoursPct} %`} hint={`${progress.modulesDone}/${progress.modulesTotal} modules · ${progress.quizPassed}/${progress.quizTotal} QCM`} />
        <Stat label="Heures de vol" value={formatDuration(progress.flightSeconds)} hint={`${progress.flightCount} vol(s) effectué(s)`} />
        <Stat label="Étapes clés validées" value={`${progress.skillsValidated}/${progress.skillsTotal}`} hint={<Link href="/eleve/carnet" className="text-blue-600 hover:underline">Voir le carnet</Link>} />
        <Stat label="Notifications" value={unread} hint={<Link href="/notifications" className="text-blue-600 hover:underline">Ouvrir</Link>} />
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Section title="Prochains vols">
          {upcoming.length === 0 ? (
            <Empty>Aucun vol réservé.</Empty>
          ) : (
            <div className="space-y-2">
              {upcoming.map((b) => (
                <Row key={b.id} href={`/eleve/reservation/${b.id}`}>
                  <span>
                    {fmtLongDateTime.format(b.slot.startsAt)} · {exerciseLabel(b.exercise)}
                  </span>
                  <Badge tone={b.status === "PAYE" ? "green" : "amber"}>{b.status === "PAYE" ? "Payé" : "À payer"}</Badge>
                </Row>
              ))}
            </div>
          )}
          <div className="flex flex-wrap gap-2">
            <Link href="/eleve/reservation" className={btnPrimary}>Réserver un créneau</Link>
            <Link href="/eleve/vols" className={btnSecondary}>Mes vols</Link>
          </div>
        </Section>

        <Section title="À faire ensuite">
          <Card className="space-y-3 text-sm">
            {nextModule ? (
              <p>
                📘 Module suivant :{" "}
                <Link href={`/eleve/cours/${nextModule.slug}`} className="font-medium text-blue-600 hover:underline">
                  {nextModule.title}
                </Link>
              </p>
            ) : (
              <p>📘 Tous les QCM de théorie sont réussis. Bravo !</p>
            )}
            {lastFlight ? (
              <p>
                ✈️ Dernier vol : {exerciseLabel(lastFlight.exercise)} ({lastFlight.alerts.length} alerte(s)) —{" "}
                <Link href={`/eleve/vol/${lastFlight.id}/debriefing`} className="text-blue-600 hover:underline">voir le débriefing</Link>
              </p>
            ) : (
              <p>✈️ Aucun vol encore effectué.</p>
            )}
            {objectives.length > 0 && (
              <div>
                <p className="font-medium">🎯 Objectifs fixés par votre instructeur :</p>
                <ul className="mt-1 list-disc pl-5">
                  {objectives.map((o) => (
                    <li key={o.id}>{o.text}</li>
                  ))}
                </ul>
              </div>
            )}
            <p>
              🤖 Une question de théorie ?{" "}
              <Link href="/eleve/assistant" className="text-blue-600 hover:underline">Demandez à l&apos;IA instructeur</Link>
            </p>
          </Card>
        </Section>
      </div>
    </div>
  );
}
