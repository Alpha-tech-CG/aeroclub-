import { createHash } from "node:crypto";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { logActivity } from "@/lib/activity";
import { parseAiReport } from "@/lib/debrief";

/** Export CSV des vols anonymisés : aucun nom, email ni identifiant réel (pseudonyme haché et salé). */
export async function GET() {
  const admin = await getCurrentUser();
  if (!admin || admin.role !== "ADMIN") return new Response("Accès refusé", { status: 403 });

  const salt = process.env.AUTH_SECRET ?? "sel";
  const flights = await prisma.flight.findMany({
    where: { status: "TERMINE" },
    select: {
      userId: true,
      exercise: true,
      startedAt: true,
      endedAt: true,
      aiReport: true,
      alerts: { select: { type: true, severity: true } },
    },
    orderBy: { startedAt: "asc" },
  });

  const header = ["pseudonyme_eleve", "mois", "exercice", "duree_s", "alertes", "alertes_danger", "types_alertes", "evaluation_ia", "altitude_max_ft", "vitesse_max_kt"];
  const rows = flights.map((f) => {
    const report = parseAiReport(f.aiReport);
    return [
      createHash("sha256").update(salt + f.userId).digest("hex").slice(0, 12),
      f.startedAt?.toISOString().slice(0, 7) ?? "",
      f.exercise,
      f.startedAt && f.endedAt ? Math.round((f.endedAt.getTime() - f.startedAt.getTime()) / 1000) : "",
      f.alerts.length,
      f.alerts.filter((a) => a.severity === "DANGER").length,
      [...new Set(f.alerts.map((a) => a.type))].join("|"),
      report?.evaluationGlobale ?? "",
      report?.resume.altitudeMaxFt ?? "",
      report?.resume.vitesseMaxKt ?? "",
    ];
  });

  await logActivity({ category: "ADMIN", action: "export_vols_anonymises", actorId: admin.id, detail: `${rows.length} vol(s)` });
  const csv = "﻿" + [header, ...rows].map((r) => r.join(";")).join("\r\n");
  return new Response(csv, {
    headers: {
      "Content-Type": "text/csv; charset=utf-8",
      "Content-Disposition": `attachment; filename="vols-anonymises-${new Date().toISOString().slice(0, 10)}.csv"`,
    },
  });
}
