import { PageHeader } from "@/components/ui";
import AggregatedStats from "@/components/AggregatedStats";

export default function InstructorStatsPage() {
  return (
    <div className="space-y-6">
      <PageHeader title="Statistiques de l'IA instructeur" subtitle="Données agrégées et anonymisées sur l'ensemble des vols de l'académie." />
      <AggregatedStats />
    </div>
  );
}
