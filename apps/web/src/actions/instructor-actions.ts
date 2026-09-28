"use server";

import { redirect } from "next/navigation";
import { revalidatePath } from "next/cache";
import { prisma } from "@/lib/prisma";
import { requireRole } from "@/lib/auth";
import { logActivity, notify, notifyRole } from "@/lib/activity";
import { finalizeFlight } from "@/lib/flight-finalize";
import { suggestObjectives } from "@/lib/ai-support";
import { parseBrazzavilleLocal } from "@/lib/format";
import { EXERCISE_KEYS, SKILL_KEYS, skillLabel } from "@/lib/referentiel";

function back(formData: FormData, fallback: string) {
  const b = String(formData.get("back") ?? "");
  return b.startsWith("/instructeur") ? b : fallback;
}

// ---------------------------------------------------------------------------
// Débriefing et validation
// ---------------------------------------------------------------------------

const CATEGORIES = ["GENERAL", "POINT_FORT", "A_AMELIORER", "RECOMMANDATION"];

export async function addDebriefCommentAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const flightId = String(formData.get("flightId"));
  const content = String(formData.get("content") ?? "").trim();
  const category = String(formData.get("category") ?? "GENERAL");
  const url = `/instructeur/vols/${flightId}`;
  if (!content) redirect(url);

  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight) redirect("/instructeur/vols");

  await prisma.debriefNote.create({
    data: {
      flightId,
      authorType: "INSTRUCTEUR",
      authorId: instructor.id,
      category: CATEGORIES.includes(category) ? category : "GENERAL",
      content,
    },
  });
  await notify(flight.userId, {
    title: "Nouveau commentaire de votre instructeur",
    body: content.slice(0, 140),
    link: `/eleve/vol/${flightId}/debriefing`,
  });
  revalidatePath(url);
  redirect(url);
}

export async function markFlightReviewedAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const flightId = String(formData.get("flightId"));
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight) redirect("/instructeur/vols");
  await prisma.flight.update({
    where: { id: flightId },
    data: { reviewedAt: new Date(), instructorId: flight.instructorId ?? instructor.id },
  });
  await notify(flight.userId, {
    title: "Débriefing revu par votre instructeur",
    body: `${instructor.name} a revu votre vol.`,
    link: `/eleve/vol/${flightId}/debriefing`,
  });
  await logActivity({ category: "VOL", action: "debriefing_revu", actorId: instructor.id, detail: flightId });
  redirect(`/instructeur/vols?ok=vol_valide`);
}

export async function validateSkillAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const studentId = String(formData.get("studentId"));
  const skillKey = String(formData.get("skillKey"));
  const validated = String(formData.get("validated")) === "1";
  const comment = String(formData.get("comment") ?? "").trim() || null;
  const flightId = String(formData.get("flightId") ?? "") || null;
  const url = back(formData, `/instructeur/eleves/${studentId}`);
  if (!SKILL_KEYS.includes(skillKey as (typeof SKILL_KEYS)[number])) redirect(url);

  await prisma.skillValidation.create({
    data: { userId: studentId, skillKey, validated, comment, flightId, instructorId: instructor.id },
  });
  await logActivity({
    category: "VOL",
    action: validated ? "etape_validee" : "etape_invalidee",
    userId: studentId,
    actorId: instructor.id,
    detail: skillKey,
  });
  await notify(studentId, {
    title: validated ? "Étape clé validée 🎉" : "Étape clé à retravailler",
    body: `${skillLabel(skillKey)} — ${instructor.name}${comment ? ` : ${comment}` : ""}`,
    link: "/eleve/carnet",
  });
  revalidatePath(url);
  redirect(url);
}

export async function validateProgressionStepAction(formData: FormData) {
  await requireRole("INSTRUCTEUR");
  const stepId = String(formData.get("stepId"));
  const url = back(formData, "/instructeur");

  const step = await prisma.progressionStep.findUnique({ where: { id: stepId } });
  if (step && step.status === "FAIT") {
    await prisma.progressionStep.update({
      where: { id: stepId },
      data: { status: "VALIDE_INSTRUCTEUR", validatedAt: new Date() },
    });
  }
  revalidatePath(url);
  redirect(url);
}

// ---------------------------------------------------------------------------
// Suivi des élèves : notes internes, signalements, objectifs
// ---------------------------------------------------------------------------

