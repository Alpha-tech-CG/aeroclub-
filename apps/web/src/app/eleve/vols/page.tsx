import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { startFlightAction } from "@/actions/flight-actions";
import { flightWindow } from "@/lib/booking-rules";
import { parseAiReport, EVALUATION_LABEL } from "@/lib/debrief";
import { fmtDateTime, fmtLongDateTime, formatDuration } from "@/lib/format";
import { EVALUATION_TONE, FLIGHT_STATUS } from "@/lib/labels";
import { exerciseLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSmall, Empty, FlashMessage, PageHeader, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  hors_creneau: "Le bouton « Voler » n'est actif qu'à partir de 10 minutes avant le début du créneau.",
  reservation_non_payee: "Cette réservation doit être payée avant de voler.",
  qcm_requis: "Réussissez d'abord les QCM de théorie requis pour cet exercice (voir la page Cours).",
};

export default async function MesVolsPage({ searchParams }: { searchParams: Promise<{ erreur?: string }> }) {
  const user = (await getCurrentUser())!;
  const { erreur } = await searchParams;

  const [upcoming, unpaid, flights] = await Promise.all([
    prisma.booking.findMany({
      where: { userId: user.id, status: "PAYE", flight: null },
      include: { slot: { include: { instructor: true } } },
      orderBy: { slot: { startsAt: "asc" } },
    }),
    prisma.booking.count({ where: { userId: user.id, status: "EN_ATTENTE_PAIEMENT" } }),
    prisma.flight.findMany({
      where: { userId: user.id },
      orderBy: { createdAt: "desc" },
      include: { _count: { select: { alerts: true } }, instructor: { select: { name: true } } },
    }),
  ]);
  const windows = await Promise.all(upcoming.map((b) => flightWindow(b.slot)));
  const live = flights.filter((f) => f.status === "PREPARATION" || f.status === "EN_COURS");
  const done = flights.filter((f) => f.status === "TERMINE");

  return (
    <div className="space-y-10">
      <PageHeader title="Mes vols" subtitle="Vols à venir, session en cours et historique de vos débriefings." />
      <FlashMessage erreur={erreur} messages={MESSAGES} />

      {live.length > 0 && (
        <Section title="Session en cours">
          {live.map((f) => (
            <Row key={f.id} href={`/eleve/vol/${f.id}`}>
              <span>
                {exerciseLabel(f.exercise)} — <Badge tone={FLIGHT_STATUS[f.status].tone}>{FLIGHT_STATUS[f.status].label}</Badge>
              </span>
              <span className="text-blue-600">Rejoindre le cockpit →</span>
            </Row>
          ))}
        </Section>
      )}

      <Section title="Vols à venir">
        {unpaid > 0 && (
          <p className="text-sm">
            {unpaid} réservation(s) en attente de paiement —{" "}
            <Link href="/eleve/reservation" className="text-blue-600 hover:underline">
              les régler
            </Link>
            .
          </p>
        )}
        {upcoming.length === 0 ? (
          <Empty>
            Aucun vol payé à venir.{" "}
            <Link href="/eleve/reservation" className="text-blue-600 hover:underline">
              Réserver un créneau
            </Link>
          </Empty>
        ) : (
          <div className="space-y-2">
            {upcoming.map((b, i) => (
              <Row key={b.id}>
                <span>
                  <span className="capitalize">{fmtLongDateTime.format(b.slot.startsAt)}</span> · {exerciseLabel(b.exercise)}
                  {b.slot.instructor && <span className="text-black/50 dark:text-white/50"> · {b.slot.instructor.name}</span>}
                </span>
                {windows[i].open ? (
                  <form action={startFlightAction}>
                    <input type="hidden" name="bookingId" value={b.id} />
                    <SubmitButton className={btnPrimary} pendingLabel="Préparation…">
                      ✈️ Voler
                    </SubmitButton>
                  </form>
                ) : (
                  <span className="text-xs text-black/50 dark:text-white/50">
                    <button disabled className={`${btnPrimary} mr-2`}>
                      ✈️ Voler
                    </button>
                    actif le {fmtDateTime.format(windows[i].opensAt)}
                  </span>
                )}
              </Row>
            ))}
          </div>
        )}
      </Section>

      <Section title={`Historique des débriefings (${done.length})`}>
        {done.length === 0 ? (
          <Empty>Aucun vol terminé pour le moment.</Empty>
        ) : (
          <div className="space-y-2">
            {done.map((f) => {
              const report = parseAiReport(f.aiReport);
              const duration = f.startedAt && f.endedAt ? (f.endedAt.getTime() - f.startedAt.getTime()) / 1000 : 0;
              return (
                <Row key={f.id} href={`/eleve/vol/${f.id}/debriefing`}>
                  <span>
                    {f.endedAt && fmtDateTime.format(f.endedAt)} · {exerciseLabel(f.exercise)} · {formatDuration(duration)}
                  </span>
                  <span className="flex flex-wrap items-center gap-2">
                    <span className="text-xs text-black/60 dark:text-white/60">{f._count.alerts} alerte(s)</span>
                    {report && <Badge tone={EVALUATION_TONE[report.evaluationGlobale]}>{EVALUATION_LABEL[report.evaluationGlobale]}</Badge>}
                    {f.reviewedAt && <Badge tone="green">Revu par {f.instructor?.name ?? "l'instructeur"}</Badge>}
                    <span className={btnSmall}>Débriefing</span>
                  </span>
                </Row>
              );
            })}
          </div>
        )}
      </Section>
    </div>
  );
}
