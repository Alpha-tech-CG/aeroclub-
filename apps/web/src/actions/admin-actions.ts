"use server";

import { randomBytes } from "node:crypto";
import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { z } from "zod";
import { prisma } from "@/lib/prisma";
import { hashPassword, requireRole } from "@/lib/auth";
import { logActivity, notify } from "@/lib/activity";
import { DEFAULT_SETTINGS, getSetting, saveSetting, type SettingsSection } from "@/lib/settings";
import { fmtLongDateTime, formatMoney, parseBrazzavilleLocal } from "@/lib/format";
import { EXERCISE_KEYS, WEATHER_PRESETS } from "@/lib/referentiel";
import { paidAmount } from "@/lib/booking-rules";
import { setInstanceState, simMode } from "@/lib/orchestrator";
import type { Role, UserStatus } from "@prisma/client";

function slugify(input: string) {
  return input
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/(^-|-$)/g, "");
}

function str(formData: FormData, key: string) {
  return String(formData.get(key) ?? "").trim();
}

const ROLES: Role[] = ["ELEVE", "INSTRUCTEUR", "ADMIN"];
const STATUSES: UserStatus[] = ["ACTIF", "INACTIF", "SUSPENDU"];

// ---------------------------------------------------------------------------
// Comptes
// ---------------------------------------------------------------------------

export async function createUserAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const { longueurMinMotDePasse } = await getSetting("securite");
  const parsed = z
    .object({
      name: z.string().min(2),
      email: z.string().toLowerCase().email(),
      password: z.string().min(longueurMinMotDePasse),
      role: z.enum(["ELEVE", "INSTRUCTEUR", "ADMIN"]),
      phone: z.string().optional(),
    })
    .safeParse({
      name: str(formData, "name"),
      email: str(formData, "email"),
      password: String(formData.get("password") ?? ""),
      role: str(formData, "role"),
      phone: str(formData, "phone") || undefined,
    });
  if (!parsed.success) redirect("/admin/utilisateurs?erreur=formulaire_invalide");
  if (await prisma.user.findUnique({ where: { email: parsed.data.email } })) redirect("/admin/utilisateurs?erreur=email_existant");

  const user = await prisma.user.create({
    data: {
      name: parsed.data.name,
      email: parsed.data.email,
      phone: parsed.data.phone,
      role: parsed.data.role,
      passwordHash: await hashPassword(parsed.data.password),
    },
  });
  await logActivity({ category: "ADMIN", action: "compte_cree", userId: user.id, actorId: admin.id, detail: `${user.email} (${user.role})` });
  redirect(`/admin/utilisateurs/${user.id}?ok=compte_cree`);
}

export async function updateUserAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const userId = str(formData, "userId");
  const url = `/admin/utilisateurs/${userId}`;
  const role = str(formData, "role") as Role;
  const status = str(formData, "status") as UserStatus;
  const email = str(formData, "email").toLowerCase();
  const name = str(formData, "name");
  const phone = str(formData, "phone") || null;
  const assignedInstructorId = str(formData, "assignedInstructorId") || null;

  if (!ROLES.includes(role) || !STATUSES.includes(status) || !name || !z.string().email().safeParse(email).success) {
    redirect(`${url}?erreur=formulaire_invalide`);
  }
  if (userId === admin.id && (role !== "ADMIN" || status !== "ACTIF")) redirect(`${url}?erreur=auto_retrogradation`);
  const clash = await prisma.user.findFirst({ where: { email, id: { not: userId } } });
  if (clash) redirect(`${url}?erreur=email_existant`);

  const before = await prisma.user.findUnique({ where: { id: userId } });
  if (!before) redirect("/admin/utilisateurs");
  await prisma.user.update({ where: { id: userId }, data: { name, email, phone, role, status, assignedInstructorId } });

  const changes = [
    before.role !== role && `rôle ${before.role} → ${role}`,
    before.status !== status && `statut ${before.status} → ${status}`,
    before.email !== email && `email ${before.email} → ${email}`,
    before.name !== name && "nom",
    before.assignedInstructorId !== assignedInstructorId && "instructeur référent",
  ].filter(Boolean);
  await logActivity({
    category: "ADMIN",
    action: "compte_modifie",
    userId,
    actorId: admin.id,
    level: before.status !== status && status !== "ACTIF" ? "WARN" : "INFO",
    detail: changes.join(", ") || "aucun changement",
  });
  revalidatePath(url);
  redirect(`${url}?ok=compte_mis_a_jour`);
}

