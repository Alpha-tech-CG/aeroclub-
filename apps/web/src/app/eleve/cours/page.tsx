import { getCurrentUser } from "@/lib/auth";
import { studentProgress } from "@/lib/progress";
import { getSetting } from "@/lib/settings";
import Icon from "@/components/Icon";
import ModuleCard from "@/components/ModuleCard";
import { HeroCard, Stat } from "@/components/ui";

const PARCOURS = {
  PPL_LAPL: { title: "Modules de théorie PPL(A)", hint: "Programme officiel : chaque QCM réussi débloque le module suivant et compte pour votre progression." },
  LIBRE: { title: "Modules libres", hint: "Approfondissements en accès libre, hors parcours." },
} as const;

export default async function CoursListPage() {
  const user = (await getCurrentUser())!;
  const [progress, { ordreStrict }] = await Promise.all([studentProgress(user.id), getSetting("qcm")]);
  const scores = progress.modules.filter((m) => m.bestScore !== null).map((m) => m.bestScore as number);
  const qcmAvg = scores.length ? Math.round(scores.reduce((a, b) => a + b, 0) / scores.length) : null;

  return (
    <div className="space-y-8">
      <HeroCard className="student-courses-hero">
        <div className="flex flex-col justify-between gap-6 lg:flex-row lg:items-center">
          <div>
            <p className="mb-1 inline-flex items-center gap-2 text-xs font-semibold text-sky-400">
              <Icon name="book-2-bold" /> Théorie PPL/LAPL
            </p>
            <h1 className="text-2xl font-extrabold tracking-tight text-white sm:text-3xl">Mes cours</h1>
            <p className="mt-1 max-w-xl text-sm text-slate-400">
              Lisez le cours, téléchargez la fiche, puis validez vos connaissances par le QCM.
              {ordreStrict && " Les modules se débloquent dans l'ordre."}
            </p>
          </div>
          <div className="grid grid-cols-3 gap-3 lg:w-[30rem]">
            <Stat label="Modules" value={`${progress.modulesDone}/${progress.modulesTotal}`} icon="book-2-bold" tone="blue" progress={(progress.modulesDone / Math.max(1, progress.modulesTotal)) * 100} />
            <Stat label="QCM réussis" value={`${progress.quizPassed}/${progress.quizTotal}`} icon="check-circle-bold" tone="green" progress={(progress.quizPassed / Math.max(1, progress.quizTotal)) * 100} />
            <Stat label="Score moyen" value={qcmAvg === null ? "—" : `${qcmAvg}%`} icon="diploma-verified-bold" tone="amber" progress={qcmAvg ?? 0} />
          </div>
        </div>
      </HeroCard>

      {(["PPL_LAPL", "LIBRE"] as const).map((parcours) => {
        const rows = progress.modules.filter((m) => m.parcours === parcours);
        if (rows.length === 0) return null;
        const pct = parcours === "PPL_LAPL" ? progress.parcoursPct : progress.librePct;
        let locked = false;
        return (
          <section key={parcours} className="space-y-4">
            <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-end">
              <div>
                <h2 className="flex items-center gap-2.5 text-xl font-bold text-white">
                  <Icon name="book-2-bold" size={22} className="text-sky-400" /> {PARCOURS[parcours].title}
                </h2>
                <p className="text-xs text-slate-400">{PARCOURS[parcours].hint}</p>
              </div>
              <div className="flex items-center gap-3 sm:w-72">
                <div className="h-2 flex-1 overflow-hidden rounded-full bg-slate-900">
                  <div className="h-full rounded-full bg-gradient-to-r from-sky-600 to-sky-400" style={{ width: `${pct}%` }} />
                </div>
                <span className="font-mono text-sm font-bold text-sky-400">{pct}%</span>
              </div>
            </div>
            <div className="grid grid-cols-1 gap-5 md:grid-cols-2 xl:grid-cols-3">
              {rows.map((m, i) => {
                const isLocked = ordreStrict && locked;
                if (m.hasQuiz && !m.passed && m.status !== "VALIDE_INSTRUCTEUR") locked = true;
                return <ModuleCard key={m.id} m={m} index={i} locked={isLocked} />;
              })}
            </div>
          </section>
        );
      })}
    </div>
  );
}
