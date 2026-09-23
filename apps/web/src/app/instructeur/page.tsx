import Link from "next/link";
import { prisma } from "@/lib/prisma";

export default async function InstructeurDashboardPage() {
  const flights = await prisma.flight.findMany({
    where: { status: "TERMINE" },
    orderBy: { endedAt: "desc" },
    include: { user: true, alerts: true, debriefNotes: true },
    take: 50,
  });

  return (
    <div className="space-y-4">
      <h1 className="text-2xl font-bold">Vols terminés</h1>
      {flights.length === 0 ? (
        <p className="text-sm text-black/60 dark:text-white/60">Aucun vol terminé pour le moment.</p>
      ) : (
        <div className="space-y-2">
          {flights.map((f) => {
            const hasInstructorNote = f.debriefNotes.some((n) => n.authorType === "INSTRUCTEUR");
            return (
              <Link
                key={f.id}
                href={`/instructeur/vols/${f.id}`}
                className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm hover:border-blue-600 dark:border-white/10"
              >
                <div>
                  <p className="font-medium">{f.user.name}</p>
                  <p className="text-xs text-black/50 dark:text-white/50">
                    {f.endedAt &&
                      new Intl.DateTimeFormat("fr-FR", {
                        dateStyle: "medium",
                        timeStyle: "short",
                        timeZone: "Africa/Brazzaville",
                      }).format(f.endedAt)}
                  </p>
                </div>
                <div className="text-right text-xs text-black/50 dark:text-white/50">
                  <p>{f.alerts.length} alerte(s)</p>
                  <p>{hasInstructorNote ? "Débriefé" : "À débriefer"}</p>
                </div>
              </Link>
            );
          })}
        </div>
      )}
    </div>
  );
}