export type ResetState = { password?: string; error?: string } | undefined;

/** Génère un mot de passe provisoire, affiché une seule fois à l'administrateur. */
export async function resetPasswordAction(_prev: ResetState, formData: FormData): Promise<ResetState> {
  const admin = await requireRole("ADMIN");
  const userId = str(formData, "userId");
  const user = await prisma.user.findUnique({ where: { id: userId } });
  if (!user || user.anonymizedAt) return { error: "Compte introuvable." };
  const password = randomBytes(9).toString("base64url");
  await prisma.user.update({ where: { id: userId }, data: { passwordHash: await hashPassword(password) } });
  await logActivity({ category: "SECURITE", action: "mot_de_passe_reinitialise", userId, actorId: admin.id, level: "WARN" });
  return { password };
}

export async function deleteUserAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const userId = str(formData, "userId");
  if (userId === admin.id) redirect(`/admin/utilisateurs/${userId}?erreur=auto_suppression`);
  const user = await prisma.user.findUnique({ where: { id: userId } });
  if (!user) redirect("/admin/utilisateurs");
  if (str(formData, "confirmEmail").toLowerCase() !== user.email) redirect(`/admin/utilisateurs/${userId}?erreur=confirmation_incorrecte`);

  // Journalisé AVANT suppression (le journal conserve l'email pour la traçabilité)
  await logActivity({ category: "ADMIN", action: "compte_supprime", actorId: admin.id, level: "WARN", detail: `${user.email} (${user.role}, id ${user.id})` });
  await prisma.user.delete({ where: { id: userId } });
  redirect("/admin/utilisateurs?ok=compte_supprime");
}

/**
 * Droit à l'effacement : supprime les données personnelles mais conserve les
 * données de vol et de paiement anonymisées (statistiques, comptabilité).
 */
export async function anonymizeUserAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const userId = str(formData, "userId");
  if (userId === admin.id) redirect(`/admin/utilisateurs/${userId}?erreur=auto_suppression`);
  const user = await prisma.user.findUnique({ where: { id: userId } });
  if (!user) redirect("/admin/utilisateurs");

  const tag = `anonyme-${user.id.slice(-8)}`;
  await prisma.$transaction([
    prisma.user.update({
      where: { id: userId },
      data: {
        name: "Utilisateur anonymisé",
        email: `${tag}@anonyme.invalid`,
        phone: null,
        passwordHash: await hashPassword(randomBytes(24).toString("hex")),
        status: "INACTIF",
        anonymizedAt: new Date(),
        assignedInstructorId: null,
      },
    }),
    prisma.studentNote.deleteMany({ where: { studentId: userId } }),
    prisma.notification.deleteMany({ where: { userId } }),
    prisma.payment.updateMany({ where: { booking: { userId } }, data: { payerPhone: null } }),
    prisma.activityLog.updateMany({ where: { userId }, data: { ip: null } }),
  ]);
  await logActivity({ category: "ADMIN", action: "donnees_personnelles_effacees", userId, actorId: admin.id, level: "WARN", detail: tag });
  redirect(`/admin/utilisateurs/${userId}?ok=donnees_anonymisees`);
}

// ---------------------------------------------------------------------------
// Contenus pédagogiques : modules, fiches, QCM, parcours
// ---------------------------------------------------------------------------

