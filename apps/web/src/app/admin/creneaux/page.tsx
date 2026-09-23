import { prisma } from "@/lib/prisma";
import { createSlotAction } from "@/actions/admin-actions";

const dateFormatter = new Intl.DateTimeFormat("fr-FR", {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: "Africa/Brazzaville",
});

export default async function AdminCreneauxPage() {
  const [slots, instructors] = await Promise.all([
    prisma.slot.findMany({
      orderBy: { startsAt: "asc" },
      include: { instructor: true, booking: { include: { user: true } } },
      take: 50,
    }),
    prisma.user.findMany({ where: { role: "INSTRUCTEUR" } }),
  ]);

  return (
    <div className="space-y-10">
      <div>
        <h1 className="text-2xl font-bold">Créneaux de vol</h1>
        <div className="mt-4 space-y-2">
          {slots.map((s) => (
            <div
              key={s.id}
              className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
            >
              <span>{dateFormatter.format(s.startsAt)}</span>
              <span className="text-xs text-black/50 dark:text-white/50">
                {s.instructor?.name ?? "Sans instructeur"} ·{" "}
                {s.booking ? `Réservé (${s.booking.user.name})` : "Ouvert"}
              </span>
            </div>
          ))}
        </div>
      </div>

      <section className="max-w-md space-y-3 rounded-lg border border-black/10 p-5 dark:border-white/10">
        <h2 className="font-semibold">Ajouter un créneau</h2>
        <form action={createSlotAction} className="space-y-3">
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="startsAt">
              Date et heure (locale, Brazzaville)
            </label>
            <input
              id="startsAt"
              name="startsAt"
              type="datetime-local"
              required
              className="w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="durationMin">
              Durée (minutes)
            </label>
            <input
              id="durationMin"
              name="durationMin"
              type="number"
              defaultValue={45}
              className="w-32 rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            />
          </div>
          <div className="space-y-1">
            <label className="text-sm font-medium" htmlFor="instructorId">
              Instructeur
            </label>
            <select
              id="instructorId"
              name="instructorId"
              className="w-full rounded-md border border-black/10 bg-transparent px-3 py-2 text-sm dark:border-white/10"
            >
              <option value="">— Aucun —</option>
              {instructors.map((i) => (
                <option key={i.id} value={i.id}>
                  {i.name}
                </option>
              ))}
            </select>
          </div>
          <button
            type="submit"
            className="rounded-md bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
          >
            Créer le créneau
          </button>
        </form>
      </section>
    </div>
  );
}
