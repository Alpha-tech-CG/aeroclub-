import { prisma } from "@/lib/prisma";
import { bridgeFlight } from "@/lib/sim/bridge-auth";
import { ingestTelemetry } from "@/lib/telemetry-ingest";

/**
 * Télémétrie envoyée par le pont FlightGear (lots d'environ 1 s, lecture du
 * property tree à 5 Hz) + métriques de l'instance. Réponse : consignes pour le
 * pont (fin de session, instructeur aux commandes → pilote automatique de stabilisation).
 */
export async function POST(request: Request, { params }: { params: Promise<{ flightId: string }> }) {
  const { flightId } = await params;
  const flight = await bridgeFlight(request, flightId);
  if (!flight) return Response.json({ erreur: "non autorisé" }, { status: 401 });

  let body: { samples?: unknown; metrics?: Record<string, number> };
  try {
    body = await request.json();
  } catch {
    return Response.json({ erreur: "JSON invalide" }, { status: 400 });
  }

  // La télémétrie n'est enregistrée qu'une fois le vol démarré par l'élève
  const result = flight.status === "EN_COURS" ? await ingestTelemetry(flightId, body.samples ?? []) : { stored: 0, alerts: 0 };

  if (body.metrics && flight.gpuInstanceId) {
    await prisma.gpuInstance.update({
      where: { id: flight.gpuInstanceId },
      data: { metrics: JSON.stringify(body.metrics), metricsAt: new Date() },
    });
  }

  return Response.json({
    ...result,
    status: flight.status,
    instructorControl: flight.instructorControl,
    stop: flight.status === "TERMINE" || flight.status === "ANNULE",
  });
}
