/**
 * Capture des commandes pilote dans le navigateur (CONTEXTE_ARCHITECTURE.md §5.3) :
 * - joystick / manche / palonnier / manette USB : Gamepad API ;
 * - clavier (et souris via les commandes à l'écran) ;
 * - inclinaison du téléphone : DeviceOrientation.
 *
 * En production, ces commandes partiront par le canal de données WebRTC
 * vers le conteneur FlightGear. Ici elles alimentent le modèle de vol local.
 */

import { clamp } from "@/lib/flight-simulation";
import type { Controls } from "@/lib/flight-model";

export type ControlMode = "CLAVIER" | "JOYSTICK" | "INCLINAISON";

export type Calibration = {
  invertPitch: boolean;
  deadzone: number;
  gamepadCenter: [number, number]; // décalage mesuré au neutre (axes 0 et 1)
  tiltNeutral: [number, number]; // beta, gamma au neutre
  sensitivity: number; // degrés d'inclinaison du téléphone pour un débattement complet
};

export const DEFAULT_CALIBRATION: Calibration = {
  invertPitch: false,
  deadzone: 0.08,
  gamepadCenter: [0, 0],
  tiltNeutral: [0, 0],
  sensitivity: 25,
};

const FLAP_STEPS = [0, 1 / 3, 2 / 3, 1];

function dz(v: number, deadzone: number) {
  return Math.abs(v) < deadzone ? 0 : (v - Math.sign(v) * deadzone) / (1 - deadzone);
}

export class InputManager {
  mode: ControlMode;
  calibration: Calibration;
  controls: Controls;
  private keys = new Set<string>();
  private trim = 0;
  private tilt: { beta: number; gamma: number } | null = null;
  private prevButtons: boolean[] = [];
  private cleanup: Array<() => void> = [];

  constructor(mode: ControlMode, calibration: Calibration, initial: Controls) {
    this.mode = mode;
    this.calibration = calibration;
    this.controls = { ...initial };
  }

  attach() {
    const down = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
      if (["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", " "].includes(e.key)) e.preventDefault();
      if (!this.keys.has(e.key)) this.onKeyPress(e.key.toLowerCase());
      this.keys.add(e.key);
    };
    const up = (e: KeyboardEvent) => this.keys.delete(e.key);
    const orient = (e: DeviceOrientationEvent) => {
      if (e.beta !== null && e.gamma !== null) this.tilt = { beta: e.beta, gamma: e.gamma };
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("deviceorientation", orient);
    const blur = () => this.keys.clear();
    window.addEventListener("blur", blur);
    this.cleanup.push(
      () => window.removeEventListener("keydown", down),
      () => window.removeEventListener("keyup", up),
      () => window.removeEventListener("deviceorientation", orient),
      () => window.removeEventListener("blur", blur)
    );
  }

  detach() {
    for (const c of this.cleanup) c();
    this.cleanup = [];
  }

  /** Touches « un coup » (bascule), communes à tous les modes. */
  private onKeyPress(key: string) {
    if (key === "f") this.flaps(1);
    if (key === "v") this.flaps(-1);
    if (key === "m") this.toggleMixture();
    if (key === "t") this.trim = clamp(this.trim + 0.05, -0.6, 0.6);
    if (key === "g") this.trim = clamp(this.trim - 0.05, -0.6, 0.6);
  }

  flaps(direction: 1 | -1) {
    const idx = FLAP_STEPS.findIndex((s) => Math.abs(s - this.controls.flaps) < 0.01);
    const next = clamp((idx < 0 ? 0 : idx) + direction, 0, FLAP_STEPS.length - 1);
    this.controls.flaps = FLAP_STEPS[next];
  }

  toggleMixture() {
    this.controls.mixture = this.controls.mixture >= 0.9 ? 0.7 : 1;
  }

  setThrottle(v: number) {
    this.controls.throttle = clamp(v, 0, 1);
  }

  setBrakes(on: boolean) {
    this.controls.brakes = on ? 1 : 0;
    this.touchBrakes = on;
  }
  private touchBrakes = false;

  get trimValue() {
    return this.trim;
  }

