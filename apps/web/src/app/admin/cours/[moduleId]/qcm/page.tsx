import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { deleteQuestionAction, deleteQuizAction, saveQuestionAction, saveQuizAction } from "@/actions/admin-actions";
import { btnPrimary, btnSmall, Card, FlashMessage, inputClass, labelClass, PageHeader, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import type { Option, Question } from "@prisma/client";

const MESSAGES: Record<string, string> = {
  qcm_enregistre: "QCM enregistré ✔",
  qcm_supprime: "QCM supprimé.",
  question_enregistree: "Question enregistrée ✔",
  question_supprimee: "Question supprimée.",
  question_incomplete: "Une question doit avoir un texte et au moins deux réponses.",
  aucune_bonne_reponse: "Cochez au moins une bonne réponse.",
  qcm_absent: "Créez d'abord le QCM (paramètres ci-dessus).",
};

function QuestionForm({ moduleId, question, nextOrder }: { moduleId: string; question?: Question & { options: Option[] }; nextOrder: number }) {
  const options = Array.from({ length: 6 }, (_, i) => question?.options[i]);
  return (
    <form action={saveQuestionAction} className="space-y-3">
      <input type="hidden" name="moduleId" value={moduleId} />
      {question && <input type="hidden" name="questionId" value={question.id} />}
      <div className="grid gap-2 sm:grid-cols-[1fr_90px]">
        <label className="space-y-1">
          <span className={labelClass}>Question</span>
          <input name="text" required defaultValue={question?.text} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className={labelClass}>Ordre</span>
          <input name="order" type="number" defaultValue={question?.order ?? nextOrder} className={inputClass} />
        </label>
      </div>
      <label className="block space-y-1">
        <span className={labelClass}>Image ou schéma (URL, facultatif)</span>
        <input name="imageUrl" type="url" defaultValue={question?.imageUrl ?? ""} className={inputClass} />
      </label>
      <div className="space-y-1.5">
        <span className={labelClass}>Réponses (cochez la ou les bonnes réponses ; laissez vide pour ignorer)</span>
        {options.map((o, i) => (
          <div key={i} className="grid grid-cols-[auto_1fr_1fr] items-center gap-2">
            <input type="checkbox" name={`correct_${i}`} defaultChecked={o?.isCorrect} aria-label={`Réponse ${i + 1} correcte`} className="accent-green-600" />
            <input name={`option_${i}`} defaultValue={o?.text} placeholder={`Réponse ${i + 1}`} className={inputClass} />
            <input name={`optexp_${i}`} defaultValue={o?.explanation ?? ""} placeholder="Explication de cette réponse (facultatif)" className={inputClass} />
          </div>
        ))}
      </div>
      <label className="block space-y-1">
        <span className={labelClass}>Explication générale (affichée après correction)</span>
        <textarea name="explanation" rows={2} defaultValue={question?.explanation ?? ""} className={inputClass} />
      </label>
      <SubmitButton className={btnPrimary}>{question ? "Enregistrer la question" : "Ajouter la question"}</SubmitButton>
    </form>
  );
}

export default async function QuizEditorPage({
  params,
  searchParams,
}: {
  params: Promise<{ moduleId: string }>;
  searchParams: Promise<{ ok?: string; erreur?: string }>;
}) {
  const { moduleId } = await params;
  const { ok, erreur } = await searchParams;
  const mod = await prisma.module.findUnique({
    where: { id: moduleId },
    include: { quiz: { include: { questions: { include: { options: true }, orderBy: { order: "asc" } }, _count: { select: { attempts: true } } } } },
  });
  if (!mod) notFound();
  const quiz = mod.quiz;

  return (
    <div className="max-w-4xl space-y-8">
      <PageHeader title={`QCM — ${mod.title}`} back={{ href: `/admin/cours/${mod.id}`, label: mod.title }} subtitle={quiz ? `${quiz.questions.length} question(s) · ${quiz._count.attempts} tentative(s) d'élèves` : "Pas encore de QCM pour ce module."} />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <Section title="Paramètres du QCM">
        <form action={saveQuizAction} className="flex flex-wrap items-end gap-3 rounded-lg border border-black/10 p-4 dark:border-white/10">
          <input type="hidden" name="moduleId" value={mod.id} />
          <label className="flex-1 space-y-1">
            <span className={labelClass}>Titre (facultatif)</span>
            <input name="title" defaultValue={quiz?.title ?? ""} placeholder={mod.title} className={inputClass} />
          </label>
          <label className="space-y-1">
            <span className={labelClass}>Score minimum de réussite (%)</span>
            <input name="passingScore" type="number" min={1} max={100} defaultValue={quiz?.passingScore ?? 80} className={`${inputClass} w-32`} />
          </label>
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" name="archived" defaultChecked={quiz?.archived} /> Archivé (masqué aux élèves)
          </label>
          <SubmitButton className={btnPrimary}>{quiz ? "Enregistrer" : "Créer le QCM"}</SubmitButton>
        </form>
        {quiz && (
          <form action={deleteQuizAction}>
            <input type="hidden" name="moduleId" value={mod.id} />
            <SubmitButton className={`${btnSmall} text-red-600`} confirm="Supprimer ce QCM, ses questions et toutes les tentatives des élèves ?">
              Supprimer le QCM
            </SubmitButton>
          </form>
        )}
      </Section>

      {quiz && (
        <>
          {quiz.questions.map((q, i) => (
            <Section key={q.id} title={`Question ${i + 1}`}>
              <Card className="space-y-3">
                <QuestionForm moduleId={mod.id} question={q} nextOrder={q.order} />
                <form action={deleteQuestionAction}>
                  <input type="hidden" name="moduleId" value={mod.id} />
                  <input type="hidden" name="questionId" value={q.id} />
                  <SubmitButton className={`${btnSmall} text-red-600`} confirm="Supprimer cette question ?">
                    Supprimer la question
                  </SubmitButton>
                </form>
              </Card>
            </Section>
          ))}
          <Section title="Nouvelle question">
            <Card>
              <QuestionForm moduleId={mod.id} nextOrder={quiz.questions.length} />
            </Card>
          </Section>
        </>
      )}
    </div>
  );
}
