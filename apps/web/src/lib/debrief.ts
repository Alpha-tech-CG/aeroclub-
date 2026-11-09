/**
 * IA instructeur — débriefing structuré après le vol (hors temps réel).
 *
 * Construit à partir de la télémétrie et des alertes réelles du vol, et des
 * vols précédents de l'élève (progression, erreurs récurrentes). Déterministe
 * et ancré sur les contenus de l'académie (lib/referentiel.ts) : chaque
 * écart renvoie au module de théorie correspondant. Le résultat est stocké
 * en JSON dans Flight.aiReport et sert de base pré-remplie à l'instructeur.
 */

import type { AlertSeverity } from "@prisma/client";
import { ALERT_TYPES, COMPETENCES, exerciseLabel, FLIGHT_PHASES, alertLabel } from "@/lib/referentiel";
import type { TelemetryPoint } from "@/lib/flight-simulation";

type AlertLike = { t: number; type: string; severity: AlertSeverity; message: string; phase?: string | null };
type SampleLike = Pick<TelemetryPoint, "t" | "altitudeFt" | "iasKt" | "rollDeg" | "pitchDeg" | "vsFpm" | "phase" | "mixture" | "flaps">;

export type Evaluation = "BIEN" | "MOYEN" | "A_AMELIORER";

export type AiReport = {
  version: 1;
  resume: {
    dureeS: number;
    exercice: string;
    conditions: string;
    altitudeMaxFt: number;
    vitesseMaxKt: number;
    inclinaisonMaxDeg: number;
    decollage: boolean;
    atterrissage: boolean;
  };
  chronologie: Array<{ t: number; label: string; severity?: AlertSeverity }>;
  alertesParType: Array<{ type: string; label: string; count: number; severityMax: AlertSeverity }>;
  pointsForts: string[];
  axesAmelioration: string[];
  explications: Array<{ type: string; label: string; conseil: string; moduleSlug: string }>;
  recommandations: { modules: string[]; exercices: string[]; conseils: string[] };
  competences: Array<{ nom: string; evaluation: Evaluation; commentaire: string }>;
  comparaison: { volsPrecedents: number; alertesMoyennesAvant: number | null; alertesCeVol: number; tendance: "PROGRES" | "STABLE" | "REGRESSION" | null };
  erreursRecurrentes: string[];
  evaluationGlobale: Evaluation;
};

export type PreviousFlightSummary = { alertTypes: string[]; alertCount: number };

const SEVERITY_RANK: Record<AlertSeverity, number> = { INFO: 0, ATTENTION: 1, DANGER: 2 };

