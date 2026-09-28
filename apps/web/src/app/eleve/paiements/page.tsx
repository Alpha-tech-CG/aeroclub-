import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { creditBalance } from "@/lib/booking-rules";
import { fmtDateTime, formatMoney } from "@/lib/format";
import { PAYMENT_STATUS } from "@/lib/labels";
import { PAYMENT_METHODS } from "@/lib/referentiel";
import { Badge, Empty, PageHeader, Section, Stat } from "@/components/ui";

export default async function PaiementsPage() {
  const user = (await getCurrentUser())!;
  const [payments, credits, balance] = await Promise.all([
    prisma.payment.findMany({
      where: { booking: { userId: user.id } },
      include: { booking: { include: { slot: true } } },
      orderBy: { createdAt: "desc" },
    }),
    prisma.creditEntry.findMany({ where: { userId: user.id }, orderBy: { createdAt: "desc" } }),
    creditBalance(user.id),
  ]);
  const totalPaid = payments.filter((p) => p.status === "REUSSI").reduce((s, p) => s + p.amountCents, 0);

  return (
    <div className="space-y-8">
      <PageHeader title="Mes paiements" subtitle="Historique des transactions et des avoirs." />
      <div className="grid gap-4 sm:grid-cols-3">
        <Stat label="Total payé" value={formatMoney(totalPaid)} />
        <Stat label="Avoir disponible" value={formatMoney(balance)} />
        <Stat label="Transactions" value={payments.length} />
      </div>

      <Section title="Transactions">
        {payments.length === 0 ? (
          <Empty>Aucun paiement pour le moment.</Empty>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[640px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Date</th>
                  <th>Moyen</th>
                  <th>Référence</th>
                  <th>Statut</th>
                  <th className="text-right">Montant</th>
                </tr>
              </thead>
              <tbody>
                {payments.map((p) => (
                  <tr key={p.id} className="border-t border-black/10 align-top dark:border-white/10">
                    <td className="py-2">
                      <Link href={`/eleve/reservation/${p.bookingId}`} className="text-blue-600 hover:underline">
                        {fmtDateTime.format(p.createdAt)}
                      </Link>
                    </td>
                    <td>
                      {PAYMENT_METHODS[p.provider] ?? p.provider}
                      {p.payerPhone && <span className="block text-xs opacity-60">{p.payerPhone}</span>}
                    </td>
                    <td className="font-mono text-xs">{p.reference}</td>
                    <td>
                      <Badge tone={PAYMENT_STATUS[p.status].tone}>{PAYMENT_STATUS[p.status].label}</Badge>
                      {p.refundReason && <span className="block text-xs opacity-60">{p.refundReason}</span>}
                    </td>
                    <td className="text-right tabular-nums">{formatMoney(p.amountCents, p.currency)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Section>

      <Section title="Mouvements d'avoir">
        {credits.length === 0 ? (
          <Empty>Aucun avoir.</Empty>
        ) : (
          <ul className="space-y-1 text-sm">
            {credits.map((c) => (
              <li key={c.id} className="flex justify-between rounded-md border border-black/10 px-3 py-2 dark:border-white/10">
                <span>
                  {fmtDateTime.format(c.createdAt)} — {c.reason}
                </span>
                <span className={`tabular-nums ${c.amountCents >= 0 ? "text-green-700 dark:text-green-300" : ""}`}>
                  {c.amountCents >= 0 ? "+" : ""}
                  {formatMoney(c.amountCents, c.currency)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </div>
  );
}
