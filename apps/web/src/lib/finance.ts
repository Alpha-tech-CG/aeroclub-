import "server-only";
import { prisma } from "@/lib/prisma";
import type { Prisma } from "@prisma/client";

export type PaymentFilters = { q?: string; du?: string; au?: string; statut?: string; methode?: string; min?: string; max?: string };

export function paymentWhere(f: PaymentFilters): Prisma.PaymentWhereInput {
  const q = f.q?.trim();
  return {
    ...(q ? { OR: [{ reference: { contains: q } }, { booking: { user: { OR: [{ name: { contains: q } }, { email: { contains: q } }] } } }] } : {}),
    ...(f.statut ? { status: f.statut as Prisma.EnumPaymentStatusFilter["equals"] } : {}),
    ...(f.methode ? { provider: f.methode } : {}),
    ...(f.du || f.au
      ? {
          createdAt: {
            ...(f.du ? { gte: new Date(`${f.du}T00:00:00+01:00`) } : {}),
            ...(f.au ? { lt: new Date(new Date(`${f.au}T00:00:00+01:00`).getTime() + 86_400_000) } : {}),
          },
        }
      : {}),
    ...(f.min || f.max
      ? {
          amountCents: {
            ...(f.min ? { gte: Math.round(Number(f.min) * 100) } : {}),
            ...(f.max ? { lte: Math.round(Number(f.max) * 100) } : {}),
          },
        }
      : {}),
  };
}

/** Rapport financier sur une sélection de paiements. */
export async function financialReport(f: PaymentFilters) {
  const payments = await prisma.payment.findMany({
    where: paymentWhere(f),
    include: { booking: { include: { slot: { include: { slotType: true } } } } },
  });
  const credits = await prisma.creditEntry.findMany({
    where: f.du || f.au ? { createdAt: (paymentWhere(f).createdAt as Prisma.DateTimeFilter) ?? undefined } : {},
  });

  const ok = payments.filter((p) => p.status === "REUSSI" || p.status === "REMBOURSE");
  const refunded = payments.filter((p) => p.status === "REMBOURSE");
  const revenue = ok.reduce((s, p) => s + p.amountCents, 0);
  const refundedTotal = refunded.reduce((s, p) => s + p.amountCents, 0);

  const byMethod = new Map<string, number>();
  for (const p of ok) byMethod.set(p.provider, (byMethod.get(p.provider) ?? 0) + p.amountCents);

  const byType = new Map<string, { hours: number; amount: number }>();
  for (const p of ok) {
    const slot = p.booking.slot;
    const key = slot.slotType?.name ?? "Sans type";
    const cur = byType.get(key) ?? { hours: 0, amount: 0 };
    cur.hours += (slot.endsAt.getTime() - slot.startsAt.getTime()) / 3_600_000;
    cur.amount += p.amountCents;
    byType.set(key, cur);
  }

  const byMonth = new Map<string, number>();
  for (const p of ok) {
    const key = p.createdAt.toISOString().slice(0, 7);
    byMonth.set(key, (byMonth.get(key) ?? 0) + p.amountCents);
  }

  return {
    count: payments.length,
    revenueCents: revenue,
    refundedCents: refundedTotal,
    netCents: revenue - refundedTotal,
    failed: payments.filter((p) => p.status === "ECHOUE").length,
    creditsGrantedCents: credits.filter((c) => c.amountCents > 0).reduce((s, c) => s + c.amountCents, 0),
    creditsUsedCents: -credits.filter((c) => c.amountCents < 0).reduce((s, c) => s + c.amountCents, 0),
    byMethod: [...byMethod.entries()].sort((a, b) => b[1] - a[1]),
    byType: [...byType.entries()].sort((a, b) => b[1].amount - a[1].amount),
    byMonth: [...byMonth.entries()].sort(),
  };
}
