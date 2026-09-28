import "server-only";
import { randomUUID } from "node:crypto";

/**
 * Opérateurs de paiement mobile money (République du Congo).
 *
 * PAIEMENT_MODE=reel active les appels réels ; sinon (défaut) le paiement est
 * simulé. Aucun code PIN ni donnée de carte ne transite par la plateforme : le
 * payeur valide la demande sur son téléphone (notification USSD / application).
 *
 * MTN MoMo — API « Collection » (momodeveloper.mtn.com) :
 *   MTN_MOMO_BASE_URL (https://sandbox.momodeveloper.mtn.com | https://proxy.momoapi.mtn.com),
 *   MTN_MOMO_SUBSCRIPTION_KEY, MTN_MOMO_API_USER, MTN_MOMO_API_KEY,
 *   MTN_MOMO_TARGET_ENV (sandbox | mtncongo), MTN_MOMO_CALLBACK_URL (facultatif).
 * Airtel Money — API « Collections » (developers.airtel.africa) :
 *   AIRTEL_BASE_URL (https://openapiuat.airtel.africa | https://openapi.airtel.africa),
 *   AIRTEL_CLIENT_ID, AIRTEL_CLIENT_SECRET, AIRTEL_COUNTRY (CG), AIRTEL_CURRENCY (XAF).
 */

export type ProviderResult = { status: "REUSSI" | "ECHOUE" | "EN_ATTENTE"; providerStatus: string };

export function paymentMode(): "demo" | "reel" {
  return process.env.PAIEMENT_MODE === "reel" ? "reel" : "demo";
}

/** Numéro congolais au format international sans « + » (242XXXXXXXXX). */
export function msisdnCongo(phone: string) {
  const digits = phone.replace(/\D/g, "").replace(/^00/, "");
  // Numéros nationaux : 9 chiffres commençant par 0 (06 MTN, 05 Airtel, 04…)
  return digits.startsWith("242") ? digits : `242${digits}`;
}

const cache = new Map<string, { token: string; expires: number }>();

async function cachedToken(key: string, fetcher: () => Promise<{ token: string; ttl: number }>) {
  const hit = cache.get(key);
  if (hit && hit.expires > Date.now() + 30_000) return hit.token;
  const { token, ttl } = await fetcher();
  cache.set(key, { token, expires: Date.now() + ttl * 1000 });
  return token;
}

// ---------------------------------------------------------------------------
// MTN MoMo
// ---------------------------------------------------------------------------

function mtnEnv() {
  const base = process.env.MTN_MOMO_BASE_URL ?? "https://sandbox.momodeveloper.mtn.com";
  const key = process.env.MTN_MOMO_SUBSCRIPTION_KEY;
  const user = process.env.MTN_MOMO_API_USER;
  const secret = process.env.MTN_MOMO_API_KEY;
  if (!key || !user || !secret) throw new Error("Configuration MTN MoMo incomplète");
  return { base, key, user, secret, target: process.env.MTN_MOMO_TARGET_ENV ?? "sandbox" };
}

async function mtnToken() {
  const env = mtnEnv();
  return cachedToken("mtn", async () => {
    const res = await fetch(`${env.base}/collection/token/`, {
      method: "POST",
      headers: {
        Authorization: `Basic ${Buffer.from(`${env.user}:${env.secret}`).toString("base64")}`,
        "Ocp-Apim-Subscription-Key": env.key,
      },
    });
    if (!res.ok) throw new Error(`MTN token → ${res.status}`);
    const json = (await res.json()) as { access_token: string; expires_in: number };
    return { token: json.access_token, ttl: json.expires_in };
  });
}