export async function saveModuleAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const id = str(formData, "id");
  const title = str(formData, "title");
  const summary = str(formData, "summary");
  const content = str(formData, "content");
  const data = {
    title,
    summary,
    content,
    objective: str(formData, "objective") || null,
    fiche: str(formData, "fiche") || null,
    parcours: str(formData, "parcours") === "LIBRE" ? "LIBRE" : "PPL_LAPL",
    order: Number(formData.get("order") ?? 0) || 0,
  };
  if (!title || !summary || !content) redirect(`${id ? `/admin/cours/${id}` : "/admin/cours/nouveau"}?erreur=champs_manquants`);

  let moduleId = id;
  if (id) {
    await prisma.module.update({ where: { id }, data });
  } else {
    let slug = slugify(title);
    if (await prisma.module.findUnique({ where: { slug } })) slug = `${slug}-${Date.now().toString(36)}`;
    moduleId = (await prisma.module.create({ data: { ...data, slug } })).id;
  }
  await logActivity({ category: "ADMIN", action: id ? "module_modifie" : "module_cree", actorId: admin.id, detail: title });
  revalidatePath("/admin/cours");
  revalidatePath("/eleve/cours");
  redirect(`/admin/cours/${moduleId}?ok=module_enregistre`);
}

export async function setModuleArchivedAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const id = str(formData, "id");
  const archived = str(formData, "archived") === "1";
  const mod = await prisma.module.update({ where: { id }, data: { archived } });
  await logActivity({ category: "ADMIN", action: archived ? "module_archive" : "module_restaure", actorId: admin.id, detail: mod.title });
  revalidatePath("/admin/cours");
  redirect("/admin/cours");
}

export async function deleteModuleAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const id = str(formData, "id");
  const mod = await prisma.module.findUnique({ where: { id } });
  if (!mod) redirect("/admin/cours");
  await prisma.$transaction([
    prisma.progressionStep.deleteMany({ where: { stepKey: mod.slug } }),
    prisma.module.delete({ where: { id } }),
  ]);
  await logActivity({ category: "ADMIN", action: "module_supprime", actorId: admin.id, level: "WARN", detail: mod.title });
  revalidatePath("/admin/cours");
  redirect("/admin/cours?ok=module_supprime");
}

export async function saveQuizAction(formData: FormData) {
  await requireRole("ADMIN");
  const moduleId = str(formData, "moduleId");
  const passingScore = Math.min(100, Math.max(1, Number(formData.get("passingScore") ?? 80) || 80));
  const title = str(formData, "title") || null;
  const archived = formData.get("archived") === "on";
  await prisma.quiz.upsert({
    where: { moduleId },
    update: { passingScore, title, archived },
    create: { moduleId, passingScore, title, archived },
  });
  revalidatePath(`/admin/cours/${moduleId}/qcm`);
  redirect(`/admin/cours/${moduleId}/qcm?ok=qcm_enregistre`);
}

export async function deleteQuizAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const moduleId = str(formData, "moduleId");
  await prisma.quiz.deleteMany({ where: { moduleId } });
  await logActivity({ category: "ADMIN", action: "qcm_supprime", actorId: admin.id, level: "WARN", detail: moduleId });
  redirect(`/admin/cours/${moduleId}/qcm?ok=qcm_supprime`);
}

