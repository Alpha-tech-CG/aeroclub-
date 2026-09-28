import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { flightWindow } from "@/lib/booking-rules";
import { EXERCISES, exerciseLabel, type ExerciseKey } from "@/lib/referentiel";
import { toTelemetryPoint } from "@/lib/telemetry";
import { simMode, viewerControlUrl, viewerStreamUrl } from "@/lib/orchestrator";
import { iceServersFor } from "@/lib/webrtc";
import FlightSession from "@/components/flight/FlightSession";

export default async function FlightPage({ params }: { params: Promise<{ flightId: string }> }) {
  const user = (await getCurrentUser())!;
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({ where: { id: flightId }, include: { booking: { include: { slot: true } }, instructor: { select: { name: true } } } });
  if (!flight) notFound();
  if (flight.userId !== user.id) redirect("/eleve/vols");
  if (flight.status === "TERMINE" || flight.status === "ANNULE") redirect(`/eleve/vol/${flightId}/debriefing`);

  const last = flight.status === "EN_COURS" ? await prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" } }) : null;
  const slotWindow = await flightWindow(flight.booking.slot);

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-bold">{flight.status === "EN_COURS" ? "Vol en cours" : "Préparation du vol"}</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {flight.aircraft} · {flight.runway} · {flight.weather}. Le moteur de règles de l&apos;IA instructeur surveille votre vol en continu.
        </p>
      </div>
      <FlightSession
        flightId={flight.id}
        initialStatus={flight.status === "EN_COURS" ? "EN_COURS" : "PREPARATION"}
        exercise={flight.exercise}
        exerciseLabel={exerciseLabel(flight.exercise)}
        exerciseConsigne={EXERCISES[flight.exercise as ExerciseKey]?.consigne ?? ""}
        conditions={`${flight.weather} · ${flight.runway}`}
        slotEndsAt={flight.booking.slot.endsAt.toISOString()}
        // Fin automatique à la fin du créneau, sauf en mode démo « vol hors créneau »
        autoEnd={slotWindow.inWindow}
        lastSample={last ? toTelemetryPoint(last) : null}
        savedControlMode={flight.controlMode}
        assisted={flight.assisted}
        demoMode={simMode() === "demo"}
        stream={flight.status === "EN_COURS" && flight.streamUrl ? { streamUrl: viewerStreamUrl(flight, "ELEVE")!, controlUrl: viewerControlUrl(flight) } : null}
        iceServers={iceServersFor(user.id)}
        instructorName={flight.instructor?.name ?? null}
      />
    </div>
  );
}
