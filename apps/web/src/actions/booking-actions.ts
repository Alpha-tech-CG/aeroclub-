"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";
import { getSetting } from "@/lib/settings";
import { exerciseEligibility } from "@/lib/course-rules";
import { cancellationTerms, creditBalance, DEFAULT_PRICE_CENTS, paidAmount } from "@/lib/booking-rules";
import { logActivity, notify } from "@/lib/activity";
import { exerciseLabel, parseExercises } from "@/lib/referentiel";
import { fmtLongDateTime, formatMoney, maskPhone } from "@/lib/format";
import { airtelCollect, mtnRequestToPay, newPaymentReference, paymentMode, type ProviderResult } from "@/lib/payments/providers";
import { refreshPendingPayment, settlePayment } from "@/lib/payments/settle";

export async function bookSlotAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const slotId = String(formData.get("slotId"));
  const exercise = String(formData.get("exercise") ?? "CIRCUIT");
  const rules = await getSetting("reservation");

  const slot = await prisma.slot.findUnique({ where: { id: slotId }, include: { slotType: true } });
  if (!slot || slot.status !== "OUVERT") redirect("/eleve/reservation?erreur=creneau_indisponible");
  if (slot.startsAt.getTime() - Date.now() < rules.delaiMinReservationH * 3_600_000) {
    redirect("/eleve/reservation?erreur=delai_trop_court");
  }
  const allowed = parseExercises(slot.slotType?.exercises ?? "DECOLLAGE,CIRCUIT,ATTERRISSAGE,VIRAGES,VOL_LENT,LIBRE");
  if (!allowed.includes(exercise as (typeof allowed)[number])) redirect(`/eleve/reservation/nouveau?slotId=${slotId}&erreur=exercice_invalide`);

  const eligibility = await exerciseEligibility(user.id, exercise);
  if (!eligibility.ok) redirect(`/eleve/reservation/nouveau?slotId=${slotId}&erreur=qcm_requis`);

  const active = await prisma.booking.count({
    where: { userId: user.id, status: { in: ["EN_ATTENTE_PAIEMENT", "PAYE"] } },
  });
  if (active >= rules.maxReservationsActives) redirect("/eleve/reservation?erreur=trop_de_reservations");

  let bookingId: string;
  try {
    const booking = await prisma.$transaction(async (tx) => {
      const fresh = await tx.slot.findUnique({ where: { id: slotId } });
      if (!fresh || fresh.status !== "OUVERT") throw new Error("creneau_indisponible");
      await tx.slot.update({ where: { id: slotId }, data: { status: "RESERVE" } });
      return tx.booking.create({
        data: {
          userId: user.id,
          slotId,
          exercise,
          priceCents: slot.slotType?.priceCents ?? DEFAULT_PRICE_CENTS,
          currency: slot.slotType?.currency ?? "XAF",
        },
      });
    });
    bookingId = booking.id;
  } catch {
    redirect("/eleve/reservation?erreur=creneau_indisponible");
  }

  await logActivity({ category: "COMPTE", action: "reservation_creee", userId: user.id, detail: bookingId });
  redirect(`/eleve/reservation/${bookingId}`);
}

/**
 * Paiement d'une réservation.
 *
 * PAIEMENT_MODE=reel : demande de paiement envoyée à MTN MoMo ou Airtel Money ;
 * l'élève valide sur son téléphone, le paiement reste EN_ATTENTE jusqu'au
 * webhook de l'opérateur ou au suivi (page de réservation, tâche planifiée).
 * Mode démo : réponse immédiate simulée (un numéro finissant par 0000 = refus).
 * L'avoir est débité immédiatement. Aucune donnée de carte n'est saisie ici.
 */
