import "server-only";
import { prisma } from "@/lib/prisma";
import { logActivity, notify } from "@/lib/activity";
import { exerciseLabel, PAYMENT_METHODS } from "@/lib/referentiel";
import { fmtLongDateTime, formatMoney } from "@/lib/format";
import { airtelStatus, mtnStatus, type ProviderResult } from "@/lib/payments/providers";

/**
 * Finalisation d'un paiement (confirmé ou refusé par l'opérateur). Idempotent :
 * un paiement déjà finalisé n'est pas retraité (webhook + suivi peuvent arriver tous les deux).
 */
export async function settlePayment(paymentId: string, result: ProviderResult) {
  const payment = await prisma.payment.findUnique({
    where: { id: paymentId },
    include: { booking: { include: { user: true, slot: true } } },
  });
  if (!payment || payment.status !== "EN_ATTENTE") return payment;
  if (result.status === "EN_ATTENTE") {
    await prisma.payment.update({ where: { id: paymentId }, data: { providerStatus: result.providerStatus } });
    return payment;
  }

  const booking = payment.booking;
  const succeeded = result.status === "REUSSI";
  // Mise à jour conditionnelle : seul le premier traitement passe (webhook et suivi concurrents)
  const updated = await prisma.payment.updateMany({
    where: { id: paymentId, status: "EN_ATTENTE" },
    data: { status: succeeded ? "REUSSI" : "ECHOUE", providerStatus: result.providerStatus },
  });
  if (updated.count === 0) return payment;
  if (succeeded) await prisma.booking.update({ where: { id: booking.id }, data: { status: "PAYE" } });

  await logActivity({
    category: "PAIEMENT",
    action: succeeded ? "paiement_reussi" : "paiement_echoue",
    userId: booking.userId,
    level: succeeded ? "INFO" : "WARN",
    detail: `${formatMoney(payment.amountCents, payment.currency)} via ${PAYMENT_METHODS[payment.provider] ?? payment.provider} (${payment.reference}) — ${result.providerStatus}`,
  });

  if (!succeeded) {
    await notify(booking.userId, {
      title: "Paiement refusé",
      body: `Le paiement de votre vol n'a pas abouti (${result.providerStatus}). Vous pouvez réessayer.`,
      link: `/eleve/reservation/${booking.id}`,
    });
    return payment;
  }

  const when = fmtLongDateTime.format(booking.slot.startsAt);
  await notify(booking.userId, {
    title: "Réservation confirmée",
    body: `Vol « ${exerciseLabel(booking.exercise)} » le ${when} — paiement de ${formatMoney(payment.amountCents, payment.currency)} reçu (réf. ${payment.reference}).`,
    link: `/eleve/reservation/${booking.id}`,
    email: true,
  });
  if (booking.slot.instructorId) {
    await notify(booking.slot.instructorId, {
      title: "Nouveau vol réservé",
      body: `${booking.user.name} a réservé le ${when} (${exerciseLabel(booking.exercise)}).`,
      link: "/instructeur/planning",
      email: true,
    });
  }
  return payment;
}

/** Interroge l'opérateur pour un paiement en attente (suivi côté élève et tâche planifiée). */
export async function refreshPendingPayment(paymentId: string) {
  const payment = await prisma.payment.findUnique({ where: { id: paymentId } });
  if (!payment || payment.status !== "EN_ATTENTE" || !payment.reference) return payment;
  try {
    const result =
      payment.provider === "MTN_MOMO" ? await mtnStatus(payment.reference) : payment.provider === "AIRTEL_MONEY" ? await airtelStatus(payment.reference) : null;
    if (!result) return payment;
    // Délai de validation dépassé côté opérateur (15 min) : échec
    if (result.status === "EN_ATTENTE" && Date.now() - payment.createdAt.getTime() > 15 * 60_000) {
      return settlePayment(paymentId, { status: "ECHOUE", providerStatus: "DELAI_DEPASSE" });
    }
    return settlePayment(paymentId, result);
  } catch (e) {
    await logActivity({ category: "PAIEMENT", action: "suivi_paiement_erreur", level: "ERROR", detail: `${payment.reference} : ${(e as Error).message}` });
    return payment;
  }
}
