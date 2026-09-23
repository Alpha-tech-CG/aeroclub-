/**
 * Simulation de vol et IA instructeur — MVP.
 *
 * En production, la télémétrie provient du property tree de FlightGear
 * (voir CONTEXTE_ARCHITECTURE.md §5–6) lu plusieurs fois par seconde par le
 * conteneur simulateur et transmise à la plateforme. Comme ce dépôt ne peut
 * pas héberger une instance GPU + FlightGear, ce module génère une
 * télémétrie synthétique plausible pour un tour de piste sur un Cessna 172,
 * afin de démontrer bout en bout : stockage FDR, moteur de règles temps
 * réel, débriefing.
 *
 * Le moteur de règles (`evaluateRules`) est en revanche le code réel qui
 * tournerait en production : il ne dépend que des valeurs instantanées de
 * télémétrie, pas de la façon dont elles sont produites.
 */

import type { AlertSeverity } from "@prisma/client";

export type TelemetryPoint = {
  t: number;
  lat: number;
  lon: number;
  altitudeFt: number;
  iasKt: number;
  headingDeg: number;
  pitchDeg: number;
  rollDeg: number;
  aoaDeg: number;
  rpm: number;
  throttle: number;
  flaps: number;
};

export type RuleAlert = {
  t: number;
  type: string;
  severity: AlertSeverity;
  message: string;
};

// Seuils du Cessna 172 (approximatifs, à but pédagogique).
const VS0_STALL_SPEED_KT = 48; // décrochage volets sortis
const VNE_KT = 163;
const NORMAL_BANK_LIMIT_DEG = 30;
const STALL_WARNING_MARGIN_KT = 10;

/** Moteur de règles temps réel : détecte les situations dangereuses. */
export function evaluateRules(sample: TelemetryPoint): RuleAlert[] {
  const alerts: RuleAlert[] = [];

  if (sample.iasKt <= VS0_STALL_SPEED_KT + STALL_WARNING_MARGIN_KT && sample.altitudeFt > 50) {
    alerts.push({
      t: sample.t,
      type: "DECROCHAGE_IMMINENT",
      severity: "DANGER",
      message: `Vitesse ${sample.iasKt.toFixed(0)} kt proche du décrochage (Vs0 ≈ ${VS0_STALL_SPEED_KT} kt). Réduisez l'assiette à cabrer et augmentez la puissance.`,
    });
  }

  if (sample.iasKt > VNE_KT) {
    alerts.push({
      t: sample.t,
      type: "VITESSE_HORS_PLAGE",
      severity: "DANGER",
      message: `Vitesse ${sample.iasKt.toFixed(0)} kt au-delà de Vne (${VNE_KT} kt). Réduisez la puissance immédiatement.`,
    });
  }

  if (Math.abs(sample.rollDeg) > NORMAL_BANK_LIMIT_DEG) {
    alerts.push({
      t: sample.t,
      type: "INCLINAISON_EXCESSIVE",
      severity: "ATTENTION",
      message: `Inclinaison ${sample.rollDeg.toFixed(0)}° supérieure aux ${NORMAL_BANK_LIMIT_DEG}° recommandés en circuit. Réduisez l'inclinaison.`,
    });
  }

  if (sample.aoaDeg > 14) {
    alerts.push({
      t: sample.t,
      type: "INCIDENCE_ELEVEE",
      severity: "ATTENTION",
      message: `Angle d'incidence élevé (${sample.aoaDeg.toFixed(1)}°). Surveillez la marge avant décrochage.`,
    });
  }

  return alerts;
}

