/**
 * Télémétrie de vol et IA instructeur (couche « moteur de règles ») — MVP.
 *
 * En production, la télémétrie provient du property tree de FlightGear
 * (voir CONTEXTE_ARCHITECTURE.md §5–6) lue plusieurs fois par seconde par le
 * conteneur simulateur et transmise à la plateforme. Dans ce dépôt, elle
 * provient soit du modèle de vol simplifié qui tourne dans le navigateur
 * (lib/flight-model.ts, piloté au clavier / joystick / inclinaison), soit,
 * à défaut, d'un tour de piste synthétique (`generateSyntheticFlight`).
 *
 * Le moteur de règles (`evaluateRules`) est le code réel qui tournerait en
 * production : il ne dépend que des valeurs instantanées de télémétrie (et
 * de l'échantillon précédent), pas de la façon dont elles sont produites.
 * Ce fichier ne dépend d'aucune API serveur : il est aussi exécuté dans le
 * cockpit (alertes instantanées) et côté serveur (alertes enregistrées).
 *
 * Convention : l'altitude est une hauteur au-dessus de la piste (altimètre
 * calé au QFE, comme en tour de piste en école).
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
  vsFpm: number;
  rpm: number;
  throttle: number; // 0..1
  flaps: number; // 0..1 (1 = 30°)
  mixture: number; // 0..1 (1 = plein riche)
  elevator: number; // -1..1 (positif = manche tiré)
  aileron: number; // -1..1 (positif = à droite)
  rudder: number; // -1..1
  brakes: number; // 0..1
  phase: string;
};

export type RuleAlert = {
  t: number;
  type: string;
  severity: AlertSeverity;
  message: string;
  phase: string;
  lat: number;
  lon: number;
  altitudeFt: number;
  iasKt: number;
  pitchDeg: number;
  rollDeg: number;
};

// Limitations du Cessna 172 (approximatives, à but pédagogique).
export const C172 = {
  VS0_KT: 48, // décrochage volets sortis
  VS1_KT: 53, // décrochage lisse
  VR_KT: 55, // rotation
  VY_KT: 74, // meilleur taux de montée
  VFE_KT: 85, // vitesse max volets sortis
  VNO_KT: 129, // début de l'arc jaune
  VNE_KT: 163,
  BANK_LIMIT_DEG: 30,
  FIELD_LAT: -4.2517, // Brazzaville Maya-Maya (FCBB)
  FIELD_LON: 15.253,
  RUNWAY_HEADING: 230,
};

const STALL_WARNING_MARGIN_KT = 10;

/** Phase de vol déduite des paramètres instantanés. */
export function detectPhase(p: Omit<TelemetryPoint, "phase">): string {
  const airborne = p.altitudeFt > 1;
  if (!airborne) {
    if (p.iasKt < 35) return "SOL";
    return p.throttle > 0.7 ? "DECOLLAGE" : "ATTERRISSAGE";
  }
  if (p.altitudeFt < 60 && p.vsFpm < 0 && p.throttle < 0.6) return "ATTERRISSAGE";
  if (p.altitudeFt < 400 && p.vsFpm > 200 && p.throttle > 0.7) return "DECOLLAGE";
  if (p.vsFpm > 250) return "MONTEE";
  if ((p.flaps > 0.1 && p.vsFpm < -150) || (p.altitudeFt < 700 && p.vsFpm < -250 && p.throttle < 0.6)) return "APPROCHE";
  if (p.vsFpm < -300) return "DESCENTE";
  return "CROISIERE";
}

function alert(p: TelemetryPoint, type: string, severity: AlertSeverity, message: string): RuleAlert {
  return {
    t: p.t,
    type,
    severity,
    message,
    phase: p.phase,
    lat: p.lat,
    lon: p.lon,
    altitudeFt: p.altitudeFt,
    iasKt: p.iasKt,
    pitchDeg: p.pitchDeg,
    rollDeg: p.rollDeg,
  };
}

