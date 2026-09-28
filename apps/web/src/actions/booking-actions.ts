"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";
import { getSetting } from "@/lib/settings";
import { cancellationTerms, creditBalance, DEFAULT_PRICE_CENTS, paidAmount } from "@/lib/booking-rules";
import { logActivity, notify } from "@/lib/activity";
import { exerciseLabel, parseExercises, PAYMENT_METHODS } from "@/lib/referentiel";
import { fmtLongDateTime, formatMoney, maskPhone } from "@/lib/format";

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
 * Paiement — MVP.
 *
 * Fournisseur SIMULÉ : aucun appel réel à MTN MoMo / Airtel Money / un
 * acquéreur carte. Pour démontrer le cas d'échec, un numéro se terminant
 * par 0000 est refusé. En production : `initiatePayment` enverra la demande
 * au fournisseur choisi (CONTEXTE_ARCHITECTURE.md §12), le paiement restera
 * EN_ATTENTE et passera REUSSI à réception du webhook de confirmation.
 * Aucune donnée de carte n'est jamais saisie ni stockée sur la plateforme.
 */
export async function payBookingAction(formData: FormData) {
  const user = await requireRole("ELEVE");
  const bookingId = String(formData.get("bookingId"));
  const method = String(formData.get("method") ?? "");
  const phone = String(formData.get("phone") ?? "").replace(/\s/g, "");
  const back = `/eleve/reservation/${bookingId}`;

  const booking = await prisma.booking.findUnique({
    where: { id: bookingId },
    include: { slot: { include: { instructor: true } } },
  });
  if (!booking || booking.userId !== user.id) redirect("/eleve/reservation");
  if (booking.status !== "EN_ATTENTE_PAIEMENT") redirect(back);

  const paiement = await getSetting("paiement");
  if (method !== "AVOIR" && !paiement.methodes[method]) redirect(`${back}?erreur=methode_indisponible`);

  if ((method === "MTN_MOMO" || method === "AIRTEL_MONEY") && !/^\+?\d{9,15}$/.test(phone)) {
    redirect(`${back}?erreur=telephone_invalide`);
  }
  if (method === "AVOIR" && (await creditBalance(user.id)) < booking.priceCents) {
    redirect(`${back}?erreur=avoir_insuffisant`);
  }

  const succeeded = method === "AVOIR" || method === "CARTE" || !phone.endsWith("0000");
  const reference = `${method}-${Date.now().toString(36).toUpperCase()}`;

  await prisma.$transaction([
    prisma.payment.create({
      data: {
        bookingId,
        provider: method,
        payerPhone: phone ? maskPhone(phone) : null,
        status: succeeded ? "REUSSI" : "ECHOUE",
        amountCents: booking.priceCents,
        currency: booking.currency,
        reference,
      },
    }),
    ...(succeeded
      ? [
          prisma.booking.update({ where: { id: bookingId }, data: { status: "PAYE" } }),
          ...(method === "AVOIR"
            ? [prisma.creditEntry.create({ data: { userId: user.id, amountCents: -booking.priceCents, reason: `Paiement réservation ${reference}` } })]
            : []),
        ]
      : []),
  ]);

  await logActivity({
    category: "PAIEMENT",
    action: succeeded ? "paiement_reussi" : "paiement_echoue",
    userId: user.id,
    level: succeeded ? "INFO" : "WARN",
    detail: `${formatMoney(booking.priceCents, booking.currency)} via ${PAYMENT_METHODS[method] ?? method} (${reference})`,
  });

  if (!succeeded) redirect(`${back}?erreur=paiement_refuse`);

  const when = fmtLongDateTime.format(booking.slot.startsAt);
  await notify(user.id, {
    title: "Réservation confirmée",
    body: `Vol « ${exerciseLabel(booking.exercise)} » le ${when} — paiement de ${formatMoney(booking.priceCents, booking.currency)} reçu (réf. ${reference}).`,
    link: back,
    email: true,
  });
  if (booking.slot.instructorId) {
    await notify(booking.slot.instructorId, {
      title: "Nouveau vol réservé",
      body: `${user.name} a réservé le ${when} (${exerciseLabel(booking.exercise)}).`,
      link: "/instructeur/planning",
      email: true,
    });
  }
  redirect(`${back}?ok=paiement_confirme`);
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
