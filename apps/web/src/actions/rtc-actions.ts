"use server";

import { prisma } from "@/lib/prisma";
import { getCurrentUser } from "@/lib/auth";

/**
 * Signalisation WebRTC de l'audio instructeur ↔ élève pendant un vol.
 * Les messages (offre, réponse, candidats ICE, fin d'appel) transitent par la
 * base ; l'audio lui-même circule en pair-à-pair (ou via le serveur TURN).
 */

type Role = "ELEVE" | "INSTRUCTEUR";
const KINDS = ["offer", "answer", "candidate", "bye"];

async function roleIn(flightId: string): Promise<Role | null> {
  const user = await getCurrentUser();
  if (!user) return null;
  const flight = await prisma.flight.findUnique({ where: { id: flightId }, select: { userId: true, instructorId: true, status: true } });
  if (!flight || (flight.status !== "EN_COURS" && flight.status !== "PREPARATION")) return null;
  if (flight.userId === user.id) return "ELEVE";
  if (user.role === "INSTRUCTEUR" && flight.instructorId === user.id) return "INSTRUCTEUR";
  return null;
}

export async function sendSignalAction(flightId: string, kind: string, payload: string) {
  const role = await roleIn(flightId);
  if (!role || !KINDS.includes(kind) || payload.length > 20_000) return { ok: false };
  if (kind === "offer") {
    // Nouvel appel : on efface la signalisation précédente de ce vol
    await prisma.rtcSignal.deleteMany({ where: { flightId } });
  }
  await prisma.rtcSignal.create({ data: { flightId, fromRole: role, kind, payload } });
  return { ok: true };
}

/** Messages de l'autre participant postérieurs à `since` (ISO). */
export async function pollSignalsAction(flightId: string, since: string | null) {
  const role = await roleIn(flightId);
  if (!role) return { ok: false as const, signals: [] };
  const signals = await prisma.rtcSignal.findMany({
    where: { flightId, fromRole: { not: role }, ...(since ? { createdAt: { gt: new Date(since) } } : {}) },
    orderBy: { createdAt: "asc" },
    take: 100,
  });
  return {
    ok: true as const,
    signals: signals.map((s) => ({ id: s.id, kind: s.kind, payload: s.payload, createdAt: s.createdAt.toISOString() })),
  };
}
