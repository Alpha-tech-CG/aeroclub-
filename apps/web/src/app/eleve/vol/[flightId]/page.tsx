import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { endFlightAction } from "@/actions/flight-actions";
import FlightCockpit from "@/components/FlightCockpit";

export default async function FlightPage({ params }: { params: Promise<{ flightId: string }> }) {
  const user = await getCurrentUser();
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight) notFound();
  if (flight!.userId !== user!.id) redirect("/eleve/reservation");
  if (flight!.status === "TERMINE") redirect(`/eleve/vol/${flightId}/debriefing`);

  return (
    <div className="mx-auto max-w-3xl space-y-6 px-4 py-8">
      <div>
        <h1 className="text-2xl font-bold">Vol en cours</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {flight!.aircraft} · zone Brazzaville. Le moteur de règles de l&apos;IA instructeur surveille votre vol en
          continu.
        </p>
      </div>

      <FlightCockpit startedAt={flight!.startedAt!.toISOString()} />

      <form action={endFlightAction} className="flex justify-end">
        <input type="hidden" name="flightId" value={flight!.id} />
        <button
          type="submit"
          className="rounded-md bg-red-600 px-5 py-2.5 text-sm font-medium text-white hover:bg-red-700"
        >
          Terminer le vol
        </button>
      </form>
    </div>
  );
}
