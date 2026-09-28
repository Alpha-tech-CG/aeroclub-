import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { fmtDateTime } from "@/lib/format";
import { Empty, PageHeader, Row, Section, Stat } from "@/components/ui";
import UsageStats from "@/components/UsageStats";
import AggregatedStats from "@/components/AggregatedStats";

export default async function AdminDashboardPage() {
  const [slotsOuverts, bookingsPayees, activeFlights, pendingAvailabilities, signalements, gpuActive] = await Promise.all([
    prisma.slot.count({ where: { status: "OUVERT", startsAt: { gt: new Date() } } }),
    prisma.booking.count({ where: { status: "PAYE" } }),
    prisma.flight.count({ where: { status: { in: ["PREPARATION", "EN_COURS"] } } }),
    prisma.availability.count({ where: { status: "PROPOSEE" } }),
    prisma.studentNote.findMany({
      where: { kind: "SIGNALEMENT" },
      orderBy: { createdAt: "desc" },
      take: 5,
      include: { student: { select: { id: true, name: true } }, author: { select: { name: true } } },
    }),
    prisma.gpuInstance.count({ where: { status: "ACTIVE" } }),
  ]);

  return (
    <div className="space-y-10">
      <PageHeader title="Tableau de bord administrateur" />

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Créneaux ouverts à venir" value={slotsOuverts} hint={<Link href="/admin/creneaux" className="text-blue-600 hover:underline">Gérer</Link>} />
        <Stat label="Réservations payées (à voler)" value={bookingsPayees} />
        <Stat label="Sessions de vol actives" value={activeFlights} hint={`${gpuActive} instance(s) GPU active(s)`} />
        <Stat
          label="Disponibilités à valider"
          value={pendingAvailabilities}
          hint={<Link href="/admin/creneaux#disponibilites" className="text-blue-600 hover:underline">Traiter</Link>}
        />
      </div>

      <Section title="Derniers signalements d'instructeurs">
        {signalements.length === 0 ? (
          <Empty>Aucun signalement.</Empty>
        ) : (
          <div className="space-y-2">
            {signalements.map((s) => (
              <Row key={s.id} href={`/admin/utilisateurs/${s.student.id}`}>
                <span>
                  <strong>{s.student.name}</strong> — {s.content.slice(0, 120)}
                </span>
                <span className="text-xs text-black/50 dark:text-white/50">
                  {s.severity} · {s.author?.name} · {fmtDateTime.format(s.createdAt)}
                </span>
              </Row>
            ))}
          </div>
        )}
      </Section>

      <Section title="Statistiques d'usage">
        <UsageStats />
      </Section>

      <Section title="Statistiques de vol (IA instructeur)">
        <AggregatedStats />
      </Section>
    </div>
  );
}
