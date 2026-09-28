import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { closeSlotAction, createSlotsAction, reviewAvailabilityAction, saveSlotTypeAction, setSlotTypeArchivedAction } from "@/actions/admin-actions";
import { fmtDateTime, fmtLongDateTime, formatMoney } from "@/lib/format";
import { SLOT_STATUS } from "@/lib/labels";
import { DEFAULT_RUNWAY, DEFAULT_WEATHER, EXERCISES, EXERCISE_KEYS, exerciseLabel, parseExercises, WEATHER_PRESETS, weatherLabel } from "@/lib/referentiel";
import { Badge, btnPrimary, btnSecondary, btnSmall, Card, Empty, FlashMessage, inputClass, labelClass, PageHeader, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";
import type { SlotType } from "@prisma/client";

const MESSAGES: Record<string, string> = {
  creneaux_crees: "Créneau(x) créé(s) ✔",
  creneau_ferme: "Créneau fermé ; les élèves concernés ont été recrédités et prévenus.",
  type_enregistre: "Type de créneau enregistré ✔",
  demande_traitee: "Demande traitée ✔",
  parametres_enregistres: "Règles de réservation enregistrées ✔",
  champs_manquants: "Champs obligatoires manquants.",
  type_inconnu: "Type de créneau inconnu.",
  instructeur_requis: "Ce type de créneau nécessite un instructeur.",
  devise_non_acceptee: "Devise non acceptée : ajoutez-la dans Paiements → devises acceptées.",
};

function SlotTypeForm({ type, devises }: { type?: SlotType; devises: string[] }) {
  const selected = type ? parseExercises(type.exercises) : ["DECOLLAGE", "CIRCUIT", "ATTERRISSAGE"];
  return (
    <form action={saveSlotTypeAction} className="grid gap-2 text-sm sm:grid-cols-6">
      {type && <input type="hidden" name="id" value={type.id} />}
      <input name="name" required defaultValue={type?.name} placeholder="Nom (ex. Vol avec instructeur 45 min)" className={`${inputClass} sm:col-span-2`} />
      <label className="flex items-center gap-1">
        <input type="checkbox" name="withInstructor" defaultChecked={type?.withInstructor ?? true} /> Avec instructeur
      </label>
      <label className="flex items-center gap-1">
        <input name="durationMin" type="number" min={10} defaultValue={type?.durationMin ?? 45} className="w-16 rounded border border-black/10 bg-transparent px-1 py-1 dark:border-white/10" /> min
      </label>
      <label className="flex items-center gap-1">
        <input name="price" type="number" min={0} step="1" defaultValue={(type?.priceCents ?? 1_500_000) / 100} className="w-24 rounded border border-black/10 bg-transparent px-1 py-1 dark:border-white/10" />
        <select name="currency" defaultValue={type?.currency ?? devises[0]} className="rounded border border-black/10 bg-transparent px-1 py-1 dark:border-white/10">
          {[...new Set([...devises, ...(type ? [type.currency] : [])])].map((d) => (
            <option key={d} value={d}>
              {d === "XAF" ? "FCFA" : d}
              {!devises.includes(d) && " (non acceptée)"}
            </option>
          ))}
        </select>
      </label>
      <label className="flex items-center gap-1">
        Priorité GPU
        <input name="priority" type="number" defaultValue={type?.priority ?? 0} className="w-14 rounded border border-black/10 bg-transparent px-1 py-1 dark:border-white/10" />
      </label>
      <div className="flex flex-wrap gap-3 sm:col-span-5">
        {EXERCISE_KEYS.map((k) => (
          <label key={k} className="flex items-center gap-1">
            <input type="checkbox" name="exercises" value={k} defaultChecked={selected.includes(k)} /> {EXERCISES[k].label}
          </label>
        ))}
      </div>
      <SubmitButton className={btnSmall}>{type ? "Enregistrer" : "Créer le type"}</SubmitButton>
    </form>
  );
}

export default async function AdminCreneauxPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string; statut?: string }> }) {
  const { ok, erreur, statut } = await searchParams;
  const [types, instructors, slots, availabilities, { devises }] = await Promise.all([
    prisma.slotType.findMany({ orderBy: [{ archived: "asc" }, { name: "asc" }], include: { _count: { select: { slots: true } } } }),
    prisma.user.findMany({ where: { role: "INSTRUCTEUR", status: "ACTIF" }, orderBy: { name: "asc" } }),
    prisma.slot.findMany({
      where: { startsAt: { gte: new Date(new Date().getTime() - 86_400_000) }, ...(statut ? { status: statut as "OUVERT" } : {}) },
      orderBy: { startsAt: "asc" },
      include: { instructor: true, slotType: true, bookings: { where: { status: { not: "ANNULE" } }, include: { user: true } } },
      take: 80,
    }),
    prisma.availability.findMany({ where: { status: "PROPOSEE" }, orderBy: { startsAt: "asc" }, include: { instructor: true } }),
    getSetting("paiement"),
  ]);
  const activeTypes = types.filter((t) => !t.archived);

  return (
    <div className="space-y-12">
      <PageHeader title="Créneaux et ressources" />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Ouvrir des créneaux">
          {activeTypes.length === 0 ? (
            <Empty>Créez d&apos;abord un type de créneau (plus bas).</Empty>
          ) : (
            <form action={createSlotsAction} className="space-y-3 rounded-lg border border-black/10 p-4 dark:border-white/10">
              <label className="block space-y-1">
                <span className={labelClass}>Type de créneau</span>
                <select name="slotTypeId" required className={inputClass}>
                  {activeTypes.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name} — {t.durationMin} min — {formatMoney(t.priceCents, t.currency)}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1">
                <span className={labelClass}>Date et heure de début (heure de Brazzaville)</span>
                <input name="startsAt" type="datetime-local" required className={inputClass} />
              </label>
              <div className="grid grid-cols-2 gap-2">
                <label className="space-y-1">
                  <span className={labelClass}>Conditions météo (simulateur)</span>
                  <select name="weather" defaultValue={DEFAULT_WEATHER} className={inputClass}>
                    {Object.entries(WEATHER_PRESETS).map(([k, w]) => (
                      <option key={k} value={k}>
                        {w.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="space-y-1">
                  <span className={labelClass}>Piste FCBB</span>
                  <select name="runway" defaultValue={DEFAULT_RUNWAY} className={inputClass}>
                    <option value="23">23</option>
                    <option value="05">05</option>
                  </select>
                </label>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <label className="space-y-1">
                  <span className={labelClass}>Instructeur</span>
                  <select name="instructorId" className={inputClass}>
                    <option value="">— Aucun (vol solo) —</option>
                    {instructors.map((i) => (
                      <option key={i.id} value={i.id}>
                        {i.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="space-y-1">
                  <span className={labelClass}>Répéter sur N jours</span>
                  <input name="repeatDays" type="number" min={1} max={60} defaultValue={1} className={inputClass} />
                </label>
              </div>
              <SubmitButton className={btnPrimary}>Créer</SubmitButton>
            </form>
          )}
        </Section>

        <Section title="Règles de réservation">
          <SettingsForm
            section="reservation"
            fields={[
              { key: "delaiMinReservationH", label: "Délai minimum avant un créneau pour réserver", type: "number", suffix: "heures" },
              { key: "delaiAnnulationH", label: "Annulation « dans les délais » jusqu'à", type: "number", suffix: "heures avant" },
              { key: "maxReservationsActives", label: "Réservations actives maximum par élève", type: "number" },
              { key: "remboursementPct", label: "Remboursement si annulation dans les délais", type: "number", suffix: "%" },
              { key: "remboursementTardifPct", label: "Remboursement si annulation hors délais", type: "number", suffix: "%" },
              { key: "modeRemboursement", label: "Forme du remboursement", type: "select", options: [["AVOIR", "Avoir sur le compte"], ["REMBOURSEMENT", "Remboursement sur le moyen de paiement"]] },
              { key: "deplacementActive", label: "Autoriser les élèves à déplacer un créneau (dans les délais d'annulation)", type: "boolean" },
              { key: "qcmRequisAvantVol", label: "Exiger la réussite des QCM prérequis avant de réserver / pratiquer un exercice", type: "boolean", help: "Parcours cours → QCM → vol (cahier des charges §7). Prérequis par exercice : src/lib/referentiel.ts." },
              { key: "volHorsCreneau", label: "Mode démo : autoriser « Voler » en dehors de la fenêtre du créneau", type: "boolean", help: "À désactiver en production : le bouton n'est alors actif que de 10 min avant le créneau jusqu'à sa fin." },
            ]}
          />
        </Section>
      </div>

      <Section title="Disponibilités et demandes des instructeurs">
        <div id="disponibilites" />
        {availabilities.length === 0 ? (
          <Empty>Aucune demande en attente.</Empty>
        ) : (
          <div className="space-y-2">
            {availabilities.map((a) => (
              <Card key={a.id} className="space-y-2 text-sm">
                <p>
                  <strong>{a.instructor.name}</strong> — {a.kind === "OUVERTURE" ? "propose une disponibilité" : "demande la fermeture d'un créneau"} :{" "}
                  <span className="capitalize">{fmtLongDateTime.format(a.startsAt)}</span>
                  {a.kind === "OUVERTURE" && ` → ${fmtDateTime.format(a.endsAt)}`}
                  {a.kind === "OUVERTURE" && <span className="block text-xs">Exercices : {parseExercises(a.exercises).map(exerciseLabel).join(", ")}</span>}
                  {a.comment && <span className="block text-xs opacity-70">« {a.comment} »</span>}
                </p>
                <div className="flex flex-wrap gap-2">
                  <form action={reviewAvailabilityAction} className="flex flex-wrap gap-2">
                    <input type="hidden" name="id" value={a.id} />
                    <input type="hidden" name="decision" value="VALIDEE" />
                    {a.kind === "OUVERTURE" && (
                      <select name="slotTypeId" className="rounded border border-black/10 bg-transparent px-2 py-1 dark:border-white/10">
                        {activeTypes
                          .filter((t) => t.withInstructor)
                          .map((t) => (
                            <option key={t.id} value={t.id}>
                              {t.name} ({t.durationMin} min)
                            </option>
                          ))}
                      </select>
                    )}
                    <SubmitButton className={btnSmall}>{a.kind === "OUVERTURE" ? "Valider et ouvrir les créneaux" : "Accepter la fermeture"}</SubmitButton>
                  </form>
                  <form action={reviewAvailabilityAction}>
                    <input type="hidden" name="id" value={a.id} />
                    <input type="hidden" name="decision" value="REFUSEE" />
                    <SubmitButton className={btnSmall}>Refuser</SubmitButton>
                  </form>
                </div>
              </Card>
            ))}
          </div>
        )}
      </Section>

      <Section
        title="Créneaux (depuis hier)"
        actions={
          <div className="flex gap-1 text-xs">
            {["", "OUVERT", "RESERVE", "ANNULE", "TERMINE"].map((s) => (
              <Link key={s} href={s ? `/admin/creneaux?statut=${s}` : "/admin/creneaux"} className={`${btnSmall} ${statut === s || (!statut && !s) ? "bg-blue-600 text-white" : ""}`}>
                {s ? SLOT_STATUS[s].label : "Tous"}
              </Link>
            ))}
          </div>
        }
      >
        {slots.length === 0 ? (
          <Empty>Aucun créneau.</Empty>
        ) : (
          <div className="space-y-2">
            {slots.map((s) => (
              <Row key={s.id}>
                <span>
                  <span className="capitalize">{fmtLongDateTime.format(s.startsAt)}</span>
                  <span className="block text-xs text-black/50 dark:text-white/50">
                    {s.slotType?.name ?? "Sans type"} · {s.instructor?.name ?? "sans instructeur"} · {weatherLabel(s.weather)}
                    {s.bookings.length > 0 && ` · ${s.bookings.map((b) => `${b.user.name} (${b.status === "PAYE" ? "payé" : b.status.toLowerCase()})`).join(", ")}`}
                  </span>
                </span>
                <span className="flex items-center gap-2">
                  <Badge tone={SLOT_STATUS[s.status].tone}>{SLOT_STATUS[s.status].label}</Badge>
                  {(s.status === "OUVERT" || s.status === "RESERVE") && s.startsAt > new Date() && (
                    <form action={closeSlotAction}>
                      <input type="hidden" name="slotId" value={s.id} />
                      <SubmitButton className={btnSmall} confirm={s.bookings.length > 0 ? "Ce créneau est réservé : l'élève sera recrédité et prévenu. Fermer ?" : "Fermer ce créneau ?"}>
                        Fermer
                      </SubmitButton>
                    </form>
                  )}
                </span>
              </Row>
            ))}
          </div>
        )}
      </Section>

      <Section title="Types de créneaux">
        <div id="types" />
        <div className="space-y-3">
          {types.map((t) => (
            <Card key={t.id} className={`space-y-2 ${t.archived ? "opacity-60" : ""}`}>
              <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
                <span>
                  <strong>{t.name}</strong> · {t._count.slots} créneau(x)
                </span>
                <form action={setSlotTypeArchivedAction}>
                  <input type="hidden" name="id" value={t.id} />
                  <input type="hidden" name="archived" value={t.archived ? "0" : "1"} />
                  <SubmitButton className={btnSmall}>{t.archived ? "Restaurer" : "Archiver"}</SubmitButton>
                </form>
              </div>
              <SlotTypeForm type={t} devises={devises} />
            </Card>
          ))}
          <Card className="space-y-2">
            <p className="text-sm font-medium">Nouveau type de créneau</p>
            <SlotTypeForm devises={devises} />
          </Card>
        </div>
        <Link href="/admin/gpu" className={btnSecondary}>
          Ressources GPU →
        </Link>
      </Section>
    </div>
  );
}
