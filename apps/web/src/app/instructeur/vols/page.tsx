import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { parseAiReport, EVALUATION_LABEL } from "@/lib/debrief";
import { fmtDateTime } from "@/lib/format";
import { EVALUATION_TONE } from "@/lib/labels";
import { exerciseLabel } from "@/lib/referentiel";
import { Badge, btnSmall, Empty, FlashMessage, PageHeader, Row } from "@/components/ui";

export default async function InstructorFlightsPage({ searchParams }: { searchParams: Promise<{ vue?: string; ok?: string }> }) {
  const { vue, ok } = await searchParams;
  const all = vue === "tous";

  const flights = await prisma.flight.findMany({
    where: { status: "TERMINE", ...(all ? {} : { reviewedAt: null }) },
    orderBy: { endedAt: "desc" },
    include: { user: true, instructor: true, _count: { select: { alerts: true } }, alerts: { where: { severity: "DANGER" }, select: { id: true } } },
    take: 100,
  });

  // Priorité : vols avec alertes DANGER puis nombreuses alertes (mise en évidence par l'IA)
  const sorted = all ? flights : [...flights].sort((a, b) => b.alerts.length - a.alerts.length || b._count.alerts - a._count.alerts);

  return (
    <div className="space-y-6">
      <PageHeader
        title={all ? "Tous les vols terminés" : "Vols à valider"}
        subtitle={all ? undefined : "Triés par priorité : les vols avec alertes DANGER et de nombreuses alertes apparaissent en premier."}
        actions={
          <Link href={all ? "/instructeur/vols" : "/instructeur/vols?vue=tous"} className={btnSmall}>
            {all ? "Seulement les vols à valider" : "Voir tous les vols"}
          </Link>
        }
      />
      <FlashMessage ok={ok} messages={{ vol_valide: "Débriefing marqué comme revu ✔" }} />
      {sorted.length === 0 ? (
        <Empty>Aucun vol {all ? "terminé" : "en attente de validation"}.</Empty>
      ) : (
        <div className="space-y-2">
          {sorted.map((f) => {
            const report = parseAiReport(f.aiReport);
            return (
              <Row key={f.id} href={`/instructeur/vols/${f.id}`}>
                <span>
                  <strong>{f.user.name}</strong> · {exerciseLabel(f.exercise)}
                  <span className="block text-xs text-black/50 dark:text-white/50">{f.endedAt && fmtDateTime.format(f.endedAt)}</span>
                </span>
                <span className="flex flex-wrap items-center gap-2 text-xs">
                  {f.alerts.length > 0 && <Badge tone="red">{f.alerts.length} DANGER</Badge>}
                  <span>{f._count.alerts} alerte(s)</span>
                  {report && <Badge tone={EVALUATION_TONE[report.evaluationGlobale]}>{EVALUATION_LABEL[report.evaluationGlobale]}</Badge>}
                  <Badge tone={f.reviewedAt ? "green" : "amber"}>{f.reviewedAt ? `Revu (${f.instructor?.name ?? "—"})` : "À valider"}</Badge>
                </span>
              </Row>
            );
          })}
        </div>
      )}
    </div>
  );
}
