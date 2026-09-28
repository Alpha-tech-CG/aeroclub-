import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { cancelBookingAction, payBookingAction } from "@/actions/booking-actions";
import { startFlightAction } from "@/actions/flight-actions";
import { cancellationTerms, creditBalance, flightWindow, paidAmount } from "@/lib/booking-rules";
import { fmtDateTime, fmtLongDateTime, formatMoney } from "@/lib/format";
import { BOOKING_STATUS, PAYMENT_STATUS } from "@/lib/labels";
import { exerciseLabel, PAYMENT_METHODS } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSecondary, Card, FlashMessage, inputClass, Notice, PageHeader, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import PaymentPending from "@/components/PaymentPending";
import { paymentMode } from "@/lib/payments/providers";

const MESSAGES: Record<string, string> = {
  paiement_confirme: "Paiement confirmé ✔ — votre réservation est validée. Une confirmation vous a été envoyée (notifications et email).",
  paiement_en_attente: "Demande de paiement envoyée à votre opérateur.",
  paiement_deja_en_cours: "Un paiement est déjà en attente de validation sur votre téléphone.",
  operateur_indisponible: "L'opérateur de paiement ne répond pas : réessayez dans quelques minutes.",
  paiement_refuse: "Paiement refusé par l'opérateur. Vérifiez votre solde ou essayez un autre moyen de paiement.",
  telephone_invalide: "Numéro de téléphone mobile money invalide.",
  methode_indisponible: "Ce moyen de paiement n'est pas disponible.",
  avoir_insuffisant: "Votre avoir ne couvre pas le montant de la réservation.",
  devise_non_acceptee: "La devise de ce créneau n'est plus acceptée par l'académie : contactez l'administration.",
  reservation_deplacee: "Réservation déplacée ✔",
  deplacement_impossible: "Le déplacement n'est plus possible (délai dépassé ou fonction désactivée).",
};