  /** Lit les périphériques et met à jour `controls`. */
  poll(dt: number): Controls {
    const c = this.controls;
    const k = this.keys;
    const cal = this.calibration;
    const ramp = (current: number, target: number, rate: number) =>
      current + clamp(target - current, -rate * dt, rate * dt);

    // Clavier (toujours actif : gaz, freins, palonnier, et manche en mode clavier)
    if (k.has("PageUp") || k.has("+") || k.has("=")) c.throttle = clamp(c.throttle + 0.5 * dt, 0, 1);
    if (k.has("PageDown") || k.has("-")) c.throttle = clamp(c.throttle - 0.5 * dt, 0, 1);
    c.brakes = k.has("b") || k.has("B") || this.touchBrakes ? 1 : 0;
    const keyRudder = (k.has("e") || k.has("E") ? 1 : 0) - (k.has("a") || k.has("A") ? 1 : 0);

    if (this.mode === "CLAVIER") {
      const pitchKey = (k.has("ArrowDown") ? 1 : 0) - (k.has("ArrowUp") ? 1 : 0);
      const rollKey = (k.has("ArrowRight") ? 1 : 0) - (k.has("ArrowLeft") ? 1 : 0);
      c.elevator = ramp(c.elevator, clamp(pitchKey * 0.6 + this.trim, -1, 1), 2.5);
      c.aileron = ramp(c.aileron, rollKey * 0.7, 3);
      c.rudder = ramp(c.rudder, keyRudder, 3);
    }

    if (this.mode === "JOYSTICK") {
      const pad = typeof navigator !== "undefined" && navigator.getGamepads ? [...navigator.getGamepads()].find(Boolean) : null;
      if (pad) {
        const ax = (i: number) => pad.axes[i] ?? 0;
        const pitchAxis = dz(ax(1) - cal.gamepadCenter[1], cal.deadzone);
        c.elevator = clamp((cal.invertPitch ? -pitchAxis : pitchAxis) + this.trim, -1, 1);
        c.aileron = dz(ax(0) - cal.gamepadCenter[0], cal.deadzone);
        const pressed = (i: number) => !!pad.buttons[i]?.pressed;
        const edge = (i: number) => pressed(i) && !this.prevButtons[i];
        if (pad.mapping === "standard") {
          // Manette de jeu : stick gauche = manche, stick droit X = palonnier, gâchettes = gaz
          c.rudder = dz(ax(2), cal.deadzone) || keyRudder;
          const up = pad.buttons[7]?.value ?? 0;
          const downT = pad.buttons[6]?.value ?? 0;
          c.throttle = clamp(c.throttle + (up - downT) * 0.6 * dt, 0, 1);
          if (edge(0)) this.flaps(1);
          if (edge(1)) this.flaps(-1);
          if (pressed(2)) c.brakes = 1;
          if (edge(3)) this.toggleMixture();
        } else {
          // Joystick HID : axe 2 = manette des gaz (absolue), axe 3 ou 5 = palonnier
          if (pad.axes.length > 2) c.throttle = clamp((1 - ax(2)) / 2, 0, 1);
          const rudderAxis = pad.axes.length > 5 ? ax(5) : pad.axes.length > 3 ? ax(3) : 0;
          c.rudder = dz(rudderAxis, cal.deadzone) || keyRudder;
          if (pressed(0)) c.brakes = 1;
          if (edge(1)) this.flaps(1);
          if (edge(2)) this.flaps(-1);
          if (edge(3)) this.toggleMixture();
        }
        this.prevButtons = pad.buttons.map((b) => b.pressed);
      }
    }

    if (this.mode === "INCLINAISON" && this.tilt) {
      const [beta0, gamma0] = cal.tiltNeutral;
      const pitch = clamp((this.tilt.beta - beta0) / cal.sensitivity, -1, 1);
      c.elevator = clamp((cal.invertPitch ? -pitch : pitch) + this.trim, -1, 1);
      c.aileron = clamp((this.tilt.gamma - gamma0) / cal.sensitivity, -1, 1);
      c.rudder = keyRudder;
    }

    return c;
  }

  /** Calibration : mémorise la position actuelle comme neutre. */
  calibrate(): Calibration {
    if (this.mode === "JOYSTICK") {
      const pad = [...navigator.getGamepads()].find(Boolean);
      if (pad) this.calibration = { ...this.calibration, gamepadCenter: [pad.axes[0] ?? 0, pad.axes[1] ?? 0] };
    }
    if (this.mode === "INCLINAISON" && this.tilt) {
      this.calibration = { ...this.calibration, tiltNeutral: [this.tilt.beta, this.tilt.gamma] };
    }
    return this.calibration;
  }

  hasTilt() {
    return this.tilt !== null;
  }
}

export function connectedGamepadName(): string | null {
  if (typeof navigator === "undefined" || !navigator.getGamepads) return null;
  const pad = [...navigator.getGamepads()].find(Boolean);
  return pad ? pad.id : null;
}

/** iOS impose une autorisation explicite pour lire l'orientation de l'appareil. */
export async function requestTiltPermission(): Promise<boolean> {
  const D = typeof DeviceOrientationEvent !== "undefined" ? (DeviceOrientationEvent as unknown as { requestPermission?: () => Promise<string> }) : null;
  if (D?.requestPermission) {
    try {
      return (await D.requestPermission()) === "granted";
    } catch {
      return false;
    }
  }
  return typeof DeviceOrientationEvent !== "undefined";
}