/** Moteur de règles temps réel : détecte les situations dangereuses ou anormales. */
export function evaluateRules(sample: TelemetryPoint, prev?: TelemetryPoint): RuleAlert[] {
  const alerts: RuleAlert[] = [];
  const airborne = sample.altitudeFt > 50;
  const ias = sample.iasKt.toFixed(0);

  // Approche du décrochage (vitesse faible)
  if (airborne && sample.iasKt <= C172.VS0_KT + STALL_WARNING_MARGIN_KT) {
    alerts.push(
      alert(sample, "DECROCHAGE_IMMINENT", "DANGER",
        `Vitesse ${ias} kt proche du décrochage (Vs0 ≈ ${C172.VS0_KT} kt). Rendez la main et augmentez la puissance.`)
    );
  } else if (airborne && sample.phase === "MONTEE" && sample.iasKt < 65) {
    alerts.push(
      alert(sample, "VITESSE_FAIBLE_PHASE", "INFO",
        `Vitesse ${ias} kt faible pour une montée (visez ${C172.VY_KT} kt). Diminuez légèrement l'assiette.`)
    );
  }

  // Vitesse trop élevée
  if (sample.iasKt > C172.VNE_KT) {
    alerts.push(
      alert(sample, "VITESSE_HORS_PLAGE", "DANGER",
        `Vitesse ${ias} kt au-delà de Vne (${C172.VNE_KT} kt). Réduisez la puissance et cabrez doucement.`)
    );
  } else if (sample.iasKt > C172.VNO_KT) {
    alerts.push(
      alert(sample, "VITESSE_HORS_PLAGE", "ATTENTION",
        `Vitesse ${ias} kt dans l'arc jaune (> ${C172.VNO_KT} kt). Réduisez la puissance.`)
    );
  }

  // Inclinaison
  const bank = Math.abs(sample.rollDeg);
  if (bank > 45) {
    alerts.push(
      alert(sample, "INCLINAISON_EXCESSIVE", "DANGER",
        `Inclinaison ${bank.toFixed(0)}° : risque de perte de contrôle. Remettez les ailes à plat.`)
    );
  } else if (bank > C172.BANK_LIMIT_DEG) {
    alerts.push(
      alert(sample, "INCLINAISON_EXCESSIVE", "ATTENTION",
        `Inclinaison ${bank.toFixed(0)}° supérieure aux ${C172.BANK_LIMIT_DEG}° recommandés. Réduisez l'inclinaison.`)
    );
  }

  // Incidence
  if (airborne && sample.aoaDeg > 14) {
    alerts.push(
      alert(sample, "INCIDENCE_ELEVEE", "ATTENTION",
        `Angle d'incidence élevé (${sample.aoaDeg.toFixed(1)}°). Relâchez la pression arrière sur le manche.`)
    );
  }

  // Assiette
  if (airborne && (sample.pitchDeg > 20 || sample.pitchDeg < -15)) {
    alerts.push(
      alert(sample, "ASSIETTE_DANGEREUSE", "DANGER",
        `Assiette ${sample.pitchDeg.toFixed(0)}° dangereuse (nez trop ${sample.pitchDeg > 0 ? "haut" : "bas"}).`)
    );
  } else if (airborne && (sample.pitchDeg > 15 || sample.pitchDeg < -10)) {
    alerts.push(
      alert(sample, "ASSIETTE_DANGEREUSE", "ATTENTION",
        `Assiette ${sample.pitchDeg.toFixed(0)}° hors des valeurs usuelles (nez trop ${sample.pitchDeg > 0 ? "haut" : "bas"}).`)
    );
  }

  // Pente d'approche
  if (sample.phase === "APPROCHE" && sample.altitudeFt < 800 && sample.altitudeFt > 100) {
    if (sample.vsFpm < -1000) {
      alerts.push(
        alert(sample, "PENTE_APPROCHE", "ATTENTION",
          `Taux de descente ${sample.vsFpm.toFixed(0)} ft/min : pente d'approche trop forte. Ajoutez de la puissance.`)
      );
    } else if (sample.vsFpm > -250 && sample.altitudeFt < 500) {
      alerts.push(
        alert(sample, "PENTE_APPROCHE", "INFO",
          `Taux de descente ${sample.vsFpm.toFixed(0)} ft/min : plan trop plat. Réduisez la puissance.`)
      );
    }
  }

  // Checklists
  if (sample.throttle > 0.8 && sample.altitudeFt < 500 && sample.mixture < 0.9) {
    alerts.push(
      alert(sample, "CHECKLIST_OUBLIEE", "ATTENTION",
        "Mélange non réglé sur plein riche pour le décollage (checklist avant décollage).")
    );
  }
  if (sample.phase === "APPROCHE" && sample.altitudeFt < 300 && sample.flaps < 0.1) {
    alerts.push(
      alert(sample, "CHECKLIST_OUBLIEE", "INFO", "Volets non sortis en courte finale (checklist finale).")
    );
  }

  // Configuration incohérente
  if (sample.flaps > 0.3 && sample.iasKt > C172.VFE_KT) {
    alerts.push(
      alert(sample, "CONFIGURATION_INCOHERENTE", "ATTENTION",
        `Volets sortis à ${ias} kt, au-delà de Vfe (${C172.VFE_KT} kt). Rentrez les volets ou réduisez la vitesse.`)
    );
  }

  // Atterrissage dur
  if (prev && prev.altitudeFt > 1 && sample.altitudeFt <= 1 && prev.vsFpm < -500) {
    alerts.push(
      alert(sample, "ATTERRISSAGE_DUR", prev.vsFpm < -900 ? "DANGER" : "ATTENTION",
        `Toucher des roues à ${prev.vsFpm.toFixed(0)} ft/min : atterrissage dur. Travaillez l'arrondi.`)
    );
  }

  return alerts;
}

