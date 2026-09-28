/** Alertes sonores (bips via Web Audio) et vocales (synthèse vocale du navigateur, en français). */

let ctx: AudioContext | null = null;

function audio() {
  if (typeof window === "undefined") return null;
  if (!ctx) {
    const Ctor = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!Ctor) return null;
    ctx = new Ctor();
  }
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

const PATTERN: Record<string, { freq: number; count: number }> = {
  DANGER: { freq: 880, count: 3 },
  ATTENTION: { freq: 660, count: 2 },
  INFO: { freq: 440, count: 1 },
};

export function beep(severity: string) {
  const a = audio();
  if (!a) return;
  const { freq, count } = PATTERN[severity] ?? PATTERN.INFO;
  for (let i = 0; i < count; i++) {
    const start = a.currentTime + i * 0.18;
    const osc = a.createOscillator();
    const gain = a.createGain();
    osc.frequency.value = freq;
    osc.type = "square";
    gain.gain.setValueAtTime(0.08, start);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.14);
    osc.connect(gain).connect(a.destination);
    osc.start(start);
    osc.stop(start + 0.15);
  }
}

export function speak(text: string) {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
  if (window.speechSynthesis.speaking) return; // ne pas empiler les messages
  const u = new SpeechSynthesisUtterance(text);
  u.lang = "fr-FR";
  u.rate = 1.1;
  window.speechSynthesis.speak(u);
}

/** À appeler lors d'un clic utilisateur : les navigateurs exigent un geste pour activer le son. */
export function unlockAudio() {
  audio();
}