export default async function BookingDetailPage({
  params,
  searchParams,
}: {
  params: Promise<{ bookingId: string }>;
  searchParams: Promise<{ ok?: string; erreur?: string }>;
}) {
  const user = (await getCurrentUser())!;
  const { bookingId } = await params;
  const { ok, erreur } = await searchParams;

  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { slot: { include: { instructor: true, slotType: true } }, payments: { orderBy: { createdAt: "desc" } }, flight: true },
  });
  if (!booking) notFound();
  if (booking.userId !== user.id) redirect("/eleve/reservation");

  const [paiement, credit] = await Promise.all([getSetting("paiement"), creditBalance(user.id)]);
  const paid = paidAmount(booking.payments);
  const terms = await cancellationTerms(booking.slot.startsAt, paid);
  const slotWindow = await flightWindow(booking.slot);
  const status = BOOKING_STATUS[booking.status];
  // En mode réel, la carte n'a pas encore de prestataire intégré : seuls MTN MoMo et Airtel Money sont proposés
  const methods = Object.entries(paiement.methodes)
    .filter(([k, enabled]) => enabled && (paymentMode() === "demo" || k !== "CARTE"))
    .map(([k]) => k);
  const active = booking.status === "EN_ATTENTE_PAIEMENT" || booking.status === "PAYE";
  const pending = booking.payments.find((p) => p.status === "EN_ATTENTE");
  const demoPayments = paymentMode() === "demo";

  return (
    <div className="max-w-2xl space-y-6">
      <PageHeader title="Ma réservation" back={{ href: "/eleve/reservation", label: "Mes réservations" }} />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <Card className="space-y-1 text-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-lg font-semibold capitalize">{fmtLongDateTime.format(booking.slot.startsAt)}</p>
          <Badge tone={status.tone}>{status.label}</Badge>
        </div>
        <p>
          {booking.slot.slotType?.name ?? "Créneau"} · exercice : <strong>{exerciseLabel(booking.exercise)}</strong>
        </p>
        {booking.slot.instructor && <p>Instructeur : {booking.slot.instructor.name}</p>}
        <p>
          Tarif : <strong>{formatMoney(booking.priceCents, booking.currency)}</strong>
          {paid > 0 && <> · payé : {formatMoney(paid, booking.currency)}</>}
        </p>
      </Card>

      {pending && <PaymentPending bookingId={booking.id} method={pending.provider} />}

      {booking.status === "EN_ATTENTE_PAIEMENT" && !pending && (
        <Section title="Paiement">
          <form action={payBookingAction} className="space-y-4 rounded-lg border border-amber-500/30 bg-amber-500/5 p-5">
            <input type="hidden" name="bookingId" value={booking.id} />
            <fieldset className="space-y-2">
              <legend className="text-sm font-medium">Moyen de paiement</legend>
              {methods.map((m, i) => (
                <label key={m} className="flex items-center gap-2 text-sm">
                  <input type="radio" name="method" value={m} defaultChecked={i === 0} required className="accent-blue-600" />
                  {PAYMENT_METHODS[m] ?? m}
                </label>
              ))}
              {credit >= booking.priceCents && (
                <label className="flex items-center gap-2 text-sm">
                  <input type="radio" name="method" value="AVOIR" className="accent-blue-600" />
                  Utiliser mon avoir ({formatMoney(credit)} disponible)
                </label>
              )}
            </fieldset>
            <div className="space-y-1">
              <label htmlFor="phone" className="text-sm font-medium">
                Numéro mobile money (MTN / Airtel)
              </label>
              <input id="phone" name="phone" type="tel" inputMode="tel" autoComplete="tel" placeholder="06 123 45 67" className={inputClass} />
              <p className="text-xs text-black/60 dark:text-white/60">
                {demoPayments
                  ? "Mode démo : paiement simulé, aucun débit réel. Un numéro finissant par 0000 simule un refus de l'opérateur."
                  : "Vous recevrez une demande de paiement sur ce numéro : validez-la avec votre code secret. Votre code n'est jamais demandé ici."}
              </p>
            </div>
            <div className="flex flex-wrap gap-3">
              <SubmitButton className={btnPrimary}>Payer {formatMoney(booking.priceCents, booking.currency)}</SubmitButton>
            </div>
          </form>
        </Section>
      )}

      {booking.status === "PAYE" && !booking.flight && (
        <Notice tone="green">
          <p className="font-semibold">Paiement confirmé — prêt à voler</p>
          <p className="mt-1">
            {slotWindow.open
              ? slotWindow.bypass
                ? "Mode démo : le bouton « Voler » est actif en dehors de la fenêtre du créneau."
                : "Votre créneau est ouvert : vous pouvez démarrer la session."
              : `Le bouton « Voler » s'activera le ${fmtDateTime.format(slotWindow.opensAt)} (10 min avant le créneau).`}
          </p>
          {slotWindow.open ? (
            <form action={startFlightAction} className="mt-3">
              <input type="hidden" name="bookingId" value={booking.id} />
              <SubmitButton className={btnPrimary} pendingLabel="Préparation de la session…">
                ✈️ Voler
              </SubmitButton>
            </form>
          ) : (
            <button disabled className={`${btnPrimary} mt-3`}>
              ✈️ Voler
            </button>
          )}
        </Notice>
      )}

      {booking.flight && (
        <Card className="text-sm">
          <h2 className="font-semibold">Session de vol</h2>
          <Link
            href={booking.flight.status === "TERMINE" ? `/eleve/vol/${booking.flight.id}/debriefing` : `/eleve/vol/${booking.flight.id}`}
            className="mt-2 inline-block text-blue-600 hover:underline"
          >
            {booking.flight.status === "TERMINE" ? "Voir le débriefing" : "Rejoindre le cockpit"}
          </Link>
        </Card>
      )}

      {active && !booking.flight && (
        <Section title="Annuler ou déplacer">
          <Card className="space-y-3 text-sm">
            <p>
              {paid === 0
                ? "Réservation non payée : l'annulation est gratuite."
                : terms.inTime
                  ? `Annulation possible jusqu'à ${terms.deadlineH} h avant le créneau : ${terms.pct} % remboursé (${formatMoney(terms.refundCents, booking.currency)}) ${terms.mode === "AVOIR" ? "sous forme d'avoir" : "sur votre moyen de paiement"}.`
                  : `Délai d'annulation dépassé (${terms.deadlineH} h) : ${terms.pct} % remboursé (${formatMoney(terms.refundCents, booking.currency)}).`}
            </p>
            <div className="flex flex-wrap gap-3">
              {terms.canMove && (
                <Link href={`/eleve/reservation/${booking.id}/deplacer`} className={btnSecondary}>
                  Déplacer le créneau
                </Link>
              )}
              <form action={cancelBookingAction}>
                <input type="hidden" name="bookingId" value={booking.id} />
                <SubmitButton className={btnSecondary} confirm="Confirmer l'annulation de cette réservation ?">
                  Annuler la réservation
                </SubmitButton>
              </form>
            </div>
          </Card>
        </Section>
      )}

      {booking.payments.length > 0 && (
        <Section title="Paiements liés">
          <div className="space-y-2">
            {booking.payments.map((p) => (
              <Row key={p.id}>
                <span>
                  {fmtDateTime.format(p.createdAt)} · {PAYMENT_METHODS[p.provider] ?? p.provider}
                  {p.payerPhone && ` (${p.payerPhone})`} · réf. {p.reference}
                </span>
                <span className="flex items-center gap-2">
                  {formatMoney(p.amountCents, p.currency)} <Badge tone={PAYMENT_STATUS[p.status].tone}>{PAYMENT_STATUS[p.status].label}</Badge>
                </span>
              </Row>
            ))}
          </div>
        </Section>
      )}
    </div>
  );
}