/**
 * Évite de répéter la même alerte à chaque échantillon : un type d'alerte
 * n'est de nouveau signalé qu'après `cooldownS` secondes, sauf s'il devient
 * plus grave.
 */
export class AlertTracker {
  private last = new Map<string, { t: number; severity: AlertSeverity }>();
  constructor(private cooldownS = 15) {}

  seed(type: string, t: number, severity: AlertSeverity) {
    this.last.set(type, { t, severity });
  }

  filter(alerts: RuleAlert[]): RuleAlert[] {
    const rank: Record<AlertSeverity, number> = { INFO: 0, ATTENTION: 1, DANGER: 2 };
    return alerts.filter((a) => {
      const prev = this.last.get(a.type);
      if (prev && a.t - prev.t < this.cooldownS && rank[a.severity] <= rank[prev.severity]) return false;
      this.last.set(a.type, { t: a.t, severity: a.severity });
      return true;
    });
  }
}

/** Consigne contextuelle affichée en mode « assisté ». */
export function guidance(exercise: string, p: TelemetryPoint): string {
  switch (p.phase) {
    case "SOL":
      if (p.mixture < 0.9) return "Checklist avant décollage : mélange plein riche (touche M).";
      if (p.flaps > 0.4) return "Volets : 0 ou 10° pour le décollage (touche V pour rentrer).";
      return "Aligné piste 23. Mettez plein gaz progressivement (Page↑ ou +), gardez l'axe au palonnier (A/E).";
    case "DECOLLAGE":
      if (p.altitudeFt <= 1) return p.iasKt < C172.VR_KT ? `Accélération… rotation à ${C172.VR_KT} kt.` : "Rotation : tirez doucement sur le manche (↓), assiette +8°.";
      return `Montée initiale : ${C172.VY_KT} kt, ailes à plat, pleine puissance.`;
    case "MONTEE":
      return exercise === "CIRCUIT" && p.altitudeFt > 700
        ? "Approche de 1000 ft : rendez la main, réduisez à 2200 tr/min pour le palier."
        : `Montée : maintenez ${C172.VY_KT} kt avec l'assiette, inclinaison max 20° dans les virages.`;
    case "CROISIERE":
      if (exercise === "CIRCUIT" || exercise === "ATTERRISSAGE") return "Vent arrière : 1000 ft, 90–95 kt. Réduisez vers 1500 tr/min et sortez 10° de volets pour l'étape de base.";
      if (exercise === "VIRAGES") return "Virage à 30° : inclinez, tirez légèrement pour garder l'altitude, coordonnez au palonnier.";
      if (exercise === "VOL_LENT") return "Réduisez la puissance progressivement en gardant l'altitude : observez l'incidence augmenter.";
      return "Palier : assiette 0°, 2200 tr/min, surveillez vos paramètres.";
    case "DESCENTE":
      return "Descente : réduisez la puissance, vitesse 80–90 kt, taux 500 ft/min.";
    case "APPROCHE":
      if (p.flaps < 0.5 && p.iasKt < C172.VFE_KT) return "Finale : sortez les volets (touche F), visez 65 kt.";
      return "Finale stabilisée : 65 kt, 500 ft/min. La puissance corrige le plan, l'assiette la vitesse.";
    case "ATTERRISSAGE":
      return p.altitudeFt > 1 ? "Arrondi : réduisez tout et cabrez progressivement." : "Au sol : freinez (B) et gardez l'axe au palonnier.";
    default:
      return "";
  }
}

