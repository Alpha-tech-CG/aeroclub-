import { prisma } from "@/lib/prisma";
import { FlashMessage, PageHeader } from "@/components/ui";
import ModuleForm from "@/components/ModuleForm";

export default async function NewModulePage({ searchParams }: { searchParams: Promise<{ erreur?: string }> }) {
  const { erreur } = await searchParams;
  const count = await prisma.module.count();
  return (
    <div className="max-w-3xl space-y-6">
      <PageHeader title="Nouveau module" back={{ href: "/admin/cours", label: "Modules" }} />
      <FlashMessage erreur={erreur} messages={{ champs_manquants: "Titre, description et contenu sont obligatoires." }} />
      <ModuleForm nextOrder={count + 1} />
    </div>
  );
}