/** Crée ou remplace une question et ses réponses (une ou plusieurs bonnes réponses). */
export async function saveQuestionAction(formData: FormData) {
  await requireRole("ADMIN");
  const moduleId = str(formData, "moduleId");
  const questionId = str(formData, "questionId");
  const url = `/admin/cours/${moduleId}/qcm`;
  const quiz = await prisma.quiz.findUnique({ where: { moduleId } });
  if (!quiz) redirect(`${url}?erreur=qcm_absent`);

  const options: Array<{ text: string; isCorrect: boolean; explanation: string | null }> = [];
  for (let i = 0; i < 6; i++) {
    const text = str(formData, `option_${i}`);
    if (text) options.push({ text, isCorrect: formData.get(`correct_${i}`) === "on", explanation: str(formData, `optexp_${i}`) || null });
  }
  const text = str(formData, "text");
  if (!text || options.length < 2) redirect(`${url}?erreur=question_incomplete`);
  if (!options.some((o) => o.isCorrect)) redirect(`${url}?erreur=aucune_bonne_reponse`);

  const data = {
    text,
    imageUrl: str(formData, "imageUrl") || null,
    explanation: str(formData, "explanation") || null,
    order: Number(formData.get("order") ?? 0) || 0,
  };
  if (questionId) {
    await prisma.$transaction([
      prisma.question.update({ where: { id: questionId }, data }),
      prisma.option.deleteMany({ where: { questionId } }),
      prisma.option.createMany({ data: options.map((o) => ({ ...o, questionId })) }),
    ]);
  } else {
    await prisma.question.create({ data: { ...data, quizId: quiz.id, options: { create: options } } });
  }
  revalidatePath(url);
  redirect(`${url}?ok=question_enregistree`);
}

export async function deleteQuestionAction(formData: FormData) {
  await requireRole("ADMIN");
  const moduleId = str(formData, "moduleId");
  await prisma.question.delete({ where: { id: str(formData, "questionId") } });
  redirect(`/admin/cours/${moduleId}/qcm?ok=question_supprimee`);
}

/** Ordre et parcours de tous les modules en une fois. */
export async function saveParcoursAction(formData: FormData) {
  await requireRole("ADMIN");
  const modules = await prisma.module.findMany();
  await prisma.$transaction(
    modules.map((m) =>
      prisma.module.update({
        where: { id: m.id },
        data: {
          order: Number(formData.get(`order_${m.id}`) ?? m.order) || 0,
          parcours: formData.get(`parcours_${m.id}`) === "LIBRE" ? "LIBRE" : "PPL_LAPL",
        },
      })
    )
  );
  revalidatePath("/eleve/cours");
  redirect("/admin/parcours?ok=parcours_enregistre");
}

// ---------------------------------------------------------------------------
// Paramètres génériques (règles de réservation, QCM, parcours, paiements, GPU, sécurité, conservation)
// ---------------------------------------------------------------------------

const SETTINGS_REDIRECT: Record<SettingsSection, string> = {
  reservation: "/admin/creneaux",
  qcm: "/admin/parcours",
  parcours: "/admin/parcours",
  paiement: "/admin/paiements",
  gpu: "/admin/gpu",
  securite: "/admin/technique",
  notifications: "/admin/technique",
  conservation: "/admin/donnees",
};

