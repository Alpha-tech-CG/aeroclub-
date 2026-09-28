import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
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
