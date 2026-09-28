import Link from "next/link";
import { notFound } from "next/navigation";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { bookSlotAction } from "@/actions/booking-actions";
import { fmtLongDateTime, formatMoney } from "@/lib/format";
import { DEFAULT_PRICE_CENTS } from "@/lib/booking-rules";
import { eligibilityByExercise } from "@/lib/course-rules";
import { DEFAULT_RUNWAY, EXERCISES, EXERCISE_KEYS, parseExercises, weatherLabel } from "@/lib/referentiel";
import { btnPrimary, Card, FlashMessage, Notice, PageHeader } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  exercice_invalide: "Choisissez un exercice proposé pour ce créneau.",
  qcm_requis: "Cet exercice nécessite d'avoir réussi les QCM de théorie indiqués.",
};

export default async function NewBookingPage({ searchParams }: { searchParams: Promise<{ slotId?: string; erreur?: string }> }) {
  const user = (await getCurrentUser())!;
  const { slotId, erreur } = await searchParams;
  if (!slotId) notFound();
  const slot = await prisma.slot.findUnique({ where: { id: slotId }, include: { slotType: true, instructor: true } });
  if (!slot) notFound();

  const exercises = slot.slotType ? parseExercises(slot.slotType.exercises) : EXERCISE_KEYS;
  const eligibility = await eligibilityByExercise(user.id, exercises);
  const firstOk = exercises.find((e) => eligibility[e].ok);
  const duration = Math.round((slot.endsAt.getTime() - slot.startsAt.getTime()) / 60000);

  return (
    <div className="max-w-xl space-y-6">
      <PageHeader title="Confirmer la réservation" back={{ href: "/eleve/reservation", label: "Calendrier" }} />
      <FlashMessage erreur={erreur} messages={MESSAGES} />

      <Card className="space-y-1 text-sm">
        <p className="text-lg font-semibold capitalize">{fmtLongDateTime.format(slot.startsAt)}</p>
        <p>
          {slot.slotType?.name ?? "Créneau"} · {duration} min · {slot.instructor ? `avec ${slot.instructor.name}` : "sans instructeur"}
        </p>
        <p>
          Conditions : {weatherLabel(slot.weather)} · FCBB piste {slot.runway ?? DEFAULT_RUNWAY}
        </p>
        <p>
          Tarif : <strong>{formatMoney(slot.slotType?.priceCents ?? DEFAULT_PRICE_CENTS, slot.slotType?.currency ?? "XAF")}</strong>
        </p>
      </Card>

      {slot.status !== "OUVERT" ? (
        <Notice tone="amber">Ce créneau n&apos;est plus disponible.</Notice>
      ) : !firstOk ? (
        <Notice tone="amber">
          Aucun exercice de ce créneau ne vous est encore accessible : réussissez d&apos;abord les QCM de théorie requis (
          {[...new Map(exercises.flatMap((e) => eligibility[e].missing).map((m) => [m.slug, m])).values()].map((m, i) => (
            <span key={m.slug}>
              {i > 0 && ", "}
              <Link href={`/eleve/cours/${m.slug}`} className="text-blue-600 underline">
                {m.title}
              </Link>
            </span>
          ))}
          ).
        </Notice>
      ) : (
        <form action={bookSlotAction} className="space-y-4">
          <input type="hidden" name="slotId" value={slot.id} />
          <fieldset className="space-y-2">
            <legend className="text-sm font-medium">Exercice à travailler</legend>
            {exercises.map((key) => {
              const el = eligibility[key];
              return (
                <label
                  key={key}
                  className={`flex items-start gap-2 rounded-md border border-black/10 p-3 text-sm dark:border-white/10 ${el.ok ? "" : "opacity-60"}`}
                >
                  <input type="radio" name="exercise" value={key} defaultChecked={key === firstOk} disabled={!el.ok} required className="mt-1 accent-blue-600" />
                  <span>
                    <strong>{EXERCISES[key].label}</strong>
                    <span className="block text-xs text-black/60 dark:text-white/60">{EXERCISES[key].consigne}</span>
                    {!el.ok && (
                      <span className="mt-1 block text-xs text-amber-700 dark:text-amber-300">
                        🔒 QCM à réussir d&apos;abord :{" "}
                        {el.missing.map((m, i) => (
                          <span key={m.slug}>
                            {i > 0 && ", "}
                            <Link href={`/eleve/cours/${m.slug}`} className="underline">
                              {m.title}
                            </Link>
                          </span>
                        ))}
                      </span>
                    )}
                  </span>
                </label>
              );
            })}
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
