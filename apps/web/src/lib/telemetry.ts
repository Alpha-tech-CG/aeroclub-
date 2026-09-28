import type { TelemetrySample } from "@prisma/client";
import type { TelemetryPoint } from "@/lib/flight-simulation";

/** Échantillon Prisma → point de télémétrie sérialisable pour un composant client. */
export function toTelemetryPoint(s: TelemetrySample): TelemetryPoint {
  return {
    t: s.t,
    lat: s.lat,
    lon: s.lon,
    altitudeFt: s.altitudeFt,
    iasKt: s.iasKt,
    headingDeg: s.headingDeg,
    pitchDeg: s.pitchDeg,
    rollDeg: s.rollDeg,
    aoaDeg: s.aoaDeg,
    vsFpm: s.vsFpm,
    rpm: s.rpm,
    throttle: s.throttle,
    flaps: s.flaps,
    mixture: s.mixture,
    elevator: s.elevator,
    aileron: s.aileron,
    rudder: s.rudder,
    brakes: s.brakes,
    phase: s.phase,
  };
}

/** Garde au plus `max` points (1 sur n) pour limiter le poids des pages en 3G. */
export function downsample<T>(arr: T[], max = 900): T[] {
  if (arr.length <= max) return arr;
  const stepN = Math.ceil(arr.length / max);
  return arr.filter((_, i) => i % stepN === 0 || i === arr.length - 1);
}
