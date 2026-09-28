"use server";

import { redirect } from "next/navigation";
import { z } from "zod";
import { prisma } from "@/lib/prisma";
import { getCurrentUser, requireRole } from "@/lib/auth";
import { AlertTracker, evaluateRules, type RuleAlert, type TelemetryPoint } from "@/lib/flight-simulation";
import { allocateSession, sessionReadiness } from "@/lib/orchestrator";
import { finalizeFlight } from "@/lib/flight-finalize";
import { flightWindow } from "@/lib/booking-rules";
import { logActivity, notify } from "@/lib/activity";
import { exerciseLabel } from "@/lib/referentiel";

/**
 * « Voler » : demande une session simulateur.
 *
 * En production : l'orchestrateur allume l'instance GPU si besoin, lance un
 * conteneur FlightGear + Selkies-GStreamer dédié et renvoie l'adresse
 * WebRTC (CONTEXTE_ARCHITECTURE.md §5.2). Ici l'orchestrateur est un bouchon
 * qui applique les règles d'allocation sans allumer de machine.
 */
export async function startFlightAction(formData: FormData) {
  const user = await requireRole("ELEVE");

  const bookingId = String(formData.get("bookingId"));
  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { flight: true, slot: true },
  });
  if (!booking || booking.userId !== user.id || (booking.status !== "PAYE" && booking.status !== "TERMINE")) {
    redirect("/eleve/vols?erreur=reservation_non_payee");
  }
  if (booking.flight) redirect(`/eleve/vol/${booking.flight.id}`);

  const slotWindow = await flightWindow(booking.slot);
  if (!slotWindow.open) redirect("/eleve/vols?erreur=hors_creneau");

  const flight = await prisma.flight.create({
    data: {
      bookingId,
      userId: user.id,
      exercise: booking.exercise,
      instructorId: booking.slot.instructorId,
      status: "PREPARATION",
      preparingAt: new Date(),
    },
  });
  await allocateSession(flight);
  await logActivity({ category: "VOL", action: "session_demandee", userId: user.id, detail: flight.id });

  if (booking.slot.instructorId) {
    await notify(booking.slot.instructorId, {
      title: "Vol en cours",
      body: `${user.name} démarre son vol (${exerciseLabel(booking.exercise)}). Vous pouvez le rejoindre.`,
      link: `/instructeur/live/${flight.id}`,
    });
  }
  redirect(`/eleve/vol/${flight.id}`);
}

async function ownFlight(flightId: string) {
  const user = await getCurrentUser();
  if (!user) return null;
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight || flight.userId !== user.id) return null;
  return flight;
}

export async function getPreparationStatusAction(flightId: string) {
  const flight = await ownFlight(flightId);
  if (!flight) return { stage: "ERREUR" as const };
  if (flight.status !== "PREPARATION") return { stage: "PRETE" as const };
  return { stage: await sessionReadiness(flight) };
}

export async function beginFlightAction(flightId: string, controlMode: string, assisted: boolean) {
  const flight = await ownFlight(flightId);
  if (!flight || flight.status !== "PREPARATION") return { ok: false };
  if ((await sessionReadiness(flight)) !== "PRETE") return { ok: false };
  const mode = ["JOYSTICK", "CLAVIER", "INCLINAISON"].includes(controlMode) ? controlMode : "CLAVIER";
  await prisma.flight.update({
    where: { id: flightId },
    data: { status: "EN_COURS", startedAt: new Date(), controlMode: mode, assisted },
  });
  await logActivity({ category: "VOL", action: "vol_demarre", userId: flight.userId, detail: `${flightId} (${mode})` });
  return { ok: true };
}

const sampleSchema = z.object({
  t: z.number().min(0).max(4 * 3600),
  lat: z.number(),
  lon: z.number(),
  altitudeFt: z.number(),
  iasKt: z.number(),
  headingDeg: z.number(),
  pitchDeg: z.number(),
  rollDeg: z.number(),
  aoaDeg: z.number(),
  vsFpm: z.number(),
  rpm: z.number(),
  throttle: z.number(),
  flaps: z.number(),
  mixture: z.number(),
  elevator: z.number(),
  aileron: z.number(),
  rudder: z.number(),
  brakes: z.number(),
  phase: z.string().max(20),
});

/**
 * Réception d'un lot de télémétrie (toutes les ~2 s) + état du vol en retour.
 *
 * Le moteur de règles tourne ici aussi, côté serveur : ce sont ces alertes
 * (horodatées, avec position et paramètres) qui sont enregistrées pour le
 * débriefing, comme le ferait le service IA instructeur en production.
 */
export async function pushTelemetryAction(flightId: string, batch: TelemetryPoint[]) {
  const flight = await ownFlight(flightId);
  if (!flight) {
    return { status: "INCONNU", instructorControl: false, instructorMode: "OBSERVATION", instructorName: null, comments: [] as Array<{ id: string; content: string; t: number | null }> };
  }

  if (flight.status === "EN_COURS" && Array.isArray(batch) && batch.length > 0) {
    const parsed = z.array(sampleSchema).max(300).safeParse(batch);
    if (parsed.success) {
      const samples = parsed.data;
      const [lastSample, recentAlerts] = await Promise.all([
        prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" } }),
        prisma.alertEvent.findMany({ where: { flightId, t: { gte: samples[0].t - 30 } }, orderBy: { t: "asc" } }),
      ]);
      const tracker = new AlertTracker();
      for (const a of recentAlerts) tracker.seed(a.type, a.t, a.severity);

      const fresh = samples.filter((s) => !lastSample || s.t > lastSample.t);
      const alerts: RuleAlert[] = [];
      let prev: TelemetryPoint | undefined = lastSample ?? undefined;
      for (const s of fresh) {
        alerts.push(...tracker.filter(evaluateRules(s, prev)));
        prev = s;
      }
      if (fresh.length > 0) {
        await prisma.$transaction([
          prisma.telemetrySample.createMany({ data: fresh.map((s) => ({ flightId, ...s })) }),
          prisma.alertEvent.createMany({ data: alerts.map((a) => ({ flightId, ...a })) }),
        ]);
      }
    }
  }

  const [current, comments] = await Promise.all([
    prisma.flight.findUnique({
      where: { id: flightId },
      select: { status: true, instructorControl: true, instructorMode: true, instructorJoinedAt: true, instructor: { select: { name: true } } },
    }),
    prisma.debriefNote.findMany({
      where: { flightId, authorType: "INSTRUCTEUR", category: "MARQUEUR" },
      orderBy: { createdAt: "desc" },
      take: 5,
      select: { id: true, content: true, t: true },
    }),
  ]);
  return {
    status: (current?.status ?? "INCONNU") as string,
    instructorControl: current?.instructorControl ?? false,
    instructorMode: current?.instructorMode ?? "OBSERVATION",
    instructorName: current?.instructorJoinedAt ? (current.instructor?.name ?? null) : null,
    comments,
  };
}

export async function endFlightAction(formData: FormData) {
  const flightId = String(formData.get("flightId"));
  const reason = String(formData.get("reason") ?? "ELEVE") === "FIN_CRENEAU" ? "FIN_CRENEAU" : "ELEVE";
  const flight = await ownFlight(flightId);
  if (!flight) redirect("/eleve/vols");
  await finalizeFlight(flightId, reason);
  redirect(`/eleve/vol/${flightId}/debriefing`);
}
