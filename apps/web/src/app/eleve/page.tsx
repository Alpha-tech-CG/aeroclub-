import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { studentProgress } from "@/lib/progress";
import { fmtLongDateTime } from "@/lib/format";
import { exerciseLabel, skillLabel } from "@/lib/referentiel";
import Icon from "@/components/Icon";
import { StudentRadarPreview } from "@/components/StudentRadarGraph";
import { btnPrimary } from "@/components/ui";

function hm(seconds: number) {
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  return `${h}h${String(m).padStart(2, "0")}`;
}

function SectionHead({ title, href, action }: { title: string; href?: string; action?: string }) {
  return (
    <div className="mb-2 flex items-baseline justify-between gap-3">
      <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">{title}</h2>
      {href && (
        <Link href={href} className="text-xs font-medium text-teal-300 hover:underline">
          {action ?? "Tout voir"}
        </Link>
      )}
    </div>
  );
}

export default async function EleveDashboardPage() {
  const user = (await getCurrentUser())!;
  const now = new Date();

  const [p, next] = await Promise.all([
    studentProgress(user.id),
    prisma.booking.findFirst({
      where: { userId: user.id, status: "PAYE", slot: { endsAt: { gt: now } } },
      include: { slot: { include: { instructor: true, slotType: true } }, flight: true },
      orderBy: { slot: { startsAt: "asc" } },
    }),
  ]);

  const done = (status: string) => status === "FAIT" || status === "VALIDE_INSTRUCTEUR";
  const nextModule = p.modules.find((module) => !done(module.status));
  const initials = user.name
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((part) => part[0])
    .join("")
    .toUpperCase();
  const departIn = next ? next.slot.startsAt.getTime() - now.getTime() : 0;
  const departLabel =
    departIn <= 0
      ? "maintenant"
      : departIn < 86_400_000
        ? `${Math.floor(departIn / 3_600_000)}h ${String(Math.floor((departIn % 3_600_000) / 60_000)).padStart(2, "0")}m`
        : fmtLongDateTime.format(next!.slot.startsAt);
  const exerciseRows = Object.entries(p.flightsByExercise).sort((a, b) => b[1] - a[1]).slice(0, 4);

  return (
    <div className="space-y-6">
      <section className="overflow-hidden rounded-2xl border border-[#282f38] bg-[#1a1e24]">
        <div className="student-cover relative px-5 pb-5 pt-6 sm:px-8">
          <div className="relative z-10">
            <div className="flex flex-wrap items-center justify-between gap-x-8 gap-y-5">
              <div className="flex items-center gap-4">
                <div className="flex size-[68px] shrink-0 items-center justify-center rounded-2xl bg-[#00d0bf] text-xl font-black text-[#06231f] ring-4 ring-[#1a1e24]">
                  {initials || "APV"}
                </div>
                <div>
                  <p className="mb-1 text-[10px] font-semibold uppercase tracking-wide text-teal-200">Espace élève</p>
                  <h1 className="text-2xl font-bold tracking-tight text-white">{user.name}</h1>
                  <p className="mt-1 flex items-center gap-2 text-sm text-slate-300">
                    <span className="size-2 rounded-full bg-emerald-400" />
                    Parcours de pilote en cours
                  </p>
                </div>
              </div>

              <div className="grid w-full grid-cols-2 gap-x-6 gap-y-3 sm:w-auto sm:grid-cols-4 sm:gap-x-8">
                {[
                  { label: "Heures de vol", value: hm(p.flightSeconds), color: "text-teal-300" },
                  { label: "Vols effectués", value: p.flightCount, color: "text-white" },
                  { label: "Théorie validée", value: `${p.modulesDone}/${p.modulesTotal}`, color: "text-emerald-300" },
                  { label: "QCM réussis", value: `${p.quizPassed}/${p.quizTotal}`, color: "text-cyan-200" },
                ].map((stat) => (
                  <div key={stat.label} className="min-w-[84px]">
                    <p className="text-[10px] font-semibold uppercase tracking-wide text-slate-400">{stat.label}</p>
                    <p className={`mt-0.5 text-lg font-bold tabular-nums ${stat.color}`}>{stat.value}</p>
                  </div>
                ))}
              </div>
            </div>

            <div className="mt-6">
              <div className="mb-1 flex items-baseline justify-between text-xs">
                <span className="font-mono text-slate-300">
                  Parcours PPL/LAPL <span className="text-teal-300">{p.parcoursPct}%</span>
                </span>
                <span className="font-mono tabular-nums text-slate-400">
                  {p.modulesDone} / {p.modulesTotal} modules
                </span>
              </div>
              <div className="h-2.5 overflow-hidden rounded-full bg-black/30">
                <div
                  className="h-full rounded-full bg-gradient-to-r from-teal-500 to-teal-300"
                  style={{ width: `${p.parcoursPct}%` }}
                />
              </div>
            </div>
          </div>
        </div>
      </section>

      <StudentRadarPreview progress={p.parcoursPct} />

      <div className="student-dashboard-split">
        <section>
          <SectionHead title="Prochain vol" href="/eleve/reservation" action={next ? "Mes réservations" : "Réserver un vol"} />
          {next ? (
            <div className="student-flight-card flex items-center gap-4 rounded-2xl border border-[#282f38] p-4 sm:p-5">
              <div className="flex size-14 shrink-0 flex-col items-center justify-center rounded-xl bg-teal-400/10 text-teal-300">
                <span className="text-lg font-bold leading-none">{next.slot.startsAt.getDate()}</span>
                <span className="text-[10px] uppercase">
                  {next.slot.startsAt.toLocaleDateString("fr-FR", { month: "short", timeZone: "Africa/Brazzaville" })}
                </span>
              </div>
              <div className="min-w-0 flex-1">
                <p className="truncate font-semibold text-white">{exerciseLabel(next.exercise)}</p>
                <p className="mt-1 text-xs text-slate-400">
                  {next.slot.instructor ? `Instructeur : ${next.slot.instructor.name}` : "Vol solo assisté par l’IA"}
                  {" · "}
                  {fmtLongDateTime.format(next.slot.startsAt)}
                </p>
                <p className="mt-1 text-xs text-slate-400">
                  Départ <strong className="font-medium text-slate-200">{departLabel}</strong>
                </p>
              </div>
              <Link
                href={next.flight ? `/eleve/vol/${next.flight.id}` : "/eleve/vols"}
                className="hidden shrink-0 rounded-lg bg-[#00d0bf] px-3 py-2 text-xs font-semibold text-[#06231f] transition hover:bg-[#00b8a8] sm:inline-flex"
              >
                Préparer le vol
              </Link>
              <Link
                href={next.flight ? `/eleve/vol/${next.flight.id}` : "/eleve/vols"}
                className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-[#00d0bf] text-[#06231f] sm:hidden"
                aria-label="Préparer le vol"
              >
                <Icon name="arrow-right-linear" size={18} />
              </Link>
            </div>
          ) : (
            <div className="student-flight-card rounded-2xl border border-[#282f38] p-5">
              <p className="font-semibold text-white">Aucun vol à venir</p>
              <p className="mt-1 text-sm text-slate-400">Choisissez un créneau pour continuer votre entraînement sur Diam’s PI 01.</p>
              <Link href="/eleve/reservation" className={`${btnPrimary} mt-4`}>
                <Icon name="calendar-add-bold" /> Réserver un vol
              </Link>
            </div>
          )}
        </section>

        <section>
          <SectionHead title="Théorie PPL/LAPL" href="/eleve/cours" />
          <div className="rounded-2xl border border-[#282f38] bg-[#1a1e24] p-5">
            <p className="text-4xl font-bold tabular-nums text-teal-300">{p.parcoursPct}%</p>
            <p className="mt-1 text-sm text-slate-400">
              {nextModule ? "Prochaine étape de votre formation" : "Tous les modules de théorie sont validés"}
            </p>
            {nextModule ? (
              <>
                <p className="mt-4 truncate font-semibold text-white">{nextModule.title}</p>
                <Link href={`/eleve/cours/${nextModule.slug}`} className="mt-3 inline-flex text-sm font-semibold text-teal-300 hover:underline">
                  Reprendre le cours →
                </Link>
              </>
            ) : (
              <Link href="/eleve/cours" className="mt-3 inline-flex text-sm font-semibold text-teal-300 hover:underline">
                Voir mes cours →
              </Link>
            )}
          </div>
        </section>
      </div>

      <div className="student-dashboard-split">
        <section>
          <SectionHead title="Activité de vol" href="/eleve/carnet" action="Ouvrir le carnet" />
          <div className="rounded-2xl border border-[#282f38] bg-[#1a1e24] p-4">
            {exerciseRows.length ? (
              <div className="space-y-3">
                {exerciseRows.map(([exercise, count]) => {
                  const share = p.flightCount ? (count / p.flightCount) * 100 : 0;
                  return (
                    <div key={exercise}>
                      <div className="mb-1 flex items-center justify-between gap-3 text-sm">
                        <span className="truncate text-slate-200">{exerciseLabel(exercise)}</span>
                        <span className="shrink-0 font-mono text-xs text-slate-400">{count} vol{count > 1 ? "s" : ""}</span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full bg-[#282f38]">
                        <div className="h-full rounded-full bg-teal-400" style={{ width: `${share}%` }} />
                      </div>
                    </div>
                  );
                })}
              </div>
            ) : (
              <div className="py-5 text-center">
                <p className="text-sm text-slate-400">Vos vols terminés apparaîtront ici.</p>
                <Link href="/eleve/reservation" className="mt-2 inline-flex text-sm font-semibold text-teal-300 hover:underline">
                  Réserver mon premier vol →
                </Link>
              </div>
            )}
          </div>
        </section>

        <section>
          <SectionHead title="Compétences de pilotage" href="/eleve/progression" action="Voir les étapes" />
          <div className="rounded-2xl border border-[#282f38] bg-[#1a1e24] p-5">
            <div className="flex items-baseline justify-between">
              <p className="text-3xl font-bold tabular-nums text-emerald-300">{p.skillsValidated}</p>
              <p className="text-xs text-slate-400">sur {p.skillsTotal} validées</p>
            </div>
            <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-[#282f38]">
              <div
                className="h-full rounded-full bg-emerald-400"
                style={{ width: `${(p.skillsValidated / Math.max(1, p.skillsTotal)) * 100}%` }}
              />
            </div>
            <div className="mt-4 space-y-2">
              {p.skills.slice(0, 3).map((skill) => (
                <div key={skill.key} className="flex items-center justify-between gap-3 text-xs">
                  <span className="truncate text-slate-300">{skillLabel(skill.key)}</span>
                  <span className={skill.latest?.validated ? "shrink-0 text-emerald-300" : "shrink-0 text-slate-500"}>
                    {skill.latest?.validated ? "Validée" : "À évaluer"}
                  </span>
                </div>
              ))}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
