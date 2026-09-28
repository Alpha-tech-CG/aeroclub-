import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { moveBookingAction } from "@/actions/booking-actions";
import { fmtLongDateTime } from "@/lib/format";
import { btnSmall, Empty, FlashMessage, PageHeader, Row } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

export default async function MoveBookingPage({
  params,
  searchParams,
}: {
  params: Promise<{ bookingId: string }>;
  searchParams: Promise<{ erreur?: string }>;
}) {
  const user = (await getCurrentUser())!;
  const { bookingId } = await params;
  const { erreur } = await searchParams;
  const booking = await prisma.booking.findUnique({ where: { id: bookingId }, include: { slot: { include: { slotType: true } } } });
  if (!booking) notFound();
  if (booking.userId !== user.id) redirect("/eleve/reservation");

  const candidates = await prisma.slot.findMany({
    where: { status: "OUVERT", startsAt: { gt: new Date() }, slotTypeId: booking.slot.slotTypeId, id: { not: booking.slotId } },
    orderBy: { startsAt: "asc" },
    include: { instructor: true },
    take: 40,
  });

  return (
    <div className="max-w-2xl space-y-6">
      <PageHeader
        title="Déplacer ma réservation"
        subtitle={`Créneau actuel : ${fmtLongDateTime.format(booking.slot.startsAt)} (${booking.slot.slotType?.name ?? "créneau"}). Même type de créneau, même tarif.`}
        back={{ href: `/eleve/reservation/${bookingId}`, label: "Ma réservation" }}
      />
      <FlashMessage erreur={erreur} messages={{ creneau_indisponible: "Ce créneau vient d'être pris : choisissez-en un autre." }} />
      {candidates.length === 0 ? (
        <Empty>Aucun autre créneau du même type n&apos;est disponible pour le moment.</Empty>
      ) : (
        <div className="space-y-2">
          {candidates.map((s) => (
            <Row key={s.id}>
              <span className="capitalize">
                {fmtLongDateTime.format(s.startsAt)}
                {s.instructor && <span className="text-black/50 dark:text-white/50"> · {s.instructor.name}</span>}
              </span>
              <form action={moveBookingAction}>
                <input type="hidden" name="bookingId" value={bookingId} />
                <input type="hidden" name="slotId" value={s.id} />
                <SubmitButton className={btnSmall} confirm="Déplacer votre réservation sur ce créneau ?">
                  Choisir
                </SubmitButton>
              </form>
            </Row>
          ))}
        </div>
      )}
    </div>
  );
}
