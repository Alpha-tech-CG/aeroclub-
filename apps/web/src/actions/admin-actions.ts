"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";
import type { Role } from "@prisma/client";

function slugify(input: string) {
  return input
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/(^-|-$)/g, "");
}

export async function createModuleAction(formData: FormData) {
  await requireRole("ADMIN");

  const title = String(formData.get("title") ?? "").trim();
  const summary = String(formData.get("summary") ?? "").trim();
  const content = String(formData.get("content") ?? "").trim();
  const order = Number(formData.get("order") ?? 0);
  if (!title || !summary || !content) redirect("/admin/cours?erreur=champs_manquants");

  const slug = slugify(title);
  await prisma.module.upsert({
    where: { slug },
    update: { title, summary, content, order },
    create: { slug, title, summary, content, order },
  });

  revalidatePath("/admin/cours");
  revalidatePath("/eleve/cours");
  redirect("/admin/cours");
}

export async function createSlotAction(formData: FormData) {
  await requireRole("ADMIN");

  const startsAtRaw = String(formData.get("startsAt") ?? "");
  const durationMin = Number(formData.get("durationMin") ?? 45);
  const instructorId = String(formData.get("instructorId") ?? "") || null;

  if (!startsAtRaw) redirect("/admin/creneaux?erreur=date_manquante");

  const startsAt = new Date(startsAtRaw);
  const endsAt = new Date(startsAt.getTime() + durationMin * 60 * 1000);

  await prisma.slot.create({
    data: { startsAt, endsAt, instructorId },
  });

  revalidatePath("/admin/creneaux");
  revalidatePath("/eleve/reservation");
  redirect("/admin/creneaux");
}

export async function setUserRoleAction(formData: FormData) {
  await requireRole("ADMIN");

  const userId = String(formData.get("userId"));
  const role = String(formData.get("role")) as Role;
  if (!["ELEVE", "INSTRUCTEUR", "ADMIN"].includes(role)) {
    redirect("/admin/utilisateurs?erreur=role_invalide");
  }

  await prisma.user.update({ where: { id: userId }, data: { role } });

  revalidatePath("/admin/utilisateurs");
  redirect("/admin/utilisateurs");
}
