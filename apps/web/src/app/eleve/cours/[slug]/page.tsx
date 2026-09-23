import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { renderModuleMarkdown } from "@/lib/markdown";

export default async function ModuleDetailPage({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  const mod = await prisma.module.findUnique({ where: { slug } });
  if (!mod) notFound();

  return (
    <div className="max-w-3xl space-y-6">
      <div>
        <Link href="/eleve/cours" className="text-sm text-blue-600 hover:underline">
          ← Tous les cours
        </Link>
        <h1 className="mt-2 text-2xl font-bold">{mod!.title}</h1>
        <p className="text-black/60 dark:text-white/60">{mod!.summary}</p>
      </div>

      <div
        className="prose-sm max-w-none"
        dangerouslySetInnerHTML={{ __html: renderModuleMarkdown(mod!.content) }}
      />

      <div className="border-t border-black/10 pt-4 dark:border-white/10">
        <Link
          href={`/eleve/cours/${mod!.slug}/qcm`}
          className="inline-block rounded-md bg-blue-600 px-4 py-2 text-sm text-white hover:bg-blue-700"
        >
          Passer le QCM de ce module
        </Link>
      </div>
    </div>
  );
}