export async function mtnRequestToPay(p: { reference: string; amountCents: number; currency: string; phone: string; note: string }): Promise<ProviderResult> {
  const env = mtnEnv();
  const res = await fetch(`${env.base}/collection/v1_0/requesttopay`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${await mtnToken()}`,
      "X-Reference-Id": p.reference,
      "X-Target-Environment": env.target,
      "Ocp-Apim-Subscription-Key": env.key,
      "Content-Type": "application/json",
      ...(process.env.MTN_MOMO_CALLBACK_URL ? { "X-Callback-Url": process.env.MTN_MOMO_CALLBACK_URL } : {}),
    },
    body: JSON.stringify({
      amount: String(Math.round(p.amountCents / 100)),
      // Le bac à sable MTN n'accepte que l'EUR
      currency: env.target === "sandbox" ? "EUR" : p.currency,
      externalId: p.reference,
      payer: { partyIdType: "MSISDN", partyId: msisdnCongo(p.phone) },
      payerMessage: p.note.slice(0, 80),
      payeeNote: p.note.slice(0, 80),
    }),
  });
  if (res.status !== 202) return { status: "ECHOUE", providerStatus: `HTTP ${res.status}` };
  return { status: "EN_ATTENTE", providerStatus: "PENDING" };
}

export async function mtnStatus(reference: string): Promise<ProviderResult> {
  const env = mtnEnv();
  const res = await fetch(`${env.base}/collection/v1_0/requesttopay/${reference}`, {
    headers: { Authorization: `Bearer ${await mtnToken()}`, "X-Target-Environment": env.target, "Ocp-Apim-Subscription-Key": env.key },
  });
  if (!res.ok) return { status: "EN_ATTENTE", providerStatus: `HTTP ${res.status}` };
  const json = (await res.json()) as { status: string; reason?: string | { code?: string } };
  const reason = typeof json.reason === "string" ? json.reason : json.reason?.code;
  if (json.status === "SUCCESSFUL") return { status: "REUSSI", providerStatus: "SUCCESSFUL" };
  if (json.status === "FAILED" || json.status === "REJECTED" || json.status === "TIMEOUT") return { status: "ECHOUE", providerStatus: `${json.status}${reason ? ` (${reason})` : ""}` };
  return { status: "EN_ATTENTE", providerStatus: json.status };
}

// ---------------------------------------------------------------------------
// Airtel Money
// ---------------------------------------------------------------------------

function airtelEnv() {
  const base = process.env.AIRTEL_BASE_URL ?? "https://openapiuat.airtel.africa";
  const id = process.env.AIRTEL_CLIENT_ID;
  const secret = process.env.AIRTEL_CLIENT_SECRET;
  if (!id || !secret) throw new Error("Configuration Airtel Money incomplète");
  return { base, id, secret, country: process.env.AIRTEL_COUNTRY ?? "CG", currency: process.env.AIRTEL_CURRENCY ?? "XAF" };
}

async function airtelToken() {
  const env = airtelEnv();
  return cachedToken("airtel", async () => {
    const res = await fetch(`${env.base}/auth/oauth2/token`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "*/*" },
      body: JSON.stringify({ client_id: env.id, client_secret: env.secret, grant_type: "client_credentials" }),
    });
    if (!res.ok) throw new Error(`Airtel token → ${res.status}`);
    const json = (await res.json()) as { access_token: string; expires_in: number | string };
    return { token: json.access_token, ttl: Number(json.expires_in) || 180 };
  });
}

const airtelHeaders = async () => {
  const env = airtelEnv();
  return { Authorization: `Bearer ${await airtelToken()}`, "Content-Type": "application/json", Accept: "*/*", "X-Country": env.country, "X-Currency": env.currency };
};

export async function airtelCollect(p: { reference: string; amountCents: number; phone: string }): Promise<ProviderResult> {
  const env = airtelEnv();
  const local = msisdnCongo(p.phone).slice(3); // Airtel attend le numéro national, sans indicatif
  const res = await fetch(`${env.base}/merchant/v1/payments/`, {
    method: "POST",
    headers: await airtelHeaders(),
    body: JSON.stringify({
      reference: "Academie Pilotage",
      subscriber: { country: env.country, currency: env.currency, msisdn: local },
      transaction: { amount: Math.round(p.amountCents / 100), country: env.country, currency: env.currency, id: p.reference },
    }),
  });
  if (!res.ok) return { status: "ECHOUE", providerStatus: `HTTP ${res.status}` };
  const json = (await res.json()) as { status?: { success?: boolean; response_code?: string } };
  if (json.status?.success === false) return { status: "ECHOUE", providerStatus: json.status.response_code ?? "REFUS" };
  return { status: "EN_ATTENTE", providerStatus: "TIP" };
}

export async function airtelStatus(reference: string): Promise<ProviderResult> {
  const env = airtelEnv();
  const res = await fetch(`${env.base}/standard/v1/payments/${reference}`, { headers: await airtelHeaders() });
  if (!res.ok) return { status: "EN_ATTENTE", providerStatus: `HTTP ${res.status}` };
  const json = (await res.json()) as { data?: { transaction?: { status?: string; message?: string } } };
  const status = json.data?.transaction?.status ?? "TIP";
  if (status === "TS") return { status: "REUSSI", providerStatus: "TS" };
  if (status === "TF" || status === "TE") return { status: "ECHOUE", providerStatus: `${status} ${json.data?.transaction?.message ?? ""}`.trim() };
  return { status: "EN_ATTENTE", providerStatus: status };
}

export function newPaymentReference() {
  // MTN exige un UUID v4 comme X-Reference-Id ; on l'utilise aussi pour Airtel
  return randomUUID();
}
