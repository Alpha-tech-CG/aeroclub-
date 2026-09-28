import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { refundPaymentAction } from "@/actions/admin-actions";
import { fmtDateTime, fmtLongDateTime, formatMoney } from "@/lib/format";
import { PAYMENT_STATUS } from "@/lib/labels";
import { exerciseLabel, PAYMENT_METHODS } from "@/lib/referentiel";
import { Badge, btnDanger, Card, FlashMessage, inputClass, labelClass, PageHeader, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  remboursement_effectue: "Remboursement effectué et journalisé ✔",
  paiement_non_remboursable: "Seul un paiement réussi peut être remboursé.",
  motif_obligatoire: "Le motif du remboursement est obligatoire.",
};

export default async function PaymentDetailPage({
  params,
  searchParams,
}: {
  params: Promise<{ paymentId: string }>;
  searchParams: Promise<{ ok?: string; erreur?: string }>;
}) {
  const { paymentId } = await params;
  const { ok, erreur } = await searchParams;
  const payment = await prisma.payment.findUnique({
    where: { id: paymentId },
    include: { booking: { include: { user: true, slot: { include: { slotType: true, instructor: true } }, flight: true } } },
  });
  if (!payment) notFound();
  const b = payment.booking;

  return (
    <div className="max-w-3xl space-y-8">
      <PageHeader title={`Transaction ${payment.reference ?? payment.id}`} back={{ href: "/admin/paiements", label: "Paiements" }} actions={<Badge tone={PAYMENT_STATUS[payment.status].tone}>{PAYMENT_STATUS[payment.status].label}</Badge>} />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <Card className="grid gap-2 text-sm sm:grid-cols-2">
        <p>
          Montant : <strong>{formatMoney(payment.amountCents, payment.currency)}</strong> ({payment.currency})
        </p>
        <p>Méthode : {PAYMENT_METHODS[payment.provider] ?? payment.provider}</p>
        <p>Date : {fmtDateTime.format(payment.createdAt)}</p>
        <p>Payeur : {payment.payerPhone ?? "—"}</p>
        <p>
          Élève :{" "}
          <Link href={`/admin/utilisateurs/${b.userId}`} className="text-blue-600 hover:underline">
            {b.user.name}
          </Link>
        </p>
        <p>Réservation : {b.status}</p>
        <p className="sm:col-span-2">
          Créneau associé : <span className="capitalize">{fmtLongDateTime.format(b.slot.startsAt)}</span> · {b.slot.slotType?.name ?? "—"} · {exerciseLabel(b.exercise)}
          {b.slot.instructor && ` · ${b.slot.instructor.name}`}
          {b.flight && ` · vol ${b.flight.status.toLowerCase()}`}
        </p>
        {payment.refundedAt && (
          <p className="sm:col-span-2">
            Remboursé le {fmtDateTime.format(payment.refundedAt)} — {payment.refundReason}
          </p>
        )}
      </Card>

      {payment.status === "REUSSI" && (
        <Section title="Rembourser / convertir en avoir">
          <form action={refundPaymentAction} className="space-y-3 rounded-lg border border-red-500/30 p-4 text-sm">
            <input type="hidden" name="paymentId" value={payment.id} />
            <div className="grid gap-2 sm:grid-cols-2">
              <label className="space-y-1">
                <span className={labelClass}>Montant (FCFA)</span>
                <input name="amount" type="number" min={1} max={payment.amountCents / 100} defaultValue={payment.amountCents / 100} className={inputClass} />
              </label>
              <label className="space-y-1">
                <span className={labelClass}>Forme</span>
                <select name="mode" className={inputClass}>
                  <option value="REMBOURSEMENT">Remboursement sur le moyen de paiement</option>
                  <option value="AVOIR">Avoir sur le compte de l&apos;élève</option>
                </select>
              </label>
            </div>
            <label className="block space-y-1">
              <span className={labelClass}>Motif (obligatoire, journalisé)</span>
              <input name="reason" required minLength={3} className={inputClass} />
            </label>
            <SubmitButton className={btnDanger} confirm="Confirmer le remboursement ?">
              Rembourser
            </SubmitButton>
          </form>
        </Section>
      )}
    </div>
  );
}
