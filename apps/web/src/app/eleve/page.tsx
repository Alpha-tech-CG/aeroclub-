import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";

export default async function EleveDashboardPage() {
  const user = await getCurrentUser();

  const [modulesCount, stepsDone, upcomingBookings, lastFlight] = await Promise.all([
    prisma.module.count(),
    prisma.progressionStep.count({
      where: { userId: user!.id, status: { in: ["FAIT", "VALIDE_INSTRUCTEUR"] } },
    }),
    prisma.booking.findMany({
      where: { userId: user!.id, status: { in: ["EN_ATTENTE_PAIEMENT", "PAYE"] } },
      include: { slot: true },
      orderBy: { slot: { startsAt: "asc" } },
    }),
    prisma.flight.findFirst({
      where: { userId: user!.id, status: "TERMINE" },
      orderBy: { endedAt: "desc" },
    }),
  ]);

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold">Bonjour {user!.name.split(" ")[0]} 👋</h1>
        <p className="text-black/60 dark:text-white/60">Voici où vous en êtes dans votre parcours.</p>
      </div>

      <div className="grid gap-4 sm:grid-cols-3">
        <div className="rounded-lg border border-black/10 p-4 dark:border-white/10">
          <p className="text-xs uppercase text-black/50 dark:text-white/50">Théorie</p>
          <p className="mt-1 text-2xl font-semibold">
            {stepsDone}/{modulesCount}
          </p>
          <p className="text-sm text-black/60 dark:text-white/60">modules validés</p>
        </div>
        <div className="rounded-lg border border-black/10 p-4 dark:border-white/10">
          <p className="text-xs uppercase text-black/50 dark:text-white/50">Réservations en cours</p>
          <p className="mt-1 text-2xl font-semibold">{upcomingBookings.length}</p>
          <Link href="/eleve/reservation" className="text-sm text-blue-600 hover:underline">
            Voir mes créneaux
          </Link>
        </div>
        <div className="rounded-lg border border-black/10 p-4 dark:border-white/10">
          <p className="text-xs uppercase text-black/50 dark:text-white/50">Dernier vol</p>
          {lastFlight ? (
            <Link href={`/eleve/vol/${lastFlight.id}/debriefing`} className="text-sm text-blue-600 hover:underline">
              Voir le débriefing
            </Link>
          ) : (
            <p className="text-sm text-black/60 dark:text-white/60">Aucun vol encore effectué</p>
          )}
        </div>
      </div>

      <div className="flex flex-wrap gap-3">
        <Link href="/eleve/cours" className="rounded-md bg-blue-600 px-4 py-2 text-sm text-white hover:bg-blue-700">
          Reprendre les cours
        </Link>
        <Link
          href="/eleve/reservation"
          className="rounded-md border border-black/10 px-4 py-2 text-sm hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
        >
          Réserver un créneau de vol
        </Link>
      </div>
    </div>
  );
}
