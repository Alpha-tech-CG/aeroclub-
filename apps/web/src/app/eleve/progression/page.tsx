import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";

const STATUS_LABEL: Record<string, string> = {
  NON_COMMENCE: "Non commencé",
  EN_COURS: "En cours",
  FAIT: "QCM réussi",
  VALIDE_INSTRUCTEUR: "Validé par un instructeur",
};

const STATUS_COLOR: Record<string, string> = {
  NON_COMMENCE: "bg-black/10 text-black/60 dark:bg-white/10 dark:text-white/60",
  EN_COURS: "bg-amber-500/15 text-amber-600",
  FAIT: "bg-blue-500/15 text-blue-600",
  VALIDE_INSTRUCTEUR: "bg-green-500/15 text-green-600",
};

export default async function ProgressionPage() {
  const user = await getCurrentUser();

  const [modules, steps, flights] = await Promise.all([
    prisma.module.findMany({ orderBy: { order: "asc" } }),
    prisma.progressionStep.findMany({ where: { userId: user!.id } }),
    prisma.flight.findMany({
      where: { userId: user!.id, status: "TERMINE" },
      orderBy: { endedAt: "desc" },
      include: { alerts: true },
    }),
  ]);

  const stepByKey = new Map(steps.map((s) => [s.stepKey, s]));

  return (
    <div className="space-y-10">
      <div>
        <h1 className="text-2xl font-bold">Fiche de progression</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          Seul un instructeur humain qualifié peut valider une étape officiellement.
        </p>
      </div>

      <section className="space-y-3">
        <h2 className="font-semibold">Modules de théorie</h2>
        <div className="space-y-2">
          {modules.map((mod) => {
            const status = stepByKey.get(mod.slug)?.status ?? "NON_COMMENCE";
            return (
              <div
                key={mod.id}
                className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
              >
                <span>{mod.title}</span>
                <span className={`rounded-full px-3 py-1 text-xs font-medium ${STATUS_COLOR[status]}`}>
                  {STATUS_LABEL[status]}
                </span>
              </div>
            );
          })}
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="font-semibold">Historique des vols</h2>
        {flights.length === 0 ? (
          <p className="text-sm text-black/60 dark:text-white/60">Aucun vol terminé pour le moment.</p>
        ) : (
          <div className="space-y-2">
            {flights.map((f) => (
              <div
                key={f.id}
                className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
              >
                <span>
                  {f.endedAt &&
                    new Intl.DateTimeFormat("fr-FR", { dateStyle: "medium", timeZone: "Africa/Brazzaville" }).format(
                      f.endedAt
                    )}
                </span>
                <span className="text-black/60 dark:text-white/60">{f.alerts.length} alerte(s)</span>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
