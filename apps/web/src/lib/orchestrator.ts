import "server-only";
import { createHash, createHmac, randomBytes } from "node:crypto";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { logActivity } from "@/lib/activity";
import { DEFAULT_RUNWAY, weatherMetar } from "@/lib/referentiel";
import { containerRunning, dockerAlive, startSessionContainer, stopSessionContainer } from "@/lib/sim/docker";
import { getInstance, publicIpv4, shelveInstance, unshelveInstance } from "@/lib/sim/ovh";
import { turnSecretConfigured } from "@/lib/webrtc";
import type { Flight, GpuInstance } from "@prisma/client";

/**
 * Orchestrateur des sessions simulateur (CONTEXTE_ARCHITECTURE.md §4–5).
 *
 * SIMULATEUR_MODE :
 *  - "demo"   (défaut) : aucune machine ; états simulés, vol piloté dans le navigateur ;
 *  - "docker" : machines GPU déclarées dans l'admin (hôte fixe, toujours allumé),
 *               un conteneur FlightGear + Selkies par élève via l'API Docker ;
 *  - "ovh"    : comme "docker", mais les instances OVH L4 sont réveillées (unshelve)
 *               à la demande et remises en réserve (shelve) après inactivité.
 *
 * Règles d'allocation (paramètres admin « Instances GPU ») : sessions max par
 * instance, plafond d'instances allumées, places réservées aux créneaux les plus
 * prioritaires, allumage anticipé, extinction après inactivité.
 */

export type SimMode = "demo" | "docker" | "ovh";
export function simMode(): SimMode {
  const m = process.env.SIMULATEUR_MODE;
  return m === "docker" || m === "ovh" ? m : "demo";
}

export type Readiness = "FILE_ATTENTE" | "ALLUMAGE" | "CONTENEUR" | "PRETE" | "ERREUR";

const DEMO_BOOT_MS = 4000;
const DEMO_CONTAINER_MS = 2500;
const START_TIMEOUT_MS = 6 * 60_000; // allumage + FlightGear + chargement du relief
const SIM_IMAGE = () => process.env.SIM_IMAGE ?? "ghcr.io/academie-pilotage/simulateur:latest";
const PORT_BASE = () => Number(process.env.SIM_PORT_BASE ?? 8100);
const PORT_COUNT = 100;

const ACTIVE_FLIGHT = { status: { in: ["PREPARATION", "EN_COURS"] as ("PREPARATION" | "EN_COURS")[] } };

export async function activeSessionsByInstance() {
  const rows = await prisma.flight.groupBy({
    by: ["gpuInstanceId"],
    where: { ...ACTIVE_FLIGHT, gpuInstanceId: { not: null } },
    _count: true,
  });
  return new Map(rows.map((r) => [r.gpuInstanceId as string, r._count]));
}

/** Jeton de visionnage du flux (élève / instructeur), dérivé du secret de la plateforme. */
export function viewerToken(flightId: string, role: "ELEVE" | "INSTRUCTEUR") {
  return createHmac("sha256", process.env.AUTH_SECRET ?? "dev").update(`${flightId}:${role}`).digest("hex").slice(0, 40);
}

/** URL du flux pour un spectateur donné (null en mode démo). */
export function viewerStreamUrl(flight: Pick<Flight, "id" | "streamUrl">, role: "ELEVE" | "INSTRUCTEUR") {
  if (!flight.streamUrl) return null;
  return `${flight.streamUrl.replace(/\/$/, "")}/t/${viewerToken(flight.id, role)}/`;
}

export function viewerControlUrl(flight: Pick<Flight, "id" | "controlUrl">, role: "ELEVE" | "INSTRUCTEUR" = "ELEVE") {
  if (!flight.controlUrl) return null;
  return `${flight.controlUrl}?jeton=${viewerToken(flight.id, role)}`;
}

// ---------------------------------------------------------------------------
// Instances
// ---------------------------------------------------------------------------

async function bootInstance(instance: GpuInstance, reason: string) {
  const mode = simMode();
  if (mode === "ovh") {
    if (!instance.providerId) throw new Error(`Instance ${instance.name} sans identifiant OVH`);
    await unshelveInstance(instance.providerId);
  }
  const updated = await prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "DEMARRAGE", lastStartAt: new Date() } });
  await logActivity({ category: "GPU", action: "instance_allumage", detail: `${instance.name} — ${reason}${mode === "demo" ? " (simulé)" : ""}` });
  return updated;
}

