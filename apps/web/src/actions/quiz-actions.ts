"use server";

import { redirect } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { getCurrentUser } from "@/lib/auth";

export async function submitQuizAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const quizId = String(formData.get("quizId"));
  const moduleSlug = String(formData.get("moduleSlug"));

  const quiz = await prisma.quiz.findUnique({
    where: { id: quizId },
    include: { questions: { include: { options: true } } },
  });
  if (!quiz) redirect(`/eleve/cours`);

  const answers: Record<string, string> = {};
  let correct = 0;
  for (const question of quiz!.questions) {
    const chosenOptionId = String(formData.get(`q_${question.id}`) ?? "");
    answers[question.id] = chosenOptionId;
    const chosen = question.options.find((o) => o.id === chosenOptionId);
    if (chosen?.isCorrect) correct += 1;
  }

  const scorePct = Math.round((correct / quiz!.questions.length) * 100);
  const passed = scorePct >= quiz!.passingScore;

  await prisma.quizAttempt.create({
    data: {
      quizId: quiz!.id,
      userId: user!.id,
      scorePct,
      passed,
      answers: JSON.stringify(answers),
    },
  });

  if (passed) {
    const existingStep = await prisma.progressionStep.findUnique({
      where: { userId_stepKey: { userId: user!.id, stepKey: moduleSlug } },
    });
    if (existingStep?.status !== "VALIDE_INSTRUCTEUR") {
      await prisma.progressionStep.upsert({
        where: { userId_stepKey: { userId: user!.id, stepKey: moduleSlug } },
        update: { status: "FAIT" },
        create: { userId: user!.id, stepKey: moduleSlug, status: "FAIT" },
      });
    }
  }

  redirect(`/eleve/cours/${moduleSlug}/qcm?resultat=${scorePct}&reussi=${passed ? "1" : "0"}`);
}
