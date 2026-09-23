import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { bookSlotAction } from "@/actions/booking-actions";

const dateFormatter = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "2-digit",
  month: "long",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Africa/Brazzaville",
});

const BOOKING_STATUS_LABEL: Record<string, string> = {
  EN_ATTENTE_PAIEMENT: "En attente de paiement",
  PAYE: "Payé — prêt à voler",
  ANNULE: "Annulé",
  TERMINE: "Terminé",
};

export default async function ReservationPage() {
  const user = await getCurrentUser();

  const [openSlots, myBookings] = await Promise.all([
    prisma.slot.findMany({
      where: { status: "OUVERT", startsAt: { gt: new Date() } },
      orderBy: { startsAt: "asc" },
      include: { instructor: true },
      take: 30,
    }),
    prisma.booking.findMany({
      where: { userId: user!.id },
      include: { slot: true, flight: true },
      orderBy: { createdAt: "desc" },
    }),
  ]);

  return (
    <div className="space-y-10">
      <div>
        <h1 className="text-2xl font-bold">Réserver une heure de vol</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          Créneaux de 45 minutes sur Cessna 172, zone Brazzaville. Le GPU n&apos;est allumé que pour votre créneau.
        </p>
      </div>

      {myBookings.length > 0 && (
        <section className="space-y-3">
          <h2 className="font-semibold">Mes réservations</h2>
          <div className="space-y-2">
            {myBookings.map((b) => (
              <Link
                key={b.id}
                href={`/eleve/reservation/${b.id}`}
                className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm hover:border-blue-600 dark:border-white/10"
              >
                <span>{dateFormatter.format(b.slot.startsAt)}</span>
                <span className="text-black/60 dark:text-white/60">{BOOKING_STATUS_LABEL[b.status]}</span>
              </Link>
            ))}
          </div>
        </section>
      )}

      <section className="space-y-3">
        <h2 className="font-semibold">Créneaux disponibles</h2>
        {openSlots.length === 0 ? (
          <p className="text-sm text-black/60 dark:text-white/60">
            Aucun créneau disponible pour le moment. Revenez bientôt.
          </p>
        ) : (
          <div className="grid gap-2 sm:grid-cols-2">
            {openSlots.map((slot) => (
              <form
                key={slot.id}
                action={bookSlotAction}
                className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
              >
                <input type="hidden" name="slotId" value={slot.id} />
                <div>
                  <p>{dateFormatter.format(slot.startsAt)}</p>
                  {slot.instructor && (
                    <p className="text-xs text-black/50 dark:text-white/50">
                      Instructeur : {slot.instructor.name}
                    </p>
                  )}
                </div>
                <button
                  type="submit"
                  className="rounded-md bg-blue-600 px-3 py-1.5 text-white hover:bg-blue-700"
                >
                  Réserver
                </button>
              </form>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
