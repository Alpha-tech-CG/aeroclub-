/** Formatage partagé (fuseau horaire de Brazzaville, montants en FCFA/EUR). */

export const TZ = "Africa/Brazzaville";

export const fmtDateTime = new Intl.DateTimeFormat("fr-FR", { dateStyle: "medium", timeStyle: "short", timeZone: TZ });
export const fmtDate = new Intl.DateTimeFormat("fr-FR", { dateStyle: "medium", timeZone: TZ });
export const fmtTime = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit", timeZone: TZ });
export const fmtLongDateTime = new Intl.DateTimeFormat("fr-FR", {
  weekday: "long",
  day: "2-digit",
  month: "long",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: TZ,
});
export const fmtDayHeader = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "2-digit", month: "short", timeZone: TZ });

export function formatMoney(cents: number, currency = "XAF") {
  if (currency === "XAF") return new Intl.NumberFormat("fr-FR").format(Math.round(cents / 100)) + " FCFA";
  return new Intl.NumberFormat("fr-FR", { style: "currency", currency }).format(cents / 100);
}

export function formatDuration(seconds: number) {
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  return h > 0 ? `${h} h ${String(m).padStart(2, "0")}` : `${m} min`;
}

export function formatClock(seconds: number) {
  const s = Math.max(0, Math.floor(seconds));
  const mmss = `${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
  return s >= 3600 ? `${Math.floor(s / 3600)}:${mmss}` : mmss;
}

/** "YYYY-MM-DD" du jour à Brazzaville pour une date donnée. */
export function localDayKey(date: Date) {
  return new Intl.DateTimeFormat("en-CA", { timeZone: TZ }).format(date);
}

/**
 * Convertit une saisie `datetime-local` (heure de Brazzaville, UTC+1 sans
 * heure d'été) en Date UTC, indépendamment du fuseau du serveur.
 */
export function parseBrazzavilleLocal(value: string) {
  return new Date(`${value}:00+01:00`);
}

export function maskPhone(phone: string) {
  const digits = phone.replace(/\D/g, "");
  if (digits.length < 4) return "••••";
  return `${digits.slice(0, 2)}${"•".repeat(Math.max(0, digits.length - 4))}${digits.slice(-2)}`;
}