async function shutdownInstance(instance: GpuInstance, reason: string) {
  const mode = simMode();
  if (mode === "docker") return instance; // machines fixes : jamais éteintes par la plateforme
  if (mode === "ovh" && instance.providerId) await shelveInstance(instance.providerId);
  const updated = await prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ETEINTE" } });
  await logActivity({ category: "GPU", action: "instance_extinction", detail: `${instance.name} — ${reason}${mode === "demo" ? " (simulé)" : ""}` });
  return updated;
}

/** Fait progresser une instance en cours de démarrage (réponse OVH, démon Docker joignable). */
async function refreshInstance(instance: GpuInstance): Promise<GpuInstance> {
  if (instance.status !== "DEMARRAGE") return instance;
  const mode = simMode();
  try {
    if (mode === "demo") {
      if (Date.now() - (instance.lastStartAt?.getTime() ?? 0) < DEMO_BOOT_MS) return instance;
      return prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ACTIVE" } });
    }
    let host = instance.host;
    if (mode === "ovh" && instance.providerId) {
      const ovh = await getInstance(instance.providerId);
      if (ovh.status === "ERROR") {
        await logActivity({ category: "GPU", action: "instance_erreur", level: "ERROR", detail: `${instance.name} : statut OVH ERROR` });
        return prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ERREUR" } });
      }
      if (ovh.status !== "ACTIVE") return instance;
      host = publicIpv4(ovh) ?? host;
    }
    if (!host || !(await dockerAlive(host))) return instance;
    return prisma.gpuInstance.update({ where: { id: instance.id }, data: { status: "ACTIVE", host } });
  } catch (e) {
    await logActivity({ category: "GPU", action: "instance_erreur", level: "ERROR", detail: `${instance.name} : ${(e as Error).message}` });
    return instance;
  }
}

// ---------------------------------------------------------------------------
// Allocation d'une session
// ---------------------------------------------------------------------------

async function flightPriority(flightId: string) {
  const [flight, maxType] = await Promise.all([
    prisma.flight.findUnique({ where: { id: flightId }, select: { booking: { select: { slot: { select: { slotType: { select: { priority: true } } } } } } } }),
    prisma.slotType.aggregate({ where: { archived: false }, _max: { priority: true } }),
  ]);
  const priority = flight?.booking.slot.slotType?.priority ?? 0;
  return { priority, isTop: priority >= (maxType._max.priority ?? 0) };
}

/**
 * Attribue une instance à la session. Retourne "FILE_ATTENTE" si aucune capacité
 * n'est disponible dans le respect des règles (le vol reste en préparation et
 * l'allocation est retentée à chaque interrogation).
 */
export async function allocateSession(flight: Pick<Flight, "id">): Promise<"ALLOUEE" | "FILE_ATTENTE"> {
  const rules = await getSetting("gpu");
  await sweepIdleInstances();

  const [instances, load, { isTop }] = await Promise.all([
    prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }),
    activeSessionsByInstance(),
    flightPriority(flight.id),
  ]);
  const capacity = (i: GpuInstance) => Math.min(i.maxSessions, rules.maxSessionsParInstance);
  const running = instances.filter((i) => i.status === "ACTIVE" || i.status === "DEMARRAGE");
  const free = (i: GpuInstance) => capacity(i) - (load.get(i.id) ?? 0);
  const totalFree = running.reduce((s, i) => s + Math.max(0, free(i)), 0);
  const reserved = isTop ? 0 : rules.placesReserveesPrioritaires;

  let instance: GpuInstance | null = totalFree - reserved >= 1 ? (running.find((i) => free(i) > 0) ?? null) : null;

  // Pas de place : allumer une instance supplémentaire si le plafond budgétaire le permet
  if (!instance && running.length < rules.maxInstances) {
    const off = instances.find((i) => i.status === "ETEINTE" && (simMode() !== "ovh" || i.providerId));
    if (off) {
      instance = await bootInstance(off, "demande de session");
    } else if (simMode() === "demo") {
      const created = await prisma.gpuInstance.create({
        data: { name: `gpu-l4-${String(instances.length + 1).padStart(2, "0")}`, status: "ETEINTE", maxSessions: rules.maxSessionsParInstance },
      });
      instance = await bootInstance(created, "capacité insuffisante");
    }
    // La nouvelle instance doit elle-même laisser les places réservées aux créneaux prioritaires
    if (instance && !isTop && totalFree + capacity(instance) - reserved < 1) instance = null;
  }

  if (!instance) {
    await logActivity({ category: "GPU", action: "session_en_file", level: "WARN", detail: `${flight.id} : aucune capacité (priorité ${isTop ? "haute" : "normale"})` });
    return "FILE_ATTENTE";
  }
  await prisma.flight.update({ where: { id: flight.id }, data: { gpuInstanceId: instance.id } });
  return "ALLOUEE";
}