export async function saveSettingsAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const section = str(formData, "section") as SettingsSection;
  if (!(section in DEFAULT_SETTINGS)) redirect("/admin");
  const current = (await getSetting(section)) as Record<string, unknown>;
  const defaults = DEFAULT_SETTINGS[section] as Record<string, unknown>;
  const next: Record<string, unknown> = { ...current };

  for (const [key, def] of Object.entries(defaults)) {
    if (typeof def === "boolean") next[key] = formData.get(key) === "on";
    else if (typeof def === "number") {
      const v = Number(formData.get(key));
      if (formData.has(key) && Number.isFinite(v) && v >= 0) next[key] = v;
    } else if (typeof def === "string") {
      if (formData.has(key)) next[key] = str(formData, key);
    } else if (Array.isArray(def)) {
      if (formData.has(key)) next[key] = str(formData, key).split(",").map((s) => s.trim().toUpperCase()).filter(Boolean);
    } else if (def && typeof def === "object") {
      // Objet clé → booléen (ex. méthodes de paiement) ou clé → nombre (ex. vols min par exercice)
      const obj: Record<string, unknown> = {};
      const posted = [...formData.keys()].filter((k) => k.startsWith(`${key}.`)).map((k) => k.slice(key.length + 1));
      const keys = new Set([...Object.keys(def), ...Object.keys((current[key] as object) ?? {}), ...posted]);
      for (const k of keys) {
        const sample = (def as Record<string, unknown>)[k] ?? Object.values(def)[0];
        if (typeof sample === "boolean") obj[k] = formData.get(`${key}.${k}`) === "on";
        else obj[k] = Math.max(0, Number(String(formData.get(`${key}.${k}`) ?? 0).replace(",", ".")) || 0);
      }
      next[key] = obj;
    }
  }

  if (section === "reservation" && !["AVOIR", "REMBOURSEMENT"].includes(String(next.modeRemboursement))) next.modeRemboursement = "AVOIR";
  if (section === "securite") next.longueurMinMotDePasse = Math.max(8, Number(next.longueurMinMotDePasse));

  await saveSetting(section, next as never);
  await logActivity({ category: section === "securite" ? "SECURITE" : "ADMIN", action: "parametres_modifies", actorId: admin.id, detail: section });
  const target = str(formData, "back") || SETTINGS_REDIRECT[section];
  redirect(`${target}${target.includes("?") ? "&" : "?"}ok=parametres_enregistres`);
}

// ---------------------------------------------------------------------------
// Créneaux, types de créneaux, disponibilités
// ---------------------------------------------------------------------------

export async function saveSlotTypeAction(formData: FormData) {
  await requireRole("ADMIN");
  const id = str(formData, "id");
  const exercises = formData.getAll("exercises").map(String).filter((e) => EXERCISE_KEYS.includes(e as (typeof EXERCISE_KEYS)[number]));
  const data = {
    name: str(formData, "name"),
    withInstructor: formData.get("withInstructor") === "on",
    durationMin: Math.max(10, Number(formData.get("durationMin")) || 45),
    priceCents: Math.max(0, Math.round((Number(formData.get("price")) || 0) * 100)),
    currency: str(formData, "currency") || "XAF",
    exercises: (exercises.length > 0 ? exercises : ["CIRCUIT"]).join(","),
    priority: Number(formData.get("priority")) || 0,
  };
  if (!data.name) redirect("/admin/creneaux?erreur=champs_manquants");
  const { devises } = await getSetting("paiement");
  if (!devises.includes(data.currency)) redirect("/admin/creneaux?erreur=devise_non_acceptee#types");
  if (id) await prisma.slotType.update({ where: { id }, data });
  else await prisma.slotType.create({ data });
  redirect("/admin/creneaux?ok=type_enregistre#types");
}

export async function setSlotTypeArchivedAction(formData: FormData) {
  await requireRole("ADMIN");
  await prisma.slotType.update({ where: { id: str(formData, "id") }, data: { archived: str(formData, "archived") === "1" } });
  redirect("/admin/creneaux#types");
}

/** Crée un créneau, éventuellement répété sur plusieurs jours consécutifs. */
export async function createSlotsAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const startsAtRaw = str(formData, "startsAt");
  const slotTypeId = str(formData, "slotTypeId");
  const instructorId = str(formData, "instructorId") || null;
  const repeatDays = Math.min(60, Math.max(1, Number(formData.get("repeatDays")) || 1));
  const weather = str(formData, "weather") in WEATHER_PRESETS ? str(formData, "weather") : null;
  const runway = str(formData, "runway") === "05" ? "05" : "23";
  if (!startsAtRaw || !slotTypeId) redirect("/admin/creneaux?erreur=champs_manquants");
  const type = await prisma.slotType.findUnique({ where: { id: slotTypeId } });
  if (!type) redirect("/admin/creneaux?erreur=type_inconnu");
  if (type.withInstructor && !instructorId) redirect("/admin/creneaux?erreur=instructeur_requis");

  const first = parseBrazzavilleLocal(startsAtRaw);
  const data = Array.from({ length: repeatDays }, (_, d) => {
    const startsAt = new Date(first.getTime() + d * 86_400_000);
    return {
      startsAt,
      endsAt: new Date(startsAt.getTime() + type.durationMin * 60_000),
      slotTypeId,
      instructorId: type.withInstructor ? instructorId : null,
      weather,
      runway,
    };
  });
  await prisma.slot.createMany({ data });
  await logActivity({ category: "ADMIN", action: "creneaux_crees", actorId: admin.id, detail: `${data.length} × ${type.name}` });
  revalidatePath("/eleve/reservation");
  redirect(`/admin/creneaux?ok=creneaux_crees`);
}

