import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { paymentWhere } from "@/lib/finance";
import { logActivity } from "@/lib/activity";

function csvCell(v: unknown) {
  const s = String(v ?? "");
  return /[";\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

/** Export CSV (séparateur « ; », compatible Excel en français) des transactions filtrées. */
export async function GET(request: Request) {
  const admin = await getCurrentUser();
  if (!admin || admin.role !== "ADMIN") return new Response("Accès refusé", { status: 403 });
  const sp = Object.fromEntries(new URL(request.url).searchParams);

  const payments = await prisma.payment.findMany({
    where: paymentWhere(sp),
    include: { booking: { include: { user: true, slot: { include: { slotType: true } } } } },
    orderBy: { createdAt: "asc" },
  });

  const header = ["date", "reference", "eleve", "email", "methode", "statut", "montant", "devise", "type_creneau", "debut_creneau", "duree_min", "rembourse_le", "motif_remboursement"];
  const rows = payments.map((p) => [
    p.createdAt.toISOString(),
    p.reference,
    p.booking.user.name,
    p.booking.user.email,
    p.provider,
    p.status,
    (p.amountCents / 100).toFixed(0),
    p.currency,
    p.booking.slot.slotType?.name ?? "",
    p.booking.slot.startsAt.toISOString(),
    Math.round((p.booking.slot.endsAt.getTime() - p.booking.slot.startsAt.getTime()) / 60000),
    p.refundedAt?.toISOString() ?? "",
    p.refundReason ?? "",
  ]);
  const csv = "﻿" + [header, ...rows].map((r) => r.map(csvCell).join(";")).join("\r\n");

  await logActivity({ category: "PAIEMENT", action: "export_rapport_financier", actorId: admin.id, detail: `${payments.length} transaction(s)` });
  return new Response(csv, {
    headers: {
      "Content-Type": "text/csv; charset=utf-8",
      "Content-Disposition": `attachment; filename="transactions-${new Date().toISOString().slice(0, 10)}.csv"`,
    },
  });
}