export async function payBookingAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const bookingId = String(formData.get("bookingId"));
  const method = String(formData.get("method") ?? "");
  const phone = String(formData.get("phone") ?? "").replace(/\s/g, "");
  const back = `/eleve/reservation/${bookingId}`;

  const booking = await prisma.booking.findUnique({ where: { id: bookingId }, include: { payments: true } });
  if (!booking || booking.userId !== user.id) redirect("/eleve/reservation");
  if (booking.status !== "EN_ATTENTE_PAIEMENT") redirect(back);
  if (booking.payments.some((p) => p.status === "EN_ATTENTE")) redirect(`${back}?erreur=paiement_deja_en_cours`);

  const paiement = await getSetting("paiement");
  const mode = paymentMode();
  if (!paiement.devises.includes(booking.currency)) redirect(`${back}?erreur=devise_non_acceptee`);
  if (method !== "AVOIR" && !paiement.methodes[method]) redirect(`${back}?erreur=methode_indisponible`);
  // En mode réel, la carte bancaire n'a pas encore de prestataire intégré
  if (mode === "reel" && method === "CARTE") redirect(`${back}?erreur=methode_indisponible`);
  if ((method === "MTN_MOMO" || method === "AIRTEL_MONEY") && !/^\+?\d{9,15}$/.test(phone)) {
    redirect(`${back}?erreur=telephone_invalide`);
  }
  if (method === "AVOIR" && (await creditBalance(user.id)) < booking.priceCents) {
    redirect(`${back}?erreur=avoir_insuffisant`);
  }

  const reference = newPaymentReference();
  let result: ProviderResult;
  if (method === "AVOIR") result = { status: "REUSSI", providerStatus: "AVOIR" };
  else if (mode === "demo") result = method !== "CARTE" && phone.endsWith("0000") ? { status: "ECHOUE", providerStatus: "DEMO_REFUS" } : { status: "REUSSI", providerStatus: "DEMO" };
  else {
    try {
      const note = `Vol ${exerciseLabel(booking.exercise)}`;
      result =
        method === "MTN_MOMO"
          ? await mtnRequestToPay({ reference, amountCents: booking.priceCents, currency: booking.currency, phone, note })
          : await airtelCollect({ reference, amountCents: booking.priceCents, phone });
    } catch (e) {
      await logActivity({ category: "PAIEMENT", action: "paiement_erreur_operateur", userId: user.id, level: "ERROR", detail: (e as Error).message });
      redirect(`${back}?erreur=operateur_indisponible`);
    }
  }

  const payment = await prisma.payment.create({
    data: {
      bookingId,
      provider: method,
      payerPhone: phone ? maskPhone(phone) : null,
      status: "EN_ATTENTE",
      amountCents: booking.priceCents,
      currency: booking.currency,
      reference,
      providerStatus: result.providerStatus,
    },
  });
  if (method === "AVOIR") {
    await prisma.creditEntry.create({ data: { userId: user.id, amountCents: -booking.priceCents, currency: booking.currency, reason: `Paiement réservation ${reference.slice(0, 8)}` } });
  }
  await settlePayment(payment.id, result);

  if (result.status === "ECHOUE") redirect(`${back}?erreur=paiement_refuse`);
  if (result.status === "EN_ATTENTE") redirect(`${back}?ok=paiement_en_attente`);
  redirect(`${back}?ok=paiement_confirme`);
}

/** Suivi d'un paiement en attente depuis la page de réservation (toutes les ~4 s). */
export async function checkPaymentAction(bookingId: string) {
  const user = await requireRole("ELEVE");
  const booking = await prisma.booking.findUnique({ where: { id: bookingId }, include: { payments: { where: { status: "EN_ATTENTE" } } } });
  if (!booking || booking.userId !== user.id) return { status: "INCONNU" };
  for (const p of booking.payments) await refreshPendingPayment(p.id);
  const fresh = await prisma.booking.findUnique({ where: { id: bookingId }, include: { payments: { orderBy: { createdAt: "desc" }, take: 1 } } });
  return { status: fresh?.payments[0]?.status ?? "INCONNU", bookingStatus: fresh?.status };
}

