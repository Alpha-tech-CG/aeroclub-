import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { bookSlotAction } from "@/actions/booking-actions";
import { creditBalance, DEFAULT_PRICE_CENTS, paidAmount } from "@/lib/booking-rules";
import { eligibilityByExercise } from "@/lib/course-rules";
import { fmtLongDateTime, fmtTime, formatMoney, localDayKey, parseBrazzavilleLocal } from "@/lib/format";
import { BOOKING_STATUS } from "@/lib/labels";
import { DEFAULT_RUNWAY, EXERCISES, EXERCISE_KEYS, exerciseLabel, parseExercises, weatherLabel } from "@/lib/referentiel";
import Icon, { type IconName } from "@/components/Icon";
import { Badge, FlashMessage, Notice } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";

const MESSAGES: Record<string, string> = {
  creneau_indisponible: "Ce créneau n'est plus disponible.",
  delai_trop_court: "Ce créneau commence trop tôt pour être réservé (délai minimum de réservation).",
  trop_de_reservations: "Vous avez atteint le nombre maximum de réservations actives.",
  reservation_annulee: "Réservation annulée.",
  exercice_invalide: "Choisissez un exercice proposé pour ce créneau.",
  qcm_requis: "Cet exercice nécessite d'avoir réussi les QCM de théorie indiqués.",
};

type Search = { date?: string; formule?: string; creneau?: string; ok?: string; erreur?: string };

const fmtWeekday = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "numeric", timeZone: "Africa/Brazzaville" });
const fmtShort = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "long", timeZone: "Africa/Brazzaville" });

function addDays(day: string, n: number) {
  const d = parseBrazzavilleLocal(`${day}T12:00`);
  return localDayKey(new Date(d.getTime() + n * 86_400_000));
}

function formulaStyle(t: { withInstructor: boolean; name: string }): { badge: string; tone: string; icon: IconName } {
  if (/test|examen|contr[oô]le/i.test(t.name)) return { badge: "Examen", tone: "border-purple-500/30 bg-purple-500/10 text-purple-300", icon: "diploma-verified-bold" };
  if (/d[ée]couverte/i.test(t.name)) return { badge: "Découverte", tone: "border-amber-500/30 bg-amber-500/10 text-amber-300", icon: "plain-bold" };
  if (t.withInstructor) return { badge: "Recommandé", tone: "border-sky-500/30 bg-sky-500/10 text-sky-400", icon: "user-speak-bold" };
  return { badge: "Autonomie", tone: "border-slate-700 bg-slate-800 text-slate-300", icon: "magic-stick-3-bold" };
}

const FORMULA_TEXT = {
  avec: "Supervision en double commande et débriefing oral avec votre instructeur.",
  solo: "Vol libre ou guidé, avec alertes en direct et débriefing IA immédiat.",
};

