import Link from "next/link";
import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { bookSlotAction } from "@/actions/booking-actions";
import { fmtLongDateTime, formatMoney } from "@/lib/format";
import { DEFAULT_PRICE_CENTS } from "@/lib/booking-rules";
import { EXERCISES, EXERCISE_KEYS, parseExercises } from "@/lib/referentiel";
import { btnPrimary, Card, FlashMessage, Notice, PageHeader } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

export default async function NewBookingPage({ searchParams }: { searchParams: Promise<{ slotId?: string; erreur?: string }> }) {
  const { slotId, erreur } = await searchParams;
  if (!slotId) notFound();
  const slot = await prisma.slot.findUnique({ where: { id: slotId }, include: { slotType: true, instructor: true } });
  if (!slot) notFound();

  const exercises = slot.slotType ? parseExercises(slot.slotType.exercises) : EXERCISE_KEYS;
  const duration = Math.round((slot.endsAt.getTime() - slot.startsAt.getTime()) / 60000);

  return (
    <div className="max-w-xl space-y-6">
      <PageHeader title="Confirmer la réservation" back={{ href: "/eleve/reservation", label: "Calendrier" }} />
      <FlashMessage erreur={erreur} messages={{ exercice_invalide: "Choisissez un exercice proposé pour ce créneau." }} />

      <Card className="space-y-1 text-sm">
        <p className="text-lg font-semibold capitalize">{fmtLongDateTime.format(slot.startsAt)}</p>
        <p>
          {slot.slotType?.name ?? "Créneau"} · {duration} min · {slot.instructor ? `avec ${slot.instructor.name}` : "sans instructeur"}
        </p>
        <p>
          Tarif : <strong>{formatMoney(slot.slotType?.priceCents ?? DEFAULT_PRICE_CENTS, slot.slotType?.currency ?? "XAF")}</strong>
        </p>
      </Card>

      {slot.status !== "OUVERT" ? (
        <Notice tone="amber">Ce créneau n&apos;est plus disponible.</Notice>
      ) : (
        <form action={bookSlotAction} className="space-y-4">
          <input type="hidden" name="slotId" value={slot.id} />
          <fieldset className="space-y-2">
            <legend className="text-sm font-medium">Exercice à travailler</legend>
            {exercises.map((key, i) => (
              <label key={key} className="flex items-start gap-2 rounded-md border border-black/10 p-3 text-sm dark:border-white/10">
                <input type="radio" name="exercise" value={key} defaultChecked={i === 0} required className="mt-1 accent-blue-600" />
                <span>
                  <strong>{EXERCISES[key].label}</strong>
                  <span className="block text-xs text-black/60 dark:text-white/60">{EXERCISES[key].consigne}</span>
                </span>
              </label>
            ))}
          </fieldset>
          <div className="flex gap-3">
            <SubmitButton className={btnPrimary}>Confirmer et passer au paiement</SubmitButton>
            <Link href="/eleve/reservation" className="self-center text-sm text-blue-600 hover:underline">
              Annuler
            </Link>
          </div>
        </form>
      )}
    </div>
  );
}
