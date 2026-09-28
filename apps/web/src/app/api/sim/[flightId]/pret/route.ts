import { prisma } from "@/lib/prisma";
import { bridgeFlight } from "@/lib/sim/bridge-auth";
import { logActivity } from "@/lib/activity";

/** Le pont signale que FlightGear a chargé l'avion et le relief : la session est prête. */
export async function POST(request: Request, { params }: { params: Promise<{ flightId: string }> }) {
  const { flightId } = await params;
  const flight = await bridgeFlight(request, flightId);
  if (!flight) return Response.json({ erreur: "non autorisé" }, { status: 401 });
  if (!flight.simReadyAt) {
    await prisma.flight.update({ where: { id: flightId }, data: { simReadyAt: new Date() } });
    await logActivity({ category: "GPU", action: "simulateur_pret", detail: flightId });
  }
  return Response.json({ ok: true });
}