/** Génère un tour de piste synthétique (~6 minutes) pour la démo. */
export function generateSyntheticFlight(seed = Date.now()) {
  const rand = mulberry32(seed);
  const telemetry: TelemetryPoint[] = [];
  const alerts: RuleAlert[] = [];

  const durationS = 360;
  const stepS = 2;

  let altitude = 0;
  let ias = 0;
  let heading = 250; // piste 25 de N'Djili, approx.
  let roll = 0;
  let pitch = 0;
  const checklistOmise = rand() < 0.3;

  for (let t = 0; t <= durationS; t += stepS) {
    const phase = t / durationS;

    if (phase < 0.15) {
      // Roulage + décollage
      ias = clamp(ias + 4 + rand() * 2, 0, 75);
      altitude = clamp(altitude + (ias > 55 ? 40 : 0), 0, 1000);
      pitch = ias > 55 ? 8 + rand() * 2 : 0;
    } else if (phase < 0.4) {
      // Montée initiale + virage vent traversier / vent arrière
      altitude = clamp(altitude + 35 + rand() * 10, 0, 1000);
      ias = clamp(ias + (rand() - 0.4) * 3, 55, 95);
      pitch = 6 + rand() * 2;
      heading = wrapHeading(heading + (phase > 0.25 ? 1.2 : 0));
      roll = phase > 0.25 ? 15 + rand() * 10 : rand() * 3;
    } else if (phase < 0.7) {
      // Vent arrière / étape de base, palier
      altitude = clamp(altitude + (rand() - 0.5) * 8, 900, 1050);
      ias = clamp(ias + (rand() - 0.5) * 3, 85, 100);
      pitch = (rand() - 0.5) * 2;
      roll = phase > 0.55 ? -(18 + rand() * 12) : (rand() - 0.5) * 4;
      heading = wrapHeading(heading + (phase > 0.55 ? -1.5 : 0));
    } else if (phase < 0.92) {
      // Finale, approche
      altitude = clamp(altitude - 12 - rand() * 4, 0, 1000);
      ias = clamp(ias - 0.3 - rand() * 0.4, 55, 90);
      pitch = -3 - rand() * 2;
      roll = (rand() - 0.5) * 6;
    } else {
      // Arrondi + atterrissage
      altitude = clamp(altitude - 20, 0, 200);
      ias = clamp(ias - 3, 45, 65);
      pitch = 2 + rand() * 3;
      roll = (rand() - 0.5) * 3;
    }

    const aoa = clamp(pitch * 0.6 + (95 - ias) * 0.08, -2, 18);
    const rpm = phase < 0.15 ? 2300 : phase < 0.4 ? 2400 : phase < 0.7 ? 2200 : phase < 0.92 ? 1800 : 1500;
    const throttle = phase < 0.4 ? 1 : phase < 0.7 ? 0.75 : phase < 0.92 ? 0.4 : 0.2;
    const flaps = phase < 0.7 ? 0 : phase < 0.92 ? 0.5 : 1;

    const point: TelemetryPoint = {
      t,
      lat: -4.2517 + (phase - 0.5) * 0.01,
      lon: 15.2534 + (phase - 0.5) * 0.015,
      altitudeFt: Math.round(altitude),
      iasKt: Math.round(ias * 10) / 10,
      headingDeg: Math.round(heading),
      pitchDeg: Math.round(pitch * 10) / 10,
      rollDeg: Math.round(roll * 10) / 10,
      aoaDeg: Math.round(aoa * 10) / 10,
      rpm,
      throttle,
      flaps,
    };

    telemetry.push(point);
    alerts.push(...evaluateRules(point));
  }

  if (checklistOmise) {
    alerts.push({
      t: 8,
      type: "CHECKLIST_OUBLIEE",
      severity: "ATTENTION",
      message: "La checklist avant décollage ne semble pas avoir été complétée (volets non vérifiés).",
    });
  }

  return { telemetry, alerts };
}

/**
 * Génère le texte de débriefing.
 *
 * MVP : gabarit déterministe ancré sur les alertes réelles du vol — pas
 * d'appel à un LLM. En production, cette fonction appellera l'API LLM
 * choisie (voir CONTEXTE_ARCHITECTURE.md §6 et §12) avec les alertes et la
 * télémétrie en contexte, et des réponses ancrées dans les contenus
 * validés de l'académie. Garder la même signature permet de brancher le
 * vrai LLM sans toucher au reste du code.
 */
export function generateDebriefText(alerts: RuleAlert[]): string {
  if (alerts.length === 0) {
    return "Beau vol, sans écart notable détecté par le moteur de règles. Continuez à travailler la régularité du circuit d'aérodrome (paliers nets, virages coordonnés) et la précision de l'approche finale.";
  }

  const bySeverityOrder: AlertSeverity[] = ["DANGER", "ATTENTION", "INFO"];
  const grouped = new Map<string, RuleAlert[]>();
  for (const alert of alerts) {
    const list = grouped.get(alert.type) ?? [];
    list.push(alert);
    grouped.set(alert.type, list);
  }

  const lines: string[] = [
    `${alerts.length} alerte(s) détectée(s) pendant le vol :`,
  ];
  for (const severity of bySeverityOrder) {
    const items = alerts.filter((a) => a.severity === severity);
    if (items.length === 0) continue;
    const types = [...new Set(items.map((a) => a.type))];
    lines.push(`- ${severity} : ${types.length} type(s) d'écart (${types.join(", ")}), ${items.length} occurrence(s).`);
  }

  lines.push(
    "",
    "Point d'attention prioritaire : " +
      (alerts.find((a) => a.severity === "DANGER")?.message ??
        alerts[0].message),
    "",
    "Relisez le module de théorie correspondant avant le prochain vol et refaites le QCM si besoin."
  );

  return lines.join("\n");
}

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value));
}

function wrapHeading(h: number) {
  return ((h % 360) + 360) % 360;
}

function mulberry32(seed: number) {
  let a = seed;
  return function () {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