export async function addStudentNoteAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR", "ADMIN");
  const studentId = String(formData.get("studentId"));
  const content = String(formData.get("content") ?? "").trim();
  const kind = String(formData.get("kind")) === "SIGNALEMENT" ? "SIGNALEMENT" : "NOTE";
  const severity = kind === "SIGNALEMENT" ? (String(formData.get("severity")) === "SECURITE" ? "SECURITE" : "COMPORTEMENT") : null;
  const url = back(formData, `/instructeur/eleves/${studentId}`);
  if (!content) redirect(url);

  const student = await prisma.user.findUnique({ where: { id: studentId } });
  if (!student) redirect("/instructeur/eleves");

  await prisma.studentNote.create({ data: { studentId, authorId: instructor.id, kind, severity, content } });

  if (kind === "SIGNALEMENT") {
    await logActivity({
      category: "SECURITE",
      action: "signalement_eleve",
      userId: studentId,
      actorId: instructor.id,
      level: "WARN",
      detail: `${severity} — ${content.slice(0, 200)}`,
    });
    if (formData.get("notifyAdmin")) {
      await notifyRole("ADMIN", {
        title: `Signalement ${severity === "SECURITE" ? "sécurité" : "comportement"}`,
        body: `${instructor.name} signale ${student.name} : ${content.slice(0, 140)}`,
        link: `/admin/utilisateurs/${studentId}`,
      });
    }
  }
  revalidatePath(url);
  redirect(url);
}

export async function addObjectiveAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const studentId = String(formData.get("studentId"));
  const text = String(formData.get("text") ?? "").trim();
  const horizon = String(formData.get("horizon")) === "MOYEN" ? "MOYEN" : "COURT";
  const url = back(formData, `/instructeur/eleves/${studentId}`);
  if (!text) redirect(url);
  await prisma.objective.create({ data: { studentId, authorId: instructor.id, text, horizon, status: "ACTIF" } });
  await notify(studentId, { title: "Nouvel objectif pédagogique", body: text, link: "/eleve/carnet" });
  revalidatePath(url);
  redirect(url);
}

export async function setObjectiveStatusAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const id = String(formData.get("objectiveId"));
  const status = String(formData.get("status"));
  if (!["ACTIF", "ATTEINT", "ABANDONNE"].includes(status)) redirect("/instructeur/eleves");
  const objective = await prisma.objective.update({
    where: { id },
    data: { status: status as "ACTIF" | "ATTEINT" | "ABANDONNE", authorId: instructor.id },
  });
  const url = back(formData, `/instructeur/eleves/${objective.studentId}`);
  if (status === "ACTIF") await notify(objective.studentId, { title: "Nouvel objectif pédagogique", body: objective.text, link: "/eleve/carnet" });
  revalidatePath(url);
  redirect(url);
}

/** L'IA propose des objectifs (statut SUGGÉRÉ) : l'instructeur les accepte ou les écarte. */
export async function suggestObjectivesAction(formData: FormData) {
  await requireRole("INSTRUCTEUR");
  const studentId = String(formData.get("studentId"));
  const suggestions = await suggestObjectives(studentId);
  const existing = await prisma.objective.findMany({ where: { studentId, status: { in: ["SUGGERE", "ACTIF"] } } });
  const fresh = suggestions.filter((s) => !existing.some((e) => e.text === s.text));
  if (fresh.length > 0) {
    await prisma.objective.createMany({ data: fresh.map((s) => ({ studentId, text: s.text, horizon: s.horizon, status: "SUGGERE" as const })) });
  }
  const url = back(formData, `/instructeur/eleves/${studentId}`);
  revalidatePath(url);
  redirect(url);
}

// ---------------------------------------------------------------------------
// Planification
// ---------------------------------------------------------------------------

export async function submitAvailabilityAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const date = String(formData.get("date") ?? "");
  const from = String(formData.get("from") ?? "");
  const to = String(formData.get("to") ?? "");
  const exercises = formData.getAll("exercises").map(String).filter((e) => EXERCISE_KEYS.includes(e as (typeof EXERCISE_KEYS)[number]));
  const comment = String(formData.get("comment") ?? "").trim() || null;
  if (!date || !from || !to) redirect("/instructeur/planning?erreur=champs_manquants");

  const startsAt = parseBrazzavilleLocal(`${date}T${from}`);
  const endsAt = parseBrazzavilleLocal(`${date}T${to}`);
  if (!(endsAt > startsAt) || startsAt < new Date()) redirect("/instructeur/planning?erreur=plage_invalide");

  await prisma.availability.create({
    data: {
      instructorId: instructor.id,
      kind: "OUVERTURE",
      startsAt,
      endsAt,
      exercises: (exercises.length > 0 ? exercises : ["CIRCUIT"]).join(","),
      comment,
    },
  });
  await notifyRole("ADMIN", {
    title: "Disponibilité à valider",
    body: `${instructor.name} propose une disponibilité le ${date} de ${from} à ${to}.`,
    link: "/admin/creneaux#disponibilites",
  });
  redirect("/instructeur/planning?ok=disponibilite_envoyee");
}

export async function requestSlotClosureAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const slotId = String(formData.get("slotId"));
  const comment = String(formData.get("comment") ?? "").trim() || null;
  const slot = await prisma.slot.findUnique({ where: { id: slotId } });
  if (!slot || slot.instructorId !== instructor.id) redirect("/instructeur/planning");

  await prisma.availability.create({
    data: { instructorId: instructor.id, kind: "FERMETURE", startsAt: slot.startsAt, endsAt: slot.endsAt, slotId, comment },
  });
  await notifyRole("ADMIN", {
    title: "Demande de fermeture de créneau",
    body: `${instructor.name} demande la fermeture d'un créneau${comment ? ` : ${comment}` : ""}.`,
    link: "/admin/creneaux#disponibilites",
  });
  redirect("/instructeur/planning?ok=demande_envoyee");
}

