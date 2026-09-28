import { timingSafeEqual } from "node:crypto";
import { runScheduledTasks } from "@/lib/cron";

/** Point d'entrée des tâches planifiées (appelé chaque minute) : Authorization: Bearer <CRON_SECRET>. */
export async function POST(request: Request) {
  const secret = process.env.CRON_SECRET;
  const given = request.headers.get("authorization")?.replace(/^Bearer\s+/i, "") ?? "";
  if (!secret || given.length !== secret.length || !timingSafeEqual(Buffer.from(given), Buffer.from(secret))) {
    return Response.json({ erreur: "non autorisé" }, { status: 401 });
  }
  return Response.json({ ok: true, taches: await runScheduledTasks() });
}
