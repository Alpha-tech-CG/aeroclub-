import Link from "next/link";
import { prisma } from "@/lib/prisma";
import { addCreditAction } from "@/actions/admin-actions";
import { financialReport, paymentWhere, type PaymentFilters } from "@/lib/finance";
import { fmtDateTime, formatMoney } from "@/lib/format";
import { PAYMENT_STATUS } from "@/lib/labels";
import { PAYMENT_METHODS } from "@/lib/referentiel";
import { Badge, btnSecondary, btnSmall, Card, Empty, FlashMessage, inputClass, PageHeader, Section, Stat } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import SettingsForm from "@/components/SettingsForm";

const MESSAGES: Record<string, string> = {
  parametres_enregistres: "Paramètres de paiement enregistrés ✔",
  avoir_enregistre: "Avoir enregistré ✔",
  formulaire_invalide: "Formulaire invalide.",
};

export default async function AdminPaiementsPage({ searchParams }: { searchParams: Promise<PaymentFilters & { ok?: string; erreur?: string }> }) {
  const sp = await searchParams;
  const filters: PaymentFilters = { q: sp.q, du: sp.du, au: sp.au, statut: sp.statut, methode: sp.methode, min: sp.min, max: sp.max, grain: sp.grain };
  const [payments, report, students] = await Promise.all([
    prisma.payment.findMany({
      where: paymentWhere(filters),
      include: { booking: { include: { user: true, slot: true } } },
      orderBy: { createdAt: "desc" },
      take: 200,
    }),
    financialReport(filters),
    prisma.user.findMany({ where: { role: "ELEVE", anonymizedAt: null }, orderBy: { name: "asc" }, select: { id: true, name: true } }),
  ]);
  const exportQs = new URLSearchParams(Object.entries(filters).filter(([, v]) => v) as Array<[string, string]>).toString();

  return (
    <div className="space-y-10">
      <PageHeader title="Paiements" subtitle="Transactions, remboursements, avoirs et rapports financiers." />
      <FlashMessage ok={sp.ok} erreur={sp.erreur} messages={MESSAGES} />

      <form className="flex flex-wrap items-end gap-2 rounded-lg border border-black/10 p-3 text-sm dark:border-white/10" action="/admin/paiements">
        <label className="flex-1 space-y-1">
          <span className="block text-xs">Élève ou référence</span>
          <input name="q" defaultValue={sp.q} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Du</span>
          <input type="date" name="du" defaultValue={sp.du} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Au</span>
          <input type="date" name="au" defaultValue={sp.au} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Statut</span>
          <select name="statut" defaultValue={sp.statut ?? ""} className={inputClass}>
            <option value="">Tous</option>
            {Object.entries(PAYMENT_STATUS).map(([k, v]) => (
              <option key={k} value={k}>
                {v.label}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Méthode</span>
          <select name="methode" defaultValue={sp.methode ?? ""} className={inputClass}>
            <option value="">Toutes</option>
            {Object.entries(PAYMENT_METHODS).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Montant min / max</span>
          <span className="flex gap-1">
            <input name="min" type="number" defaultValue={sp.min} className={`${inputClass} w-24`} />
            <input name="max" type="number" defaultValue={sp.max} className={`${inputClass} w-24`} />
          </span>
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Rapport par</span>
          <select name="grain" defaultValue={sp.grain ?? "mois"} className={inputClass}>
            <option value="jour">Jour</option>
            <option value="semaine">Semaine</option>
            <option value="mois">Mois</option>
          </select>
        </label>
        <button className={btnSecondary}>Filtrer</button>
      </form>

      <Section
        title="Rapport financier (sélection courante)"
        actions={
          <span className="flex flex-wrap gap-1">
            <a href={`/admin/paiements/rapport?${exportQs}`} className={btnSmall}>
              ⬇ Rapport financier (CSV)
            </a>
            <a href={`/admin/paiements/export?${exportQs}`} className={btnSmall}>
              ⬇ Transactions (CSV)
            </a>
          </span>
        }
      >
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          <Stat label="Chiffre d'affaires" value={formatMoney(report.revenueCents)} hint={`${report.count} transaction(s), ${report.failed} échec(s)`} />
          <Stat label="Remboursements" value={formatMoney(report.refundedCents)} />
          <Stat label="Net" value={formatMoney(report.netCents)} />
          <Stat label="Avoirs" value={formatMoney(report.creditsGrantedCents)} hint={`accordés · ${formatMoney(report.creditsUsedCents)} utilisés`} />
        </div>
        <div className="grid gap-4 md:grid-cols-3">
          <Card className="text-sm">
            <p className="mb-1 font-medium">Revenus par méthode</p>
            {report.byMethod.length === 0 ? <Empty>—</Empty> : report.byMethod.map(([m, v]) => <p key={m}>{PAYMENT_METHODS[m] ?? m} : {formatMoney(v)}</p>)}
          </Card>
          <Card className="text-sm">
            <p className="mb-1 font-medium">Heures de vol vendues par type</p>
            {report.byType.length === 0 ? (
              <Empty>—</Empty>
            ) : (
              report.byType.map(([t, v]) => (
                <p key={t}>
                  {t} : {v.hours.toFixed(1)} h · {formatMoney(v.amount)}
                </p>
              ))
            )}
          </Card>
          <Card className="text-sm">
            <p className="mb-1 font-medium">Chiffre d&apos;affaires par {report.grain}</p>
            {report.byPeriod.length === 0 ? (
              <Empty>—</Empty>
            ) : (
              report.byPeriod.map(([m, v]) => (
                <p key={m}>
                  {m} : {formatMoney(v.revenue)} · {v.hours.toFixed(1)} h{v.refunded > 0 && ` · remb. ${formatMoney(v.refunded)}`}
                </p>
              ))
            )}
          </Card>
        </div>
      </Section>

      <Section title={`Transactions (${payments.length})`}>
        {payments.length === 0 ? (
          <Empty>Aucune transaction.</Empty>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[720px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Date</th>
                  <th>Élève</th>
                  <th>Méthode</th>
                  <th>Référence</th>
                  <th>Statut</th>
                  <th className="text-right">Montant</th>
                </tr>
              </thead>
              <tbody>
                {payments.map((p) => (
                  <tr key={p.id} className="border-t border-black/10 dark:border-white/10">
                    <td className="py-2">
                      <Link href={`/admin/paiements/${p.id}`} className="text-blue-600 hover:underline">
                        {fmtDateTime.format(p.createdAt)}
                      </Link>
                    </td>
                    <td>{p.booking.user.name}</td>
                    <td>{PAYMENT_METHODS[p.provider] ?? p.provider}</td>
                    <td className="font-mono text-xs">{p.reference}</td>
                    <td>
                      <Badge tone={PAYMENT_STATUS[p.status].tone}>{PAYMENT_STATUS[p.status].label}</Badge>
                    </td>
                    <td className="text-right tabular-nums">{formatMoney(p.amountCents, p.currency)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Section>

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Méthodes de paiement et devises">
          <SettingsForm
            section="paiement"
            fields={[
              { key: "methodes", label: "Méthodes proposées aux élèves", type: "map-boolean", itemLabels: { MTN_MOMO: "MTN Mobile Money", AIRTEL_MONEY: "Airtel Money", CARTE: "Carte bancaire" } },
              { key: "devises", label: "Devises acceptées (séparées par des virgules)", type: "list", help: "Ex. : XAF, EUR" },
              { key: "deviseParDefaut", label: "Devise par défaut", type: "select", options: [["XAF", "FCFA (XAF)"], ["EUR", "Euro (EUR)"]] },
            ]}
          />
        </Section>
        <Section title="Ajouter un avoir sur un compte">
          <form action={addCreditAction} className="space-y-2 rounded-lg border border-black/10 p-4 text-sm dark:border-white/10">
            <select name="userId" required className={inputClass}>
              <option value="">— Élève —</option>
              {students.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
            <input name="amount" type="number" required placeholder="Montant en FCFA" className={inputClass} />
            <input name="reason" required placeholder="Motif (obligatoire)" className={inputClass} />
            <SubmitButton className={btnSecondary}>Créditer</SubmitButton>
          </form>
        </Section>
      </div>
    </div>
  );
}
