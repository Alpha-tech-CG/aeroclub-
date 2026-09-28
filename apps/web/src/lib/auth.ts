import "server-only";
import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { SignJWT, jwtVerify } from "jose";
import bcrypt from "bcryptjs";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import type { Role, User } from "@prisma/client";

const COOKIE_NAME = "apv_session";

function getSecretKey() {
  const secret = process.env.AUTH_SECRET;
  if (!secret) throw new Error("AUTH_SECRET manquant dans l'environnement");
  return new TextEncoder().encode(secret);
}

export async function hashPassword(password: string) {
  return bcrypt.hash(password, 10);
}

export async function verifyPassword(password: string, hash: string) {
  return bcrypt.compare(password, hash);
}

type SessionPayload = { sub: string; role: Role };

export async function createSession(user: Pick<User, "id" | "role">) {
  // Durée de session réglable par l'admin (Supervision technique → Sécurité)
  const SESSION_DURATION_SECONDS = Math.round((await getSetting("securite")).dureeSessionH * 3600);
  const token = await new SignJWT({ role: user.role } satisfies Omit<SessionPayload, "sub">)
    .setProtectedHeader({ alg: "HS256" })
    .setSubject(user.id)
    .setIssuedAt()
    .setExpirationTime(`${SESSION_DURATION_SECONDS}s`)
    .sign(getSecretKey());

  const cookieStore = await cookies();
  cookieStore.set(COOKIE_NAME, token, {
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "lax",
    path: "/",
    maxAge: SESSION_DURATION_SECONDS,
  });
}

export async function destroySession() {
  const cookieStore = await cookies();
  cookieStore.delete(COOKIE_NAME);
}

export async function getSessionPayload(): Promise<SessionPayload | null> {
  const cookieStore = await cookies();
  const token = cookieStore.get(COOKIE_NAME)?.value;
  if (!token) return null;
  try {
    const { payload } = await jwtVerify(token, getSecretKey());
    return { sub: payload.sub as string, role: payload.role as Role };
  } catch {
    return null;
  }
}

export async function getCurrentUser() {
  const session = await getSessionPayload();
  if (!session) return null;
  const user = await prisma.user.findUnique({ where: { id: session.sub } });
  // Un compte suspendu, désactivé ou anonymisé perd immédiatement l'accès
  if (!user || user.status !== "ACTIF" || user.anonymizedAt) return null;
  return user;
}

const ROLE_HOME: Record<Role, string> = {
  ELEVE: "/eleve",
  INSTRUCTEUR: "/instructeur",
  ADMIN: "/admin",
};

export function homeForRole(role: Role) {
  return ROLE_HOME[role];
}

/** À appeler en haut d'un layout/page serveur pour protéger une section par rôle. */
export async function requireRole(...roles: Role[]) {
  const user = await getCurrentUser();
  if (!user) {
    redirect("/connexion");
  }
  if (!roles.includes(user.role)) {
    redirect(homeForRole(user.role));
  }
  return user;
}