/** Lance le conteneur de session sur une instance active. */
async function launchContainer(flightId: string, instance: GpuInstance) {
  const flight = await prisma.flight.findUniqueOrThrow({ where: { id: flightId }, include: { booking: { include: { slot: true } } } });
  const mode = simMode();

  if (mode === "demo") {
    await prisma.flight.update({
      where: { id: flightId },
      data: { containerId: `apv-sess-${flightId.slice(-8)}`, simReadyAt: new Date(Date.now() + DEMO_CONTAINER_MS) },
    });
    await logActivity({ category: "GPU", action: "conteneur_lancement", detail: `apv-sess-${flightId.slice(-8)} sur ${instance.name} (simulé)` });
    return;
  }

  if (!instance.host) throw new Error(`Instance ${instance.name} sans adresse`);
  const used = new Set(
    (await prisma.flight.findMany({ where: { ...ACTIVE_FLIGHT, gpuInstanceId: instance.id, simPort: { not: null } }, select: { simPort: true } })).map((f) => f.simPort)
  );
  const port = Array.from({ length: PORT_COUNT }, (_, i) => PORT_BASE() + i).find((p) => !used.has(p));
  if (!port) throw new Error(`Plus de port libre sur ${instance.name}`);

  const bridgeToken = randomBytes(24).toString("hex");
  // URL publique : SIM_PUBLIC_URL, ex. « https://{name}.sim.academie.cg:{port} » (certificat TLS par nom DNS)
  const base = (process.env.SIM_PUBLIC_URL ?? "https://{host}:{port}")
    .replace("{host}", instance.host)
    .replace("{name}", instance.name)
    .replace("{port}", String(port));
  // Par défaut, le pont n'écoute que sur 127.0.0.1:(port+1000) et Caddy (TLS) publie le port public
  const direct = process.env.SIM_DIRECT_PORTS === "1";
  const env: Record<string, string> = {
    APV_PLATFORM_URL: process.env.PLATFORM_URL ?? "http://localhost:3000",
    APV_FLIGHT_ID: flightId,
    APV_BRIDGE_TOKEN: bridgeToken,
    APV_VIEW_TOKENS: `${viewerToken(flightId, "ELEVE")},${viewerToken(flightId, "INSTRUCTEUR")}`,
    APV_AIRPORT: "FCBB",
    APV_RUNWAY: flight.booking.slot.runway ?? DEFAULT_RUNWAY,
    APV_METAR: weatherMetar(flight.booking.slot.weather),
    APV_AIRCRAFT: "c172p",
    APV_EXERCISE: flight.exercise,
    // Selkies-GStreamer : encodage matériel NVENC 720p, débit adaptatif (CONTEXTE_ARCHITECTURE.md §5.1)
    SELKIES_ENCODER: "nvh264enc",
    SELKIES_FRAMERATE: "60",
    SELKIES_VIDEO_BITRATE: "6000",
    SELKIES_CONGESTION_CONTROL: "true",
    DISPLAY_SIZEW: "1280",
    DISPLAY_SIZEH: "720",
    ...(turnSecretConfigured()
      ? {
          SELKIES_TURN_HOST: process.env.TURN_HOST ?? "",
          SELKIES_TURN_PORT: process.env.TURN_PORT ?? "3478",
          SELKIES_TURN_SHARED_SECRET: process.env.TURN_SHARED_SECRET ?? "",
          SELKIES_TURN_PROTOCOL: process.env.TURN_PROTOCOL ?? "udp",
        }
      : {}),
  };

  const containerId = await startSessionContainer(instance.host, {
    name: `apv-sess-${flightId}`,
    image: SIM_IMAGE(),
    env,
    hostPort: direct ? port : port + 1000,
    hostIp: direct ? "0.0.0.0" : "127.0.0.1",
    sceneryDir: process.env.SIM_SCENERY_DIR || undefined,
  });
  await prisma.flight.update({
    where: { id: flightId },
    data: {
      containerId,
      simPort: port,
      streamUrl: base,
      controlUrl: `${base.replace(/^http/, "ws").replace(/\/$/, "")}/controles`,
      bridgeTokenHash: createHash("sha256").update(bridgeToken).digest("hex"),
    },
  });
  await logActivity({ category: "GPU", action: "conteneur_lancement", detail: `${containerId.slice(0, 12)} sur ${instance.name}:${port}` });
}

