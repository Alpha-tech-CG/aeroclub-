import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { studentProgress } from "@/lib/progress";
import { getSetting } from "@/lib/settings";
import { PROGRESSION_STATUS } from "@/lib/labels";
import { Badge, Section } from "@/components/ui";

const PARCOURS_LABEL: Record<string, string> = { PPL_LAPL: "Parcours PPL/LAPL", LIBRE: "Modules libres" };

export default async function CoursListPage() {
  const user = (await getCurrentUser())!;
  const [progress, { ordreStrict }] = await Promise.all([studentProgress(user.id), getSetting("qcm")]);

  return (
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold">Cours de théorie</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {progress.modulesDone}/{progress.modulesTotal} modules complétés · {progress.quizPassed}/{progress.quizTotal} QCM réussis
          {ordreStrict && " · les modules se débloquent dans l'ordre"}
        </p>
      </div>

      {(["PPL_LAPL", "LIBRE"] as const).map((parcours) => {
        const rows = progress.modules.filter((m) => m.parcours === parcours);
        if (rows.length === 0) return null;
        const pct = parcours === "PPL_LAPL" ? progress.parcoursPct : progress.librePct;
        let locked = false;
        return (
          <Section key={parcours} title={`${PARCOURS_LABEL[parcours]} — ${pct} %`}>
            <div className="h-2 rounded bg-black/10 dark:bg-white/10">
              <div className="h-2 rounded bg-blue-600" style={{ width: `${pct}%` }} />
            </div>
            <div className="grid gap-3">
              {rows.map((mod, i) => {
                const isLocked = ordreStrict && locked;
                if (mod.hasQuiz && !mod.passed && mod.status !== "VALIDE_INSTRUCTEUR") locked = true;
                const status = PROGRESSION_STATUS[mod.status];
                const body = (
                  <>
                    <div>
                      <h2 className="font-semibold">
                        {i + 1}. {mod.title}
                      </h2>
                      <p className="text-xs text-black/50 dark:text-white/50">
                        {mod.hasQuiz
                          ? mod.attempts > 0
                            ? `QCM : meilleur score ${mod.bestScore} % (${mod.attempts} tentative(s))`
                            : "QCM non tenté"
                          : "Pas de QCM"}
                      </p>
                    </div>
                    {isLocked ? <Badge>🔒 Verrouillé</Badge> : <Badge tone={status.tone}>{status.label}</Badge>}
                  </>
                );
                return isLocked ? (
                  <div
                    key={mod.id}
                    className="flex items-center justify-between gap-3 rounded-lg border border-black/10 p-4 opacity-60 dark:border-white/10"
                  >
                    {body}
                  </div>
                ) : (
                  <Link
                    key={mod.id}
                    href={`/eleve/cours/${mod.slug}`}
                    className="flex items-center justify-between gap-3 rounded-lg border border-black/10 p-4 hover:border-blue-600 dark:border-white/10"
                  >
                    {body}
                  </Link>
                );
              })}
            </div>
          </Section>
        );
      })}
    </div>
  );
}
