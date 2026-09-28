import Link from "next/link";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { prisma } from "@/lib/prisma";
import { activeSessionsByInstance, instanceMetrics, simMode } from "@/lib/orchestrator";
import { fmtDateTime } from "@/lib/format";
import { GPU_STATUS } from "@/lib/labels";
import { Badge, btnSmall, Card, Empty, Notice, PageHeader, Section, Stat } from "@/components/ui";
import SettingsForm from "@/components/SettingsForm";

const CATEGORIES = ["AUTH", "PAIEMENT", "VOL", "ADMIN", "COMPTE", "SYSTEME", "GPU", "SECURITE", "EMAIL"];

function versions() {
  try {
    const pkg = JSON.parse(readFileSync(join(process.cwd(), "package.json"), "utf8"));
    return {
      plateforme: pkg.version as string,
      next: pkg.dependencies?.next as string,
      prisma: pkg.dependencies?.["@prisma/client"] as string,
      react: pkg.dependencies?.react as string,
    };
  } catch {
    return null;
  }
}

export default async function TechniquePage({ searchParams }: { searchParams: Promise<{ categorie?: string; niveau?: string; ok?: string }> }) {
  const { categorie, niveau, ok } = await searchParams;
  const now = new Date().getTime();
  const last24h = new Date(now - 86_400_000);

  const [connected, activeFlights, instances, load, logs24, errors24, logs, stuckFlights, failedPayments, securityEvents] = await Promise.all([
    prisma.activityLog.findMany({ where: { category: "AUTH", action: "connexion", createdAt: { gte: new Date(now - 30 * 60_000) } }, distinct: ["userId"], select: { userId: true } }),
    prisma.flight.count({ where: { status: { in: ["PREPARATION", "EN_COURS"] } } }),
    prisma.gpuInstance.findMany({ orderBy: { name: "asc" } }),
    activeSessionsByInstance(),
    prisma.activityLog.count({ where: { createdAt: { gte: last24h } } }),
    prisma.activityLog.count({ where: { createdAt: { gte: last24h }, level: "ERROR" } }),
    prisma.activityLog.findMany({
      where: { ...(categorie ? { category: categorie } : {}), ...(niveau ? { level: niveau } : {}) },
      orderBy: { createdAt: "desc" },
      take: 100,
      include: { user: { select: { name: true } } },
    }),
    prisma.flight.findMany({ where: { status: "PREPARATION", preparingAt: { lt: new Date(now - 10 * 60_000) } }, include: { user: { select: { name: true } } } }),
    prisma.payment.count({ where: { status: "ECHOUE", createdAt: { gte: last24h } } }),
    prisma.activityLog.findMany({ where: { category: "SECURITE", level: { in: ["WARN", "ERROR"] }, createdAt: { gte: new Date(now - 7 * 86_400_000) } }, orderBy: { createdAt: "desc" }, take: 10 }),
  ]);

  const metrics = instances.map((i) => instanceMetrics(i, load.get(i.id) ?? 0)).filter((m): m is NonNullable<typeof m> => m !== null);
  const avg = (k: "latencyMs" | "fps" | "packetLossPct" | "cpuPct" | "gpuPct" | "memPct") => {
    const values = metrics.map((m) => m[k]).filter((v): v is number => typeof v === "number");
    return values.length ? Math.round((values.reduce((s, v) => s + v, 0) / values.length) * 10) / 10 : "—";
  };
  const simulated = metrics.some((m) => m.simulated);
  const v = versions();
  const alerts = [
    ...instances.filter((i) => i.status === "ERREUR").map((i) => ({ level: "red" as const, text: `Instance GPU ${i.name} en erreur / hors ligne.` })),
    ...stuckFlights.map((f) => ({ level: "red" as const, text: `Session de ${f.user.name} bloquée en préparation depuis plus de 10 min.` })),
    ...(failedPayments > 0 ? [{ level: "amber" as const, text: `${failedPayments} paiement(s) échoué(s) sur 24 h.` }] : []),
    ...securityEvents.map((e) => ({ level: e.level === "ERROR" ? ("red" as const) : ("amber" as const), text: `Sécurité : ${e.action} — ${e.detail ?? ""} (${fmtDateTime.format(e.createdAt)})` })),
  ];

  return (
    <div className="space-y-10">
      <PageHeader title="Supervision technique" />
      {ok && <Notice tone="green">Paramètres de sécurité enregistrés ✔</Notice>}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Stat label="Utilisateurs connectés" value={connected.length} hint="connexions sur 30 min" />
        <Stat label="Sessions de vol actives" value={activeFlights} />
        <Stat label="Instances GPU actives" value={`${instances.filter((i) => i.status === "ACTIVE").length}/${instances.length}`} hint={<Link href="/admin/gpu" className="text-blue-600 hover:underline">Détail</Link>} />
        <Stat label="Taux d'erreur (24 h)" value={logs24 ? `${((errors24 / logs24) * 100).toFixed(1)} %` : "0 %"} hint={`${errors24} erreur(s) / ${logs24} événement(s)`} />
      </div>

      <Section title="Alertes techniques">
        {alerts.length === 0 ? (
          <Notice tone="green">Aucune alerte : instances, sessions, paiements et sécurité nominaux.</Notice>
        ) : (
          <ul className="space-y-1 text-sm">
            {alerts.map((a, i) => (
              <li key={i} className={`rounded-md border px-3 py-2 ${a.level === "red" ? "border-red-500/40 bg-red-500/5" : "border-amber-500/40 bg-amber-500/5"}`}>
                {a.text}
              </li>
            ))}
          </ul>
        )}
      </Section>

      <Section title={`Métriques de performance (moyenne des instances actives${simulated ? " — simulées" : ""})`}>
        {metrics.length === 0 ? (
          <Empty>Aucune instance active : pas de métriques.</Empty>
        ) : (
          <div className="grid gap-4 sm:grid-cols-3 lg:grid-cols-6">
            <Stat label="Latence élève–GPU" value={`${avg("latencyMs")} ms`} hint="objectif < 100 ms" />
            <Stat label="Images/s" value={avg("fps")} hint="objectif ≥ 30" />
            <Stat label="Pertes paquets" value={`${avg("packetLossPct")} %`} />
            <Stat label="CPU" value={`${avg("cpuPct")} %`} />
            <Stat label="GPU" value={`${avg("gpuPct")} %`} />
            <Stat label="Mémoire" value={`${avg("memPct")} %`} />
          </div>
        )}
        <p className="text-xs text-black/50 dark:text-white/50">
          {simMode() === "demo"
            ? "Mode démo : valeurs simulées."
            : "GPU, VRAM et images/s mesurés dans les conteneurs (nvidia-smi, FlightGear). La latence élève–GPU et les pertes de paquets se lisent dans les statistiques WebRTC de Selkies."}
        </p>
      </Section>

      <Section
        title="Journaux (backend, sessions de vol, GPU, sécurité)"
        actions={
          <div className="flex flex-wrap gap-1">
            <Link href="/admin/technique" className={`${btnSmall} ${!categorie && !niveau ? "bg-blue-600 text-white" : ""}`}>
              Tous
            </Link>
            {CATEGORIES.map((c) => (
              <Link key={c} href={`/admin/technique?categorie=${c}`} className={`${btnSmall} ${categorie === c ? "bg-blue-600 text-white" : ""}`}>
                {c}
              </Link>
            ))}
            <Link href="/admin/technique?niveau=ERROR" className={`${btnSmall} ${niveau === "ERROR" ? "bg-red-600 text-white" : ""}`}>
              Erreurs
            </Link>
          </div>
        }
      >
        {logs.length === 0 ? (
          <Empty>Aucun événement.</Empty>
        ) : (
          <div className="max-h-[480px] overflow-auto rounded-lg border border-black/10 dark:border-white/10">
            <table className="w-full min-w-[720px] font-mono text-xs">
              <tbody>
                {logs.map((l) => (
                  <tr key={l.id} className="border-t border-black/5 align-top dark:border-white/5">
                    <td className="whitespace-nowrap px-2 py-1">{fmtDateTime.format(l.createdAt)}</td>
                    <td className="px-2">
                      <Badge tone={l.level === "ERROR" ? "red" : l.level === "WARN" ? "amber" : "gray"}>{l.level}</Badge>
                    </td>
                    <td className="px-2">{l.category}</td>
                    <td className="px-2">{l.action}</td>
                    <td className="px-2">{l.user?.name ?? ""}</td>
                    <td className="px-2">{l.detail}</td>
                    <td className="px-2">{l.ip}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Versions des composants">
          <Card className="space-y-1 text-sm">
            <p>Plateforme (frontend + backend Next.js) : {v?.plateforme ?? "?"}</p>
            <p>Next.js {v?.next} · React {v?.react} · Prisma {v?.prisma}</p>
            <p>Base de données : SQLite (développement) — PostgreSQL prévu en production</p>
            <p>
              Conteneur simulateur : {process.env.SIM_IMAGE ?? "ghcr.io/academie-pilotage/simulateur:latest"} (FlightGear + JSBSim c172p + Selkies-GStreamer) — mode{" "}
              {simMode()}
            </p>
            <p>Instances GPU : {[...new Set(instances.map((i) => i.flavor))].join(", ") || "—"}</p>
            <p>Modèle LLM de l&apos;assistant théorie : {process.env.ANTHROPIC_API_KEY ? "claude-opus-5 (configuré)" : "non configuré (mode extractif)"}</p>
          </Card>
        </Section>
        <Section title="Notifications et rappels">
          <SettingsForm
            section="notifications"
            fields={[
              { key: "rappel24h", label: "Rappel la veille du vol (élève + instructeur, notification et email)", type: "boolean" },
              { key: "rappel1h", label: "Rappel une heure avant le vol", type: "boolean" },
            ]}
          />
          <p className="text-xs text-black/50 dark:text-white/50">
            Emails : {process.env.SMTP_URL ? "SMTP configuré" : "SMTP_URL non configuré (emails tracés dans le journal uniquement)"}. Tâches planifiées : /api/cron
            chaque minute ({process.env.CRON_SECRET ? "clé configurée" : "CRON_SECRET manquant"}).
          </p>
        </Section>
        <Section title="Paramètres de sécurité">
          <SettingsForm
            section="securite"
            fields={[
              { key: "longueurMinMotDePasse", label: "Longueur minimale des mots de passe", type: "number", help: "8 caractères minimum imposés." },
              { key: "dureeSessionH", label: "Durée des sessions de connexion", type: "number", suffix: "heures", help: "S'applique aux prochaines connexions." },
              { key: "ipAutoriseesAdmin", label: "Adresses IP autorisées pour les comptes administrateurs", type: "text", placeholder: "Vide = pas de restriction. Ex. : 41.202.1.10, 41.202.1.11", help: "Attention à ne pas vous bloquer : votre IP actuelle doit figurer dans la liste." },
            ]}
          />
        </Section>
      </div>

      {instances.length > 0 && (
        <p className="text-xs text-black/50 dark:text-white/50">
          État GPU : {instances.map((i) => `${i.name} ${GPU_STATUS[i.status]?.label ?? i.status}`).join(" · ")}
        </p>
      )}
    </div>
  );
}
