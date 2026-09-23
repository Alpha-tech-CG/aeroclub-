import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";

const SEVERITY_COLOR: Record<string, string> = {
  DANGER: "border-red-500/30 bg-red-500/5 text-red-600",
  ATTENTION: "border-amber-500/30 bg-amber-500/5 text-amber-600",
  INFO: "border-blue-500/30 bg-blue-500/5 text-blue-600",
};

export default async function DebriefingPage({ params }: { params: Promise<{ flightId: string }> }) {
  const user = await getCurrentUser();
  const { flightId } = await params;

  const flight = await prisma.flight.findUnique({
    where: { id: flightId },
    include: {
      telemetry: { orderBy: { t: "asc" } },
      alerts: { orderBy: { t: "asc" } },
      debriefNotes: { orderBy: { createdAt: "asc" }, include: { author: true } },
      instructor: true,
    },
  });
  if (!flight) notFound();
  if (flight!.userId !== user!.id) redirect("/eleve/reservation");
  if (flight!.status !== "TERMINE") redirect(`/eleve/vol/${flightId}`);

  const altitudes = flight!.telemetry.map((t) => t.altitudeFt);
  const speeds = flight!.telemetry.map((t) => t.iasKt);
  const durationS = flight!.telemetry.at(-1)?.t ?? 0;

  const stats = [
    { label: "Durée", value: `${Math.round(durationS / 60)} min` },
    { label: "Altitude max", value: `${Math.max(0, ...altitudes).toFixed(0)} ft` },
    { label: "Vitesse max", value: `${Math.max(0, ...speeds).toFixed(0)} kt` },
    { label: "Alertes", value: `${flight!.alerts.length}` },
  ];

  const aiNote = flight!.debriefNotes.find((n) => n.authorType === "IA");
  const instructorNotes = flight!.debriefNotes.filter((n) => n.authorType === "INSTRUCTEUR");

  return (
    <div className="mx-auto max-w-3xl space-y-8 px-4 py-8">
      <div>
        <Link href="/eleve" className="text-sm text-blue-600 hover:underline">
          ← Tableau de bord
        </Link>
        <h1 className="mt-2 text-2xl font-bold">Débriefing de vol</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {flight!.aircraft} · terminé le{" "}
          {flight!.endedAt &&
            new Intl.DateTimeFormat("fr-FR", { dateStyle: "long", timeStyle: "short", timeZone: "Africa/Brazzaville" }).format(
              flight!.endedAt
            )}
        </p>
      </div>

      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        {stats.map((s) => (
          <div key={s.label} className="rounded-lg border border-black/10 p-4 text-center dark:border-white/10">
            <p className="text-xs uppercase text-black/50 dark:text-white/50">{s.label}</p>
            <p className="mt-1 text-xl font-semibold">{s.value}</p>
          </div>
        ))}
      </div>

      {aiNote && (
        <section className="space-y-2">
          <h2 className="font-semibold">Débriefing de l&apos;IA instructeur</h2>
          <div className="whitespace-pre-line rounded-lg border border-blue-500/30 bg-blue-500/5 p-4 text-sm">
            {aiNote.content}
          </div>
        </section>
      )}

      {flight!.alerts.length > 0 && (
        <section className="space-y-2">
          <h2 className="font-semibold">Alertes détectées pendant le vol</h2>
          <div className="space-y-2">
            {flight!.alerts.map((a) => (
              <div key={a.id} className={`rounded-md border px-3 py-2 text-sm ${SEVERITY_COLOR[a.severity]}`}>
                <span className="font-mono text-xs opacity-70">
                  t+{Math.round(a.t)}s · {a.type}
                </span>
                <p>{a.message}</p>
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="space-y-2">
        <h2 className="font-semibold">
          Notes de l&apos;instructeur {flight!.instructor ? `(${flight!.instructor.name})` : ""}
        </h2>
        {instructorNotes.length === 0 ? (
          <p className="text-sm text-black/60 dark:text-white/60">
            Pas encore de note d&apos;instructeur pour ce vol.
          </p>
        ) : (
          <div className="space-y-2">
            {instructorNotes.map((n) => (
              <div key={n.id} className="rounded-md border border-black/10 p-3 text-sm dark:border-white/10">
                {n.content}
              </div>
            ))}
          </div>
        )}
      </section>

      <Link
        href="/eleve/progression"
        className="inline-block rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
      >
        Voir ma fiche de progression
      </Link>
    </div>
  );
}
