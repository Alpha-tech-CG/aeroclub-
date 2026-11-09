import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { exerciseLabel, SKILL_KEYS, type SkillKey } from "@/lib/referentiel";

/**
 * Synthèse de progression d'un élève (tableau de bord, fiche de progression,
 * carnet, vue instructeur) : théorie par parcours, QCM, heures de vol,
 * étapes clés, et conditions de réussite globales définies par l'admin.
 */
export async function studentProgress(userId: string) {
  const [modules, steps, attempts, flights, validations, rules] = await Promise.all([
    prisma.module.findMany({ where: { archived: false }, orderBy: { order: "asc" }, include: { quiz: { select: { id: true, archived: true } } } }),
    prisma.progressionStep.findMany({ where: { userId } }),
    prisma.quizAttempt.findMany({ where: { userId }, orderBy: { createdAt: "desc" }, include: { quiz: { select: { moduleId: true } } } }),
    prisma.flight.findMany({ where: { userId, status: "TERMINE" }, select: { id: true, exercise: true, startedAt: true, endedAt: true } }),
    prisma.skillValidation.findMany({ where: { userId }, orderBy: { createdAt: "desc" }, include: { instructor: { select: { name: true } } } }),
    getSetting("parcours"),
  ]);

  const stepByKey = new Map(steps.map((s) => [s.stepKey, s]));
  const moduleRows = modules.map((m) => {
    const moduleAttempts = attempts.filter((a) => a.quiz.moduleId === m.id);
    return {
      id: m.id,
      slug: m.slug,
      title: m.title,
      summary: m.summary,
      parcours: m.parcours,
      status: stepByKey.get(m.slug)?.status ?? "NON_COMMENCE",
      validatedAt: stepByKey.get(m.slug)?.validatedAt ?? null,
      hasQuiz: !!m.quiz && !m.quiz.archived,
      attempts: moduleAttempts.length,
      bestScore: moduleAttempts.length > 0 ? Math.max(...moduleAttempts.map((a) => a.scorePct)) : null,
      passed: moduleAttempts.some((a) => a.passed),
      failed: moduleAttempts.filter((a) => !a.passed).length,
    };
  });

  const done = (s: string) => s === "FAIT" || s === "VALIDE_INSTRUCTEUR";
  const ppl = moduleRows.filter((m) => m.parcours === "PPL_LAPL");
  const libre = moduleRows.filter((m) => m.parcours === "LIBRE");
  const pct = (rows: typeof moduleRows) => (rows.length === 0 ? 0 : Math.round((rows.filter((m) => done(m.status)).length / rows.length) * 100));

  const flightSeconds = flights.reduce(
    (s, f) => s + (f.startedAt && f.endedAt ? Math.max(0, (f.endedAt.getTime() - f.startedAt.getTime()) / 1000) : 0),
    0
  );
  const flightsByExercise: Record<string, number> = {};
  const secondsByExercise: Record<string, number> = {};
  for (const f of flights) {
    flightsByExercise[f.exercise] = (flightsByExercise[f.exercise] ?? 0) + 1;
    const s = f.startedAt && f.endedAt ? Math.max(0, (f.endedAt.getTime() - f.startedAt.getTime()) / 1000) : 0;
    secondsByExercise[f.exercise] = (secondsByExercise[f.exercise] ?? 0) + s;
  }

  // Dernière décision de l'instructeur pour chaque étape clé
  const latestSkill = new Map<string, (typeof validations)[number]>();
  for (const v of validations) if (!latestSkill.has(v.skillKey)) latestSkill.set(v.skillKey, v);
  const skills = SKILL_KEYS.map((key: SkillKey) => ({ key, latest: latestSkill.get(key) ?? null }));

  const modulesDone = moduleRows.filter((m) => done(m.status)).length;
  const quizRows = moduleRows.filter((m) => m.hasQuiz);
  const quizPassed = quizRows.filter((m) => m.passed).length;

  const conditions = [
    { label: `${rules.minModules} modules de théorie complétés`, ok: modulesDone >= rules.minModules, value: `${modulesDone}/${rules.minModules}` },
    { label: `${rules.minQcm} QCM réussis`, ok: quizPassed >= rules.minQcm, value: `${quizPassed}/${rules.minQcm}` },
    { label: `${rules.minHeuresVol} h de vol au simulateur`, ok: flightSeconds / 3600 >= rules.minHeuresVol, value: `${(flightSeconds / 3600).toFixed(1)}/${rules.minHeuresVol} h` },
    ...Object.entries(rules.minHeuresParExercice ?? {})
      .filter(([, h]) => h > 0)
      .map(([ex, h]) => {
        const done = (secondsByExercise[ex] ?? 0) / 3600;
        return { label: `${h} h en « ${exerciseLabel(ex)} »`, ok: done >= h, value: `${done.toFixed(1)}/${h} h` };
      }),
  ];

  return {
    modules: moduleRows,
    modulesTotal: moduleRows.length,
    modulesDone,
    quizTotal: quizRows.length,
    quizPassed,
    quizFailedAttempts: attempts.filter((a) => !a.passed).length,
    parcoursPct: pct(ppl),
    librePct: pct(libre),
    hasLibre: libre.length > 0,
    flightCount: flights.length,
    flightSeconds,
    flightsByExercise,
    secondsByExercise,
    skills,
    skillsTotal: SKILL_KEYS.length,
    skillsValidated: skills.filter((s) => s.latest?.validated).length,
    validations,
    conditions,
    allConditionsMet: conditions.every((c) => c.ok),
  };
}

export type StudentProgress = Awaited<ReturnType<typeof studentProgress>>;