export function buildAiReport(input: {
  exercise: string;
  weather: string;
  runway: string;
  telemetry: SampleLike[];
  alerts: AlertLike[];
  previous: PreviousFlightSummary[];
}): AiReport {
  const { telemetry, alerts, previous } = input;
  const dureeS = telemetry.at(-1)?.t ?? 0;
  const altitudeMaxFt = Math.round(Math.max(0, ...telemetry.map((p) => p.altitudeFt)));
  const vitesseMaxKt = Math.round(Math.max(0, ...telemetry.map((p) => p.iasKt)));
  const inclinaisonMaxDeg = Math.round(Math.max(0, ...telemetry.map((p) => Math.abs(p.rollDeg))));
  const decollage = altitudeMaxFt > 50;
  const last = telemetry.at(-1);
  const atterrissage = decollage && !!last && last.altitudeFt <= 1;

  // Chronologie : changements de phase + alertes
  const chronologie: AiReport["chronologie"] = [];
  let lastPhase = "";
  for (const p of telemetry) {
    if (p.phase !== lastPhase) {
      chronologie.push({ t: p.t, label: `Phase : ${FLIGHT_PHASES[p.phase] ?? p.phase}` });
      lastPhase = p.phase;
    }
  }
  for (const a of alerts) chronologie.push({ t: a.t, label: `${alertLabel(a.type)} — ${a.message}`, severity: a.severity });
  chronologie.sort((a, b) => a.t - b.t);
  // Évite une chronologie illisible sur un long vol
  const chronologieCompacte = chronologie.filter((c, i) => c.severity || i === 0 || c.label !== chronologie[i - 1]?.label).slice(0, 60);

  // Alertes par type
  const byType = new Map<string, { count: number; severityMax: AlertSeverity }>();
  for (const a of alerts) {
    const cur = byType.get(a.type) ?? { count: 0, severityMax: "INFO" as AlertSeverity };
    cur.count += 1;
    if (SEVERITY_RANK[a.severity] > SEVERITY_RANK[cur.severityMax]) cur.severityMax = a.severity;
    byType.set(a.type, cur);
  }
  const alertesParType = [...byType.entries()]
    .map(([type, v]) => ({ type, label: alertLabel(type), ...v }))
    .sort((a, b) => SEVERITY_RANK[b.severityMax] - SEVERITY_RANK[a.severityMax] || b.count - a.count);

  // Points forts
  const pointsForts: string[] = [];
  const alertsIn = (phases: string[]) => alerts.filter((a) => a.phase && phases.includes(a.phase)).length;
  if (decollage && alertsIn(["SOL", "DECOLLAGE", "MONTEE"]) === 0) pointsForts.push("Décollage et montée initiale réalisés sans écart.");
  if (atterrissage && !byType.has("ATTERRISSAGE_DUR")) pointsForts.push("Atterrissage en douceur, taux de descente maîtrisé au toucher.");
  if (decollage && !byType.has("CHECKLIST_OUBLIEE")) pointsForts.push("Checklists respectées (mélange, volets).");
  if (inclinaisonMaxDeg >= 10 && !byType.has("INCLINAISON_EXCESSIVE")) pointsForts.push(`Virages bien dosés (inclinaison max ${inclinaisonMaxDeg}°).`);
  const cruise = telemetry.filter((p) => p.phase === "CROISIERE" && p.altitudeFt > 300);
  if (cruise.length >= 10) {
    const mean = cruise.reduce((s, p) => s + p.iasKt, 0) / cruise.length;
    const sd = Math.sqrt(cruise.reduce((s, p) => s + (p.iasKt - mean) ** 2, 0) / cruise.length);
    const altMean = cruise.reduce((s, p) => s + p.altitudeFt, 0) / cruise.length;
    const altSd = Math.sqrt(cruise.reduce((s, p) => s + (p.altitudeFt - altMean) ** 2, 0) / cruise.length);
    if (sd < 5) pointsForts.push(`Vitesse stable en palier (${mean.toFixed(0)} kt ± ${sd.toFixed(1)}).`);
    if (altSd < 60) pointsForts.push(`Altitude bien tenue en palier (± ${altSd.toFixed(0)} ft).`);
  }
  if (!byType.has("DECROCHAGE_IMMINENT") && decollage) pointsForts.push("Aucune approche du décrochage : bonne marge de vitesse.");

  // Comparaison avec les vols précédents
  const alertesMoyennesAvant = previous.length > 0 ? previous.reduce((s, p) => s + p.alertCount, 0) / previous.length : null;
  let tendance: AiReport["comparaison"]["tendance"] = null;
  if (alertesMoyennesAvant !== null) {
    if (alerts.length < alertesMoyennesAvant * 0.8) tendance = "PROGRES";
    else if (alerts.length > alertesMoyennesAvant * 1.2 + 1) tendance = "REGRESSION";
    else tendance = "STABLE";
    if (tendance === "PROGRES") pointsForts.push(`Progression : ${alerts.length} alerte(s) contre ${alertesMoyennesAvant.toFixed(1)} en moyenne sur vos vols précédents.`);
  }

  const erreursRecurrentes = [...byType.keys()].filter((type) => previous.filter((p) => p.alertTypes.includes(type)).length >= 1);

  // Axes d'amélioration + explications pédagogiques
  const axesAmelioration: string[] = [];
  const explications: AiReport["explications"] = [];
  for (const a of alertesParType) {
    const ref = ALERT_TYPES[a.type];
    const recurrent = erreursRecurrentes.includes(a.type) ? " (erreur récurrente)" : "";
    axesAmelioration.push(`${a.label} : ${a.count} occurrence(s), niveau max ${a.severityMax}${recurrent}.`);
    if (ref) explications.push({ type: a.type, label: a.label, conseil: ref.conseil, moduleSlug: ref.moduleSlug });
  }
  if (!decollage) axesAmelioration.push("L'avion n'a pas décollé : entraînez-vous à la mise en puissance et à la rotation à 55 kt.");
  else if (!atterrissage && input.exercise !== "LIBRE") axesAmelioration.push("Le vol s'est terminé en l'air : terminez l'exercice par un atterrissage complet.");

  // Compétences
  const competences: AiReport["competences"] = COMPETENCES.map((nom) => {
    const related = alerts.filter((a) => ALERT_TYPES[a.type]?.competence === nom);
    const danger = related.some((a) => a.severity === "DANGER");
    const evaluation: Evaluation = related.length === 0 ? "BIEN" : danger || related.length > 3 ? "A_AMELIORER" : "MOYEN";
    const commentaire =
      related.length === 0
        ? "Aucun écart détecté."
        : `${related.length} écart(s) : ${[...new Set(related.map((a) => alertLabel(a.type)))].join(", ")}.`;
    return { nom, evaluation, commentaire };
  });
  const nbAAmeliorer = competences.filter((c) => c.evaluation === "A_AMELIORER").length;
  const nbMoyen = competences.filter((c) => c.evaluation === "MOYEN").length;
  const evaluationGlobale: Evaluation = nbAAmeliorer > 0 || !decollage ? "A_AMELIORER" : nbMoyen > 1 ? "MOYEN" : "BIEN";

  // Recommandations
  const modules = [...new Set(explications.map((e) => e.moduleSlug))];
  const exercices: string[] = [];
  if (byType.has("ATTERRISSAGE_DUR") || byType.has("PENTE_APPROCHE")) exercices.push("ATTERRISSAGE");
  if (byType.has("INCLINAISON_EXCESSIVE")) exercices.push("VIRAGES");
  if (byType.has("DECROCHAGE_IMMINENT") || byType.has("INCIDENCE_ELEVEE")) exercices.push("VOL_LENT");
  if (!decollage) exercices.push("DECOLLAGE");
  if (exercices.length === 0) exercices.push(input.exercise === "CIRCUIT" ? "ATTERRISSAGE" : "CIRCUIT");
  const conseils = explications.slice(0, 3).map((e) => e.conseil);
  if (conseils.length === 0) conseils.push("Continuez à travailler la régularité : paliers nets, virages coordonnés, approche stabilisée à 65 kt.");

  return {
    version: 1,
    resume: {
      dureeS,
      exercice: input.exercise,
      conditions: `${input.weather} · ${input.runway}`,
      altitudeMaxFt,
      vitesseMaxKt,
      inclinaisonMaxDeg,
      decollage,
      atterrissage,
    },
    chronologie: chronologieCompacte,
    alertesParType,
    pointsForts: pointsForts.length > 0 ? pointsForts : ["Vol mené jusqu'au bout : c'est la base de la progression."],
    axesAmelioration,
    explications,
    recommandations: { modules, exercices: [...new Set(exercices)], conseils },
    competences,
    comparaison: { volsPrecedents: previous.length, alertesMoyennesAvant, alertesCeVol: alerts.length, tendance },
    erreursRecurrentes,
    evaluationGlobale,
  };
}