/** État de préparation de la session (appelé toutes les ~1,5 s par la page de vol). */
export async function sessionReadiness(flightId: string): Promise<Readiness> {
  let flight = await prisma.flight.findUniqueOrThrow({ where: { id: flightId } });

  if (!flight.gpuInstanceId) {
    if ((await allocateSession(flight)) === "FILE_ATTENTE") return "FILE_ATTENTE";
    flight = await prisma.flight.findUniqueOrThrow({ where: { id: flightId } });
  }
  const current = await prisma.gpuInstance.findUnique({ where: { id: flight.gpuInstanceId! } });
  if (!current) return "ERREUR";
  const instance = await refreshInstance(current);
  if (instance.status === "ERREUR") return "ERREUR";
  if (instance.status !== "ACTIVE") return "ALLUMAGE";

  if (!flight.containerId) {
    try {
      await launchContainer(flight.id, instance);
    } catch (e) {
      await logActivity({ category: "GPU", action: "conteneur_erreur", level: "ERROR", detail: `${flight.id} : ${(e as Error).message}` });
      return "ERREUR";
    }
    return "CONTENEUR";
  }
  if (flight.simReadyAt && flight.simReadyAt.getTime() <= Date.now()) return "PRETE";
  if (simMode() !== "demo" && flight.preparingAt && Date.now() - flight.preparingAt.getTime() > START_TIMEOUT_MS) {
    await logActivity({ category: "GPU", action: "session_timeout", level: "ERROR", detail: `${flight.id} : simulateur non prêt après 6 min` });
    return "ERREUR";
  }
  return "CONTENEUR";
}

export async function releaseSession(flight: Pick<Flight, "id" | "containerId" | "gpuInstanceId">) {
  if (flight.containerId) {
    if (simMode() !== "demo" && flight.gpuInstanceId) {
      const instance = await prisma.gpuInstance.findUnique({ where: { id: flight.gpuInstanceId } });
      if (instance?.host) {
        try {
          await stopSessionContainer(instance.host, flight.containerId);
        } catch (e) {
          await logActivity({ category: "GPU", action: "conteneur_erreur", level: "ERROR", detail: `arrêt ${flight.containerId.slice(0, 12)} : ${(e as Error).message}` });
        }
      }
    }
    await logActivity({ category: "GPU", action: "conteneur_arret", detail: flight.containerId.slice(0, 24) });
  }
  await sweepIdleInstances();
}

/** Met en réserve les instances sans session active depuis plus de N minutes (règle admin). */
export async function sweepIdleInstances() {
  const rules = await getSetting("gpu");
  for (const starting of await prisma.gpuInstance.findMany({ where: { status: "DEMARRAGE" } })) await refreshInstance(starting);

  const load = await activeSessionsByInstance();
  const actives = await prisma.gpuInstance.findMany({ where: { status: "ACTIVE" } });
  const threshold = Date.now() - rules.extinctionApresInactiviteMin * 60 * 1000;
  const soon = await upcomingDemand(rules.allumageAnticipeMin);

  for (const instance of actives) {
    if ((load.get(instance.id) ?? 0) > 0) continue;
    const lastFlight = await prisma.flight.findFirst({ where: { gpuInstanceId: instance.id }, orderBy: { endedAt: "desc" }, select: { endedAt: true } });
    const lastActivity = Math.max(lastFlight?.endedAt?.getTime() ?? 0, instance.lastStartAt?.getTime() ?? 0);
    // On garde l'instance si des vols payés commencent bientôt (allumage anticipé)
    if (lastActivity < threshold && soon === 0) await shutdownInstance(instance, "inactive");
  }
}

