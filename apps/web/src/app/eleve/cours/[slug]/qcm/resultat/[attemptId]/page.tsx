import Link from "next/link";
import { notFound } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { fmtDateTime } from "@/lib/format";
import { btnPrimary, btnSecondary, Notice } from "@/components/ui";

export default async function QcmResultPage({ params }: { params: Promise<{ slug: string; attemptId: string }> }) {
  const user = (await getCurrentUser())!;
  const { slug, attemptId } = await params;

  const attempt = await prisma.quizAttempt.findUnique({
    where: { id: attemptId },
    include: {
      quiz: { include: { module: true, questions: { include: { options: true }, orderBy: { order: "asc" } } } },
    },
  });
  if (!attempt || attempt.userId !== user.id || attempt.quiz.module.slug !== slug) notFound();

  // Compatibilité : les anciennes tentatives stockaient une seule réponse (string) par question
  const raw = JSON.parse(attempt.answers) as Record<string, string | string[]>;
  const answers = Object.fromEntries(Object.entries(raw).map(([k, v]) => [k, Array.isArray(v) ? v : [v]]));

  return (
    <div className="max-w-2xl space-y-6">
      <Link href={`/eleve/cours/${slug}`} className="text-sm text-blue-600 hover:underline">
        ← {attempt.quiz.module.title}
      </Link>

      <Notice tone={attempt.passed ? "green" : "amber"}>
        <h1 className="text-xl font-bold">{attempt.passed ? "QCM réussi 🎉" : "QCM non validé"}</h1>
        <p className="mt-1">
          Score : <strong>{attempt.scorePct} %</strong>
          {attempt.total > 0 && ` (${attempt.correct} bonne(s) réponse(s) sur ${attempt.total})`} — seuil {attempt.quiz.passingScore} % ·{" "}
          {fmtDateTime.format(attempt.createdAt)}
        </p>
        {!attempt.passed && <p className="mt-1">Relisez le cours, notamment les points corrigés ci-dessous, puis retentez le QCM.</p>}
      </Notice>

      <div className="space-y-4">
        {attempt.quiz.questions.map((q, i) => {
          const chosen = new Set(answers[q.id] ?? []);
          const good = q.options.filter((o) => o.isCorrect);
          const ok = good.length === chosen.size && good.every((o) => chosen.has(o.id));
          return (
            <div key={q.id} className={`rounded-lg border p-4 text-sm ${ok ? "border-green-500/30" : "border-red-500/30"}`}>
              <p className="font-medium">
                {ok ? "✅" : "❌"} {i + 1}. {q.text}
              </p>
              <ul className="mt-2 space-y-1">
                {q.options.map((o) => (
                  <li
                    key={o.id}
                    className={`rounded px-2 py-1 ${o.isCorrect ? "bg-green-500/10" : chosen.has(o.id) ? "bg-red-500/10" : ""}`}
                  >
                    {chosen.has(o.id) ? "☑" : "☐"} {o.text}
                    {o.isCorrect && <span className="ml-2 text-xs text-green-700 dark:text-green-300">bonne réponse</span>}
                    {chosen.has(o.id) && !o.isCorrect && <span className="ml-2 text-xs text-red-700 dark:text-red-300">votre réponse</span>}
                    {o.explanation && (chosen.has(o.id) || o.isCorrect) && <p className="text-xs opacity-70">{o.explanation}</p>}
                  </li>
                ))}
              </ul>
              {q.explanation && <p className="mt-2 text-black/70 dark:text-white/70">💡 {q.explanation}</p>}
            </div>
          );
        })}
      </div>

      <div className="flex flex-wrap gap-3">
        <Link href={`/eleve/cours/${slug}`} className={btnSecondary}>
          Revoir le cours
        </Link>
        {attempt.passed ? (
          <Link href="/eleve/cours" className={btnPrimary}>
            Retour aux cours
          </Link>
        ) : (
          <Link href={`/eleve/cours/${slug}/qcm`} className={btnPrimary}>
            Retenter le QCM
          </Link>
        )}
      </div>
    </div>
  );
}
