"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { getCurrentUser } from "@/lib/auth";

const PRICE_CENTS = 1_500_000; // 15 000 FCFA, repère budgétaire (voir CONTEXTE_ARCHITECTURE.md §10)

export async function bookSlotAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const slotId = String(formData.get("slotId"));

  const slot = await prisma.slot.findUnique({ where: { id: slotId } });
  if (!slot || slot.status !== "OUVERT") {
    redirect("/eleve/reservation?erreur=creneau_indisponible");
  }

  const booking = await prisma.$transaction(async (tx) => {
    const freshSlot = await tx.slot.findUnique({ where: { id: slotId } });
    if (!freshSlot || freshSlot.status !== "OUVERT") {
      throw new Error("creneau_indisponible");
    }
    await tx.slot.update({ where: { id: slotId }, data: { status: "RESERVE" } });
    return tx.booking.create({
      data: {
        userId: user!.id,
        slotId,
        priceCents: PRICE_CENTS,
      },
    });
  });

  redirect(`/eleve/reservation/${booking.id}`);
}

/**
 * Paiement mobile money — MVP.
 *
 * Simule un paiement réussi immédiatement. En production, cette action
 * initiera une requête vers le fournisseur choisi (MTN MoMo, Airtel Money…,
 * voir CONTEXTE_ARCHITECTURE.md §12) et le statut PAYE ne sera positionné
 * qu'après confirmation par webhook.
 */
export async function payBookingAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const bookingId = String(formData.get("bookingId"));
  const booking = await prisma.booking.findUnique({ where: { id: bookingId } });
  if (!booking || booking.userId !== user!.id) redirect("/eleve/reservation");

  await prisma.$transaction([
    prisma.payment.upsert({
      where: { bookingId },
      update: { status: "REUSSI", amountCents: booking!.priceCents, provider: "mobile_money_demo" },
      create: {
        bookingId,
        status: "REUSSI",
        amountCents: booking!.priceCents,
        provider: "mobile_money_demo",
        reference: `DEMO-${Date.now()}`,
      },
    }),
    prisma.booking.update({ where: { id: bookingId }, data: { status: "PAYE" } }),
  ]);

  redirect(`/eleve/reservation/${bookingId}`);
}

export async function cancelBookingAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");

  const bookingId = String(formData.get("bookingId"));
  const booking = await prisma.booking.findUnique({ where: { id: bookingId } });
  if (!booking || booking.userId !== user!.id) redirect("/eleve/reservation");

  await prisma.$transaction([
    prisma.booking.update({ where: { id: bookingId }, data: { status: "ANNULE" } }),
    prisma.slot.update({ where: { id: booking!.slotId }, data: { status: "OUVERT" } }),
  ]);

  revalidatePath("/eleve/reservation");
  redirect("/eleve/reservation");
}
