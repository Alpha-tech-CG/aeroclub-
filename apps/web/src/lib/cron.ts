import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { logActivity, notify } from "@/lib/activity";
import { preheatInstances, releaseSession, sweepIdleInstances } from "@/lib/orchestrator";
import { finalizeFlight } from "@/lib/flight-finalize";
import { refreshPendingPayment } from "@/lib/payments/settle";
import { exerciseLabel } from "@/lib/referentiel";
import { fmtLongDateTime } from "@/lib/format";

/**
 * Tâches planifiées de la plateforme, exécutées chaque minute via /api/cron
 * (conteneur « cron » du docker-compose en production, `npm run cron` en dev).
 * Chaque tâche est idempotente : une exécution manquée ou doublée est sans effet.
 */

async function sendReminders() {
  const rules = await getSetting("notifications");
  const now = Date.now();
  let sent = 0;

  const windows = [
    { enabled: rules.rappel24h, field: "reminder24hAt" as const, from: now + 60 * 60_000, to: now + 24 * 3600_000, label: "demain" },
    { enabled: rules.rappel1h, field: "reminder1hAt" as const, from: now, to: now + 60 * 60_000, label: "dans moins d'une heure" },
  ];
  for (const w of windows) {
    if (!w.enabled) continue;
    const bookings = await prisma.booking.findMany({
      where: { status: "PAYE", [w.field]: null, slot: { startsAt: { gt: new Date(w.from), lte: new Date(w.to) } } },
      include: { slot: true, user: { select: { name: true } } },
    });
    for (const b of bookings) {
      const when = fmtLongDateTime.format(b.slot.startsAt);
      await notify(b.userId, {
        title: `Rappel : votre vol ${w.label}`,
        body: `Vol « ${exerciseLabel(b.exercise)} » le ${when}. Le bouton « Voler » s'active 10 minutes avant le créneau.`,
        link: "/eleve/vols",
        email: true,
      });
      if (b.slot.instructorId) {
        await notify(b.slot.instructorId, {
          title: `Rappel : vol ${w.label}`,
          body: `${b.user.name} — ${exerciseLabel(b.exercise)} le ${when}.`,
          link: "/instructeur/planning",
          email: true,
        });
      }
      await prisma.booking.update({ where: { id: b.id }, data: { [w.field]: new Date() } });
      sent += 1;
    }
  }
  return sent;
}

/** Sessions abandonnées : plus de télémétrie depuis 20 min, ou créneau terminé depuis 15 min. */
async function closeAbandonedFlights() {
  const now = Date.now();
  const flights = await prisma.flight.findMany({
    where: { status: "EN_COURS" },
    include: { booking: { include: { slot: true } } },
  });
  let closed = 0;
  for (const f of flights) {
    const lastSign = (f.lastTelemetryAt ?? f.startedAt ?? f.createdAt).getTime();
    if (now - lastSign > 20 * 60_000 || now - f.booking.slot.endsAt.getTime() > 15 * 60_000) {
      await finalizeFlight(f.id, "FIN_CRENEAU");
      closed += 1;
    }
  }

  // Préparations bloquées (> 30 min) : session annulée, la réservation reste payée pour réessayer
  const stuck = await prisma.flight.findMany({ where: { status: "PREPARATION", preparingAt: { lt: new Date(now - 30 * 60_000) } } });
  for (const f of stuck) {
    await releaseSession(f);
    await prisma.flight.delete({ where: { id: f.id } });
    await notify(f.userId, {
      title: "Session de vol non démarrée",
      body: "La préparation du simulateur a échoué. Votre réservation reste valable : relancez « Voler » ou contactez l'académie.",
      link: "/eleve/vols",
    });
    await logActivity({ category: "GPU", action: "preparation_abandonnee", level: "WARN", userId: f.userId, detail: f.id });
    closed += 1;
  }
  return closed;
}

async function refreshPayments() {
  const pending = await prisma.payment.findMany({ where: { status: "EN_ATTENTE" }, select: { id: true } });
  for (const p of pending) await refreshPendingPayment(p.id);
  return pending.length;
}

export async function runScheduledTasks() {
  const result: Record<string, number | string> = {};
  const tasks: Array<[string, () => Promise<number | void>]> = [
    ["rappels", sendReminders],
    ["paiements", refreshPayments],
    ["sessionsCloses", closeAbandonedFlights],
    ["instancesAllumees", preheatInstances],
    ["veilleGpu", async () => sweepIdleInstances()],
  ];
  for (const [name, task] of tasks) {
    try {
      result[name] = (await task()) ?? "ok";
    } catch (e) {
      result[name] = `erreur : ${(e as Error).message}`;
      await logActivity({ category: "SYSTEME", action: `cron_${name}_erreur`, level: "ERROR", detail: (e as Error).message });
    }
  }
  return result;
}
