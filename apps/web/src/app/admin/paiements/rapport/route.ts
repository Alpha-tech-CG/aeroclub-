import { getCurrentUser } from "@/lib/auth";
import { financialReport } from "@/lib/finance";
import { logActivity } from "@/lib/activity";
import { PAYMENT_METHODS } from "@/lib/referentiel";

const money = (cents: number) => (cents / 100).toFixed(0);

/**
 * Rapport financier (CSV « ; », compatible Excel) sur la sélection courante :
 * CA par période, heures vendues par type, revenus par méthode, remboursements et avoirs.
 */
export async function GET(request: Request) {
  const admin = await getCurrentUser();
  if (!admin || admin.role !== "ADMIN") return new Response("Accès refusé", { status: 403 });
  const filters = Object.fromEntries(new URL(request.url).searchParams);
  const r = await financialReport(filters);

  const lines: string[][] = [
    ["Rapport financier — Académie de Pilotage Virtuelle"],
    ["Période", filters.du ?? "début", filters.au ?? "aujourd'hui"],
    [],
    ["Synthèse", "Montant (FCFA)"],
    ["Chiffre d'affaires", money(r.revenueCents)],
    ["Remboursements", money(r.refundedCents)],
    ["Net", money(r.netCents)],
    ["Avoirs accordés", money(r.creditsGrantedCents)],
    ["Avoirs utilisés", money(r.creditsUsedCents)],
    ["Paiements échoués (nombre)", String(r.failed)],
    [],
    [`Chiffre d'affaires par ${r.grain}`, "CA", "Remboursé", "Heures vendues"],
    ...r.byPeriod.map(([k, v]) => [k, money(v.revenue), money(v.refunded), v.hours.toFixed(2)]),
    [],
    ["Heures de vol vendues par type", "Heures", "CA"],
    ...r.byType.map(([k, v]) => [k, v.hours.toFixed(2), money(v.amount)]),
    [],
    ["Revenus par méthode de paiement", "CA"],
    ...r.byMethod.map(([k, v]) => [PAYMENT_METHODS[k] ?? k, money(v)]),
  ];
  const csv = "﻿" + lines.map((l) => l.map((c) => (/[";\n]/.test(c) ? `"${c.replace(/"/g, '""')}"` : c)).join(";")).join("\r\n");

  await logActivity({ category: "PAIEMENT", action: "export_rapport_financier", actorId: admin.id, detail: `par ${r.grain}` });
  return new Response(csv, {
    headers: {
      "Content-Type": "text/csv; charset=utf-8",
      "Content-Disposition": `attachment; filename="rapport-financier-${new Date().toISOString().slice(0, 10)}.csv"`,
    },
  });
}