/** Génère un tour de piste synthétique (~6 minutes) pour la démo (sans pilote humain). */
export function generateSyntheticFlight(seed = Date.now()) {
  const rand = mulberry32(seed);
  const telemetry: TelemetryPoint[] = [];
  const alerts: RuleAlert[] = [];
  const tracker = new AlertTracker();

  const durationS = 360;
  const stepS = 2;

  let altitude = 0;
  let ias = 0;
  let heading = C172.RUNWAY_HEADING;
  let roll = 0;
  let pitch = 0;
  const checklistOmise = rand() < 0.3;
  let prev: TelemetryPoint | undefined;

  for (let t = 0; t <= durationS; t += stepS) {
    const phase = t / durationS;
    const prevAltitude = altitude;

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
    const vsFpm = ((altitude - prevAltitude) / stepS) * 60;

    const base = {
      t,
      lat: C172.FIELD_LAT + (phase - 0.5) * 0.01,
      lon: C172.FIELD_LON + (phase - 0.5) * 0.015,
      altitudeFt: Math.round(altitude),
      iasKt: Math.round(ias * 10) / 10,
      headingDeg: Math.round(heading),
      pitchDeg: Math.round(pitch * 10) / 10,
      rollDeg: Math.round(roll * 10) / 10,
      aoaDeg: Math.round(aoa * 10) / 10,
      vsFpm: Math.round(vsFpm),
      rpm,
      throttle,
      flaps,
      mixture: checklistOmise && phase < 0.15 ? 0.7 : 1,
      elevator: clamp(pitch / 15, -1, 1),
      aileron: clamp(roll / 30, -1, 1) * 0.3,
      rudder: 0,
      brakes: phase > 0.97 ? 0.6 : 0,
    };
    const point: TelemetryPoint = { ...base, phase: detectPhase(base) };

    telemetry.push(point);
    alerts.push(...tracker.filter(evaluateRules(point, prev)));
    prev = point;
  }

  return { telemetry, alerts };
}

/**
 * Texte de débriefing court (résumé des alertes).
 *
 * Le débriefing structuré complet est produit par lib/debrief.ts ; ce texte
 * sert de note IA lisible et de base pré-remplie pour l'instructeur.
 */
export function generateDebriefText(alerts: Pick<RuleAlert, "type" | "severity" | "message">[]): string {
  if (alerts.length === 0) {
    return "Beau vol, sans écart notable détecté par le moteur de règles. Continuez à travailler la régularité du circuit d'aérodrome (paliers nets, virages coordonnés) et la précision de l'approche finale.";
  }

  const bySeverityOrder: AlertSeverity[] = ["DANGER", "ATTENTION", "INFO"];
  const lines: string[] = [`${alerts.length} alerte(s) détectée(s) pendant le vol :`];
  for (const severity of bySeverityOrder) {
    const items = alerts.filter((a) => a.severity === severity);
    if (items.length === 0) continue;
    const types = [...new Set(items.map((a) => a.type))];
    lines.push(`- ${severity} : ${types.length} type(s) d'écart (${types.join(", ")}), ${items.length} occurrence(s).`);
  }

  lines.push(
    "",
    "Point d'attention prioritaire : " + (alerts.find((a) => a.severity === "DANGER")?.message ?? alerts[0].message),
    "",
    "Relisez le module de théorie correspondant avant le prochain vol et refaites le QCM si besoin."
  );

  return lines.join("\n");
}

export function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value));
}

export function wrapHeading(h: number) {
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
