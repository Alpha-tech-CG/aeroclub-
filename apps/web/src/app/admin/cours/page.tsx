import { prisma } from "@/lib/prisma";
import { createModuleAction } from "@/actions/admin-actions";

export default async function AdminCoursPage() {
  const modules = await prisma.module.findMany({ orderBy: { order: "asc" }, include: { quiz: true } });

  return (
    <div className="space-y-10">
      <div>
        <h1 className="text-2xl font-bold">Modules de cours</h1>
        <div className="mt-4 space-y-2">
          {modules.map((m) => (
            <div
              key={m.id}
              className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
            >
              <span>
                {m.order}. {m.title}
              </span>
              <span className="text-xs text-black/50 dark:text-white/50">
                {m.quiz ? "QCM configuré" : "Pas de QCM"}
              </span>
            </div>
          ))}
        </div>
      </div>

      <section className="max-w-xl space-y-3 rounded-lg border border-black/10 p-5 dark:border-white/10">
        <h2 className="font-semibold">
          Nouveau module (ou mise à jour d&apos;un module existant, même titre)
        </h2>
        <p className="text-xs text-black/50 dark:text-white/50">
          La création du QCM associé se fait pour l&apos;instant directement en base (voir
          <code className="mx-1 rounded bg-black/10 px-1 dark:bg-white/10">prisma/seed.ts</code>) — l&apos;éditeur de
          QCM admin est prévu en phase 2 de la feuille de route.
        </p>
        <form action={createModuleAction} className="space-y-3">
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="title">
              Titre
            </label>
            <input
              id="title"
              name="title"
              required
              className="w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="summary">
              Résumé
            </label>
            <input
              id="summary"
              name="summary"
              required
              className="w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="content">
              Contenu (Markdown simplifié : ##, -, **gras**)
            </label>
            <textarea
              id="content"
              name="content"
              required
              rows={8}
              className="w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="order">
              Ordre d&apos;affichage
            </label>
            <input
              id="order"
              name="order"
              type="number"
              defaultValue={modules.length + 1}
              className="w-32 rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <button
            type="submit"
            className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
          >
            Enregistrer le module
          </button>
        </form>
      </section>
    </div>
  );
}
