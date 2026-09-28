import "server-only";
import { createHash, timingSafeEqual } from "node:crypto";
import { prisma } from "@/lib/prisma";

/** Authentifie le pont d'un conteneur de session (en-tête Authorization: Bearer <jeton>). */
export async function bridgeFlight(request: Request, flightId: string) {
  const token = request.headers.get("authorization")?.replace(/^Bearer\s+/i, "") ?? "";
  if (!token) return null;
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight?.bridgeTokenHash) return null;
  const given = Buffer.from(createHash("sha256").update(token).digest("hex"));
  const expected = Buffer.from(flight.bridgeTokenHash);
  return given.length === expected.length && timingSafeEqual(given, expected) ? flight : null;
}