// ---------------------------------------------------------------------------
// Double commande et vols en direct
// ---------------------------------------------------------------------------

export async function joinFlightAction(formData: FormData) {
  const instructor = await requireRole("INSTRUCTEUR");
  const flightId = String(formData.get("flightId"));
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight || (flight.status !== "EN_COURS" && flight.status !== "PREPARATION")) redirect("/instructeur?erreur=vol_termine");
  if (flight.instructorId && flight.instructorId !== instructor.id && flight.instructorJoinedAt) {
    redirect("/instructeur?erreur=vol_deja_supervise");
  }
  await prisma.flight.update({
    where: { id: flightId },
    data: { instructorId: instructor.id, instructorJoinedAt: new Date(), instructorMode: "OBSERVATION" },
  });
  await logActivity({ category: "VOL", action: "instructeur_rejoint", userId: flight.userId, actorId: instructor.id, detail: flightId });
  redirect(`/instructeur/live/${flightId}`);
}

async function supervisedFlight(flightId: string) {
  const instructor = await requireRole("INSTRUCTEUR");
  const flight = await prisma.flight.findUnique({ where: { id: flightId } });
  if (!flight || flight.instructorId !== instructor.id) return null;
  return { instructor, flight };
}

export async function getLiveStateAction(flightId: string) {
  const ctx = await supervisedFlight(flightId);
  if (!ctx) return null;
  const [sample, alerts, markers] = await Promise.all([
    prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" } }),
    prisma.alertEvent.findMany({ where: { flightId }, orderBy: { t: "desc" }, take: 8 }),
    prisma.debriefNote.findMany({ where: { flightId, category: "MARQUEUR" }, orderBy: { createdAt: "desc" }, take: 10 }),
  ]);
  return {
    status: ctx.flight.status,
    instructorMode: ctx.flight.instructorMode,
    instructorControl: ctx.flight.instructorControl,
    sample,
    alerts: alerts.map((a) => ({ id: a.id, t: a.t, severity: a.severity, type: a.type, message: a.message })),
    markers: markers.map((m) => ({ id: m.id, t: m.t, content: m.content })),
  };
}

export async function setInstructorModeAction(flightId: string, mode: "OBSERVATION" | "DOUBLE_COMMANDE") {
  const ctx = await supervisedFlight(flightId);
  if (!ctx) return { ok: false };
  await prisma.flight.update({
    where: { id: flightId },
    data: { instructorMode: mode, ...(mode === "OBSERVATION" ? { instructorControl: false } : {}) },
  });
  return { ok: true };
}

export async function setInstructorControlAction(flightId: string, control: boolean) {
  const ctx = await supervisedFlight(flightId);
  if (!ctx || ctx.flight.instructorMode !== "DOUBLE_COMMANDE") return { ok: false };
  await prisma.flight.update({ where: { id: flightId }, data: { instructorControl: control } });
  await logActivity({
    category: "VOL",
    action: control ? "instructeur_prend_commandes" : "instructeur_rend_commandes",
    userId: ctx.flight.userId,
    actorId: ctx.instructor.id,
    detail: flightId,
  });
  return { ok: true };
}

export async function addLiveMarkerAction(flightId: string, content: string) {
  const ctx = await supervisedFlight(flightId);
  const text = content.trim().slice(0, 300);
  if (!ctx || !text) return { ok: false };
  const last = await prisma.telemetrySample.findFirst({ where: { flightId }, orderBy: { t: "desc" }, select: { t: true } });
  await prisma.debriefNote.create({
    data: { flightId, authorType: "INSTRUCTEUR", authorId: ctx.instructor.id, category: "MARQUEUR", t: last?.t ?? 0, content: text },
  });
  return { ok: true };
}

export async function leaveFlightAction(formData: FormData) {
  const flightId = String(formData.get("flightId"));
  const ctx = await supervisedFlight(flightId);
  if (ctx) {
    await prisma.flight.update({
      where: { id: flightId },
      data: { instructorJoinedAt: null, instructorControl: false, instructorMode: "OBSERVATION" },
    });
  }
  redirect("/instructeur?ok=session_quittee");
}

/** Terminer le vol pour l'élève (problème de sécurité, comportement…). */
export async function terminateFlightAction(formData: FormData) {
  const flightId = String(formData.get("flightId"));
  const ctx = await supervisedFlight(flightId);
  if (!ctx) redirect("/instructeur");
  await logActivity({ category: "SECURITE", action: "vol_termine_par_instructeur", userId: ctx.flight.userId, actorId: ctx.instructor.id, detail: flightId, level: "WARN" });
  await finalizeFlight(flightId, "INSTRUCTEUR");
  redirect(`/instructeur/vols/${flightId}`);
}