/** Ferme (annule) un créneau ; si un élève l'avait réservé et payé, il est intégralement recrédité. */
export async function closeSlotAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const slotId = str(formData, "slotId");
  await closeSlot(slotId, admin.id, "Créneau fermé par l'académie");
  redirect(`${str(formData, "back") || "/admin/creneaux"}?ok=creneau_ferme`);
}

async function closeSlot(slotId: string, actorId: string, reason: string) {
  const slot = await prisma.slot.findUnique({
    where: { id: slotId },
    include: { bookings: { where: { status: { in: ["EN_ATTENTE_PAIEMENT", "PAYE"] } }, include: { payments: true } } },
  });
  if (!slot) return;
  await prisma.slot.update({ where: { id: slotId }, data: { status: "ANNULE" } });
  for (const booking of slot.bookings) {
    const paid = paidAmount(booking.payments);
    await prisma.booking.update({ where: { id: booking.id }, data: { status: "ANNULE", cancelledAt: new Date() } });
    if (paid > 0) {
      await prisma.creditEntry.create({ data: { userId: booking.userId, amountCents: paid, currency: booking.currency, reason } });
    }
    await notify(booking.userId, {
      title: "Créneau annulé par l'académie",
      body: `Votre vol du ${fmtLongDateTime.format(slot.startsAt)} est annulé${paid > 0 ? ` : ${formatMoney(paid, booking.currency)} crédités en avoir` : ""}. Nous vous prions de nous en excuser.`,
      link: "/eleve/reservation",
      email: true,
    });
  }
  if (slot.instructorId) {
    await notify(slot.instructorId, { title: "Créneau fermé", body: `Le créneau du ${fmtLongDateTime.format(slot.startsAt)} est fermé.`, link: "/instructeur/planning" });
  }
  await logActivity({ category: "ADMIN", action: "creneau_ferme", actorId, detail: `${slotId} — ${slot.bookings.length} réservation(s) annulée(s)` });
}

export async function reviewAvailabilityAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const id = str(formData, "id");
  const decision = str(formData, "decision") === "VALIDEE" ? "VALIDEE" : "REFUSEE";
  const slotTypeId = str(formData, "slotTypeId");
  const availability = await prisma.availability.findUnique({ where: { id } });
  if (!availability || availability.status !== "PROPOSEE") redirect("/admin/creneaux#disponibilites");

  let created = 0;
  if (decision === "VALIDEE" && availability.kind === "OUVERTURE") {
    const type = await prisma.slotType.findUnique({ where: { id: slotTypeId } });
    if (!type) redirect("/admin/creneaux?erreur=type_inconnu#disponibilites");
    const slots = [];
    for (let t = availability.startsAt.getTime(); t + type.durationMin * 60_000 <= availability.endsAt.getTime(); t += (type.durationMin + 15) * 60_000) {
      slots.push({ startsAt: new Date(t), endsAt: new Date(t + type.durationMin * 60_000), slotTypeId: type.id, instructorId: availability.instructorId });
    }
    await prisma.slot.createMany({ data: slots });
    created = slots.length;
  }
  if (decision === "VALIDEE" && availability.kind === "FERMETURE" && availability.slotId) {
    await closeSlot(availability.slotId, admin.id, "Créneau fermé à la demande de l'instructeur");
  }

  await prisma.availability.update({ where: { id }, data: { status: decision } });
  await notify(availability.instructorId, {
    title: decision === "VALIDEE" ? "Demande acceptée" : "Demande refusée",
    body:
      availability.kind === "OUVERTURE"
        ? `Votre disponibilité du ${fmtLongDateTime.format(availability.startsAt)} est ${decision === "VALIDEE" ? `validée (${created} créneau(x) ouvert(s))` : "refusée"}.`
        : `Votre demande de fermeture du ${fmtLongDateTime.format(availability.startsAt)} est ${decision === "VALIDEE" ? "acceptée" : "refusée"}.`,
    link: "/instructeur/planning",
  });
  redirect("/admin/creneaux?ok=demande_traitee#disponibilites");
}

