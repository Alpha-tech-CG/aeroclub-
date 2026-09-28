import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { EXERCISE_PREREQUIS, type ExerciseKey } from "@/lib/referentiel";
import type { Module } from "@prisma/client";

/** Un module est-il accessible (parcours en ordre strict : QCM du module précédent réussi) ? */
export async function moduleUnlocked(userId: string, mod: Pick<Module, "order" | "parcours">) {
  const { ordreStrict } = await getSetting("qcm");
  if (!ordreStrict) return { unlocked: true as const };
  const previous = await prisma.module.findFirst({
    where: { parcours: mod.parcours, archived: false, order: { lt: mod.order }, quiz: { isNot: null } },
    orderBy: { order: "desc" },
  });
  if (!previous) return { unlocked: true as const };
  const step = await prisma.progressionStep.findUnique({ where: { userId_stepKey: { userId, stepKey: previous.slug } } });
  const ok = step?.status === "FAIT" || step?.status === "VALIDE_INSTRUCTEUR";
  return ok ? { unlocked: true as const } : { unlocked: false as const, previous };
}

/**
 * Parcours cours → QCM → vol (CONTEXTE_ARCHITECTURE.md §7) : un exercice n'est
 * accessible que si les QCM de ses modules prérequis sont réussis. Les modules
 * archivés ou sans QCM actif ne bloquent pas.
 */
export async function exerciseEligibility(userId: string, exercise: string) {
  const { qcmRequisAvantVol } = await getSetting("reservation");
  if (!qcmRequisAvantVol) return { ok: true as const, missing: [] as Array<{ slug: string; title: string }> };
  const required = EXERCISE_PREREQUIS[exercise as ExerciseKey] ?? [];
  if (required.length === 0) return { ok: true as const, missing: [] };

  const [modules, steps] = await Promise.all([
    prisma.module.findMany({ where: { slug: { in: required }, archived: false, quiz: { is: { archived: false } } }, select: { slug: true, title: true, order: true }, orderBy: { order: "asc" } }),
    prisma.progressionStep.findMany({ where: { userId, stepKey: { in: required }, status: { in: ["FAIT", "VALIDE_INSTRUCTEUR"] } } }),
  ]);
  const passed = new Set(steps.map((s) => s.stepKey));
  const missing = modules.filter((m) => !passed.has(m.slug)).map(({ slug, title }) => ({ slug, title }));
  return missing.length === 0 ? { ok: true as const, missing } : { ok: false as const, missing };
}

/** Éligibilité de l'élève à chacun des exercices proposés. */
export async function eligibilityByExercise(userId: string, exercises: string[]) {
  const entries = await Promise.all(exercises.map(async (e) => [e, await exerciseEligibility(userId, e)] as const));
  return Object.fromEntries(entries);
}

/** Règles de (re)passage d'un QCM : ordre du parcours, délai entre tentatives, tentatives max par jour. */
export async function quizAvailability(userId: string, mod: Pick<Module, "id" | "order" | "parcours">) {
  const rules = await getSetting("qcm");
  const unlock = await moduleUnlocked(userId, mod);
  if (!unlock.unlocked) return { allowed: false as const, reason: "module_verrouille" };

  const quiz = await prisma.quiz.findUnique({ where: { moduleId: mod.id } });
  if (!quiz) return { allowed: false as const, reason: "pas_de_qcm" };

  const since = new Date(Date.now() - 24 * 3600 * 1000);
  const recent = await prisma.quizAttempt.findMany({
    where: { userId, quizId: quiz.id, createdAt: { gte: since } },
    orderBy: { createdAt: "desc" },
  });
  if (recent.length >= rules.maxTentativesParJour) {
    return { allowed: false as const, reason: "trop_de_tentatives", retryAt: new Date(recent.at(-1)!.createdAt.getTime() + 24 * 3600 * 1000) };
  }
  const last = recent[0];
  if (last && !last.passed && rules.delaiEntreTentativesMin > 0) {
    const retryAt = new Date(last.createdAt.getTime() + rules.delaiEntreTentativesMin * 60 * 1000);
    if (retryAt > new Date()) return { allowed: false as const, reason: "delai_entre_tentatives", retryAt };
  }
  return { allowed: true as const };
}