export const EVALUATION_LABEL: Record<Evaluation, string> = { BIEN: "Bien", MOYEN: "Moyen", A_AMELIORER: "À améliorer" };

/** Texte lisible (note IA + base pré-remplie pour l'instructeur). */
export function reportToText(r: AiReport): string {
  const lines = [
    `Exercice : ${exerciseLabel(r.resume.exercice)} — évaluation globale : ${EVALUATION_LABEL[r.evaluationGlobale]}.`,
    "",
    "Points forts :",
    ...r.pointsForts.map((p) => `- ${p}`),
  ];
  if (r.axesAmelioration.length > 0) lines.push("", "Axes d'amélioration :", ...r.axesAmelioration.map((a) => `- ${a}`));
  lines.push("", "Conseils :", ...r.recommandations.conseils.map((c) => `- ${c}`));
  lines.push("", `Exercices conseillés : ${r.recommandations.exercices.map(exerciseLabel).join(", ")}.`);
  return lines.join("\n");
}

export function parseAiReport(json: string | null | undefined): AiReport | null {
  if (!json) return null;
  try {
    const r = JSON.parse(json);
    return r?.version === 1 ? (r as AiReport) : null;
  } catch {
    return null;
  }
}

/**
 * Score IA sur 100 (affiché aux élèves et instructeurs) : 100 moins une pénalité par
 * alerte (DANGER 12, ATTENTION 5, INFO 1), plafonné par l'évaluation globale.
 */
export function aiScore(alerts: Array<{ severity: AlertSeverity }>, report?: AiReport | null) {
  const penalty = alerts.reduce((s, a) => s + (a.severity === "DANGER" ? 12 : a.severity === "ATTENTION" ? 5 : 1), 0);
  let score = Math.max(0, 100 - penalty);
  if (report && !report.resume.decollage) score = Math.min(score, 40);
  return score;
}

export function scoreTone(score: number) {
  return score >= 80 ? "green" : score >= 60 ? "amber" : "red";
}
