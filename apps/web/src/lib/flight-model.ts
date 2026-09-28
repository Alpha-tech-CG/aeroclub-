/**
 * Modèle de vol simplifié d'un Cessna 172, exécuté dans le navigateur.
 *
 * ⚠️ Remplaçant de démonstration : en production, le modèle de vol est
 * JSBSim dans FlightGear sur l'instance GPU, et le navigateur ne reçoit que
 * la vidéo WebRTC (CONTEXTE_ARCHITECTURE.md §5). Ce modèle « point matériel »
 * sert uniquement à rendre le parcours vol → alertes → débriefing pilotable
 * sans infrastructure GPU. Il est volontairement simple mais cohérent :
 * portance/incidence, traînée, traction, décrochage, virage en fonction de
 * l'inclinaison, roulage au sol.
 */

import { C172, clamp, detectPhase, wrapHeading, type TelemetryPoint } from "@/lib/flight-simulation";

export type Controls = {
  elevator: number; // -1..1 (positif = manche tiré, nez haut)
  aileron: number; // -1..1 (positif = inclinaison à droite)
  rudder: number; // -1..1
  throttle: number; // 0..1
  flaps: number; // 0, 1/3, 2/3, 1
  brakes: number; // 0..1
  mixture: number; // 0..1
};

export type AircraftState = {
  t: number;
  lat: number;
  lon: number;
  altitudeFt: number;
  iasKt: number;
  headingDeg: number;
  pitchDeg: number;
  rollDeg: number;
  vsFpm: number;
  aoaDeg: number;
  rpm: number;
  stalled: boolean;
  onGround: boolean;
};

const KT_TO_FPM = 101.27;
const G_KT_PER_S = 19.07; // g exprimé en kt/s

export function initialState(): AircraftState {
  return {
    t: 0,
    lat: C172.FIELD_LAT,
    lon: C172.FIELD_LON,
    altitudeFt: 0,
    iasKt: 0,
    headingDeg: C172.RUNWAY_HEADING,
    pitchDeg: 0,
    rollDeg: 0,
    vsFpm: 0,
    aoaDeg: 0,
    rpm: 750,
    stalled: false,
    onGround: true,
  };
}

export function initialControls(): Controls {
  return { elevator: 0, aileron: 0, rudder: 0, throttle: 0, flaps: 0, brakes: 0, mixture: 0.8 };
}

