"use server";

import { redirect } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { getCurrentUser, requireRole } from "@/lib/auth";
import type { TelemetryPoint } from "@/lib/flight-simulation";
import { ingestTelemetry, liveFlightState } from "@/lib/telemetry-ingest";
import { allocateSession, sessionReadiness, viewerControlUrl, viewerStreamUrl } from "@/lib/orchestrator";
import { finalizeFlight } from "@/lib/flight-finalize";
import { flightWindow } from "@/lib/booking-rules";
import { exerciseEligibility } from "@/lib/course-rules";
import { logActivity, notify } from "@/lib/activity";
import { DEFAULT_RUNWAY, exerciseLabel, weatherLabel } from "@/lib/referentiel";

/**
 * « Voler » : demande une session simulateur.
 *
 * L'orchestrateur attribue une instance GPU (en l'allumant si besoin), puis la
 * page de vol suit la préparation : allumage, lancement du conteneur FlightGear +
 * Selkies-GStreamer, signal « prêt » du pont (CONTEXTE_ARCHITECTURE.md §5.2).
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
  if (!(await exerciseEligibility(user.id, booking.exercise)).ok) redirect("/eleve/vols?erreur=qcm_requis");

  const flight = await prisma.flight.create({
    data: {
      bookingId,
      userId: user.id,
      exercise: booking.exercise,
      instructorId: booking.slot.instructorId,
      weather: weatherLabel(booking.slot.weather),
      runway: `FCBB piste ${booking.slot.runway ?? DEFAULT_RUNWAY}`,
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

/** État de préparation ; une fois prête, fournit les URL du flux et des commandes (modes docker/ovh). */
export async function getPreparationStatusAction(flightId: string) {
  const flight = await ownFlight(flightId);
  if (!flight) return { stage: "ERREUR" as const, streamUrl: null, controlUrl: null };
  const stage = flight.status === "PREPARATION" ? await sessionReadiness(flight.id) : ("PRETE" as const);
  if (stage !== "PRETE") return { stage, streamUrl: null, controlUrl: null };
  const fresh = await prisma.flight.findUniqueOrThrow({ where: { id: flightId } });
  return { stage, streamUrl: viewerStreamUrl(fresh, "ELEVE"), controlUrl: viewerControlUrl(fresh) };
}

export async function beginFlightAction(flightId: string, controlMode: string, assisted: boolean) {
  const flight = await ownFlight(flightId);
  if (!flight || flight.status !== "PREPARATION") return { ok: false };
  if ((await sessionReadiness(flight.id)) !== "PRETE") return { ok: false };
  const mode = ["JOYSTICK", "CLAVIER", "INCLINAISON"].includes(controlMode) ? controlMode : "CLAVIER";
  await prisma.flight.update({
    where: { id: flightId },
    data: { status: "EN_COURS", startedAt: new Date(), controlMode: mode, assisted },
  });
  await logActivity({ category: "VOL", action: "vol_demarre", userId: flight.userId, detail: `${flightId} (${mode})` });
  return { ok: true };
}

/**
 * Mode démo : lot de télémétrie produit par le modèle de vol du navigateur
 * (toutes les ~2 s), puis état du vol en retour. En mode docker/ovh, la
 * télémétrie arrive directement du pont FlightGear (route /api/sim/…) et la
 * page appelle cette action avec un lot vide pour suivre l'état du vol.
 */
export async function pushTelemetryAction(flightId: string, batch: TelemetryPoint[]) {
  const flight = await ownFlight(flightId);
  if (!flight) return null;
  if (flight.status === "EN_COURS" && Array.isArray(batch) && batch.length > 0 && !flight.streamUrl) {
    await ingestTelemetry(flightId, batch);
  }
  return liveFlightState(flightId);
}

export async function endFlightAction(formData: FormData) {
  const flightId = String(formData.get("flightId"));
  const reason = String(formData.get("reason") ?? "ELEVE") === "FIN_CRENEAU" ? "FIN_CRENEAU" : "ELEVE";
  const flight = await ownFlight(flightId);
  if (!flight) redirect("/eleve/vols");
  await finalizeFlight(flightId, reason);
  redirect(`/eleve/vol/${flightId}/debriefing`);
}
