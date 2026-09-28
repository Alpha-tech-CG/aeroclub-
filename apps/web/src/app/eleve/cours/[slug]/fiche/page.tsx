import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { renderModuleMarkdown } from "@/lib/markdown";
import { btnSecondary } from "@/components/ui";
import { PrintButton } from "@/components/client-ui";

export default async function FichePage({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const mod = await prisma.module.findUnique({ where: { slug } });
  if (!mod || mod.archived || !mod.fiche) notFound();

  return (
    <div className="max-w-3xl space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3 print:hidden">
        <Link href={`/eleve/cours/${slug}`} className="text-sm text-blue-600 hover:underline">
          ← {mod.title}
        </Link>
        <div className="flex gap-2">
          <PrintButton />
          <a href={`/eleve/cours/${slug}/fiche/telecharger`} className={btnSecondary}>
            Télécharger (.txt)
          </a>
        </div>
      </div>
      <header className="border-b border-black/10 pb-3 dark:border-white/10">
        <p className="text-xs uppercase tracking-wide text-black/50 dark:text-white/50">
          Fiche pédagogique — Académie de Pilotage Virtuelle
        </p>
        <h1 className="text-2xl font-bold">{mod.title}</h1>
        {mod.objective && <p className="text-sm">Objectif : {mod.objective}</p>}
      </header>
      <article className="space-y-2" dangerouslySetInnerHTML={{ __html: renderModuleMarkdown(mod.fiche) }} />
      <p className="text-xs text-black/50 dark:text-white/50">
        Document de préparation au pilotage — ne remplace pas une formation certifiée.
      </p>
    </div>
  );
}
