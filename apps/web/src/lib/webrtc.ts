import "server-only";
import { createHmac } from "node:crypto";

/**
 * Serveurs ICE pour WebRTC (audio instructeur ↔ élève, et flux Selkies).
 *
 * Un serveur TURN est indispensable derrière les NAT des opérateurs mobiles
 * (3G/4G). Avec coturn configuré en `use-auth-secret`, on délivre des
 * identifiants éphémères (valables 12 h) : username = "<expiration>:<utilisateur>",
 * credential = base64(HMAC-SHA1(TURN_SHARED_SECRET, username)).
 *
 * Variables : STUN_URL (défaut stun:stun.l.google.com:19302), TURN_HOST,
 * TURN_PORT (3478), TURN_SHARED_SECRET, TURN_PROTOCOL (udp).
 */
export function turnSecretConfigured() {
  return Boolean(process.env.TURN_HOST && process.env.TURN_SHARED_SECRET);
}

export function iceServersFor(userId: string): RTCIceServer[] {
  const servers: RTCIceServer[] = [{ urls: process.env.STUN_URL ?? "stun:stun.l.google.com:19302" }];
  if (turnSecretConfigured()) {
    const expiry = Math.floor(Date.now() / 1000) + 12 * 3600;
    const username = `${expiry}:${userId}`;
    const credential = createHmac("sha1", process.env.TURN_SHARED_SECRET!).update(username).digest("base64");
    const host = process.env.TURN_HOST;
    const port = process.env.TURN_PORT ?? "3478";
    servers.push({ urls: [`turn:${host}:${port}?transport=udp`, `turn:${host}:${port}?transport=tcp`], username, credential });
  }
  return servers;
}