export default async function ReservationPage({ searchParams }: { searchParams: Promise<Search> }) {
  const user = (await getCurrentUser())!;
  const sp = await searchParams;
  const today = localDayKey(new Date());

  const selected = sp.creneau
    ? await prisma.slot.findUnique({ where: { id: sp.creneau }, include: { slotType: true, instructor: true, bookings: { where: { status: { not: "ANNULE" } }, select: { userId: true } } } })
    : null;
  const day = /^\d{4}-\d{2}-\d{2}$/.test(sp.date ?? "") ? sp.date! : selected ? localDayKey(selected.startsAt) : today;

  // Semaine du lundi au dimanche (heure de Brazzaville)
  const weekday = (parseBrazzavilleLocal(`${day}T12:00`).getUTCDay() + 6) % 7;
  const monday = addDays(day, -weekday);
  const days = Array.from({ length: 7 }, (_, i) => addDays(monday, i));
  const from = parseBrazzavilleLocal(`${days[0]}T00:00`);
  const to = parseBrazzavilleLocal(`${addDays(days[6], 1)}T00:00`);

  const [slotTypes, slots, myBookings, rules, credit] = await Promise.all([
    prisma.slotType.findMany({ where: { archived: false }, orderBy: [{ withInstructor: "desc" }, { priceCents: "desc" }] }),
    prisma.slot.findMany({
      where: { startsAt: { gte: from, lt: to }, status: { not: "ANNULE" }, ...(sp.formule ? { slotTypeId: sp.formule } : {}) },
      orderBy: { startsAt: "asc" },
      include: { bookings: { where: { status: { not: "ANNULE" } }, select: { userId: true } } },
    }),
    prisma.booking.findMany({
      where: { userId: user.id },
      include: { slot: { include: { slotType: true } }, payments: true },
      orderBy: { slot: { startsAt: "desc" } },
      take: 8,
    }),
    getSetting("reservation"),
    creditBalance(user.id),
  ]);

  const minStart = new Date().getTime() + rules.delaiMinReservationH * 3_600_000;
  const active = myBookings.filter((b) => b.status === "EN_ATTENTE_PAIEMENT" || b.status === "PAYE").length;
  const qs = (patch: Partial<Search>) => {
    const p = new URLSearchParams();
    const merged = { date: day, formule: sp.formule, creneau: sp.creneau, ...patch };
    for (const [k, v] of Object.entries(merged)) if (v) p.set(k, v);
    return `/eleve/reservation?${p.toString()}`;
  };

  // Récapitulatif du créneau choisi
  const selectedOk = selected && selected.status === "OUVERT" && selected.startsAt.getTime() >= minStart && !selected.bookings.some((b) => b.userId === user.id);
  const exercises = selected?.slotType ? parseExercises(selected.slotType.exercises) : EXERCISE_KEYS;
  const eligibility = selected ? await eligibilityByExercise(user.id, exercises) : null;
  const firstOk = eligibility ? exercises.find((e) => eligibility[e].ok) : undefined;
  const price = selected ? formatMoney(selected.slotType?.priceCents ?? DEFAULT_PRICE_CENTS, selected.slotType?.currency ?? "XAF") : null;

  return (
    <div className="space-y-7">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="mb-1 inline-flex items-center gap-2 text-xs font-semibold text-sky-400">
            <Icon name="calendar-bold" /> Simulateur Cessna 172 · GPU cloud · Brazzaville
          </p>
          <h1 className="text-2xl font-extrabold tracking-tight text-white sm:text-3xl">Réservation de séance de vol</h1>
        </div>
        <div className="flex flex-wrap gap-2 font-mono text-xs">
          <span className="rounded-xl border border-slate-800 bg-slate-950/70 px-3 py-2 text-slate-300">
            Réservations actives : <span className="font-bold text-sky-400">{active}/{rules.maxReservationsActives}</span>
          </span>
          {credit > 0 && (
            <span className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-emerald-300">Avoir : {formatMoney(credit)}</span>
          )}
        </div>
      </div>

      <FlashMessage ok={sp.ok} erreur={sp.erreur} messages={MESSAGES} />

      <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-12">
        <div className="space-y-6 lg:col-span-8">
          {/* 1. Formule */}
          <section className="rounded-[2rem] border border-slate-800 bg-[#0B132B] p-6 shadow-xl">
            <h2 className="mb-5 flex items-center gap-3 text-lg font-bold text-white">
              <span className="flex size-7 items-center justify-center rounded-full bg-sky-500 text-xs font-black text-white">1</span>
              Sélectionnez la formule de vol
            </h2>
            <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
              {slotTypes.map((t) => {
                const st = formulaStyle(t);
                const on = sp.formule === t.id;
                return (
                  <Link
                    key={t.id}
                    href={on ? qs({ formule: undefined, creneau: undefined }) : qs({ formule: t.id, creneau: undefined })}
                    className={`flex flex-col gap-3 rounded-3xl border-2 p-5 transition-all ${
                      on ? "border-sky-500 bg-sky-500/10 shadow-lg shadow-sky-500/10" : "border-slate-800 bg-slate-950/50 hover:border-slate-700"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <Icon name={st.icon} size={20} className={on ? "text-sky-400" : "text-slate-400"} />
                      <span className={`rounded-md border px-2 py-0.5 text-[9px] font-extrabold uppercase tracking-wider ${st.tone}`}>{st.badge}</span>
                    </div>
                    <div>
                      <p className="font-bold text-white">{t.name}</p>
                      <p className="mt-1 text-xs leading-relaxed text-slate-400">
                        {t.withInstructor ? FORMULA_TEXT.avec : FORMULA_TEXT.solo} {t.durationMin} min.
                      </p>
                    </div>
                    <p className="mt-auto font-mono text-sm font-bold text-white">{formatMoney(t.priceCents, t.currency)}</p>
                  </Link>
                );
              })}
            </div>
            {sp.formule && (
              <Link href={qs({ formule: undefined, creneau: undefined })} className="mt-3 inline-block text-xs text-sky-400 hover:underline">
                Afficher toutes les formules
              </Link>
            )}
          </section>

          {/* 2. Date et créneau */}
          <section className="rounded-[2rem] border border-slate-800 bg-[#0B132B] p-6 shadow-xl">
            <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
              <h2 className="flex items-center gap-3 text-lg font-bold text-white">
                <span className="flex size-7 items-center justify-center rounded-full bg-sky-500 text-xs font-black text-white">2</span>
                Choisissez la date et le créneau
              </h2>
              <div className="flex items-center gap-2 text-sm">
                <Link href={qs({ date: addDays(day, -7), creneau: undefined })} aria-label="Semaine précédente" className="flex size-8 items-center justify-center rounded-lg border border-slate-800 text-slate-300 hover:bg-slate-900">
                  ←
                </Link>
                <Link href={qs({ date: today, creneau: undefined })} className="px-1 font-semibold text-white hover:text-sky-300">
                  Semaine du {fmtShort.format(parseBrazzavilleLocal(`${days[0]}T12:00`))} au {fmtShort.format(parseBrazzavilleLocal(`${days[6]}T12:00`))}
                </Link>
                <Link href={qs({ date: addDays(day, 7), creneau: undefined })} aria-label="Semaine suivante" className="flex size-8 items-center justify-center rounded-lg border border-slate-800 text-slate-300 hover:bg-slate-900">
                  →
                </Link>
              </div>
            </div>

            <div className="-mx-2 overflow-x-auto px-2 pb-1">
              <div className="grid min-w-[44rem] grid-cols-7 gap-2.5">
                {days.map((d) => {
                  const daySlots = slots.filter((s) => localDayKey(s.startsAt) === d);
                  const hasSelected = selected && localDayKey(selected.startsAt) === d;
                  const past = d < today;
                  return (
                    <div
                      key={d}
                      className={`rounded-3xl border-2 p-2.5 ${hasSelected ? "border-sky-500 bg-sky-500/5" : "border-slate-800 bg-slate-950/40"} ${past ? "opacity-50" : ""}`}
                    >
                      <p className={`mb-2.5 text-center text-xs font-bold capitalize ${hasSelected ? "text-sky-400" : d === today ? "text-amber-300" : "text-slate-200"}`}>
                        {fmtWeekday.format(parseBrazzavilleLocal(`${d}T12:00`))}
                        {d === today && <span className="block text-[9px] font-semibold uppercase tracking-wider">Aujourd&apos;hui</span>}
                      </p>
                      <div className="space-y-1.5">
                        {daySlots.length === 0 && <p className="py-2 text-center text-[11px] text-slate-600">—</p>}
                        {daySlots.map((s) => {
                          const mine = s.bookings.some((b) => b.userId === user.id);
                          const bookable = s.status === "OUVERT" && s.startsAt.getTime() >= minStart;
                          const isSel = selected?.id === s.id;
                          const time = fmtTime.format(s.startsAt);
                          if (mine)
                            return (
                              <span key={s.id} className="block rounded-lg border border-emerald-500/40 bg-emerald-500/10 py-1.5 text-center font-mono text-[11px] font-bold text-emerald-300" title="Votre réservation">
                                {time} ✓
                              </span>
                            );
                          if (!bookable)
                            return (
                              <span key={s.id} className="block rounded-lg border border-slate-800/60 py-1.5 text-center font-mono text-[11px] text-slate-600 line-through" title={s.status === "RESERVE" ? "Complet" : "Trop tard"}>
                                {time}
                              </span>
                            );
                          return (
                            <Link
                              key={s.id}
                              href={qs({ creneau: s.id, date: d })}
                              scroll={false}
                              className={`block rounded-lg py-1.5 text-center font-mono text-[11px] font-semibold transition-colors ${
                                isSel ? "bg-sky-500 text-white shadow-md shadow-sky-500/30" : "border border-slate-800 bg-slate-900 text-slate-200 hover:border-sky-500/50 hover:text-white"
                              }`}
                            >
                              {time}
                              {isSel && " ✓"}
                            </Link>
                          );
                        })}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
            <p className="mt-4 flex flex-wrap gap-x-5 gap-y-1 text-[11px] text-slate-500">
              <span>
                <span className="mr-1.5 inline-block size-2 rounded-sm bg-slate-700" />
                Disponible
              </span>
              <span>
                <span className="mr-1.5 inline-block size-2 rounded-sm bg-emerald-500" />
                Votre réservation
              </span>
              <span className="line-through">Complet ou trop tard</span>
              <span>Réservation au plus tard {rules.delaiMinReservationH} h avant le vol.</span>
            </p>
          </section>
        </div>

        {/* Récapitulatif */}
        <aside className="rounded-[2rem] border border-slate-800 bg-[#0B132B] p-6 shadow-xl lg:sticky lg:top-28 lg:col-span-4">
          <h2 className="border-b border-slate-800 pb-4 text-lg font-bold text-white">Récapitulatif & paiement</h2>
          {!selected ? (
            <div className="flex flex-col items-center gap-3 py-10 text-center">
              <span className="flex size-12 items-center justify-center rounded-2xl border border-slate-800 bg-slate-950 text-slate-500">
                <Icon name="calendar-add-bold" size={24} />
              </span>
              <p className="text-sm text-slate-400">Choisissez un horaire dans le calendrier pour voir le récapitulatif.</p>
            </div>
          ) : (
            <div className="space-y-5 pt-4">
              <dl className="space-y-2.5 text-sm">
                {[
                  ["Date & heure", <span key="d" className="inline-block first-letter:uppercase">{fmtLongDateTime.format(selected.startsAt)}</span>],
                  ["Formule", <span key="f" className="text-sky-400">{selected.slotType?.name ?? "Créneau"}</span>],
                  ["Instructeur", selected.instructor?.name ?? "IA instructeur (solo)"],
                  ["Aéronef", "Cessna 172 Skyhawk"],
                  ["Aérodrome", `FCBB (Maya-Maya) · piste ${selected.runway ?? DEFAULT_RUNWAY}`],
                  ["Météo simulée", weatherLabel(selected.weather)],
                ].map(([k, v]) => (
                  <div key={k as string} className="flex justify-between gap-3">
                    <dt className="text-slate-400">{k}</dt>
                    <dd className="text-right font-semibold text-white">{v}</dd>
                  </div>
                ))}
              </dl>
              <div className="flex items-center justify-between border-t border-slate-800 pt-4">
                <span className="font-bold text-white">Montant total</span>
                <span className="font-mono text-xl font-black text-amber-400">{price}</span>
              </div>

              {!selectedOk ? (
                <Notice tone="amber">Ce créneau n&apos;est plus réservable. Choisissez un autre horaire.</Notice>
              ) : !firstOk ? (
                <Notice tone="amber">
                  Réussissez d&apos;abord les QCM requis :{" "}
                  {[...new Map(exercises.flatMap((e) => eligibility![e].missing).map((m) => [m.slug, m])).values()].map((m, i) => (
                    <span key={m.slug}>
                      {i > 0 && ", "}
                      <Link href={`/eleve/cours/${m.slug}`} className="text-sky-400 underline">
                        {m.title}
                      </Link>
                    </span>
                  ))}
                  .
                </Notice>
              ) : (
                <form action={bookSlotAction} className="space-y-4">
                  <input type="hidden" name="slotId" value={selected.id} />
                  <fieldset className="space-y-2">
                    <legend className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-400">Exercice à travailler</legend>
                    {exercises.map((key) => {
                      const el = eligibility![key];
                      return (
                        <label
                          key={key}
                          className={`flex cursor-pointer items-start gap-2.5 rounded-xl border border-slate-800 bg-slate-950/60 p-3 text-sm has-[:checked]:border-sky-500 has-[:checked]:bg-sky-500/10 ${el.ok ? "" : "cursor-not-allowed opacity-50"}`}
                        >
                          <input type="radio" name="exercise" value={key} defaultChecked={key === firstOk} disabled={!el.ok} required className="mt-1 accent-sky-500" />
                          <span>
                            <strong className="text-white">{EXERCISES[key].label}</strong>
                            {!el.ok && <span className="block text-[11px] text-amber-300">QCM requis : {el.missing.map((m) => m.title).join(", ")}</span>}
                          </span>
                        </label>
                      );
                    })}
                  </fieldset>
                  <div>
                    <p className="mb-2 text-xs font-bold uppercase tracking-wider text-slate-400">Règlement à l&apos;étape suivante</p>
                    <div className="grid grid-cols-2 gap-2 text-xs font-bold">
                      <span className="flex items-center gap-2 rounded-xl border border-amber-500/40 bg-amber-500/5 px-3 py-2.5 text-white">
                        <span className="size-2 rounded-full bg-amber-400" /> MTN MoMo
                      </span>
                      <span className="flex items-center gap-2 rounded-xl border border-red-500/30 bg-red-500/5 px-3 py-2.5 text-white">
                        <span className="size-2 rounded-full bg-red-400" /> Airtel Money
                      </span>
                    </div>
                  </div>
                  <SubmitButton
                    pendingLabel="Réservation…"
                    className="flex w-full items-center justify-center gap-2 rounded-2xl bg-gradient-to-r from-amber-500 to-orange-500 px-4 py-3.5 text-sm font-bold text-white shadow-lg shadow-orange-500/25 transition-all hover:from-amber-600 hover:to-orange-600 disabled:opacity-60"
                  >
                    <Icon name="card-send-bold" size={18} /> Réserver et payer {price}
                  </SubmitButton>
                  <p className="text-center text-[11px] text-slate-500">
                    Créneau bloqué pendant le paiement · annulation dans les délais jusqu&apos;à {rules.delaiAnnulationH} h avant le vol.
                  </p>
                </form>
              )}
            </div>
          )}
        </aside>
      </div>

      {/* Historique */}
      <section className="rounded-[2rem] border border-slate-800 bg-[#0B132B] p-6 shadow-xl">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <h2 className="flex items-center gap-2 text-lg font-bold text-white">
            <Icon name="history-bold" className="text-sky-400" /> Mes réservations
          </h2>
          <Link href="/eleve/paiements" className="text-xs font-semibold text-sky-400 hover:underline">
            Historique des paiements →
          </Link>
        </div>
        {myBookings.length === 0 ? (
          <p className="text-sm text-slate-400">Aucune réservation pour le moment.</p>
        ) : (
          <div className="divide-y divide-slate-800/80">
            {myBookings.map((b) => {
              const status = BOOKING_STATUS[b.status];
              return (
                <Link key={b.id} href={`/eleve/reservation/${b.id}`} className="-mx-2 flex flex-wrap items-center justify-between gap-3 rounded-xl px-2 py-3 hover:bg-slate-900/60">
                  <div>
                    <p className="text-sm font-semibold text-white first-letter:uppercase">{fmtLongDateTime.format(b.slot.startsAt)}</p>
                    <p className="text-xs text-slate-400">
                      {b.slot.slotType?.name ?? "Créneau"} · {exerciseLabel(b.exercise)}
                    </p>
                  </div>
                  <div className="flex items-center gap-3">
                    <span className="font-mono text-xs text-slate-300">{formatMoney(paidAmount(b.payments), b.currency)}</span>
                    <Badge tone={status.tone}>{status.label}</Badge>
                  </div>
                </Link>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
