"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";
import { quizAvailability } from "@/lib/course-rules";
import { answerTheoryQuestion, type TheoryAnswer } from "@/lib/theory-assistant";

export async function submitQuizAction(formData: FormData) {
  const user = await requireRole("ELEVE");

  const quizId = String(formData.get("quizId"));
  const moduleSlug = String(formData.get("moduleSlug"));

  const quiz = await prisma.quiz.findUnique({
    where: { id: quizId },
    include: { questions: { include: { options: true } }, module: true },
  });
  if (!quiz || quiz.archived || quiz.module.slug !== moduleSlug) redirect(`/eleve/cours`);

  const availability = await quizAvailability(user.id, quiz.module);
  if (!availability.allowed) redirect(`/eleve/cours/${moduleSlug}/qcm?erreur=${availability.reason}`);

  // Une question est juste si l'ensemble des options cochées = l'ensemble des bonnes réponses
  const answers: Record<string, string[]> = {};
  let correct = 0;
  for (const question of quiz.questions) {
    const chosen = formData.getAll(`q_${question.id}`).map(String);
    answers[question.id] = chosen;
    const good = question.options.filter((o) => o.isCorrect).map((o) => o.id).sort();
    const picked = [...new Set(chosen)].sort();
    if (good.length === picked.length && good.every((id, i) => id === picked[i])) correct += 1;
  }

  const total = quiz.questions.length;
  const scorePct = total > 0 ? Math.round((correct / total) * 100) : 0;
  const passed = scorePct >= quiz.passingScore;

  const attempt = await prisma.quizAttempt.create({
    data: { quizId: quiz.id, userId: user.id, scorePct, correct, total, passed, answers: JSON.stringify(answers) },
  });

  if (passed) {
    const existingStep = await prisma.progressionStep.findUnique({
      where: { userId_stepKey: { userId: user.id, stepKey: moduleSlug } },
    });
    if (existingStep?.status !== "VALIDE_INSTRUCTEUR") {
      await prisma.progressionStep.upsert({
        where: { userId_stepKey: { userId: user.id, stepKey: moduleSlug } },
        update: { status: "FAIT" },
        create: { userId: user.id, stepKey: moduleSlug, status: "FAIT" },
      });
    }
  }

  redirect(`/eleve/cours/${moduleSlug}/qcm/resultat/${attempt.id}`);
}

/** « Marquer comme lu » (ne fait jamais régresser un module dont le QCM est réussi). */
export async function markModuleReadAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const slug = String(formData.get("slug"));
  const status = String(formData.get("status")) === "EN_COURS" ? "EN_COURS" : "LU";
  const step = await prisma.progressionStep.findUnique({ where: { userId_stepKey: { userId: user.id, stepKey: slug } } });
  if (step && (step.status === "FAIT" || step.status === "VALIDE_INSTRUCTEUR")) redirect(`/eleve/cours/${slug}`);

  await prisma.progressionStep.upsert({
    where: { userId_stepKey: { userId: user.id, stepKey: slug } },
    update: { status },
    create: { userId: user.id, stepKey: slug, status },
  });
  revalidatePath("/eleve/cours");
  redirect(`/eleve/cours/${slug}`);
}

export type AssistantState = { question?: string; result?: TheoryAnswer; error?: string } | undefined;

export async function askTheoryAction(_prev: AssistantState, formData: FormData): Promise<AssistantState> {
  await requireRole("ELEVE");
  const question = String(formData.get("example") || formData.get("question") || "").trim();
  if (question.length < 5) return { error: "Posez une question un peu plus détaillée." };
  if (question.length > 500) return { error: "Question trop longue (500 caractères maximum)." };
  return { question, result: await answerTheoryQuestion(question) };
}
