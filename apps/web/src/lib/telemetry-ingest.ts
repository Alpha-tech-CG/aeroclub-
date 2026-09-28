import "server-only";
import { z } from "zod";
import { prisma } from "@/lib/prisma";
import { AlertTracker, detectPhase, evaluateRules, type RuleAlert, type TelemetryPoint } from "@/lib/flight-simulation";

/**
 * Ingestion de la télémétrie d'un vol (FDR) et moteur de règles côté serveur.
 *
 * Deux sources : le modèle de vol du navigateur (mode démo, action serveur) et
 * le pont du conteneur simulateur (mode docker/ovh, route /api/sim/…), qui lit
 * le property tree de FlightGear. Les alertes enregistrées ici font foi pour le
 * débriefing (horodatage, position, paramètres, phase).
 */

const n = z.number().finite();
export const sampleSchema = z.object({
  t: n.min(0).max(4 * 3600),
  lat: n,
  lon: n,
  altitudeFt: n,
  iasKt: n,
  headingDeg: n,
  pitchDeg: n,
  rollDeg: n,
  aoaDeg: n,
  vsFpm: n,
  rpm: n,
  throttle: n,
  flaps: n,
  mixture: n.default(1),
  elevator: n.default(0),
  aileron: n.default(0),
  rudder: n.default(0),
  brakes: n.default(0),
  phase: z.string().max(20).optional(),
});

export const batchSchema = z.array(sampleSchema).max(600);

export async function ingestTelemetry(flightId: string, raw: unknown) {
  const parsed = batchSchema.safeParse(raw);
  if (!parsed.success) return { stored: 0, alerts: 0, error: "format" as const };
  // La phase est calculée ici si la source ne la fournit pas (pont FlightGear)
  const samples: TelemetryPoint[] = parsed.data.map(({ phase, ...rest }) => ({ ...rest, phase: phase ?? detectPhase(rest) }));
  if (samples.length === 0) return { stored: 0, alerts: 0 };

  const [lastSample, recentAlerts] = await Promise.all([
    prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" } }),
    prisma.alertEvent.findMany({ where: { flightId, t: { gte: samples[0].t - 30 } }, orderBy: { t: "asc" } }),
  ]);
  const tracker = new AlertTracker();
  for (const a of recentAlerts) tracker.seed(a.type, a.t, a.severity);

  const fresh = samples.filter((s) => !lastSample || s.t > lastSample.t).sort((a, b) => a.t - b.t);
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
      prisma.flight.update({ where: { id: flightId }, data: { lastTelemetryAt: new Date() } }),
    ]);
  }
  return { stored: fresh.length, alerts: alerts.length };
}

/** État du vol renvoyé à l'élève (et au pont) après chaque lot de télémétrie. */
export async function liveFlightState(flightId: string) {
  const [current, comments, alerts, sample] = await Promise.all([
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
    prisma.alertEvent.findMany({ where: { flightId }, orderBy: { t: "desc" }, take: 10, select: { id: true, t: true, type: true, severity: true, message: true } }),
    prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" } }),
  ]);
  return {
    status: (current?.status ?? "INCONNU") as string,
    instructorControl: current?.instructorControl ?? false,
    instructorMode: current?.instructorMode ?? "OBSERVATION",
    instructorName: current?.instructorJoinedAt ? (current.instructor?.name ?? null) : null,
    comments,
    alerts,
    sample,
  };
}

export type LiveFlightState = Awaited<ReturnType<typeof liveFlightState>>;
