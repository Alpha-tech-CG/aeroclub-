import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { creditBalance, paidAmount } from "@/lib/booking-rules";
import { fmtDayHeader, fmtLongDateTime, fmtTime, formatMoney, localDayKey, parseBrazzavilleLocal } from "@/lib/format";
import { BOOKING_STATUS } from "@/lib/labels";
import { EXERCISES, EXERCISE_KEYS, exerciseLabel, parseExercises } from "@/lib/referentiel";
import { Badge, btnSecondary, btnSmall, FlashMessage, inputClass, Notice, PageHeader, Section } from "@/components/ui";

const MESSAGES: Record<string, string> = {
  creneau_indisponible: "Ce créneau n'est plus disponible.",
  delai_trop_court: "Ce créneau commence trop tôt pour être réservé (délai minimum de réservation).",
  trop_de_reservations: "Vous avez atteint le nombre maximum de réservations actives.",
  reservation_annulee: "Réservation annulée.",
};

type Search = { vue?: string; date?: string; type?: string; duree?: string; exercice?: string; ok?: string; erreur?: string };

function addDays(day: string, n: number) {
  const d = parseBrazzavilleLocal(`${day}T12:00`);
  return localDayKey(new Date(d.getTime() + n * 86_400_000));
}

export default async function ReservationPage({ searchParams }: { searchParams: Promise<Search> }) {
  const user = (await getCurrentUser())!;
  const sp = await searchParams;
  const vue = sp.vue === "jour" ? "jour" : "semaine";
  const today = localDayKey(new Date());
  const day = /^\d{4}-\d{2}-\d{2}$/.test(sp.date ?? "") ? sp.date! : today;

  // Semaine du lundi au dimanche (heure de Brazzaville)
  const weekday = (parseBrazzavilleLocal(`${day}T12:00`).getUTCDay() + 6) % 7;
  const first = vue === "jour" ? day : addDays(day, -weekday);
  const days = Array.from({ length: vue === "jour" ? 1 : 7 }, (_, i) => addDays(first, i));
  const from = parseBrazzavilleLocal(`${days[0]}T00:00`);
  const to = parseBrazzavilleLocal(`${addDays(days.at(-1)!, 1)}T00:00`);

  const [slots, myBookings, rules, credit] = await Promise.all([
    prisma.slot.findMany({
      where: { startsAt: { gte: from, lt: to } },
      orderBy: { startsAt: "asc" },
      include: { instructor: true, slotType: true, bookings: { where: { status: { not: "ANNULE" } }, select: { userId: true } } },
    }),
    prisma.booking.findMany({
      where: { userId: user.id },
      include: { slot: { include: { slotType: true } }, payments: true },
      orderBy: { slot: { startsAt: "desc" } },
    }),
    getSetting("reservation"),
    creditBalance(user.id),
  ]);

  const filtered = slots.filter((s) => {
    const withInstructor = s.slotType?.withInstructor ?? !!s.instructorId;
    const duration = Math.round((s.endsAt.getTime() - s.startsAt.getTime()) / 60000);
    if (sp.type === "AVEC" && !withInstructor) return false;
    if (sp.type === "SANS" && withInstructor) return false;
    if (sp.duree && duration !== Number(sp.duree)) return false;
    if (sp.exercice && s.slotType && !parseExercises(s.slotType.exercises).includes(sp.exercice as never)) return false;
    return true;
  });

  const minStart = new Date().getTime() + rules.delaiMinReservationH * 3_600_000;
  const qs = (patch: Partial<Search>) => {
    const p = new URLSearchParams();
    const merged = { vue, date: day, type: sp.type, duree: sp.duree, exercice: sp.exercice, ...patch };
    for (const [k, v] of Object.entries(merged)) if (v) p.set(k, v);
    return `/eleve/reservation?${p.toString()}`;
  };
  const durations = [...new Set(slots.map((s) => Math.round((s.endsAt.getTime() - s.startsAt.getTime()) / 60000)))].sort((a, b) => a - b);
  const active = myBookings.filter((b) => b.status === "EN_ATTENTE_PAIEMENT" || b.status === "PAYE").length;

  return (
    <div className="space-y-10">
      <PageHeader
        title="Réserver une heure de vol"
        subtitle={`Cessna 172, zone Brazzaville. Le GPU n'est allumé que pour votre créneau. Réservations actives : ${active}/${rules.maxReservationsActives}.`}
      />
      <FlashMessage ok={sp.ok} erreur={sp.erreur} messages={MESSAGES} />
      {credit > 0 && <Notice tone="green">Vous disposez d&apos;un avoir de {formatMoney(credit)}, utilisable au moment du paiement.</Notice>}

      <Section title="Calendrier des créneaux">
        <form className="flex flex-wrap items-end gap-3 rounded-lg border border-black/10 p-3 text-sm dark:border-white/10" action="/eleve/reservation">
          <input type="hidden" name="vue" value={vue} />
          <input type="hidden" name="date" value={day} />
          <label className="space-y-1">
            <span className="block text-xs">Type</span>
            <select name="type" defaultValue={sp.type ?? ""} className={inputClass}>
              <option value="">Tous</option>
              <option value="AVEC">Avec instructeur</option>
              <option value="SANS">Sans instructeur</option>
            </select>
          </label>
          <label className="space-y-1">
            <span className="block text-xs">Durée</span>
            <select name="duree" defaultValue={sp.duree ?? ""} className={inputClass}>
              <option value="">Toutes</option>
              {[...new Set([30, 45, 60, ...durations])].sort((a, b) => a - b).map((d) => (
                <option key={d} value={d}>
                  {d} min
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1">
            <span className="block text-xs">Exercice</span>
            <select name="exercice" defaultValue={sp.exercice ?? ""} className={inputClass}>
              <option value="">Tous</option>
              {EXERCISE_KEYS.map((k) => (
                <option key={k} value={k}>
                  {EXERCISES[k].label}
                </option>
              ))}
            </select>
          </label>
          <button className={btnSecondary}>Filtrer</button>
        </form>

        <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
          <div className="flex gap-1">
            <Link href={qs({ date: addDays(day, vue === "jour" ? -1 : -7) })} className={btnSmall}>
              ← Précédent
            </Link>
            <Link href={qs({ date: today })} className={btnSmall}>
              Aujourd&apos;hui
            </Link>
            <Link href={qs({ date: addDays(day, vue === "jour" ? 1 : 7) })} className={btnSmall}>
              Suivant →
            </Link>
          </div>
          <div className="flex gap-1">
            <Link href={qs({ vue: "jour" })} className={`${btnSmall} ${vue === "jour" ? "bg-blue-600 text-white" : ""}`}>
              Jour
            </Link>
            <Link href={qs({ vue: "semaine" })} className={`${btnSmall} ${vue === "semaine" ? "bg-blue-600 text-white" : ""}`}>
              Semaine
            </Link>
          </div>
        </div>

        <div className={`grid gap-2 ${vue === "semaine" ? "md:grid-cols-7" : ""}`}>
          {days.map((d) => {
            const daySlots = filtered.filter((s) => localDayKey(s.startsAt) === d);
            return (
              <div key={d} className={`rounded-lg border p-2 ${d === today ? "border-blue-500/50" : "border-black/10 dark:border-white/10"}`}>
                <p className="mb-2 text-center text-xs font-semibold capitalize">
                  <Link href={qs({ vue: "jour", date: d })} className="hover:underline">
                    {fmtDayHeader.format(parseBrazzavilleLocal(`${d}T12:00`))}
                  </Link>
                </p>
                <div className="space-y-1.5">
                  {daySlots.length === 0 && <p className="text-center text-xs text-black/40 dark:text-white/40">—</p>}
                  {daySlots.map((s) => {
                    const mine = s.bookings.some((b) => b.userId === user.id);
                    const bookable = s.status === "OUVERT" && s.startsAt.getTime() >= minStart;
                    const label = mine ? "Réservé (vous)" : s.status === "OUVERT" ? (bookable ? "Disponible" : "Trop tard") : s.status === "RESERVE" ? "Complet" : s.status === "ANNULE" ? "Annulé" : "Terminé";
                    const tone = mine ? "blue" : bookable ? "green" : s.status === "RESERVE" ? "amber" : "gray";
                    const content = (
                      <>
                        <span className="font-mono text-xs">
                          {fmtTime.format(s.startsAt)}–{fmtTime.format(s.endsAt)}
                        </span>
                        <span className="block text-[11px] text-black/60 dark:text-white/60">
                          {s.slotType?.name ?? (s.instructor ? "Avec instructeur" : "Solo")}
                          {s.instructor && ` · ${s.instructor.name}`}
                        </span>
                        {s.slotType && <span className="block text-[11px]">{formatMoney(s.slotType.priceCents, s.slotType.currency)}</span>}
                        <Badge tone={tone}>{label}</Badge>
                      </>
                    );
                    return bookable && !mine ? (
                      <Link
                        key={s.id}
                        href={`/eleve/reservation/nouveau?slotId=${s.id}`}
                        className="block rounded-md border border-green-500/40 p-2 hover:bg-green-500/10"
                      >
                        {content}
                      </Link>
                    ) : (
                      <div key={s.id} className={`rounded-md border border-black/10 p-2 dark:border-white/10 ${s.status === "ANNULE" ? "line-through opacity-50" : ""}`}>
                        {content}
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </Section>

      <Section title="Historique de mes réservations" actions={<Link href="/eleve/paiements" className="text-sm text-blue-600 hover:underline">Historique des paiements →</Link>}>
        {myBookings.length === 0 ? (
          <p className="text-sm text-black/60 dark:text-white/60">Aucune réservation pour le moment.</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[640px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Date</th>
                  <th>Type</th>
                  <th>Exercice</th>
                  <th>Statut</th>
                  <th className="text-right">Payé</th>
                </tr>
              </thead>
              <tbody>
                {myBookings.map((b) => {
                  const status = BOOKING_STATUS[b.status];
                  return (
                    <tr key={b.id} className="border-t border-black/10 dark:border-white/10">
                      <td className="py-2">
                        <Link href={`/eleve/reservation/${b.id}`} className="text-blue-600 hover:underline">
                          {fmtLongDateTime.format(b.slot.startsAt)}
                        </Link>
                      </td>
                      <td>{b.slot.slotType?.name ?? "—"}</td>
                      <td>{exerciseLabel(b.exercise)}</td>
                      <td>
                        <Badge tone={status.tone}>{status.label}</Badge>
                      </td>
                      <td className="text-right tabular-nums">{formatMoney(paidAmount(b.payments), b.currency)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </Section>
    </div>
  );
}
