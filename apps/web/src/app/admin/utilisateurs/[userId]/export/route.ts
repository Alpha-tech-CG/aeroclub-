import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { logActivity } from "@/lib/activity";

/** Export des données personnelles d'un utilisateur (droit d'accès / portabilité), format JSON lisible. */
export async function GET(_request: Request, { params }: { params: Promise<{ userId: string }> }) {
  const admin = await getCurrentUser();
  if (!admin || admin.role !== "ADMIN") return new Response("Accès refusé", { status: 403 });
  const { userId } = await params;

  const user = await prisma.user.findUnique({
    where: { id: userId },
    select: {
      id: true,
      name: true,
      email: true,
      phone: true,
      role: true,
      status: true,
      createdAt: true,
      lastLoginAt: true,
      anonymizedAt: true,
      bookings: { include: { slot: { select: { startsAt: true, endsAt: true } }, payments: true } },
      flights: {
        include: {
          alerts: { select: { t: true, type: true, severity: true, message: true } },
          debriefNotes: { select: { authorType: true, category: true, content: true, createdAt: true } },
        },
      },
      quizAttempts: { select: { quizId: true, scorePct: true, passed: true, createdAt: true } },
      progressionSteps: { select: { stepKey: true, status: true, validatedAt: true } },
      skillValidations: { select: { skillKey: true, validated: true, comment: true, createdAt: true } },
      objectives: { select: { text: true, horizon: true, status: true, createdAt: true } },
      credits: { select: { amountCents: true, reason: true, createdAt: true } },
      notifications: { select: { title: true, body: true, createdAt: true, readAt: true } },
      activityLogs: { select: { category: true, action: true, ip: true, createdAt: true } },
    },
  });
  if (!user) return new Response("Utilisateur introuvable", { status: 404 });

  await logActivity({ category: "ADMIN", action: "export_donnees_personnelles", userId, actorId: admin.id, level: "WARN" });
  const payload = {
    exporteLe: new Date().toISOString(),
    remarque: "La télémétrie détaillée des vols (échantillons FDR) est disponible sur demande ; elle n'est pas incluse pour limiter la taille du fichier.",
    utilisateur: user,
  };
  return new Response(JSON.stringify(payload, null, 2), {
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Content-Disposition": `attachment; filename="donnees-${user.id}.json"`,
    },
  });
}
