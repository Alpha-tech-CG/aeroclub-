import { prisma } from "@/lib/prisma";

export default async function AdminDashboardPage() {
  const [users, modules, slotsOuverts, bookingsPayees, flightsTermines] = await Promise.all([
    prisma.user.count(),
    prisma.module.count(),
    prisma.slot.count({ where: { status: "OUVERT" } }),
    prisma.booking.count({ where: { status: "PAYE" } }),
    prisma.flight.count({ where: { status: "TERMINE" } }),
  ]);

  const stats = [
    { label: "Utilisateurs", value: users },
    { label: "Modules de cours", value: modules },
    { label: "Créneaux ouverts", value: slotsOuverts },
    { label: "Réservations payées (à voler)", value: bookingsPayees },
    { label: "Vols terminés", value: flightsTermines },
  ];

  return (
    <div className="space-y-6">
      <h1 className="text-2xl font-bold">Tableau de bord admin</h1>
      <div className="grid gap-4 sm:grid-cols-3">
        {stats.map((s) => (
          <div key={s.label} className="rounded-lg border border-black/10 p-4 dark:border-white/10">
            <p className="text-xs uppercase text-black/50 dark:text-white/50">{s.label}</p>
            <p className="mt-1 text-2xl font-semibold">{s.value}</p>
          </div>
        ))}
      </div>
    </div>
  );
}