// ---------------------------------------------------------------------------
// Instances GPU
// ---------------------------------------------------------------------------

export async function addGpuInstanceAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const name = str(formData, "name") || `gpu-l4-${Date.now().toString(36)}`;
  if (await prisma.gpuInstance.findUnique({ where: { name } })) redirect("/admin/gpu?erreur=nom_existant");
  await prisma.gpuInstance.create({
    data: {
      name,
      region: str(formData, "region") || "GRA",
      flavor: str(formData, "flavor") || "L4-90",
      maxSessions: Number(formData.get("maxSessions")) || 3,
      providerId: str(formData, "providerId") || null,
      host: str(formData, "host") || null,
      // Mode docker : machine fixe, considérée allumée ; modes ovh / démo : éteinte jusqu'à la première demande
      status: simMode() === "docker" ? "ACTIVE" : "ETEINTE",
    },
  });
  await logActivity({ category: "GPU", action: "instance_ajoutee", actorId: admin.id, detail: name });
  redirect("/admin/gpu?ok=instance_ajoutee");
}

export async function updateGpuInstanceAction(formData: FormData) {
  await requireRole("ADMIN");
  await prisma.gpuInstance.update({
    where: { id: str(formData, "id") },
    data: {
      providerId: str(formData, "providerId") || null,
      host: str(formData, "host") || null,
      maxSessions: Math.max(1, Number(formData.get("maxSessions")) || 3),
    },
  });
  redirect("/admin/gpu?ok=instance_modifiee");
}

export async function setGpuStatusAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const id = str(formData, "id");
  const status = str(formData, "status");
  if (!["ETEINTE", "ACTIVE", "ERREUR"].includes(status)) redirect("/admin/gpu");
  const active = await prisma.flight.count({ where: { gpuInstanceId: id, status: { in: ["PREPARATION", "EN_COURS"] } } });
  if (status === "ETEINTE" && active > 0) redirect("/admin/gpu?erreur=sessions_en_cours");
  try {
    await setInstanceState(id, status as "ACTIVE" | "ETEINTE" | "ERREUR");
  } catch (e) {
    await logActivity({ category: "GPU", action: "instance_erreur", actorId: admin.id, level: "ERROR", detail: (e as Error).message });
    redirect("/admin/gpu?erreur=action_impossible");
  }
  redirect("/admin/gpu");
}

// ---------------------------------------------------------------------------
// Paiements : remboursements et avoirs
// ---------------------------------------------------------------------------

