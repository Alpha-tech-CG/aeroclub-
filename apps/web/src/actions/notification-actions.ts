"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { getCurrentUser } from "@/lib/auth";

export async function markAllNotificationsReadAction() {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");
  await prisma.notification.updateMany({ where: { userId: user.id, readAt: null }, data: { readAt: new Date() } });
  revalidatePath("/", "layout");
  redirect("/notifications");
}

/** Ouvre une notification : la marque comme lue puis suit son lien. */
export async function openNotificationAction(formData: FormData) {
  const user = await getCurrentUser();
  if (!user) redirect("/connexion");
  const notification = await prisma.notification.findUnique({ where: { id: String(formData.get("id")) } });
  if (!notification || notification.userId !== user.id) redirect("/notifications");
  if (!notification.readAt) await prisma.notification.update({ where: { id: notification.id }, data: { readAt: new Date() } });
  revalidatePath("/", "layout");
  redirect(notification.link?.startsWith("/") ? notification.link : "/notifications");
}
