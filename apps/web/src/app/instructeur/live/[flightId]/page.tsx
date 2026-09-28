import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { exerciseLabel } from "@/lib/referentiel";
import { PageHeader } from "@/components/ui";
import LiveFlight from "@/components/LiveFlight";
import { viewerControlUrl, viewerStreamUrl } from "@/lib/orchestrator";
import { iceServersFor } from "@/lib/webrtc";

export default async function LiveFlightPage({ params }: { params: Promise<{ flightId: string }> }) {
  const me = (await getCurrentUser())!;
  const { flightId } = await params;
  const flight = await prisma.flight.findUnique({ where: { id: flightId }, include: { user: true } });
  if (!flight) notFound();
  if (flight.status === "TERMINE") redirect(`/instructeur/vols/${flightId}`);
  if (flight.instructorId !== me.id || !flight.instructorJoinedAt) redirect("/instructeur");

  return (
    <div className="space-y-4">
      <PageHeader
        title={`En vol avec ${flight.user.name}`}
        subtitle={`${exerciseLabel(flight.exercise)} · ${flight.aircraft} · ${flight.weather}`}
        back={{ href: "/instructeur", label: "Tableau de bord" }}
      />
      <LiveFlight
        flightId={flightId}
        studentName={flight.user.name}
        streamUrl={viewerStreamUrl(flight, "INSTRUCTEUR")}
        controlUrl={viewerControlUrl(flight, "INSTRUCTEUR")}
        iceServers={iceServersFor(me.id)}
      />
    </div>
  );
}
