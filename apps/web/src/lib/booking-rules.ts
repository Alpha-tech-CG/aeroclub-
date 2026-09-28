import "server-only";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";

export const DEFAULT_PRICE_CENTS = 1_500_000; // 15 000 FCFA, repère budgétaire (CONTEXTE_ARCHITECTURE.md §10)

/** Fenêtre pendant laquelle le bouton « Voler » est actif : 10 min avant le créneau → fin du créneau. */
export async function flightWindow(slot: { startsAt: Date; endsAt: Date }) {
  const { volHorsCreneau } = await getSetting("reservation");
  const opensAt = new Date(slot.startsAt.getTime() - 10 * 60 * 1000);
  const now = Date.now();
  const inWindow = now >= opensAt.getTime() && now <= slot.endsAt.getTime();
  return { open: volHorsCreneau || inWindow, inWindow, opensAt, bypass: volHorsCreneau && !inWindow };
}

/** Règle d'annulation : remboursement selon le délai restant avant le créneau. */
export async function cancellationTerms(slotStartsAt: Date, paidCents: number) {
  const rules = await getSetting("reservation");
  const hoursLeft = (slotStartsAt.getTime() - Date.now()) / 3_600_000;
  const inTime = hoursLeft >= rules.delaiAnnulationH;
  const pct = inTime ? rules.remboursementPct : rules.remboursementTardifPct;
  return {
    inTime,
    pct,
    refundCents: Math.round((paidCents * pct) / 100),
    mode: rules.modeRemboursement,
    deadlineH: rules.delaiAnnulationH,
    canMove: rules.deplacementActive && inTime,
  };
}

export async function creditBalance(userId: string) {
  const agg = await prisma.creditEntry.aggregate({ where: { userId }, _sum: { amountCents: true } });
  return agg._sum.amountCents ?? 0;
}

export function paidAmount(payments: Array<{ status: string; amountCents: number }>) {
  return payments.filter((p) => p.status === "REUSSI").reduce((s, p) => s + p.amountCents, 0);
}
