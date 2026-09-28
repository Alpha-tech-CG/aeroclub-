import Link from "next/link";
import { notFound } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { submitQuizAction } from "@/actions/quiz-actions";
import { quizAvailability } from "@/lib/course-rules";
import { fmtDateTime } from "@/lib/format";
import { Badge, btnPrimary, Notice, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const REASONS: Record<string, string> = {
  module_verrouille: "Ce QCM se débloque après la réussite du module précédent.",
  trop_de_tentatives: "Nombre maximum de tentatives sur 24 h atteint.",
  delai_entre_tentatives: "Un délai est imposé entre deux tentatives après un échec : relisez le cours en attendant.",
  pas_de_qcm: "Ce module n'a pas de QCM.",
};

export default async function QcmPage({ params }: { params: Promise<{ slug: string }> }) {
  const user = (await getCurrentUser())!;
  const { slug } = await params;

  const mod = await prisma.module.findUnique({
    where: { slug },
    include: { quiz: { include: { questions: { include: { options: true }, orderBy: { order: "asc" } } } } },
  });
  if (!mod || mod.archived || !mod.quiz || mod.quiz.archived) notFound();
  const quiz = mod.quiz;

  const [availability, attempts] = await Promise.all([
    quizAvailability(user.id, mod),
    prisma.quizAttempt.findMany({ where: { userId: user.id, quizId: quiz.id }, orderBy: { createdAt: "desc" }, take: 10 }),
  ]);

  return (
    <div className="max-w-2xl space-y-6">
      <div>
        <Link href={`/eleve/cours/${slug}`} className="text-sm text-blue-600 hover:underline">
          ← {mod.title}
        </Link>
        <h1 className="mt-2 text-2xl font-bold">QCM — {quiz.title ?? mod.title}</h1>
        <p className="text-sm text-black/60 dark:text-white/60">
          {quiz.questions.length} questions · seuil de réussite {quiz.passingScore} %
        </p>
      </div>

      {!availability.allowed ? (
        <Notice tone="amber">
          {REASONS[availability.reason] ?? availability.reason}
          {"retryAt" in availability && availability.retryAt && <> Prochaine tentative possible : {fmtDateTime.format(availability.retryAt)}.</>}
        </Notice>
      ) : quiz.questions.length === 0 ? (
        <Notice tone="amber">Ce QCM ne contient pas encore de questions.</Notice>
      ) : (
        <form action={submitQuizAction} className="space-y-6">
          <input type="hidden" name="quizId" value={quiz.id} />
          <input type="hidden" name="moduleSlug" value={slug} />

          {quiz.questions.map((q, i) => {
            const multiple = q.options.filter((o) => o.isCorrect).length > 1;
            return (
              <fieldset key={q.id} className="rounded-lg border border-black/10 p-4 dark:border-white/10">
                <legend className="px-1 text-sm font-medium">
                  {i + 1}. {q.text} {multiple && <span className="text-xs font-normal text-blue-600">(plusieurs réponses possibles)</span>}
                </legend>
                {q.imageUrl && (
                  // eslint-disable-next-line @next/next/no-img-element
                  <img src={q.imageUrl} alt="" loading="lazy" className="my-2 max-h-64 rounded-md" />
                )}
                <div className="mt-2 space-y-2">
                  {q.options.map((opt) => (
                    <label key={opt.id} className="flex items-center gap-2 text-sm">
                      <input
                        type={multiple ? "checkbox" : "radio"}
                        name={`q_${q.id}`}
                        value={opt.id}
                        required={!multiple}
                        className="accent-blue-600"
                      />
                      {opt.text}
                    </label>
                  ))}
                </div>
              </fieldset>
            );
          })}

          <SubmitButton className={btnPrimary}>Valider le QCM</SubmitButton>
        </form>
      )}

      {attempts.length > 0 && (
        <Section title="Mes tentatives">
          <div className="space-y-2">
            {attempts.map((a) => (
              <Row key={a.id} href={`/eleve/cours/${slug}/qcm/resultat/${a.id}`}>
                <span>{fmtDateTime.format(a.createdAt)}</span>
                <span className="flex items-center gap-2">
                  {a.scorePct} %<Badge tone={a.passed ? "green" : "amber"}>{a.passed ? "Réussi" : "Non validé"}</Badge>
                </span>
              </Row>
            ))}
          </div>
        </Section>
      )}
    </div>
  );
}