async function upcomingDemand(minutes: number) {
  const now = new Date();
  return prisma.booking.count({
    where: { status: "PAYE", flight: null, slot: { startsAt: { gte: now, lte: new Date(now.getTime() + minutes * 60_000) } } },
  });
}

/**
 * Allumage anticipé (tâche planifiée) : allume assez d'instances pour les vols
 * payés qui commencent dans les N prochaines minutes, dans la limite du plafond.
 */
export async function preheatInstances() {
  const rules = await getSetting("gpu");
  const demand = await upcomingDemand(rules.allumageAnticipeMin);
  if (demand === 0) return 0;

  const [instances, load] = await Promise.all([prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }), activeSessionsByInstance()]);
  const capacity = (i: GpuInstance) => Math.min(i.maxSessions, rules.maxSessionsParInstance);
  const running = instances.filter((i) => i.status === "ACTIVE" || i.status === "DEMARRAGE");
  let free = running.reduce((s, i) => s + Math.max(0, capacity(i) - (load.get(i.id) ?? 0)), 0);
  let booted = 0;
  for (const off of instances.filter((i) => i.status === "ETEINTE" && (simMode() !== "ovh" || i.providerId))) {
    if (free >= demand || running.length + booted >= rules.maxInstances) break;
    await bootInstance(off, `allumage anticipé (${demand} vol(s) dans ${rules.allumageAnticipeMin} min)`);
    free += capacity(off);
    booted += 1;
  }
  return booted;
}

/** Allumage / extinction manuels depuis l'admin. */
export async function setInstanceState(instanceId: string, target: "ACTIVE" | "ETEINTE" | "ERREUR") {
  const instance = await prisma.gpuInstance.findUniqueOrThrow({ where: { id: instanceId } });
  if (target === "ACTIVE") return bootInstance(instance, "allumage manuel");
  if (target === "ETEINTE") return shutdownInstance(instance, "extinction manuelle");
  return prisma.gpuInstance.update({ where: { id: instanceId }, data: { status: "ERREUR" } });
}

/** Vérifie qu'un conteneur de session tourne encore (supervision). */
export async function sessionAlive(flight: Pick<Flight, "containerId" | "gpuInstanceId">) {
  if (simMode() === "demo" || !flight.containerId || !flight.gpuInstanceId) return true;
  const instance = await prisma.gpuInstance.findUnique({ where: { id: flight.gpuInstanceId } });
  if (!instance?.host) return false;
  try {
    return await containerRunning(instance.host, flight.containerId);
  } catch {
    return false;
  }
}

/**
 * Métriques de performance SIMULÉES. En production : exporteur DCGM/Prometheus
 * sur l'instance et statistiques WebRTC (getStats) remontées par le lecteur.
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

export type InstanceMetrics = {
  simulated: boolean;
  gpuPct?: number;
  gpuMemPct?: number;
  cpuPct?: number;
  cpuLoad?: number;
  memPct?: number;
  netMbps?: number;
  latencyMs?: number;
  fps?: number;
  packetLossPct?: number;
};

/**
 * Métriques d'une instance : réelles (remontées par les ponts de session depuis
 * moins de 2 min : GPU via nvidia-smi, images/s de FlightGear, charge CPU) ou
 * simulées en mode démo.
 */
export function instanceMetrics(instance: GpuInstance, sessions: number): InstanceMetrics | null {
  if (simMode() === "demo") {
    const m = simulatedMetrics(instance, sessions);
    return m ? { simulated: true, ...m } : null;
  }
  if (!instance.metrics || !instance.metricsAt || Date.now() - instance.metricsAt.getTime() > 120_000) return null;
  try {
    return { simulated: false, ...(JSON.parse(instance.metrics) as Omit<InstanceMetrics, "simulated">) };
  } catch {
    return null;
  }
}
