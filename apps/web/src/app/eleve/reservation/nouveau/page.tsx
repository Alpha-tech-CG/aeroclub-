import { redirect } from "next/navigation";

/** Ancienne adresse de confirmation : la réservation se fait désormais dans le récapitulatif du calendrier. */
export default async function NewBookingPage({ searchParams }: { searchParams: Promise<{ slotId?: string; erreur?: string }> }) {
  const { slotId, erreur } = await searchParams;
  const p = new URLSearchParams();
  if (slotId) p.set("creneau", slotId);
  if (erreur) p.set("erreur", erreur);
  redirect(`/eleve/reservation?${p.toString()}`);
}