/** Avance la simulation de `dt` secondes. */
export function step(s: AircraftState, c: Controls, dt: number): AircraftState {
  const n = { ...s, t: s.t + dt };
  const mixtureFactor = c.mixture >= 0.9 ? 1 : 0.75 + c.mixture * 0.2;
  const ias = Math.max(0, s.iasKt);

  // Incidence nécessaire pour soutenir l'avion (portance ∝ V² · incidence)
  const bankRad = (Math.abs(s.rollDeg) * Math.PI) / 180;
  const loadFactor = 1 / Math.max(0.3, Math.cos(bankRad));
  const aoaNeeded = ias > 5 ? 8.5 * Math.pow(72 / ias, 2) * loadFactor - 2.5 - c.flaps * 3.5 : 20;
  const criticalAoa = 16;

  // --- Assiette (tangage)
  const targetPitch = 2 + c.elevator * 16;
  const pitchRate = s.onGround ? (ias > C172.VR_KT - 5 ? 1 : 0) : 1.6;
  n.pitchDeg = s.pitchDeg + (targetPitch - s.pitchDeg) * clamp(dt * pitchRate, 0, 1);
  if (s.onGround) n.pitchDeg = clamp(n.pitchDeg, 0, 12);

  // --- Inclinaison (roulis) et cap
  if (s.onGround) {
    n.rollDeg = 0;
    n.headingDeg = wrapHeading(s.headingDeg + c.rudder * 12 * clamp(ias / 20, 0.2, 1) * dt);
  } else {
    n.rollDeg = clamp(s.rollDeg + c.aileron * 30 * dt - s.rollDeg * 0.08 * dt, -85, 85);
    const v = Math.max(30, ias) * 0.5144;
    const turnRate = ((9.81 * Math.tan((n.rollDeg * Math.PI) / 180)) / v) * (180 / Math.PI);
    n.headingDeg = wrapHeading(s.headingDeg + (turnRate + c.rudder * 3) * dt);
  }

  // --- Pente, décrochage
  let gammaDeg = 0;
  if (!s.onGround) {
    n.stalled = aoaNeeded > criticalAoa;
    if (n.stalled) {
      // Décrochage : l'avion abat, le nez tombe
      gammaDeg = Math.max(-25, (s.vsFpm / Math.max(1, ias * KT_TO_FPM)) * 57.3 - 12 * dt);
      n.pitchDeg = s.pitchDeg - 8 * dt;
    } else {
      gammaDeg = n.pitchDeg - aoaNeeded;
    }
  }

  // --- Vitesse
  const thrust = c.throttle * mixtureFactor * Math.max(0, 4.2 - ias * 0.02);
  const drag = 0.00013 * ias * ias + c.flaps * 0.00012 * ias * ias + (s.stalled ? 0.001 * ias * ias : 0);
  let accel = thrust - drag - G_KT_PER_S * Math.sin((gammaDeg * Math.PI) / 180);
  if (s.onGround) accel -= 0.4 + c.brakes * 6;
  n.iasKt = Math.max(0, ias + accel * dt);

  // --- Vertical
  if (s.onGround) {
    const canLiftOff = ias > C172.VR_KT - 3 && n.pitchDeg > 4;
    n.vsFpm = canLiftOff ? ias * KT_TO_FPM * Math.sin(((n.pitchDeg - aoaNeeded) * Math.PI) / 180) : 0;
    n.vsFpm = Math.max(0, n.vsFpm);
    n.onGround = !(canLiftOff && n.vsFpm > 0);
    n.altitudeFt = n.onGround ? 0 : Math.max(0.5, s.altitudeFt + (n.vsFpm / 60) * dt);
  } else {
    n.vsFpm = ias * KT_TO_FPM * Math.sin((gammaDeg * Math.PI) / 180);
    n.altitudeFt = s.altitudeFt + (n.vsFpm / 60) * dt;
    if (n.altitudeFt <= 0) {
      n.altitudeFt = 0;
      n.onGround = true;
      n.pitchDeg = Math.max(0, n.pitchDeg);
      n.rollDeg = 0;
    }
  }
  if (n.onGround) n.vsFpm = n.altitudeFt <= 0 ? 0 : n.vsFpm;

  n.aoaDeg = s.onGround ? n.pitchDeg : clamp(n.stalled ? criticalAoa + 3 : aoaNeeded, -2, 22);

  // --- Moteur
  n.rpm = clamp(700 + c.throttle * mixtureFactor * 1650 + ias * 2.5, 650, 2700);

  // --- Position
  const distNm = (n.iasKt / 3600) * dt;
  const h = (n.headingDeg * Math.PI) / 180;
  n.lat = s.lat + (Math.cos(h) * distNm) / 60;
  n.lon = s.lon + (Math.sin(h) * distNm) / 60 / Math.cos((s.lat * Math.PI) / 180);

  return n;
}

/** Commandes d'un instructeur qui a « pris les commandes » : stabilise l'avion (ailes à plat, palier). */
export function instructorStabilize(s: AircraftState, c: Controls): Controls {
  return {
    ...c,
    aileron: clamp(-s.rollDeg / 20, -1, 1),
    elevator: s.onGround ? 0 : clamp((-s.vsFpm / 800) + (s.iasKt < 70 ? -0.3 : 0), -0.6, 0.6),
    throttle: s.onGround ? 0 : 0.75,
    rudder: 0,
    flaps: s.iasKt > C172.VFE_KT ? 0 : c.flaps,
    mixture: 1,
  };
}

export function toTelemetry(s: AircraftState, c: Controls): TelemetryPoint {
  const base = {
    t: Math.round(s.t * 10) / 10,
    lat: s.lat,
    lon: s.lon,
    altitudeFt: Math.round(s.altitudeFt),
    iasKt: Math.round(s.iasKt * 10) / 10,
    headingDeg: Math.round(s.headingDeg),
    pitchDeg: Math.round(s.pitchDeg * 10) / 10,
    rollDeg: Math.round(s.rollDeg * 10) / 10,
    aoaDeg: Math.round(s.aoaDeg * 10) / 10,
    vsFpm: Math.round(s.vsFpm),
    rpm: Math.round(s.rpm),
    throttle: Math.round(c.throttle * 100) / 100,
    flaps: Math.round(c.flaps * 100) / 100,
    mixture: Math.round(c.mixture * 100) / 100,
    elevator: Math.round(c.elevator * 100) / 100,
    aileron: Math.round(c.aileron * 100) / 100,
    rudder: Math.round(c.rudder * 100) / 100,
    brakes: Math.round(c.brakes * 100) / 100,
  };
  return { ...base, phase: detectPhase(base) };
}
