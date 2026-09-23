import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";

const STATUS_LABEL: Record<string, string> = {
  NON_COMMENCE: "À commencer",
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

export default async function CoursListPage() {
  const user = await getCurrentUser();
  const [modules, steps] = await Promise.all([
    prisma.module.findMany({ orderBy: { order: "asc" } }),
    prisma.progressionStep.findMany({ where: { userId: user!.id } }),
  ]);

  const stepByKey = new Map(steps.map((s) => [s.stepKey, s]));

  return (
    <div className="space-y-6">
      <h1 className="text-2xl font-bold">Cours de théorie</h1>
      <div className="grid gap-4">
        {modules.map((mod) => {
          const status = stepByKey.get(mod.slug)?.status ?? "NON_COMMENCE";
          return (
            <Link
              key={mod.id}
              href={`/eleve/cours/${mod.slug}`}
              className="flex items-center justify-between rounded-lg border border-black/10 p-4 hover:border-blue-600 dark:border-white/10"
            >
              <div>
                <h2 className="font-semibold">{mod.title}</h2>
                <p className="text-sm text-black/60 dark:text-white/60">{mod.summary}</p>
              </div>
              <span className={`rounded-full px-3 py-1 text-xs font-medium ${STATUS_COLOR[status]}`}>
                {STATUS_LABEL[status]}
              </span>
            </Link>
          );
        })}
      </div>
    </div>
  );
}
