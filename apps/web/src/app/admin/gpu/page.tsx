import { prisma } from "@/lib/prisma";
import { activeSessionsByInstance, simulatedMetrics, sweepIdleInstances } from "@/lib/orchestrator";
import { addGpuInstanceAction, setGpuStatusAction } from "@/actions/admin-actions";
import { fmtDateTime } from "@/lib/format";
import { GPU_STATUS } from "@/lib/labels";
import { Badge, btnSmall, Card, Empty, FlashMessage, inputClass, Notice, PageHeader, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";

const MESSAGES: Record<string, string> = {
  instance_ajoutee: "Instance ajoutée ✔",
  nom_existant: "Une instance porte déjà ce nom.",
  sessions_en_cours: "Impossible d'éteindre une instance qui porte des sessions en cours.",
  parametres_enregistres: "Règles d'allocation enregistrées ✔",
};

export default async function GpuPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string }> }) {
  const { ok, erreur } = await searchParams;
  await sweepIdleInstances();
  const [instances, load, flights] = await Promise.all([
    prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }),
    activeSessionsByInstance(),
    prisma.flight.findMany({
      where: { status: { in: ["PREPARATION", "EN_COURS"] } },
      include: { user: { select: { name: true } } },
    }),
  ]);
  const totalSessions = [...load.values()].reduce((a, b) => a + b, 0);
  const capacity = instances.filter((i) => i.status === "ACTIVE").reduce((a, i) => a + i.maxSessions, 0);

  return (
    <div className="space-y-10">
      <PageHeader title="Instances GPU" subtitle="Instances OVH L4-90 portant les conteneurs simulateur (FlightGear + Selkies-GStreamer)." />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />
      <Notice tone="amber">
        Orchestrateur de démonstration : l&apos;état des instances et les sessions sont réels (base de données), mais aucune machine OVH n&apos;est
        pilotée et les métriques CPU/GPU/réseau sont <strong>simulées</strong>. Le branchement sur l&apos;API OVH + Docker se fait dans{" "}
        <code>src/lib/orchestrator.ts</code> (Phase 1 de la feuille de route).
      </Notice>

      <div className="grid gap-4 sm:grid-cols-4">
        <Stat label="Instances actives" value={`${instances.filter((i) => i.status === "ACTIVE").length}/${instances.length}`} />
        <Stat label="Sessions en cours" value={totalSessions} />
        <Stat label="Capacité disponible" value={Math.max(0, capacity - totalSessions)} hint="sessions" />
        <Stat label="Coût estimé" value={`${(instances.filter((i) => i.status === "ACTIVE").length * 1.44).toFixed(2)} €/h`} hint="≈ 1,44 €/h par L4-90" />
      </div>

      <Section title="État des instances">
        {instances.length === 0 ? (
          <Empty>Aucune instance : l&apos;orchestrateur en créera une au premier vol.</Empty>
        ) : (
          <div className="grid gap-3 md:grid-cols-2">
            {instances.map((i) => {
              const sessions = load.get(i.id) ?? 0;
              const m = simulatedMetrics(i, sessions);
              return (
                <Card key={i.id} className="space-y-2 text-sm">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span>
                      <strong>{i.name}</strong> · {i.flavor} · {i.region}
                    </span>
                    <Badge tone={GPU_STATUS[i.status]?.tone ?? "gray"}>{GPU_STATUS[i.status]?.label ?? i.status}</Badge>
                  </div>
                  <p>
                    Sessions : {sessions}/{i.maxSessions}
                    {i.lastStartAt && <span className="text-xs text-black/50 dark:text-white/50"> · dernier allumage {fmtDateTime.format(i.lastStartAt)}</span>}
                  </p>
                  {m ? (
                    <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs sm:grid-cols-4">
                      <span>CPU {m.cpuPct} %</span>
                      <span>GPU {m.gpuPct} %</span>
                      <span>Mémoire {m.memPct} %</span>
                      <span>Réseau {m.netMbps} Mbit/s</span>
                      <span>Latence {m.latencyMs} ms</span>
                      <span>{m.fps} i/s</span>
                      <span>Pertes {m.packetLossPct} %</span>
                      <span className="opacity-50">(simulé)</span>
                    </div>
                  ) : (
                    <p className="text-xs text-black/50 dark:text-white/50">Pas de métriques (instance non active).</p>
                  )}
                  <div className="flex flex-wrap gap-1">
                    {(["ACTIVE", "ETEINTE", "ERREUR"] as const)
                      .filter((st) => st !== i.status)
                      .map((st) => (
                        <form key={st} action={setGpuStatusAction}>
                          <input type="hidden" name="id" value={i.id} />
                          <input type="hidden" name="status" value={st === "ACTIVE" ? "DEMARRAGE" : st} />
                          <SubmitButton className={btnSmall} confirm={st === "ETEINTE" ? `Éteindre ${i.name} ?` : undefined}>
                            {st === "ACTIVE" ? "Allumer" : st === "ETEINTE" ? "Éteindre" : "Marquer en erreur"}
                          </SubmitButton>
                        </form>
                      ))}
                  </div>
                </Card>
              );
            })}
          </div>
        )}
        {flights.length > 0 && (
          <ul className="text-sm">
            {flights.map((f) => (
              <li key={f.id}>
                ✈️ {f.user.name} — conteneur <code>{f.containerId}</code> sur {instances.find((i) => i.id === f.gpuInstanceId)?.name ?? "—"}
              </li>
            ))}
          </ul>
        )}
        <form action={addGpuInstanceAction} className="flex flex-wrap gap-2 text-sm">
          <input name="name" placeholder="Nom (ex. gpu-l4-02)" className={`${inputClass} w-48`} />
          <input name="region" placeholder="Région (GRA, SBG…)" className={`${inputClass} w-40`} />
          <input name="maxSessions" type="number" min={1} defaultValue={3} className={`${inputClass} w-24`} aria-label="Sessions maximum" />
          <SubmitButton className={btnSmall}>Déclarer une instance</SubmitButton>
        </form>
      </Section>

      <Section title="Règles d'allocation des ressources GPU">
        <SettingsForm
          section="gpu"
          fields={[
            { key: "maxSessionsParInstance", label: "Nombre maximum de sessions par instance", type: "number", help: "Objectif 2 à 4 par L4, à confirmer par test de charge (CONTEXTE_ARCHITECTURE.md §5.1)." },
            { key: "allumageAnticipeMin", label: "Allumage anticipé avant le premier créneau réservé", type: "number", suffix: "minutes" },
            { key: "extinctionApresInactiviteMin", label: "Extinction automatique après inactivité", type: "number", suffix: "minutes" },
            { key: "prioriteAvecInstructeur", label: "Priorité aux créneaux avec instructeur en cas de saturation", type: "boolean" },
          ]}
        />
      </Section>
    </div>
  );
}
