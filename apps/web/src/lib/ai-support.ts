import "server-only";
import { prisma } from "@/lib/prisma";
import { alertLabel, ALERT_TYPES, exerciseLabel } from "@/lib/referentiel";
import { parseAiReport } from "@/lib/debrief";

/**
 * IA instructeur — support à l'instructeur humain et aux admins :
 * élèves / vols nécessitant une attention particulière, statistiques
 * agrégées, suggestions d'objectifs pédagogiques (toujours à valider par
 * un instructeur humain).
 */

export type AttentionFlag = { studentId: string; studentName: string; reason: string; level: "ATTENTION" | "DANGER"; flightId?: string };

const MANY_ALERTS = 8;

export async function studentsNeedingAttention(studentIds?: string[]): Promise<AttentionFlag[]> {
  const students = await prisma.user.findMany({
    where: { role: "ELEVE", status: "ACTIF", ...(studentIds ? { id: { in: studentIds } } : {}) },
    include: {
      flights: {
        where: { status: "TERMINE" },
        orderBy: { endedAt: "desc" },
        take: 5,
        include: { alerts: { select: { type: true, severity: true } } },
      },
      progressionSteps: true,
      quizAttempts: { select: { passed: true, createdAt: true } },
    },
  });

  const flags: AttentionFlag[] = [];
  const now = Date.now();
  for (const s of students) {
    const last = s.flights[0];
    if (last && (last.alerts.length >= MANY_ALERTS || last.alerts.some((a) => a.severity === "DANGER"))) {
      flags.push({
        studentId: s.id,
        studentName: s.name,
        flightId: last.id,
        level: last.alerts.some((a) => a.severity === "DANGER") ? "DANGER" : "ATTENTION",
        reason: `Dernier vol : ${last.alerts.length} alerte(s)${last.alerts.some((a) => a.severity === "DANGER") ? " dont au moins une DANGER" : ""}.`,
      });
    }

    // Erreurs récurrentes : même type d'alerte sur 3 vols ou plus parmi les 5 derniers
    const counts = new Map<string, number>();
    for (const f of s.flights) for (const type of new Set(f.alerts.map((a) => a.type))) counts.set(type, (counts.get(type) ?? 0) + 1);
    for (const [type, n] of counts) {
      if (n >= 3) flags.push({ studentId: s.id, studentName: s.name, level: "ATTENTION", reason: `Erreur récurrente : ${alertLabel(type)} sur ${n} des ${s.flights.length} derniers vols.` });
    }

    // Progression anormalement lente ou rapide
    const ageDays = (now - s.createdAt.getTime()) / 86_400_000;
    const done = s.progressionSteps.filter((p) => p.status === "FAIT" || p.status === "VALIDE_INSTRUCTEUR").length;
    const failed = s.quizAttempts.filter((q) => !q.passed).length;
    if (ageDays > 21 && done === 0) {
      flags.push({ studentId: s.id, studentName: s.name, level: "ATTENTION", reason: `Progression lente : aucun QCM réussi en ${Math.round(ageDays)} jours.` });
    }
    if (failed >= 5 && failed > done * 2) {
      flags.push({ studentId: s.id, studentName: s.name, level: "ATTENTION", reason: `${failed} QCM échoués pour ${done} réussi(s) : difficultés en théorie.` });
    }
    if (ageDays < 3 && done >= 4) {
      flags.push({ studentId: s.id, studentName: s.name, level: "ATTENTION", reason: `Progression très rapide (${done} modules en ${Math.max(1, Math.round(ageDays))} jour(s)) : vérifier la compréhension.` });
    }
  }
  return flags;
}

/** Statistiques agrégées (anonymisées : aucun nom d'élève). */
export async function aggregatedFlightStats() {
  const flights = await prisma.flight.findMany({
    where: { status: "TERMINE" },
    select: { exercise: true, aiReport: true, alerts: { select: { type: true, severity: true } } },
  });

  const byExercise = new Map<string, { vols: number; reussis: number; erreurs: Map<string, number> }>();
  const distribution = new Map<string, number>();
  const bySeverity = { INFO: 0, ATTENTION: 0, DANGER: 0 };

  for (const f of flights) {
    const ex = byExercise.get(f.exercise) ?? { vols: 0, reussis: 0, erreurs: new Map() };
    ex.vols += 1;
    const report = parseAiReport(f.aiReport);
    if (report ? report.evaluationGlobale !== "A_AMELIORER" : !f.alerts.some((a) => a.severity === "DANGER")) ex.reussis += 1;
    for (const a of f.alerts) {
      ex.erreurs.set(a.type, (ex.erreurs.get(a.type) ?? 0) + 1);
      distribution.set(a.type, (distribution.get(a.type) ?? 0) + 1);
      bySeverity[a.severity] += 1;
    }
    byExercise.set(f.exercise, ex);
  }

  return {
    totalVols: flights.length,
    parExercice: [...byExercise.entries()].map(([exercise, v]) => ({
      exercise,
      label: exerciseLabel(exercise),
      vols: v.vols,
      tauxReussitePct: Math.round((v.reussis / v.vols) * 100),
      erreursFrequentes: [...v.erreurs.entries()]
        .sort((a, b) => b[1] - a[1])
        .slice(0, 3)
        .map(([type, n]) => ({ type, label: alertLabel(type), n })),
    })),
    distribution: [...distribution.entries()]
      .sort((a, b) => b[1] - a[1])
      .map(([type, n]) => ({ type, label: alertLabel(type), n })),
    parGravite: bySeverity,
  };
}

/** Objectifs pédagogiques suggérés par l'IA, à partir des derniers vols (statut SUGGERE). */
export async function suggestObjectives(studentId: string) {
  const flights = await prisma.flight.findMany({
    where: { userId: studentId, status: "TERMINE" },
    orderBy: { endedAt: "desc" },
    take: 3,
    include: { alerts: { select: { type: true } } },
  });
  const suggestions: Array<{ text: string; horizon: "COURT" | "MOYEN" }> = [];
  const counts = new Map<string, number>();
  for (const f of flights) for (const a of f.alerts) counts.set(a.type, (counts.get(a.type) ?? 0) + 1);
  const top = [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 2);

  for (const [type] of top) {
    const ref = ALERT_TYPES[type];
    if (ref) suggestions.push({ horizon: "COURT", text: `Prochain vol sans alerte « ${alertLabel(type)} » (${ref.competence.toLowerCase()}).` });
  }
  if (flights.length === 0) suggestions.push({ horizon: "COURT", text: "Réaliser un premier vol d'initiation (exercice Décollage)." });
  else if (flights.length < 5) suggestions.push({ horizon: "MOYEN", text: "Enchaîner 3 tours de piste complets avec atterrissage d'ici un mois." });
  else suggestions.push({ horizon: "MOYEN", text: "Réaliser un tour de piste en autonomie, sans aucune alerte DANGER, d'ici un mois." });

  const steps = await prisma.progressionStep.count({ where: { userId: studentId, status: { in: ["FAIT", "VALIDE_INSTRUCTEUR"] } } });
  const modules = await prisma.module.count({ where: { archived: false } });
  if (steps < modules) suggestions.push({ horizon: "MOYEN", text: `Réussir les ${modules - steps} QCM de théorie restants.` });
  return suggestions;
}
