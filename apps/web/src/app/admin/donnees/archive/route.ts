import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { getSetting } from "@/lib/settings";
import { logActivity } from "@/lib/activity";

/**
 * Archive (téléchargement JSON) de toutes les données qui seront supprimées par la
 * prochaine purge, selon les durées de conservation. La purge exige une archive de
 * moins de 24 h (voir purgeDataAction).
 */
export async function GET() {
  const admin = await getCurrentUser();
  if (!admin || admin.role !== "ADMIN") return new Response("Accès refusé", { status: 403 });

  const rules = await getSetting("conservation");
  const days = (n: number) => new Date(Date.now() - n * 86_400_000);

  const [logs, flightsTelemetry, notes, reports] = await Promise.all([
    prisma.activityLog.findMany({ where: { category: "AUTH", createdAt: { lt: days(rules.logsConnexionJours) } }, orderBy: { createdAt: "asc" } }),
    prisma.flight.findMany({
      where: { endedAt: { lt: days(rules.telemetrieJours) }, telemetry: { some: {} } },
      select: { id: true, userId: true, exercise: true, startedAt: true, endedAt: true, telemetry: { orderBy: { t: "asc" } } },
    }),
    prisma.debriefNote.findMany({ where: { createdAt: { lt: days(rules.debriefingsJours) } }, orderBy: { createdAt: "asc" } }),
    prisma.flight.findMany({
      where: { endedAt: { lt: days(rules.debriefingsJours) }, aiReport: { not: null } },
      select: { id: true, userId: true, aiReport: true },
    }),
  ]);

  const sampleCount = flightsTelemetry.reduce((s, f) => s + f.telemetry.length, 0);
  await logActivity({
    category: "ADMIN",
    action: "archive_donnees",
    actorId: admin.id,
    detail: `${logs.length} log(s), ${sampleCount} échantillon(s) sur ${flightsTelemetry.length} vol(s), ${notes.length + reports.length} débriefing(s)`,
  });

  const payload = {
    archiveLe: new Date().toISOString(),
    reglesConservation: rules,
    logsConnexion: logs,
    telemetrie: flightsTelemetry,
    notesDebriefing: notes,
    rapportsIA: reports.map((r) => ({ ...r, aiReport: JSON.parse(r.aiReport ?? "null") })),
  };
  return new Response(JSON.stringify(payload), {
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Content-Disposition": `attachment; filename="archive-${new Date().toISOString().slice(0, 10)}.json"`,
    },
  });
}
