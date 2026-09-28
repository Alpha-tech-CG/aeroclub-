import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { requestSlotClosureAction, submitAvailabilityAction } from "@/actions/instructor-actions";
import { fmtDateTime, fmtLongDateTime, localDayKey } from "@/lib/format";
import { EXERCISES, EXERCISE_KEYS, exerciseLabel, parseExercises } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSmall, Empty, FlashMessage, inputClass, labelClass, PageHeader, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  disponibilite_envoyee: "Disponibilité envoyée à l'administration pour validation.",
  demande_envoyee: "Demande de fermeture envoyée à l'administration.",
  champs_manquants: "Renseignez la date et les heures.",
  plage_invalide: "Plage horaire invalide (fin avant début, ou date passée).",
};

export default async function PlanningPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string }> }) {
  const me = (await getCurrentUser())!;
  const { ok, erreur } = await searchParams;
  const now = new Date();

  const [slots, requests] = await Promise.all([
    prisma.slot.findMany({
      where: { instructorId: me.id, startsAt: { gte: new Date(now.getTime() - 7 * 86_400_000) } },
      include: { slotType: true, bookings: { include: { user: true } } },
      orderBy: { startsAt: "asc" },
    }),
    prisma.availability.findMany({ where: { instructorId: me.id }, orderBy: { createdAt: "desc" }, take: 20 }),
  ]);

  const upcoming = slots.filter((s) => s.startsAt > now);
  const booked = upcoming.filter((s) => s.status === "RESERVE");
  const free = upcoming.filter((s) => s.status === "OUVERT");
  const cancelled = slots.filter((s) => s.status === "ANNULE");
  const pendingClosure = new Set(requests.filter((r) => r.kind === "FERMETURE" && r.status === "PROPOSEE").map((r) => r.slotId));

  return (
    <div className="space-y-10">
      <PageHeader title="Mon planning" subtitle="Vols à venir, créneaux libres et annulés, disponibilités." />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title={`Vols à venir avec mes élèves (${booked.length})`}>
          {booked.length === 0 ? (
            <Empty>Aucun vol réservé.</Empty>
          ) : (
            <div className="space-y-2">
              {booked.map((s) => {
                const b = s.bookings.find((x) => x.status !== "ANNULE");
                return (
                  <Row key={s.id}>
                    <span className="capitalize">{fmtLongDateTime.format(s.startsAt)}</span>
                    <span className="text-xs">
                      {b ? `${b.user.name} · ${exerciseLabel(b.exercise)}` : "—"}{" "}
                      {b && <Badge tone={b.status === "PAYE" ? "green" : "amber"}>{b.status === "PAYE" ? "Payé" : "Non payé"}</Badge>}
                    </span>
                  </Row>
                );
              })}
            </div>
          )}
        </Section>

        <Section title={`Créneaux libres (${free.length})`}>
          {free.length === 0 ? (
            <Empty>Aucun créneau libre.</Empty>
          ) : (
            <div className="max-h-96 space-y-2 overflow-y-auto">
              {free.map((s) => (
                <Row key={s.id}>
                  <span className="capitalize">
                    {fmtLongDateTime.format(s.startsAt)}
                    <span className="block text-xs text-black/50 dark:text-white/50">
                      {s.slotType?.name} · {s.slotType ? parseExercises(s.slotType.exercises).map(exerciseLabel).join(", ") : ""}
                    </span>
                  </span>
                  {pendingClosure.has(s.id) ? (
                    <Badge tone="amber">Fermeture demandée</Badge>
                  ) : (
                    <form action={requestSlotClosureAction} className="flex gap-1">
                      <input type="hidden" name="slotId" value={s.id} />
                      <input name="comment" placeholder="Motif" className="w-28 rounded border border-black/10 bg-transparent px-2 py-1 text-xs dark:border-white/10" />
                      <SubmitButton className={btnSmall}>Demander la fermeture</SubmitButton>
                    </form>
                  )}
                </Row>
              ))}
            </div>
          )}
        </Section>
      </div>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Proposer une disponibilité (ouverture de créneaux)">
          <form action={submitAvailabilityAction} className="space-y-3 rounded-lg border border-black/10 p-4 dark:border-white/10">
            <div className="grid grid-cols-3 gap-2">
              <label className="space-y-1">
                <span className={labelClass}>Date</span>
                <input type="date" name="date" required min={localDayKey(now)} className={inputClass} />
              </label>
              <label className="space-y-1">
                <span className={labelClass}>De</span>
                <input type="time" name="from" required defaultValue="09:00" className={inputClass} />
              </label>
              <label className="space-y-1">
                <span className={labelClass}>À</span>
                <input type="time" name="to" required defaultValue="12:00" className={inputClass} />
              </label>
            </div>
            <fieldset>
              <legend className={labelClass}>Exercices que j&apos;accepte de superviser</legend>
              <div className="mt-1 flex flex-wrap gap-3 text-sm">
                {EXERCISE_KEYS.map((k) => (
                  <label key={k} className="flex items-center gap-1">
                    <input type="checkbox" name="exercises" value={k} defaultChecked={k !== "LIBRE"} /> {EXERCISES[k].label}
                  </label>
                ))}
              </div>
            </fieldset>
            <input name="comment" placeholder="Commentaire pour l'administration (facultatif)" className={inputClass} />
            <SubmitButton className={btnPrimary}>Envoyer pour validation</SubmitButton>
          </form>
        </Section>

        <Section title="Mes demandes">
          {requests.length === 0 ? (
            <Empty>Aucune demande.</Empty>
          ) : (
            <ul className="space-y-2 text-sm">
              {requests.map((r) => (
                <li key={r.id} className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-black/10 px-3 py-2 dark:border-white/10">
                  <span>
                    {r.kind === "OUVERTURE" ? "Ouverture" : "Fermeture"} · {fmtDateTime.format(r.startsAt)}
                    {r.kind === "OUVERTURE" && ` → ${fmtDateTime.format(r.endsAt)}`}
                    {r.comment && <span className="block text-xs opacity-60">{r.comment}</span>}
                  </span>
                  <Badge tone={r.status === "VALIDEE" ? "green" : r.status === "REFUSEE" ? "red" : "amber"}>
                    {r.status === "VALIDEE" ? "Validée" : r.status === "REFUSEE" ? "Refusée" : "En attente"}
                  </Badge>
                </li>
              ))}
            </ul>
          )}
        </Section>
      </div>

      <Section title={`Créneaux annulés (${cancelled.length})`}>
        {cancelled.length === 0 ? (
          <Empty>Aucun créneau annulé récemment.</Empty>
        ) : (
          <ul className="space-y-1 text-sm">
            {cancelled.map((s) => (
              <li key={s.id} className="capitalize line-through opacity-70">
                {fmtLongDateTime.format(s.startsAt)}
              </li>
            ))}
          </ul>
        )}
      </Section>
    </div>
  );
}
