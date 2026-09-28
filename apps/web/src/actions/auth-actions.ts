"use server";

import { z } from "zod";
import { redirect } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { createSession, destroySession, getCurrentUser, hashPassword, homeForRole, verifyPassword } from "@/lib/auth";
import { getClientIp, logActivity, notify } from "@/lib/activity";
import { getSetting } from "@/lib/settings";

export type FormState = { error?: string } | undefined;

export async function registerAction(_prev: FormState, formData: FormData): Promise<FormState> {
  const { longueurMinMotDePasse } = await getSetting("securite");
  const registerSchema = z.object({
    name: z.string().trim().min(2, "Nom trop court"),
    email: z.string().trim().toLowerCase().email("Email invalide"),
    password: z.string().min(longueurMinMotDePasse, `${longueurMinMotDePasse} caractères minimum`),
  });

  const parsed = registerSchema.safeParse({
    name: formData.get("name"),
    email: formData.get("email"),
    password: formData.get("password"),
  });

  if (!parsed.success) {
    return { error: parsed.error.issues[0]?.message ?? "Formulaire invalide" };
  }

  const existing = await prisma.user.findUnique({ where: { email: parsed.data.email } });
  if (existing) {
    return { error: "Un compte existe déjà avec cet email." };
  }

  const passwordHash = await hashPassword(parsed.data.password);
  const user = await prisma.user.create({
    data: {
      name: parsed.data.name,
      email: parsed.data.email,
      passwordHash,
      role: "ELEVE",
      lastLoginAt: new Date(),
    },
  });

  await logActivity({ category: "COMPTE", action: "inscription", userId: user.id });
  await notify(user.id, {
    title: "Bienvenue à l'Académie",
    body: "Commencez par le module « Principes du vol », puis réservez votre premier créneau.",
    link: "/eleve/cours",
    email: true,
  });
  await createSession(user);
  redirect(homeForRole(user.role));
}

const loginSchema = z.object({
  email: z.string().trim().toLowerCase().email("Email invalide"),
  password: z.string().min(1, "Mot de passe requis"),
});

export async function loginAction(_prev: FormState, formData: FormData): Promise<FormState> {
  const parsed = loginSchema.safeParse({
    email: formData.get("email"),
    password: formData.get("password"),
  });

  if (!parsed.success) {
    return { error: parsed.error.issues[0]?.message ?? "Formulaire invalide" };
  }

  const user = await prisma.user.findUnique({ where: { email: parsed.data.email } });
  if (!user || user.anonymizedAt || !(await verifyPassword(parsed.data.password, user.passwordHash))) {
    await logActivity({
      category: "AUTH",
      action: "connexion_echec",
      userId: user?.id ?? null,
      detail: parsed.data.email,
      level: "WARN",
    });
    return { error: "Email ou mot de passe incorrect." };
  }

  if (user.status !== "ACTIF") {
    await logActivity({ category: "AUTH", action: "connexion_refusee_statut", userId: user.id, detail: user.status, level: "WARN" });
    return {
      error:
        user.status === "SUSPENDU"
          ? "Ce compte est suspendu. Contactez l'administration de l'académie."
          : "Ce compte est désactivé. Contactez l'administration de l'académie.",
    };
  }

  if (user.role === "ADMIN") {
    const { ipAutoriseesAdmin } = await getSetting("securite");
    const allowed = ipAutoriseesAdmin.split(",").map((s) => s.trim()).filter(Boolean);
    const ip = await getClientIp();
    if (allowed.length > 0 && (!ip || !allowed.includes(ip))) {
      await logActivity({ category: "SECURITE", action: "connexion_admin_ip_refusee", userId: user.id, detail: ip ?? "IP inconnue", level: "ERROR" });
      return { error: "Connexion administrateur refusée depuis cette adresse IP." };
    }
  }

  await prisma.user.update({ where: { id: user.id }, data: { lastLoginAt: new Date() } });
  await logActivity({ category: "AUTH", action: "connexion", userId: user.id });
  await createSession(user);
  redirect(homeForRole(user.role));
}

export async function logoutAction() {
  const user = await getCurrentUser();
  if (user) await logActivity({ category: "AUTH", action: "deconnexion", userId: user.id });
  await destroySession();
  redirect("/");
}
