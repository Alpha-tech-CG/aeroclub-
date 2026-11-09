import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { studentsNeedingAttention } from "@/lib/ai-support";
import { joinFlightAction } from "@/actions/instructor-actions";
import { fmtDateTime, fmtLongDateTime } from "@/lib/format";
import { FLIGHT_STATUS } from "@/lib/labels";
import { exerciseLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, Empty, FlashMessage, PageHeader, Row, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  vol_termine: "Ce vol n'est plus en cours.",
  vol_deja_supervise: "Un autre instructeur supervise déjà ce vol.",
  session_quittee: "Vous avez quitté la session ; l'élève poursuit son vol.",
};

export default async function InstructeurDashboardPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string }> }) {
  const me = (await getCurrentUser())!;
  const { ok, erreur } = await searchParams;

  const assigned = await prisma.user.findMany({ where: { assignedInstructorId: me.id }, select: { id: true } });
  const assignedIds = assigned.map((a) => a.id);

  const [live, toReview, upcoming, flags] = await Promise.all([
    prisma.flight.findMany({
      where: { status: { in: ["PREPARATION", "EN_COURS"] } },
      include: { user: true, booking: { include: { slot: true } }, _count: { select: { alerts: true } } },
      orderBy: { createdAt: "desc" },
    }),
    prisma.flight.count({ where: { status: "TERMINE", reviewedAt: null } }),
    prisma.slot.findMany({
      where: { instructorId: me.id, startsAt: { gt: new Date() }, status: "RESERVE" },
      include: { bookings: { where: { status: { in: ["PAYE", "EN_ATTENTE_PAIEMENT"] } }, include: { user: true } } },
      orderBy: { startsAt: "asc" },
      take: 3,
    }),
    studentsNeedingAttention(assignedIds.length > 0 ? assignedIds : undefined),
  ]);

  const mine = live.filter((f) => f.instructorId === me.id || assignedIds.includes(f.userId));
  const others = live.filter((f) => !mine.includes(f));

  return (
    <div className="space-y-6">
      <PageHeader title={`Bonjour ${me.name.split(" ")[0]}`} subtitle={`${assignedIds.length} élève(s) assigné(s).`} />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <div className="grid gap-4 sm:grid-cols-3">
        <Stat label="Vols en cours" value={live.length} />
        <Stat label="Vols à valider" value={toReview} hint={<Link href="/instructeur/vols" className="text-sky-400 hover:underline">Ouvrir</Link>} />
        <Stat label="Élèves à surveiller" value={new Set(flags.map((f) => f.studentId)).size} hint="signalés par l'IA" />
      </div>

      <Section title="Vols en cours" actions={<Link href="/instructeur/vols" className="text-sm text-teal-300 hover:underline">Voir tous</Link>}>
        {live.length === 0 ? (
          <Empty>Aucun vol en cours.</Empty>
        ) : (
          <div className="space-y-2">
            {[...mine, ...others].map((f) => (
              <Row key={f.id}>
                <span>
                  <strong>{f.user.name}</strong> · {exerciseLabel(f.exercise)} · <Badge tone={FLIGHT_STATUS[f.status].tone}>{FLIGHT_STATUS[f.status].label}</Badge>{" "}
                  <span className="text-xs text-slate-400">
                    {f._count.alerts} alerte(s){mine.includes(f) ? " · votre élève / créneau" : ""}
                  </span>
                </span>
                {f.instructorId === me.id && f.instructorJoinedAt ? (
                  <Link href={`/instructeur/live/${f.id}`} className={btnPrimary}>
                    Retourner au vol
                  </Link>
                ) : (
                  <form action={joinFlightAction}>
                    <input type="hidden" name="flightId" value={f.id} />
                    <SubmitButton className={btnPrimary}>Rejoindre le vol</SubmitButton>
                  </form>
                )}
              </Row>
            ))}
          </div>
        )}
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Élèves à suivre" actions={<Link href="/instructeur/eleves" className="text-sm text-teal-300 hover:underline">Voir tous</Link>}>
          {flags.length === 0 ? (
            <Empty>Rien à signaler.</Empty>
          ) : (
            <ul className="space-y-2 text-sm">
              {flags.slice(0, 3).map((f, i) => (
                <li key={i} className={`rounded-xl border px-3 py-2 ${f.level === "DANGER" ? "border-red-500/40 bg-red-500/5" : "border-amber-500/40 bg-amber-500/5"}`}>
                  <Link href={`/instructeur/eleves/${f.studentId}`} className="font-medium hover:underline">
                    {f.studentName}
                  </Link>{" "}
                  — {f.reason}
                  {f.flightId && (
                    <Link href={`/instructeur/vols/${f.flightId}`} className="ml-1 text-sky-400 hover:underline">
                      voir le vol
                    </Link>
                  )}
                </li>
              ))}
            </ul>
          )}
        </Section>

        <Section title="Mes prochains vols" actions={<Link href="/instructeur/planning" className="text-sm text-sky-400 hover:underline">Planning complet →</Link>}>
          {upcoming.length === 0 ? (
            <Empty>Aucun vol réservé sur vos créneaux.</Empty>
          ) : (
            <div className="space-y-2">
              {upcoming.map((s) => (
                <Row key={s.id}>
                  <span className="capitalize">{fmtLongDateTime.format(s.startsAt)}</span>
                  <span className="text-xs">
                    {s.bookings.map((b) => `${b.user.name} (${exerciseLabel(b.exercise)})`).join(", ") || "—"}
                  </span>
                </Row>
              ))}
            </div>
          )}
          <p className="text-xs text-slate-400">Mis à jour le {fmtDateTime.format(new Date())}.</p>
        </Section>
      </div>
    </div>
  );
}
