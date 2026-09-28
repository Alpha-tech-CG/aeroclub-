import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { logActivity } from "@/lib/activity";
import type { Flight, GpuInstance } from "@prisma/client";

/**
 * Orchestrateur des sessions simulateur — BOUCHON (stub).
 *
 * En production (CONTEXTE_ARCHITECTURE.md §4–5), ce module appellera l'API
 * OVH Public Cloud pour allumer/éteindre les instances L4-90 et Docker pour
 * lancer un conteneur FlightGear + Selkies-GStreamer par élève. Ici, il
 * applique déjà les vraies règles d'allocation (sessions max par instance,
 * extinction après inactivité, instance supplémentaire si saturation) mais
 * se contente de mettre à jour l'état en base : aucune machine n'est allumée.
 */

const BOOT_DELAY_MS = 4000; // temps simulé d'allumage d'une instance
const CONTAINER_DELAY_MS = 2500; // temps simulé de lancement d'un conteneur

const ACTIVE_FLIGHT = { status: { in: ["PREPARATION", "EN_COURS"] as ("PREPARATION" | "EN_COURS")[] } };

export async function activeSessionsByInstance() {
  const rows = await prisma.flight.groupBy({
    by: ["gpuInstanceId"],
    where: { ...ACTIVE_FLIGHT, gpuInstanceId: { not: null } },
    _count: true,
  });
  return new Map(rows.map((r) => [r.gpuInstanceId as string, r._count]));
}

export async function allocateSession(flight: Pick<Flight, "id">) {
  const rules = await getSetting("gpu");
  await sweepIdleInstances();

  const [instances, load] = await Promise.all([
    prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }),
    activeSessionsByInstance(),
  ]);
  const capacity = (i: GpuInstance) => Math.min(i.maxSessions, rules.maxSessionsParInstance);

  let instance =
    instances.find((i) => (i.status === "ACTIVE" || i.status === "DEMARRAGE") && (load.get(i.id) ?? 0) < capacity(i)) ??
    null;

  if (!instance) {
    const off = instances.find((i) => i.status === "ETEINTE");
    if (off) {
      instance = await prisma.gpuInstance.update({ where: { id: off.id }, data: { status: "DEMARRAGE", lastStartAt: new Date() } });
    } else {
      instance = await prisma.gpuInstance.create({
        data: {
          name: `gpu-l4-${String(instances.length + 1).padStart(2, "0")}`,
          status: "DEMARRAGE",
          maxSessions: rules.maxSessionsParInstance,
          lastStartAt: new Date(),
        },
      });
    }
    await logActivity({ category: "GPU", action: "instance_allumage", detail: `${instance.name} (simulé)` });
  }

  const containerId = `apv-sess-${flight.id.slice(-8)}`;
  await prisma.flight.update({ where: { id: flight.id }, data: { gpuInstanceId: instance.id, containerId } });
  await logActivity({ category: "GPU", action: "conteneur_lancement", detail: `${containerId} sur ${instance.name}` });
  return { instance, containerId };
}

/** Étape de préparation atteinte : "ALLUMAGE" | "CONTENEUR" | "PRETE". */
export async function sessionReadiness(flight: Pick<Flight, "gpuInstanceId" | "preparingAt">) {
  if (!flight.gpuInstanceId || !flight.preparingAt) return "ALLUMAGE" as const;
  const instance = await prisma.gpuInstance.findUnique({ where: { id: flight.gpuInstanceId } });
  if (!instance) return "ALLUMAGE" as const;

  const bootedAt = (instance.lastStartAt?.getTime() ?? 0) + BOOT_DELAY_MS;
  if (instance.status === "DEMARRAGE") {
    if (Date.now() < bootedAt) return "ALLUMAGE" as const;
    await prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ACTIVE" } });
  }
  // Le conteneur démarre une fois l'instance allumée (ou dès la demande si elle l'était déjà)
  const containerStart = Math.max(flight.preparingAt.getTime(), instance.status === "DEMARRAGE" ? bootedAt : 0);
  if (Date.now() - containerStart < CONTAINER_DELAY_MS) return "CONTENEUR" as const;
  return "PRETE" as const;
}

export async function releaseSession(flight: Pick<Flight, "id" | "containerId" | "gpuInstanceId">) {
  if (flight.containerId) {
    await logActivity({ category: "GPU", action: "conteneur_arret", detail: flight.containerId });
  }
  await sweepIdleInstances();
}

/** Éteint les instances sans session active depuis plus de N minutes (règle admin). */
export async function sweepIdleInstances() {
  const rules = await getSetting("gpu");
  // Fin de démarrage (simulée) des instances allumées depuis plus que le délai d'allumage
  await prisma.gpuInstance.updateMany({
    where: { status: "DEMARRAGE", lastStartAt: { lt: new Date(Date.now() - BOOT_DELAY_MS) } },
    data: { status: "ACTIVE" },
  });
  const load = await activeSessionsByInstance();
  const actives = await prisma.gpuInstance.findMany({ where: { status: "ACTIVE" } });
  const threshold = Date.now() - rules.extinctionApresInactiviteMin * 60 * 1000;

  for (const instance of actives) {
    if ((load.get(instance.id) ?? 0) > 0) continue;
    const lastFlight = await prisma.flight.findFirst({
      where: { gpuInstanceId: instance.id },
      orderBy: { endedAt: "desc" },
      select: { endedAt: true },
    });
    const lastActivity = Math.max(lastFlight?.endedAt?.getTime() ?? 0, instance.lastStartAt?.getTime() ?? 0);
    if (lastActivity < threshold) {
      await prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ETEINTE" } });
      await logActivity({ category: "GPU", action: "instance_extinction", detail: `${instance.name} inactive (simulé)` });
    }
  }
}

/**
 * Métriques de performance SIMULÉES (aucune instance réelle). En production :
 * exporteur Prometheus/DCGM sur l'instance GPU et statistiques WebRTC
 * (getStats) remontées par le lecteur de l'élève.
 */
export function simulatedMetrics(instance: GpuInstance, sessions: number) {
  if (instance.status !== "ACTIVE") return null;
  const seed = instance.name.length + sessions;
  const wobble = (n: number) => (Math.sin(Date.now() / 60000 + seed * n) + 1) / 2;
  return {
    cpuPct: Math.round(8 + sessions * 18 + wobble(1) * 6),
    gpuPct: Math.round(5 + sessions * 26 + wobble(2) * 8),
    memPct: Math.round(12 + sessions * 14 + wobble(3) * 4),
    netMbps: Math.round(sessions * 7.5 + wobble(4) * 2),
    latencyMs: Math.round(78 + wobble(5) * 20),
    fps: Math.round(sessions > 0 ? 52 - sessions * 4 + wobble(6) * 5 : 0),
    packetLossPct: Math.round(wobble(7) * 12) / 10,
  };
}