export async function refundPaymentAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const paymentId = str(formData, "paymentId");
  const reason = str(formData, "reason");
  const mode = str(formData, "mode") === "AVOIR" ? "AVOIR" : "REMBOURSEMENT";
  const url = `/admin/paiements/${paymentId}`;
  const payment = await prisma.payment.findUnique({ where: { id: paymentId }, include: { booking: true } });
  if (!payment || payment.status !== "REUSSI") redirect(`${url}?erreur=paiement_non_remboursable`);
  if (reason.length < 3) redirect(`${url}?erreur=motif_obligatoire`);
  const amount = Math.min(payment.amountCents, Math.round((Number(formData.get("amount")) || payment.amountCents / 100) * 100));

  await prisma.$transaction([
    prisma.payment.update({
      where: { id: paymentId },
      data: { status: "REMBOURSE", refundedAt: new Date(), refundReason: `${reason} — ${formatMoney(amount, payment.currency)} (${mode === "AVOIR" ? "avoir" : "remboursement"})` },
    }),
    ...(mode === "AVOIR"
      ? [prisma.creditEntry.create({ data: { userId: payment.booking.userId, amountCents: amount, currency: payment.currency, reason: `Avoir : ${reason}` } })]
      : []),
  ]);
  await logActivity({ category: "PAIEMENT", action: "remboursement", userId: payment.booking.userId, actorId: admin.id, level: "WARN", detail: `${payment.reference} — ${formatMoney(amount, payment.currency)} — ${reason}` });
  await notify(payment.booking.userId, {
    title: mode === "AVOIR" ? "Avoir crédité" : "Remboursement effectué",
    body: `${formatMoney(amount, payment.currency)} — ${reason}`,
    link: "/eleve/paiements",
    email: true,
  });
  redirect(`${url}?ok=remboursement_effectue`);
}

export async function addCreditAction(formData: FormData) {
  const admin = await requireRole("ADMIN");
  const userId = str(formData, "userId");
  const amount = Math.round((Number(formData.get("amount")) || 0) * 100);
  const reason = str(formData, "reason");
  const url = str(formData, "back") || "/admin/paiements";
  if (!userId || amount === 0 || reason.length < 3) redirect(`${url}?erreur=formulaire_invalide`);
  await prisma.creditEntry.create({ data: { userId, amountCents: amount, reason } });
  await logActivity({ category: "PAIEMENT", action: "avoir_manuel", userId, actorId: admin.id, detail: `${formatMoney(amount)} — ${reason}` });
  if (amount > 0) await notify(userId, { title: "Avoir crédité", body: `${formatMoney(amount)} — ${reason}`, link: "/eleve/paiements" });
  redirect(`${url}?ok=avoir_enregistre`);
}

// ---------------------------------------------------------------------------
// Données et conformité
// ---------------------------------------------------------------------------

/** Purge selon les durées de conservation configurées. */
export async function purgeDataAction() {
  const admin = await requireRole("ADMIN");
  // Archivage obligatoire : une archive téléchargée depuis moins de 24 h
  const archive = await prisma.activityLog.findFirst({
    where: { action: "archive_donnees", createdAt: { gte: new Date(Date.now() - 86_400_000) } },
  });
  if (!archive) redirect("/admin/donnees?erreur=archive_requise");
  const rules = await getSetting("conservation");
  const days = (n: number) => new Date(Date.now() - n * 86_400_000);

  const logs = await prisma.activityLog.deleteMany({ where: { category: "AUTH", createdAt: { lt: days(rules.logsConnexionJours) } } });
  const telemetry = await prisma.telemetrySample.deleteMany({ where: { flight: { endedAt: { lt: days(rules.telemetrieJours) } } } });
  const notes = await prisma.debriefNote.deleteMany({ where: { createdAt: { lt: days(rules.debriefingsJours) } } });
  const reports = await prisma.flight.updateMany({ where: { endedAt: { lt: days(rules.debriefingsJours) }, aiReport: { not: null } }, data: { aiReport: null } });

  await logActivity({
    category: "ADMIN",
    action: "purge_donnees",
    actorId: admin.id,
    level: "WARN",
    detail: `${logs.count} log(s) de connexion, ${telemetry.count} échantillon(s) de télémétrie, ${notes.count + reports.count} débriefing(s)`,
  });
  redirect(`/admin/donnees?ok=purge_effectuee`);
}

