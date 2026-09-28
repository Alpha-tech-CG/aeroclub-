import "server-only";
import { headers } from "next/headers";
import { prisma } from "@/lib/prisma";
import { emailConfigured, sendEmail } from "@/lib/email";
import type { Role } from "@prisma/client";

export type LogCategory = "AUTH" | "PAIEMENT" | "VOL" | "ADMIN" | "COMPTE" | "SYSTEME" | "GPU" | "SECURITE" | "EMAIL";

export async function getClientIp(): Promise<string | null> {
  try {
    const h = await headers();
    return h.get("x-forwarded-for")?.split(",")[0]?.trim() || h.get("x-real-ip") || null;
  } catch {
    return null;
  }
}

/** Journal d'activité : connexions, actions sensibles, événements techniques. */
export async function logActivity(entry: {
  category: LogCategory;
  action: string;
  userId?: string | null;
  actorId?: string | null;
  detail?: string;
  level?: "INFO" | "WARN" | "ERROR";
}) {
  await prisma.activityLog.create({
    data: {
      category: entry.category,
      action: entry.action,
      userId: entry.userId ?? null,
      actorId: entry.actorId ?? entry.userId ?? null,
      detail: entry.detail,
      level: entry.level ?? "INFO",
      ip: await getClientIp(),
    },
  });
}

/**
 * Notification interne (cloche dans la barre de navigation) et, si `email: true`,
 * email à l'utilisateur (SMTP_URL). Sans SMTP configuré, l'email est tracé dans
 * le journal (catégorie EMAIL). Un échec d'envoi n'interrompt jamais l'action.
 */
export async function notify(
  userId: string,
  n: { title: string; body: string; link?: string; email?: boolean }
) {
  await prisma.notification.create({
    data: { userId, title: n.title, body: n.body, link: n.link },
  });
  if (!n.email) return;
  const user = await prisma.user.findUnique({ where: { id: userId }, select: { email: true, anonymizedAt: true } });
  if (!user || user.anonymizedAt) return;
  let action = "email_simule";
  let level: "INFO" | "WARN" = "INFO";
  if (emailConfigured()) {
    try {
      await sendEmail(user.email, n.title, n.body, n.link);
      action = "email_envoye";
    } catch (e) {
      action = "email_echec";
      level = "WARN";
      console.error("Envoi d'email impossible", e);
    }
  }
  await prisma.activityLog.create({
    data: { category: "EMAIL", action, level, userId, detail: `${n.title} — ${n.body}`.slice(0, 500) },
  });
}

export async function notifyRole(role: Role, n: { title: string; body: string; link?: string }) {
  const users = await prisma.user.findMany({ where: { role, status: "ACTIF" }, select: { id: true } });
  if (users.length === 0) return;
  await prisma.notification.createMany({
    data: users.map((u) => ({ userId: u.id, title: n.title, body: n.body, link: n.link })),
  });
}
