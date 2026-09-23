import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { cancelBookingAction, payBookingAction } from "@/actions/booking-actions";
import { startFlightAction } from "@/actions/flight-actions";

const dateFormatter = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "2-digit",
  month: "long",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Africa/Brazzaville",
});

function formatFcfa(cents: number) {
  return new Intl.NumberFormat("fr-FR").format(Math.round(cents / 100)) + " FCFA";
}

export default async function BookingDetailPage({ params }: { params: Promise<{ bookingId: string }> }) {
  const user = await getCurrentUser();
  const { bookingId } = await params;

  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { slot: { include: { instructor: true } }, payment: true, flight: true },
  });
  if (!booking) notFound();
  if (booking!.userId !== user!.id) redirect("/eleve/reservation");

  return (
    <div className="max-w-xl space-y-6">
      <Link href="/eleve/reservation" className="text-sm text-blue-600 hover:underline">
        ← Mes réservations
      </Link>

      <div className="rounded-lg border border-black/10 p-5 dark:border-white/10">
        <h1 className="text-xl font-bold">{dateFormatter.format(booking!.slot.startsAt)}</h1>
        {booking!.slot.instructor && (
          <p className="text-sm text-black/60 dark:text-white/60">
            Instructeur assigné : {booking!.slot.instructor.name}
          </p>
        )}
        <p className="mt-2 text-sm">
          Tarif : <strong>{formatFcfa(booking!.priceCents)}</strong>
        </p>
      </div>

      {booking!.status === "EN_ATTENTE_PAIEMENT" && (
        <div className="space-y-3 rounded-lg border border-amber-500/30 bg-amber-500/5 p-5">
          <h2 className="font-semibold">Paiement mobile money</h2>
          <p className="text-sm text-black/70 dark:text-white/70">
            Démo MVP : le paiement est simulé et confirmé immédiatement. En production, une notification mobile
            money (MTN MoMo / Airtel Money) sera envoyée et le créneau ne sera confirmé qu&apos;après réception du
            paiement.
          </p>
          <div className="flex gap-3">
            <form action={payBookingAction}>
              <input type="hidden" name="bookingId" value={booking!.id} />
              <button
                type="submit"
                className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
              >
                Payer {formatFcfa(booking!.priceCents)}
              </button>
            </form>
            <form action={cancelBookingAction}>
              <input type="hidden" name="bookingId" value={booking!.id} />
              <button
                type="submit"
                className="rounded-md border border-black/10 px-4 py-2 text-sm hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
              >
                Annuler
              </button>
            </form>
          </div>
        </div>
      )}

      {booking!.status === "PAYE" && !booking!.flight && (
        <div className="space-y-3 rounded-lg border border-green-500/30 bg-green-500/5 p-5">
          <h2 className="font-semibold">Paiement confirmé</h2>
          <p className="text-sm text-black/70 dark:text-white/70">
            Vous pouvez démarrer votre session dès que vous êtes prêt. En production, cette étape allume
            l&apos;instance GPU et lance votre conteneur simulateur (délai attendu : moins de 30 s).
          </p>
          <form action={startFlightAction}>
            <input type="hidden" name="bookingId" value={booking!.id} />
            <button
              type="submit"
              className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
            >
              Démarrer le vol
            </button>
          </form>
        </div>
      )}

      {booking!.flight && (
        <div className="rounded-lg border border-black/10 p-5 dark:border-white/10">
          <h2 className="font-semibold">Session de vol</h2>
          <Link
            href={
              booking!.flight.status === "TERMINE"
                ? `/eleve/vol/${booking!.flight.id}/debriefing`
                : `/eleve/vol/${booking!.flight.id}`
            }
            className="mt-2 inline-block text-sm text-blue-600 hover:underline"
          >
            {booking!.flight.status === "TERMINE" ? "Voir le débriefing" : "Rejoindre le cockpit"}
          </Link>
        </div>
      )}
    </div>
  );
}
