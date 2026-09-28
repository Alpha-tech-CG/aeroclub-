import "server-only";
import { readFileSync, existsSync } from "node:fs";
import https from "node:https";
import http from "node:http";

/**
 * Client minimal de l'API Docker Engine d'une machine GPU (port 2376, TLS mutuel).
 *
 * Variables d'environnement :
 *   DOCKER_PORT      (défaut 2376)
 *   DOCKER_TLS       "0" pour HTTP en clair (réseau privé uniquement), sinon TLS
 *   DOCKER_TLS_CA / DOCKER_TLS_CERT / DOCKER_TLS_KEY : contenu PEM ou chemin de fichier
 */

function pem(value: string | undefined) {
  if (!value) return undefined;
  return value.includes("-----BEGIN") ? value : existsSync(value) ? readFileSync(value, "utf8") : undefined;
}

export class DockerError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

export function dockerRequest<T = unknown>(host: string, method: string, path: string, body?: unknown, timeoutMs = 20_000): Promise<T> {
  const tls = process.env.DOCKER_TLS !== "0";
  const port = Number(process.env.DOCKER_PORT ?? (tls ? 2376 : 2375));
  const payload = body === undefined ? undefined : JSON.stringify(body);
  const options: https.RequestOptions = {
    host,
    port,
    method,
    path: `/v1.43${path}`,
    headers: { "Content-Type": "application/json", ...(payload ? { "Content-Length": Buffer.byteLength(payload) } : {}) },
    timeout: timeoutMs,
    ...(tls ? { ca: pem(process.env.DOCKER_TLS_CA), cert: pem(process.env.DOCKER_TLS_CERT), key: pem(process.env.DOCKER_TLS_KEY) } : {}),
  };

  return new Promise((resolve, reject) => {
    const req = (tls ? https : http).request(options, (res) => {
      let data = "";
      res.on("data", (c) => (data += c));
      res.on("end", () => {
        const status = res.statusCode ?? 500;
        if (status >= 400) return reject(new DockerError(status, `Docker ${method} ${path} → ${status} ${data.slice(0, 300)}`));
        try {
          resolve((data ? JSON.parse(data) : null) as T);
        } catch {
          resolve(data as T);
        }
      });
    });
    req.on("timeout", () => req.destroy(new Error(`Docker ${method} ${path} : délai dépassé`)));
    req.on("error", reject);
    if (payload) req.write(payload);
    req.end();
  });
}

export type SessionContainerSpec = {
  name: string;
  image: string;
  env: Record<string, string>;
  hostPort: number; // port de la machine → port 8000 du pont (proxy authentifié vers Selkies + WebSocket de commandes)
  hostIp: string; // 127.0.0.1 derrière le Caddy TLS de la machine GPU, 0.0.0.0 en accès direct
  sceneryDir?: string; // cache de relief FlightGear sur la machine (monté en lecture seule)
};

/** Crée et démarre le conteneur de session (GPU NVIDIA, isolé, supprimé à l'arrêt). */
export async function startSessionContainer(host: string, spec: SessionContainerSpec) {
  const created = await dockerRequest<{ Id: string }>(host, "POST", `/containers/create?name=${encodeURIComponent(spec.name)}`, {
    Image: spec.image,
    Env: Object.entries(spec.env).map(([k, v]) => `${k}=${v}`),
    ExposedPorts: { "8000/tcp": {} },
    Labels: { "apv.session": "1" },
    HostConfig: {
      AutoRemove: true,
      PortBindings: { "8000/tcp": [{ HostIp: spec.hostIp, HostPort: String(spec.hostPort) }] },
      DeviceRequests: [{ Driver: "nvidia", Count: -1, Capabilities: [["gpu", "video", "graphics", "utility", "compute"]] }],
      ShmSize: 2 * 1024 * 1024 * 1024,
      // Isolation (CONTEXTE_ARCHITECTURE.md §5.1) : un conteneur par élève, aucun volume partagé,
      // mémoire bornée ; seul le relief (données publiques) est monté, en lecture seule. Les capacités Linux sont laissées par défaut : le bureau Selkies en a besoin.
      Memory: 12 * 1024 * 1024 * 1024,
      Binds: spec.sceneryDir ? [`${spec.sceneryDir}:/scenery:ro`] : [],
    },
  });
  await dockerRequest(host, "POST", `/containers/${created.Id}/start`);
  return created.Id;
}

export async function stopSessionContainer(host: string, containerId: string) {
  try {
    await dockerRequest(host, "POST", `/containers/${containerId}/stop?t=5`);
  } catch (e) {
    if (!(e instanceof DockerError) || (e.status !== 404 && e.status !== 304)) throw e;
  }
}

export async function containerRunning(host: string, containerId: string) {
  try {
    const info = await dockerRequest<{ State: { Running: boolean } }>(host, "GET", `/containers/${containerId}/json`);
    return info.State.Running;
  } catch (e) {
    if (e instanceof DockerError && e.status === 404) return false;
    throw e;
  }
}

/** Vérifie que le démon Docker de la machine répond (utilisé après l'allumage d'une instance). */
export async function dockerAlive(host: string) {
  try {
    await dockerRequest(host, "GET", "/_ping", undefined, 4000);
    return true;
  } catch {
    return false;
  }
}
