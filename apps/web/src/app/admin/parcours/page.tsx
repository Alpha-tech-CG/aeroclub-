import { prisma } from "@/lib/prisma";
import { saveParcoursAction } from "@/actions/admin-actions";
import { EXERCISES, EXERCISE_KEYS } from "@/lib/referentiel";
import { btnPrimary, FlashMessage, PageHeader, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";

export default async function ParcoursPage({ searchParams }: { searchParams: Promise<{ ok?: string }> }) {
  const { ok } = await searchParams;
  const modules = await prisma.module.findMany({ orderBy: [{ parcours: "asc" }, { order: "asc" }], include: { quiz: { select: { passingScore: true } } } });

  return (
    <div className="space-y-10">
      <PageHeader title="Parcours et conditions de progression" subtitle="Organisation des modules en parcours PPL/LAPL et parcours libres, règles des QCM et conditions de réussite." />
      <FlashMessage ok={ok} messages={{ parcours_enregistre: "Parcours enregistré ✔", parametres_enregistres: "Paramètres enregistrés ✔" }} />

      <Section title="Organisation des modules">
        <form action={saveParcoursAction} className="space-y-3">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[560px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Module</th>
                  <th>Parcours</th>
                  <th>Ordre</th>
                  <th>Seuil QCM</th>
                </tr>
              </thead>
              <tbody>
                {modules.map((m) => (
                  <tr key={m.id} className={`border-t border-black/10 dark:border-white/10 ${m.archived ? "opacity-50" : ""}`}>
                    <td className="py-2">{m.title}</td>
                    <td>
                      <select name={`parcours_${m.id}`} defaultValue={m.parcours} className="rounded border border-black/10 bg-transparent px-2 py-1 dark:border-white/10">
                        <option value="PPL_LAPL">PPL/LAPL</option>
                        <option value="LIBRE">Libre</option>
                      </select>
                    </td>
                    <td>
                      <input type="number" name={`order_${m.id}`} defaultValue={m.order} className="w-20 rounded border border-black/10 bg-transparent px-2 py-1 dark:border-white/10" />
                    </td>
                    <td>{m.quiz ? `${m.quiz.passingScore} %` : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <SubmitButton className={btnPrimary}>Enregistrer l&apos;organisation</SubmitButton>
        </form>
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Conditions de progression (QCM)">
          <SettingsForm
            section="qcm"
            fields={[
              { key: "ordreStrict", label: "Ordre imposé : un module ne s'ouvre qu'après la réussite du QCM précédent", type: "boolean" },
              { key: "delaiEntreTentativesMin", label: "Délai entre deux tentatives après un échec", type: "number", suffix: "minutes" },
              { key: "maxTentativesParJour", label: "Tentatives maximum par QCM sur 24 h", type: "number" },
            ]}
          />
        </Section>

        <Section title="Conditions de réussite globales du parcours">
          <SettingsForm
            section="parcours"
            fields={[
              { key: "minModules", label: "Nombre minimum de modules complétés", type: "number" },
              { key: "minQcm", label: "Nombre minimum de QCM réussis", type: "number" },
              { key: "minHeuresVol", label: "Heures de vol minimum au simulateur", type: "number", suffix: "h" },
              {
                key: "minHeuresParExercice",
                label: "Heures de vol minimum par type d'exercice (décimales acceptées, ex. 0.5)",
                type: "map-number",
                itemLabels: Object.fromEntries(EXERCISE_KEYS.map((k) => [k, EXERCISES[k].label])),
              },
            ]}
          />
        </Section>
      </div>
    </div>
  );
}