export async function cancelBookingAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const bookingId = String(formData.get("bookingId"));
  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { slot: true, payments: true },
  });
  if (!booking || booking.userId !== user.id) redirect("/eleve/reservation");
  if (booking.status !== "EN_ATTENTE_PAIEMENT" && booking.status !== "PAYE") redirect(`/eleve/reservation/${bookingId}`);

  const paid = paidAmount(booking.payments);
  const terms = await cancellationTerms(booking.slot.startsAt, paid);
  const lastPayment = booking.payments.find((p) => p.status === "REUSSI");
  const reason = `Annulation ${terms.inTime ? "dans les délais" : "hors délais"} (${terms.pct} %)`;

  await prisma.$transaction([
    prisma.booking.update({ where: { id: bookingId }, data: { status: "ANNULE", cancelledAt: new Date() } }),
    prisma.slot.update({
      where: { id: booking.slotId },
      data: { status: booking.slot.startsAt > new Date() ? "OUVERT" : "ANNULE" },
    }),
    ...(terms.refundCents > 0 && terms.mode === "AVOIR"
      ? [prisma.creditEntry.create({ data: { userId: user.id, amountCents: terms.refundCents, currency: booking.currency, reason } })]
      : []),
    ...(terms.refundCents > 0 && terms.mode === "REMBOURSEMENT" && lastPayment
      ? [
          prisma.payment.update({
            where: { id: lastPayment.id },
            data: { status: "REMBOURSE", refundedAt: new Date(), refundReason: `${reason} — ${formatMoney(terms.refundCents, booking.currency)}` },
          }),
        ]
      : []),
  ]);

  await logActivity({ category: "PAIEMENT", action: "reservation_annulee", userId: user.id, detail: `${bookingId} — ${reason}` });
  await notify(user.id, {
    title: "Réservation annulée",
    body:
      paid > 0
        ? `${reason} : ${formatMoney(terms.refundCents, booking.currency)} ${terms.mode === "AVOIR" ? "crédité(s) en avoir" : "remboursé(s)"}.`
        : "Votre réservation non payée a été annulée.",
    link: "/eleve/paiements",
    email: true,
  });
  if (booking.slot.instructorId) {
    await notify(booking.slot.instructorId, {
      title: "Créneau annulé",
      body: `${user.name} a annulé son vol du ${fmtLongDateTime.format(booking.slot.startsAt)}.`,
      link: "/instructeur/planning",
    });
  }

  revalidatePath("/eleve/reservation");
  redirect("/eleve/reservation?ok=reservation_annulee");
}

export async function moveBookingAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const bookingId = String(formData.get("bookingId"));
  const newSlotId = String(formData.get("slotId"));
  const back = `/eleve/reservation/${bookingId}`;

  const booking = await prisma.booking.findUnique({ where: { id: bookingId }, include: { slot: true, payments: true } });
  if (!booking || booking.userId !== user.id) redirect("/eleve/reservation");
  if (booking.status !== "PAYE" && booking.status !== "EN_ATTENTE_PAIEMENT") redirect(back);
  const terms = await cancellationTerms(booking.slot.startsAt, paidAmount(booking.payments));
  if (!terms.canMove) redirect(`${back}?erreur=deplacement_impossible`);

  const target = await prisma.slot.findUnique({ where: { id: newSlotId } });
  if (!target || target.status !== "OUVERT" || target.startsAt <= new Date() || target.slotTypeId !== booking.slot.slotTypeId) {
    redirect(`${back}/deplacer?erreur=creneau_indisponible`);
  }

  try {
    await prisma.$transaction(async (tx) => {
      const fresh = await tx.slot.findUnique({ where: { id: newSlotId } });
      if (!fresh || fresh.status !== "OUVERT") throw new Error("indisponible");
      await tx.slot.update({ where: { id: newSlotId }, data: { status: "RESERVE" } });
      await tx.slot.update({ where: { id: booking.slotId }, data: { status: "OUVERT" } });
      await tx.booking.update({ where: { id: bookingId }, data: { slotId: newSlotId } });
    });
  } catch {
    redirect(`${back}/deplacer?erreur=creneau_indisponible`);
  }

  await logActivity({ category: "COMPTE", action: "reservation_deplacee", userId: user.id, detail: `${bookingId} → ${newSlotId}` });
  const from = fmtLongDateTime.format(booking.slot.startsAt);
  const to = fmtLongDateTime.format(target.startsAt);
  await notify(user.id, { title: "Réservation déplacée", body: `Votre vol du ${from} est déplacé au ${to}.`, link: back, email: true });
  for (const instructorId of new Set([booking.slot.instructorId, target.instructorId])) {
    if (instructorId) {
      await notify(instructorId, { title: "Modification de créneau", body: `${user.name} a déplacé son vol du ${from} au ${to}.`, link: "/instructeur/planning" });
    }
  }
  redirect(`${back}?ok=reservation_deplacee`);
}
