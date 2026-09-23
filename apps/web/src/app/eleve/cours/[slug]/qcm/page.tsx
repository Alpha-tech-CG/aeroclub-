import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { submitQuizAction } from "@/actions/quiz-actions";

export default async function QcmPage({
  params,
  searchParams,
}: {
  params: Promise<{ slug: string }>;
  searchParams: Promise<{ resultat?: string; reussi?: string }>;
}) {
  const { slug } = await params;
  const { resultat, reussi } = await searchParams;

  const mod = await prisma.module.findUnique({
    where: { slug },
    include: { quiz: { include: { questions: { include: { options: true }, orderBy: { order: "asc" } } } } },
  });
  if (!mod || !mod.quiz) notFound();

  if (resultat !== undefined) {
    const passed = reussi === "1";
    return (
      <div className="max-w-xl space-y-4">
        <div
          className={`rounded-lg border p-5 ${
            passed
              ? "border-green-500/30 bg-green-500/5"
              : "border-amber-500/30 bg-amber-500/5"
          }`}
        >
          <h1 className="text-xl font-bold">
            {passed ? "QCM réussi 🎉" : "QCM non validé"}
          </h1>
          <p className="mt-2 text-sm">
            Score : <strong>{resultat}%</strong> (seuil de réussite : {mod!.quiz.passingScore}%)
          </p>
          {!passed && (
            <p className="mt-2 text-sm text-black/70 dark:text-white/70">
              Relisez le cours puis retentez le QCM quand vous êtes prêt.
            </p>
          )}
        </div>
        <div className="flex gap-3">
          <Link href={`/eleve/cours/${slug}`} className="text-sm text-blue-600 hover:underline">
            Revoir le cours
          </Link>
          {!passed && (
            <Link
              href={`/eleve/cours/${slug}/qcm`}
              className="rounded-md bg-blue-600 px-4 py-2 text-sm text-white hover:bg-blue-700"
            >
              Retenter le QCM
            </Link>
          )}
          {passed && (
            <Link
              href="/eleve/cours"
              className="rounded-md bg-blue-600 px-4 py-2 text-sm text-white hover:bg-blue-700"
            >
              Retour aux cours
            </Link>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="max-w-2xl space-y-6">
      <div>
        <Link href={`/eleve/cours/${slug}`} className="text-sm text-blue-600 hover:underline">
          ← {mod!.title}
        </Link>
        <h1 className="mt-2 text-2xl font-bold">QCM — {mod!.title}</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {mod!.quiz.questions.length} questions · seuil de réussite {mod!.quiz.passingScore}%
        </p>
      </div>

      <form action={submitQuizAction} className="space-y-6">
        <input type="hidden" name="quizId" value={mod!.quiz.id} />
        <input type="hidden" name="moduleSlug" value={slug} />

        {mod!.quiz.questions.map((q, i) => (
          <fieldset key={q.id} className="rounded-lg border border-black/10 p-4 dark:border-white/10">
            <legend className="px-1 text-sm font-medium">
              {i + 1}. {q.text}
            </legend>
            <div className="mt-2 space-y-2">
              {q.options.map((opt) => (
                <label key={opt.id} className="flex items-center gap-2 text-sm">
                  <input type="radio" name={`q_${q.id}`} value={opt.id} required className="accent-blue-600" />
                  {opt.text}
                </label>
              ))}
            </div>
          </fieldset>
        ))}

        <button
          type="submit"
          className="rounded-md bg-blue-600 px-5 py-2.5 text-sm font-medium text-white hover:bg-blue-700"
        >
          Valider le QCM
        </button>
      </form>
    </div>
  );
}
