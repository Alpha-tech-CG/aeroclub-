import "server-only";
import { prisma } from "@/lib/prisma";
import { generateSyntheticFlight } from "@/lib/flight-simulation";
import { buildAiReport, reportToText } from "@/lib/debrief";
import { releaseSession } from "@/lib/orchestrator";
import { logActivity, notify } from "@/lib/activity";
import { exerciseLabel } from "@/lib/referentiel";

const MIN_REAL_SAMPLES = 10;

/**
 * Clôture d'un vol (par l'élève, l'instructeur ou la fin du créneau) :
 * arrêt de la session simulateur, débriefing IA structuré, notifications.
 *
 * Si le vol n'a presque pas produit de télémétrie (élève sans commandes,
 * démo rapide), un tour de piste synthétique est enregistré à la place
 * pour que le débriefing reste démontrable — c'est signalé dans le rapport.
 */
export async function finalizeFlight(flightId: string, endedBy: "ELEVE" | "INSTRUCTEUR" | "FIN_CRENEAU") {
  const flight = await prisma.flight.findUnique({
    where: { id: flightId },
    include: { booking: { include: { slot: true } }, user: true },
  });
  if (!flight || flight.status === "TERMINE" || flight.status === "ANNULE") return flight;

  let synthetic = false;
  const count = await prisma.telemetrySample.count({ where: { flightId } });
  if (count < MIN_REAL_SAMPLES) {
    synthetic = true;
    const { telemetry, alerts } = generateSyntheticFlight(flight.createdAt.getTime());
    await prisma.$transaction([
      prisma.telemetrySample.deleteMany({ where: { flightId } }),
      prisma.alertEvent.deleteMany({ where: { flightId } }),
      prisma.telemetrySample.createMany({ data: telemetry.map((p) => ({ flightId, ...p })) }),
      prisma.alertEvent.createMany({ data: alerts.map((a) => ({ flightId, ...a })) }),
    ]);
  }

  const [telemetry, alerts, previousFlights] = await Promise.all([
    prisma.telemetrySample.findMany({ where: { flightId }, orderBy: { t: "asc" } }),
    prisma.alertEvent.findMany({ where: { flightId }, orderBy: { t: "asc" } }),
    prisma.flight.findMany({
      where: { userId: flight.userId, status: "TERMINE", id: { not: flightId } },
      orderBy: { endedAt: "desc" },
      take: 5,
      include: { alerts: { select: { type: true } } },
    }),
  ]);

  const report = buildAiReport({
    exercise: flight.exercise,
    weather: flight.weather,
    runway: flight.runway,
    telemetry,
    alerts,
    previous: previousFlights.map((f) => ({ alertTypes: [...new Set(f.alerts.map((a) => a.type))], alertCount: f.alerts.length })),
  });
  const text =
    (synthetic ? "(Vol de démonstration : télémétrie synthétique, aucune commande pilote reçue.)\n\n" : "") + reportToText(report);

  // Heures de vol = temps réellement volé : si la session a été abandonnée (onglet fermé,
  // coupure réseau) bien avant sa clôture, la fin du vol est calée sur la dernière télémétrie reçue.
  let now = new Date();
  const flownS = telemetry.at(-1)?.t ?? 0;
  if (!synthetic && flight.startedAt && now.getTime() - flight.startedAt.getTime() > (flownS + 600) * 1000) {
    now = new Date(flight.startedAt.getTime() + flownS * 1000);
  }
  await prisma.$transaction([
    prisma.debriefNote.create({ data: { flightId, authorType: "IA", content: text } }),
    prisma.flight.update({
      where: { id: flightId },
      data: { status: "TERMINE", endedAt: now, endedBy, aiReport: JSON.stringify(report), instructorControl: false, startedAt: flight.startedAt ?? now },
    }),
    prisma.booking.update({ where: { id: flight.bookingId }, data: { status: "TERMINE" } }),
    prisma.slot.update({ where: { id: flight.booking.slotId }, data: { status: "TERMINE" } }),
  ]);

  await releaseSession(flight);
  await prisma.rtcSignal.deleteMany({ where: { flightId } });
  await logActivity({ category: "VOL", action: "vol_termine", userId: flight.userId, detail: `${flightId} (${endedBy})` });

  await notify(flight.userId, {
    title: "Débriefing disponible",
    body: `Votre vol « ${exerciseLabel(flight.exercise)} » est terminé : consultez le débriefing de l'IA instructeur.`,
    link: `/eleve/vol/${flightId}/debriefing`,
  });
  const instructorId = flight.instructorId ?? flight.booking.slot.instructorId ?? flight.user.assignedInstructorId;
  if (instructorId) {
    await notify(instructorId, {
      title: "Vol à valider",
      body: `${flight.user.name} a terminé un vol (${exerciseLabel(flight.exercise)}, ${alerts.length} alerte(s)).`,
      link: `/instructeur/vols/${flightId}`,
    });
  }
  return flight;
}
