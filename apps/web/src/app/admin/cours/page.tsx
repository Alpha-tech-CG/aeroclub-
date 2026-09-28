import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { deleteModuleAction, setModuleArchivedAction } from "@/actions/admin-actions";
import { Badge, btnPrimary, btnSmall, FlashMessage, PageHeader, Row } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

export default async function AdminCoursPage({ searchParams }: { searchParams: Promise<{ ok?: string }> }) {
  const { ok } = await searchParams;
  const modules = await prisma.module.findMany({
    orderBy: [{ archived: "asc" }, { parcours: "asc" }, { order: "asc" }],
    include: { quiz: { include: { _count: { select: { questions: true, attempts: true } } } }, _count: { select: { views: true } } },
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Modules de cours et QCM"
        subtitle="Contenus pédagogiques : texte, images, vidéos, schémas, fiches et QCM."
        actions={
          <Link href="/admin/cours/nouveau" className={btnPrimary}>
            + Nouveau module
          </Link>
        }
      />
      <FlashMessage ok={ok} messages={{ module_supprime: "Module supprimé." }} />
      <div className="space-y-2">
        {modules.map((m) => (
          <Row key={m.id}>
            <span className={m.archived ? "opacity-50" : ""}>
              <Link href={`/admin/cours/${m.id}`} className="font-medium hover:underline">
                {m.order}. {m.title}
              </Link>
              <span className="block text-xs text-black/50 dark:text-white/50">
                {m.parcours === "LIBRE" ? "Module libre" : "Parcours PPL/LAPL"} · {m._count.views} consultation(s) · {m.fiche ? "fiche ✓" : "pas de fiche"}
              </span>
            </span>
            <span className="flex flex-wrap items-center gap-2">
              {m.archived && <Badge>Archivé</Badge>}
              <Link href={`/admin/cours/${m.id}/qcm`} className={btnSmall}>
                {m.quiz ? `QCM (${m.quiz._count.questions} q.)${m.quiz.archived ? " — archivé" : ""}` : "Créer le QCM"}
              </Link>
              <form action={setModuleArchivedAction}>
                <input type="hidden" name="id" value={m.id} />
                <input type="hidden" name="archived" value={m.archived ? "0" : "1"} />
                <SubmitButton className={btnSmall}>{m.archived ? "Restaurer" : "Archiver"}</SubmitButton>
              </form>
              <form action={deleteModuleAction}>
                <input type="hidden" name="id" value={m.id} />
                <SubmitButton className={`${btnSmall} text-red-600`} confirm={`Supprimer définitivement « ${m.title} », son QCM et les tentatives des élèves ? Préférez l'archivage.`}>
                  Supprimer
                </SubmitButton>
              </form>
            </span>
          </Row>
        ))}
      </div>
    </div>
  );
}
