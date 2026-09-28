import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { renderModuleMarkdown } from "@/lib/markdown";
import { btnSecondary, Card, FlashMessage, PageHeader, Section } from "@/components/ui";
import ModuleForm from "@/components/ModuleForm";

export default async function EditModulePage({
  params,
  searchParams,
}: {
  params: Promise<{ moduleId: string }>;
  searchParams: Promise<{ ok?: string; erreur?: string }>;
}) {
  const { moduleId } = await params;
  const { ok, erreur } = await searchParams;
  const mod = await prisma.module.findUnique({ where: { id: moduleId } });
  if (!mod) notFound();

  return (
    <div className="space-y-8">
      <PageHeader
        title={mod.title}
        back={{ href: "/admin/cours", label: "Modules" }}
        subtitle={`slug : ${mod.slug}${mod.archived ? " · archivé" : ""}`}
        actions={
          <Link href={`/admin/cours/${mod.id}/qcm`} className={btnSecondary}>
            Éditer le QCM
          </Link>
        }
      />
      <FlashMessage ok={ok} erreur={erreur} messages={{ module_enregistre: "Module enregistré ✔", champs_manquants: "Champs obligatoires manquants." }} />
      <div className="grid gap-8 lg:grid-cols-2">
        <ModuleForm module={mod} nextOrder={mod.order} />
        <Section title="Aperçu (vue élève)">
          <Card>
            <article className="space-y-2 text-sm" dangerouslySetInnerHTML={{ __html: renderModuleMarkdown(mod.content) }} />
          </Card>
        </Section>
      </div>
    </div>
  );
}
