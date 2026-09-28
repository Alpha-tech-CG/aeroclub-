import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { purgeDataAction } from "@/actions/admin-actions";
import { btnDanger, btnSmall, Card, FlashMessage, Notice, PageHeader, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";
import UsageStats from "@/components/UsageStats";

const MESSAGES: Record<string, string> = {
  parametres_enregistres: "Durées de conservation enregistrées ✔",
  purge_effectuee: "Purge effectuée selon les durées de conservation (détail dans le journal technique).",
  archive_requise: "Téléchargez d'abord l'archive des données à purger (moins de 24 h).",
};

const INVENTORY: Array<[string, string, string]> = [
  ["Identité", "Nom, email, téléphone, rôle, statut", "Jusqu'à suppression / anonymisation du compte"],
  ["Connexion", "Journal des connexions (date, heure, adresse IP)", "Durée « logs de connexion »"],
  ["Réservations et paiements", "Créneaux, montants, méthode, numéro mobile money masqué, références", "Obligations comptables (anonymisés à l'effacement)"],
  ["Vols", "Télémétrie (FDR), alertes, débriefings IA et instructeur", "Durées « télémétrie » et « débriefings »"],
  ["Théorie", "Tentatives de QCM, progression, consultations de modules", "Jusqu'à suppression du compte"],
  ["Suivi pédagogique", "Notes internes, signalements, objectifs, validations d'étapes", "Jusqu'à suppression / anonymisation"],
];

export default async function DonneesPage({ searchParams }: { searchParams: Promise<{ ok?: string; erreur?: string }> }) {
  const { ok, erreur } = await searchParams;
  const [users, samples, logs] = await Promise.all([
    prisma.user.findMany({
      orderBy: { createdAt: "desc" },
      take: 50,
      select: { id: true, name: true, email: true, anonymizedAt: true, _count: { select: { flights: true, bookings: true, activityLogs: true } } },
    }),
    prisma.telemetrySample.count(),
    prisma.activityLog.count(),
  ]);

  return (
    <div className="space-y-10">
      <PageHeader title="Données et conformité" subtitle="Accès limité aux données personnelles, export et suppression sur demande (CONTEXTE_ARCHITECTURE.md §8)." />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <Section title="Données personnelles stockées">
        <div className="overflow-x-auto">
          <table className="w-full min-w-[640px] text-sm">
            <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
              <tr>
                <th className="py-2">Catégorie</th>
                <th>Données</th>
                <th>Conservation</th>
              </tr>
            </thead>
            <tbody>
              {INVENTORY.map(([c, d, r]) => (
                <tr key={c} className="border-t border-black/10 dark:border-white/10">
                  <td className="py-2 font-medium">{c}</td>
                  <td>{d}</td>
                  <td>{r}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="text-sm">
          Volume : {samples.toLocaleString("fr-FR")} échantillons de télémétrie · {logs.toLocaleString("fr-FR")} entrées de journal.
        </p>
      </Section>

      <Section title="Par utilisateur : export et effacement">
        <div className="space-y-1 text-sm">
          {users.map((u) => (
            <div key={u.id} className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-black/10 px-3 py-2 dark:border-white/10">
              <span>
                {u.name} <span className="text-xs opacity-60">{u.email}</span>
                <span className="block text-xs opacity-60">
                  {u._count.bookings} réservation(s) · {u._count.flights} vol(s) · {u._count.activityLogs} entrée(s) de journal {u.anonymizedAt && "· anonymisé"}
                </span>
              </span>
              <span className="flex gap-1">
                <a href={`/admin/utilisateurs/${u.id}/export`} className={btnSmall}>
                  Exporter
                </a>
                <Link href={`/admin/utilisateurs/${u.id}`} className={btnSmall}>
                  Effacer / gérer
                </Link>
              </span>
            </div>
          ))}
        </div>
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Durées de conservation">
          <SettingsForm
            section="conservation"
            fields={[
              { key: "logsConnexionJours", label: "Logs de connexion", type: "number", suffix: "jours" },
              { key: "telemetrieJours", label: "Télémétrie des vols", type: "number", suffix: "jours" },
              { key: "debriefingsJours", label: "Débriefings et évaluations", type: "number", suffix: "jours" },
            ]}
          />
        </Section>
        <Section title="Archivage et purge">
          <Card className="space-y-3 text-sm">
            <p>Supprime les logs de connexion, la télémétrie et les débriefings plus anciens que les durées configurées. Action journalisée.</p>
            <p>
              1.{" "}
              <a href="/admin/donnees/archive" className={btnSmall}>
                ⬇ Archiver les données à purger (JSON)
              </a>
            </p>
            <p className="text-xs text-black/60 dark:text-white/60">
              2. Conservez l&apos;archive hors de la plateforme, puis lancez la purge (possible pendant 24 h après l&apos;archivage).
            </p>
            <form action={purgeDataAction}>
              <SubmitButton className={btnDanger} confirm="Purger définitivement les données au-delà des durées de conservation ?">
                Lancer la purge
              </SubmitButton>
            </form>
          </Card>
          <Card className="space-y-2 text-sm">
            <p className="font-medium">Données de vol anonymisées</p>
            <p>Export des vols sans aucun identifiant personnel (identifiant d&apos;élève remplacé par un pseudonyme) pour les statistiques agrégées.</p>
            <a href="/admin/donnees/vols-anonymises" className={btnSmall}>
              ⬇ Exporter (CSV)
            </a>
          </Card>
        </Section>
      </div>

      <Section title="Statistiques d'usage globales">
        <UsageStats />
      </Section>

      <Notice tone="gray">
        Les statistiques de vol présentées aux instructeurs et administrateurs sont agrégées et ne contiennent aucun nom d&apos;élève.
      </Notice>
    </div>
  );
}
