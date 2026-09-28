import { prisma } from "@/lib/prisma";
import { activeSessionsByInstance, instanceMetrics, simMode, sweepIdleInstances } from "@/lib/orchestrator";
import { addGpuInstanceAction, setGpuStatusAction, updateGpuInstanceAction } from "@/actions/admin-actions";
import { fmtDateTime } from "@/lib/format";
import { GPU_STATUS } from "@/lib/labels";
import { Badge, btnSmall, Card, Empty, FlashMessage, inputClass, Notice, PageHeader, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";

const MESSAGES: Record<string, string> = {
  instance_ajoutee: "Instance déclarée ✔",
  instance_modifiee: "Instance mise à jour ✔",
  nom_existant: "Une instance porte déjà ce nom.",
  sessions_en_cours: "Impossible d'éteindre une instance qui porte des sessions en cours.",
  action_impossible: "L'action a échoué (voir le journal technique, catégorie GPU).",
  parametres_enregistres: "Règles d'allocation enregistrées ✔",
};

const MODE_TEXT = {
  demo: "Mode démo (SIMULATEUR_MODE=demo) : aucune machine n'est pilotée, les métriques sont simulées et le vol se fait dans le navigateur de l'élève.",
  docker: "Mode docker : les machines GPU déclarées ci-dessous sont supposées allumées en permanence ; un conteneur FlightGear + Selkies est lancé par élève via l'API Docker (TLS).",
  ovh: "Mode OVH : les instances sont réveillées (unshelve) à la demande ou par l'allumage anticipé, et remises en réserve (shelve, facturation arrêtée) après inactivité.",
};

export default async function GpuPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string }> }) {
  const { ok, erreur } = await searchParams;
  await sweepIdleInstances();
  const mode = simMode();
  const [instances, load, flights] = await Promise.all([
    prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }),
    activeSessionsByInstance(),
    prisma.flight.findMany({ where: { status: { in: ["PREPARATION", "EN_COURS"] } }, include: { user: { select: { name: true } } } }),
  ]);
  const totalSessions = [...load.values()].reduce((a, b) => a + b, 0);
  const capacity = instances.filter((i) => i.status === "ACTIVE").reduce((a, i) => a + i.maxSessions, 0);
  const waiting = flights.filter((f) => !f.gpuInstanceId).length;

  return (
    <div className="space-y-10">
      <PageHeader title="Instances GPU" subtitle="Instances OVH L4-90 portant les conteneurs simulateur (FlightGear + Selkies-GStreamer)." />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />
      <Notice tone={mode === "demo" ? "amber" : "blue"}>{MODE_TEXT[mode]} Configuration : docs/deploiement.md.</Notice>

      <div className="grid gap-4 sm:grid-cols-5">
        <Stat label="Instances actives" value={`${instances.filter((i) => i.status === "ACTIVE").length}/${instances.length}`} />
        <Stat label="Sessions en cours" value={totalSessions} />
        <Stat label="En file d'attente" value={waiting} />
        <Stat label="Capacité disponible" value={Math.max(0, capacity - totalSessions)} hint="sessions" />
        <Stat label="Coût estimé" value={`${(instances.filter((i) => i.status === "ACTIVE" || i.status === "DEMARRAGE").length * 1.44).toFixed(2)} €/h`} hint="≈ 1,44 €/h par L4-90" />
      </div>

      <Section title="État des instances">
        {instances.length === 0 ? (
          <Empty>Aucune instance déclarée{mode === "demo" ? " : l'orchestrateur en créera une au premier vol." : "."}</Empty>
        ) : (
          <div className="grid gap-3 md:grid-cols-2">
            {instances.map((i) => {
              const sessions = load.get(i.id) ?? 0;
              const m = instanceMetrics(i, sessions);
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
                      {m.gpuPct !== undefined && <span>GPU {m.gpuPct} %</span>}
                      {m.gpuMemPct !== undefined && <span>VRAM {m.gpuMemPct} %</span>}
                      {m.cpuPct !== undefined && <span>CPU {m.cpuPct} %</span>}
                      {m.cpuLoad !== undefined && <span>Charge CPU {m.cpuLoad}</span>}
                      {m.memPct !== undefined && <span>Mémoire {m.memPct} %</span>}
                      {m.netMbps !== undefined && <span>Réseau {m.netMbps} Mbit/s</span>}
                      {m.latencyMs !== undefined && <span>Latence {m.latencyMs} ms</span>}
                      {m.fps !== undefined && <span>{m.fps} i/s</span>}
                      {m.packetLossPct !== undefined && <span>Pertes {m.packetLossPct} %</span>}
                      <span className="opacity-50">{m.simulated ? "(simulé)" : `(réel, ${i.metricsAt ? fmtDateTime.format(i.metricsAt) : ""})`}</span>
                    </div>
                  ) : (
                    <p className="text-xs text-black/50 dark:text-white/50">Pas de métriques récentes.</p>
                  )}
                  {mode !== "demo" && (
                    <form action={updateGpuInstanceAction} className="flex flex-wrap gap-1 text-xs">
                      <input type="hidden" name="id" value={i.id} />
                      <input name="host" defaultValue={i.host ?? ""} placeholder="Adresse IP / DNS" className="w-36 rounded border border-black/10 bg-transparent px-1 py-0.5 dark:border-white/10" />
                      {mode === "ovh" && (
                        <input name="providerId" defaultValue={i.providerId ?? ""} placeholder="ID instance OVH" className="w-44 rounded border border-black/10 bg-transparent px-1 py-0.5 dark:border-white/10" />
                      )}
                      <input name="maxSessions" type="number" min={1} defaultValue={i.maxSessions} className="w-14 rounded border border-black/10 bg-transparent px-1 py-0.5 dark:border-white/10" aria-label="Sessions max" />
                      <SubmitButton className={btnSmall}>Enregistrer</SubmitButton>
                    </form>
                  )}
                  <div className="flex flex-wrap gap-1">
                    {(["ACTIVE", "ETEINTE", "ERREUR"] as const)
                      .filter((st) => st !== i.status)
                      .map((st) => (
                        <form key={st} action={setGpuStatusAction}>
                          <input type="hidden" name="id" value={i.id} />
                          <input type="hidden" name="status" value={st} />
                          <SubmitButton className={btnSmall} confirm={st === "ETEINTE" ? `Éteindre ${i.name} ?` : undefined}>
                            {st === "ACTIVE" ? "Allumer" : st === "ETEINTE" ? (mode === "ovh" ? "Mettre en réserve" : "Éteindre") : "Marquer en erreur"}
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
                ✈️ {f.user.name} —{" "}
                {f.gpuInstanceId ? (
                  <>
                    conteneur <code>{f.containerId?.slice(0, 24) ?? "en cours de lancement"}</code> sur {instances.find((i) => i.id === f.gpuInstanceId)?.name ?? "—"}
                    {f.simPort && ` (port ${f.simPort})`}
                  </>
                ) : (
                  "en file d'attente"
                )}
              </li>
            ))}
          </ul>
        )}
        <form action={addGpuInstanceAction} className="flex flex-wrap gap-2 text-sm">
          <input name="name" placeholder="Nom (ex. gpu-l4-02)" className={`${inputClass} w-44`} />
          <input name="region" placeholder="Région (GRA, SBG…)" className={`${inputClass} w-36`} />
          {mode !== "demo" && <input name="host" placeholder="Adresse IP / DNS" className={`${inputClass} w-40`} />}
          {mode === "ovh" && <input name="providerId" placeholder="ID instance OVH" className={`${inputClass} w-48`} />}
          <input name="maxSessions" type="number" min={1} defaultValue={3} className={`${inputClass} w-20`} aria-label="Sessions maximum" />
          <SubmitButton className={btnSmall}>Déclarer une instance</SubmitButton>
        </form>
      </Section>

      <Section title="Règles d'allocation des ressources GPU">
        <SettingsForm
          section="gpu"
          fields={[
            { key: "maxSessionsParInstance", label: "Nombre maximum de sessions par instance", type: "number", help: "Objectif 2 à 4 par L4, à confirmer par test de charge (CONTEXTE_ARCHITECTURE.md §5.1)." },
            { key: "maxInstances", label: "Nombre maximum d'instances allumées simultanément (plafond budgétaire)", type: "number" },
            { key: "placesReserveesPrioritaires", label: "Places gardées libres pour les créneaux de priorité la plus haute", type: "number", help: "La priorité se règle par type de créneau (page Créneaux). Les autres vols passent en file d'attente plutôt que d'occuper ces places." },
            { key: "allumageAnticipeMin", label: "Allumage anticipé avant un vol payé", type: "number", suffix: "minutes", help: "Exécuté par la tâche planifiée (/api/cron) ; une instance n'est pas éteinte si un vol commence dans ce délai." },
            { key: "extinctionApresInactiviteMin", label: "Extinction / mise en réserve après inactivité", type: "number", suffix: "minutes" },
          ]}
        />
      </Section>
    </div>
  );
}
