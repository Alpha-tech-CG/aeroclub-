import Link from "next/link";
import { notFound } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { renderModuleMarkdown } from "@/lib/markdown";
import { moduleUnlocked } from "@/lib/course-rules";
import { PROGRESSION_STATUS } from "@/lib/labels";
import { markModuleReadAction } from "@/actions/quiz-actions";
import { Badge, btnPrimary, btnSecondary, Notice } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

export default async function ModuleDetailPage({ params }: { params: Promise<{ slug: string }> }) {
  const user = (await getCurrentUser())!;
  const { slug } = await params;
  const mod = await prisma.module.findUnique({ where: { slug }, include: { quiz: true } });
  if (!mod || mod.archived) notFound();

  const unlock = await moduleUnlocked(user.id, mod);
  if (!unlock.unlocked) {
    return (
      <div className="max-w-2xl space-y-4">
        <Link href="/eleve/cours" className="text-sm text-blue-600 hover:underline">
          ← Tous les cours
        </Link>
        <Notice tone="amber">
          🔒 Ce module se débloque après la réussite du QCM « {unlock.previous.title} ».{" "}
          <Link href={`/eleve/cours/${unlock.previous.slug}`} className="text-blue-600 underline">
            Y aller
          </Link>
        </Notice>
      </div>
    );
  }

  // Consultation : statistiques + passage automatique « en cours »
  await prisma.moduleView.create({ data: { moduleId: mod.id, userId: user.id } });
  const step = await prisma.progressionStep.upsert({
    where: { userId_stepKey: { userId: user.id, stepKey: slug } },
    update: {},
    create: { userId: user.id, stepKey: slug, status: "EN_COURS" },
  });
  const status = PROGRESSION_STATUS[step.status];
  const canMark = step.status === "EN_COURS" || step.status === "LU" || step.status === "NON_COMMENCE";

  return (
    <div className="max-w-3xl space-y-6">
      <div>
        <Link href="/eleve/cours" className="text-sm text-blue-600 hover:underline">
          ← Tous les cours
        </Link>
        <div className="mt-2 flex flex-wrap items-center gap-3">
          <h1 className="text-2xl font-bold">{mod.title}</h1>
          <Badge tone={status.tone}>{status.label}</Badge>
        </div>
        <p className="text-black/60 dark:text-white/60">{mod.summary}</p>
      </div>

      {mod.objective && (
        <Notice>
          <strong>Objectif pédagogique :</strong> {mod.objective}
        </Notice>
      )}

      <article className="max-w-none space-y-2" dangerouslySetInnerHTML={{ __html: renderModuleMarkdown(mod.content) }} />

      <div className="flex flex-wrap items-center gap-3 border-t border-black/10 pt-4 dark:border-white/10">
        {mod.quiz && !mod.quiz.archived && (
          <Link href={`/eleve/cours/${mod.slug}/qcm`} className={btnPrimary}>
            Passer le QCM de ce module
          </Link>
        )}
        {mod.fiche && (
          <Link href={`/eleve/cours/${mod.slug}/fiche`} className={btnSecondary}>
            📄 Fiche pédagogique
          </Link>
        )}
        {canMark && (
          <form action={markModuleReadAction}>
            <input type="hidden" name="slug" value={slug} />
            <input type="hidden" name="status" value={step.status === "LU" ? "EN_COURS" : "LU"} />
            <SubmitButton className={btnSecondary}>{step.status === "LU" ? "Marquer « en cours »" : "✓ Marquer comme lu"}</SubmitButton>
          </form>
        )}
      </div>
    </div>
  );
}
