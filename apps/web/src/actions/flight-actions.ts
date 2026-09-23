"use server";

import { redirect } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { getCurrentUser } from "@/lib/auth";
import { generateDebriefText, generateSyntheticFlight } from "@/lib/flight-simulation";

/**
 * Démarre une session de vol.
 *
 * En production : l'orchestrateur allume l'instance GPU si besoin, lance un
 * conteneur FlightGear + Selkies-GStreamer dédié, et renvoie l'adresse
 * WebRTC (voir CONTEXTE_ARCHITECTURE.md §5.2). Ici, on crée directement
 * l'enregistrement de vol ; la page /eleve/vol/[id] affiche un cockpit de
 * démonstration à la place du flux vidéo réel.
 */
export async function startFlightAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const bookingId = String(formData.get("bookingId"));
  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { flight: true },
  });
  if (!booking || booking.userId !== user!.id || booking.status !== "PAYE") {
    redirect("/eleve/reservation");
  }

  if (booking!.flight) {
    redirect(`/eleve/vol/${booking!.flight.id}`);
  }

  const flight = await prisma.flight.create({
    data: {
      bookingId,
      userId: user!.id,
      status: "EN_COURS",
      startedAt: new Date(),
    },
  });

  redirect(`/eleve/vol/${flight.id}`);
}

export async function endFlightAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const flightId = String(formData.get("flightId"));
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight || flight.userId !== user!.id) redirect("/eleve/reservation");
  if (flight!.status === "TERMINE") redirect(`/eleve/vol/${flightId}/debriefing`);

  const { telemetry, alerts } = generateSyntheticFlight(flight!.createdAt.getTime());
  const debriefText = generateDebriefText(alerts);

  await prisma.$transaction([
    prisma.telemetrySample.createMany({
      data: telemetry.map((p) => ({ flightId: flightId, ...p })),
    }),
    prisma.alertEvent.createMany({
      data: alerts.map((a) => ({ flightId: flightId, ...a })),
    }),
    prisma.debriefNote.create({
      data: {
        flightId: flightId,
        authorType: "IA",
        content: debriefText,
      },
    }),
    prisma.flight.update({
      where: { id: flightId },
      data: { status: "TERMINE", endedAt: new Date() },
    }),
    prisma.booking.update({
      where: { id: flight!.bookingId },
      data: { status: "TERMINE" },
    }),
  ]);

  redirect(`/eleve/vol/${flightId}/debriefing`);
}
