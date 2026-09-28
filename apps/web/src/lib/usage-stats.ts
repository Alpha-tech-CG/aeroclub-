import "server-only";
import { prisma } from "@/lib/prisma";

/** Statistiques d'usage globales (tableau de bord admin, données et conformité). */
export async function usageStats() {
  const now = Date.now();
  const since = (days: number) => new Date(now - days * 86_400_000);

  const [students, instructors, admins, flights7, flights30, flightsAll, views, modules, attempts, revenue30] = await Promise.all([
    prisma.user.count({ where: { role: "ELEVE", anonymizedAt: null } }),
    prisma.user.count({ where: { role: "INSTRUCTEUR", anonymizedAt: null } }),
    prisma.user.count({ where: { role: "ADMIN" } }),
    prisma.flight.count({ where: { status: "TERMINE", endedAt: { gte: since(7) } } }),
    prisma.flight.count({ where: { status: "TERMINE", endedAt: { gte: since(30) } } }),
    prisma.flight.count({ where: { status: "TERMINE" } }),
    prisma.moduleView.groupBy({ by: ["moduleId"], _count: true }),
    prisma.module.findMany({ select: { id: true, title: true, quiz: { select: { id: true } } } }),
    prisma.quizAttempt.groupBy({ by: ["quizId", "passed"], _count: true }),
    prisma.payment.aggregate({ where: { status: "REUSSI", createdAt: { gte: since(30) } }, _sum: { amountCents: true } }),
  ]);

  const viewsById = new Map(views.map((v) => [v.moduleId, v._count]));
  const mostViewed = modules
    .map((m) => ({ title: m.title, views: viewsById.get(m.id) ?? 0 }))
    .sort((a, b) => b.views - a.views);

  const qcmSuccess = modules
    .filter((m) => m.quiz)
    .map((m) => {
      const rows = attempts.filter((a) => a.quizId === m.quiz!.id);
      const total = rows.reduce((s, r) => s + r._count, 0);
      const passed = rows.filter((r) => r.passed).reduce((s, r) => s + r._count, 0);
      return { title: m.title, attempts: total, successPct: total > 0 ? Math.round((passed / total) * 100) : null };
    });

  // Vols par semaine sur les 8 dernières semaines
  const recentFlights = await prisma.flight.findMany({ where: { status: "TERMINE", endedAt: { gte: since(56) } }, select: { endedAt: true } });
  const weekly = Array.from({ length: 8 }, (_, i) => {
    const start = now - (8 - i) * 7 * 86_400_000;
    const end = start + 7 * 86_400_000;
    return { label: `S-${7 - i}`, n: recentFlights.filter((f) => f.endedAt && f.endedAt.getTime() >= start && f.endedAt.getTime() < end).length };
  });

  return { students, instructors, admins, flights7, flights30, flightsAll, mostViewed, qcmSuccess, weekly, revenue30Cents: revenue30._sum.amountCents ?? 0 };
}
