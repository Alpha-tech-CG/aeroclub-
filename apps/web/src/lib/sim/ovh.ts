import "server-only";
import { createHash } from "node:crypto";

/**
 * Client minimal de l'API OVHcloud (Public Cloud) pour allumer / mettre en veille
 * les instances GPU L4-90.
 *
 * ⚠️ Facturation : une instance simplement « arrêtée » (stop) continue d'être
 * facturée à l'heure chez OVH. On utilise donc shelve (mise en réserve : la
 * facturation de calcul s'arrête) et unshelve (réveil, quelques minutes).
 *
 * Variables : OVH_ENDPOINT (défaut https://eu.api.ovh.com/1.0), OVH_APP_KEY,
 * OVH_APP_SECRET, OVH_CONSUMER_KEY, OVH_PROJECT_ID (identifiant du projet Public Cloud).
 */

const ENDPOINT = () => process.env.OVH_ENDPOINT ?? "https://eu.api.ovh.com/1.0";
let timeDelta: number | null = null;

async function ovhTime() {
  if (timeDelta === null) {
    const res = await fetch(`${ENDPOINT()}/auth/time`);
    const server = Number(await res.text());
    timeDelta = server - Math.floor(Date.now() / 1000);
  }
  return Math.floor(Date.now() / 1000) + timeDelta;
}

/** Signature OVH : "$1$" + SHA1(AS + CK + METHODE + URL + CORPS + HORODATAGE, joints par "+"). */
export function ovhSignature(appSecret: string, consumerKey: string, method: string, url: string, body: string, timestamp: number) {
  return "$1$" + createHash("sha1").update([appSecret, consumerKey, method, url, body, timestamp].join("+")).digest("hex");
}

export async function ovhRequest<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  const appKey = process.env.OVH_APP_KEY;
  const appSecret = process.env.OVH_APP_SECRET;
  const consumerKey = process.env.OVH_CONSUMER_KEY;
  if (!appKey || !appSecret || !consumerKey) throw new Error("Identifiants OVH manquants (OVH_APP_KEY / OVH_APP_SECRET / OVH_CONSUMER_KEY)");

  const url = `${ENDPOINT()}${path}`;
  const payload = body === undefined ? "" : JSON.stringify(body);
  const timestamp = await ovhTime();
  const res = await fetch(url, {
    method,
    headers: {
      "Content-Type": "application/json",
      "X-Ovh-Application": appKey,
      "X-Ovh-Consumer": consumerKey,
      "X-Ovh-Timestamp": String(timestamp),
      "X-Ovh-Signature": ovhSignature(appSecret, consumerKey, method, url, payload, timestamp),
    },
    body: payload || undefined,
  });
  const text = await res.text();
  if (!res.ok) throw new Error(`OVH ${method} ${path} → ${res.status} ${text.slice(0, 300)}`);
  return (text ? JSON.parse(text) : null) as T;
}

const project = () => {
  const id = process.env.OVH_PROJECT_ID;
  if (!id) throw new Error("OVH_PROJECT_ID manquant");
  return id;
};

export type OvhInstance = { id: string; status: string; ipAddresses: Array<{ ip: string; type: string; version: number }> };

export function getInstance(instanceId: string) {
  return ovhRequest<OvhInstance>("GET", `/cloud/project/${project()}/instance/${instanceId}`);
}

export function unshelveInstance(instanceId: string) {
  return ovhRequest("POST", `/cloud/project/${project()}/instance/${instanceId}/unshelve`);
}

export function shelveInstance(instanceId: string) {
  return ovhRequest("POST", `/cloud/project/${project()}/instance/${instanceId}/shelve`);
}

export function publicIpv4(instance: OvhInstance) {
  return instance.ipAddresses.find((a) => a.type === "public" && a.version === 4)?.ip ?? null;
}
