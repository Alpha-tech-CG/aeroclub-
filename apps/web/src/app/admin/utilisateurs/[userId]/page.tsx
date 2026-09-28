import { notFound } from "next/navigation";
import { prisma } from "@/lib/prisma";
import { addCreditAction, anonymizeUserAction, deleteUserAction, updateUserAction } from "@/actions/admin-actions";
import { creditBalance } from "@/lib/booking-rules";
import { fmtDate, fmtDateTime, formatMoney } from "@/lib/format";
import { ROLE_LABEL, USER_STATUS } from "@/lib/labels";
import { Badge, btnDanger, btnPrimary, btnSecondary, Card, Empty, FlashMessage, inputClass, labelClass, Notice, PageHeader, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import ResetPasswordForm from "@/components/ResetPasswordForm";

const MESSAGES: Record<string, string> = {
  compte_cree: "Compte créé.",
  compte_mis_a_jour: "Compte mis à jour (modification journalisée).",
  formulaire_invalide: "Formulaire invalide.",
  email_existant: "Cet email est déjà utilisé par un autre compte.",
  auto_retrogradation: "Vous ne pouvez pas retirer vos propres droits d'administrateur ni suspendre votre compte.",
  auto_suppression: "Vous ne pouvez pas supprimer ou anonymiser votre propre compte.",
  confirmation_incorrecte: "Pour supprimer, saisissez exactement l'email du compte.",
  donnees_anonymisees: "Données personnelles effacées ; les données de vol et comptables sont conservées de façon anonyme.",
  avoir_enregistre: "Avoir enregistré.",
};

export default async function AdminUserPage({
  params,
  searchParams,
}: {
  params: Promise<{ userId: string }>;
  searchParams: Promise<{ ok?: string; erreur?: string }>;
}) {
  const { userId } = await params;
  const { ok, erreur } = await searchParams;
  const user = await prisma.user.findUnique({
    where: { id: userId },
    include: { _count: { select: { bookings: true, flights: true, quizAttempts: true, notifications: true } } },
  });
  if (!user) notFound();

  const [instructors, logs, notes, credit] = await Promise.all([
    prisma.user.findMany({ where: { role: "INSTRUCTEUR", status: "ACTIF" }, orderBy: { name: "asc" } }),
    prisma.activityLog.findMany({ where: { OR: [{ userId }, { actorId: userId }] }, orderBy: { createdAt: "desc" }, take: 50 }),
    prisma.studentNote.findMany({ where: { studentId: userId }, orderBy: { createdAt: "desc" }, include: { author: { select: { name: true } } } }),
    creditBalance(userId),
  ]);
  const back = `/admin/utilisateurs/${userId}`;

  return (
    <div className="space-y-10">
      <PageHeader
        title={user.name}
        back={{ href: "/admin/utilisateurs", label: "Comptes" }}
        subtitle={`${ROLE_LABEL[user.role]} · id ${user.id} · inscrit le ${fmtDate.format(user.createdAt)}${user.lastLoginAt ? ` · dernière connexion ${fmtDateTime.format(user.lastLoginAt)}` : ""}`}
        actions={<Badge tone={USER_STATUS[user.status].tone}>{user.anonymizedAt ? "Anonymisé" : USER_STATUS[user.status].label}</Badge>}
      />
      <FlashMessage ok={ok} erreur={erreur} messages={MESSAGES} />

      <div className="grid gap-8 lg:grid-cols-2">
        <Section title="Informations, rôle et statut">
          <form action={updateUserAction} className="space-y-3 rounded-lg border border-black/10 p-4 dark:border-white/10">
            <input type="hidden" name="userId" value={user.id} />
            <label className="block space-y-1">
              <span className={labelClass}>Nom complet</span>
              <input name="name" defaultValue={user.name} required className={inputClass} />
            </label>
            <label className="block space-y-1">
              <span className={labelClass}>Email</span>
              <input name="email" type="email" defaultValue={user.email} required className={inputClass} />
            </label>
            <label className="block space-y-1">
              <span className={labelClass}>Téléphone</span>
              <input name="phone" type="tel" defaultValue={user.phone ?? ""} className={inputClass} />
            </label>
            <div className="grid grid-cols-2 gap-2">
              <label className="space-y-1">
                <span className={labelClass}>Rôle</span>
                <select name="role" defaultValue={user.role} className={inputClass}>
                  {Object.entries(ROLE_LABEL).map(([k, v]) => (
                    <option key={k} value={k}>
                      {v}
                    </option>
                  ))}
                </select>
              </label>
              <label className="space-y-1">
                <span className={labelClass}>Statut</span>
                <select name="status" defaultValue={user.status} className={inputClass}>
                  {Object.entries(USER_STATUS).map(([k, v]) => (
                    <option key={k} value={k}>
                      {v.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            {user.role === "ELEVE" && (
              <label className="block space-y-1">
                <span className={labelClass}>Instructeur référent</span>
                <select name="assignedInstructorId" defaultValue={user.assignedInstructorId ?? ""} className={inputClass}>
                  <option value="">— Aucun —</option>
                  {instructors.map((i) => (
                    <option key={i.id} value={i.id}>
                      {i.name}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <SubmitButton className={btnPrimary}>Enregistrer</SubmitButton>
          </form>
        </Section>

        <div className="space-y-8">
          <Section title="Sécurité">
            <Card className="space-y-3">
              <ResetPasswordForm userId={user.id} />
            </Card>
          </Section>

          {user.role === "ELEVE" && (
            <Section title="Avoir">
              <Card className="space-y-2 text-sm">
                <p>
                  Solde : <strong>{formatMoney(credit)}</strong>
                </p>
                <form action={addCreditAction} className="flex flex-wrap gap-2">
                  <input type="hidden" name="userId" value={user.id} />
                  <input type="hidden" name="back" value={back} />
                  <input name="amount" type="number" step="1" required placeholder="Montant FCFA (négatif = retrait)" className={`${inputClass} w-48`} />
                  <input name="reason" required placeholder="Motif" className={`${inputClass} flex-1`} />
                  <SubmitButton className={btnSecondary}>Ajouter</SubmitButton>
                </form>
              </Card>
            </Section>
          )}

          <Section title="Données personnelles (RGPD)">
            <Card className="space-y-3 text-sm">
              <p>
                Données stockées : identité (nom, email, téléphone), {user._count.bookings} réservation(s), {user._count.flights} vol(s) avec
                télémétrie, {user._count.quizAttempts} tentative(s) de QCM, {user._count.notifications} notification(s), journal de connexion (IP).
              </p>
              <div className="flex flex-wrap gap-2">
                <a href={`/admin/utilisateurs/${user.id}/export`} className={btnSecondary}>
                  Exporter (JSON)
                </a>
                {!user.anonymizedAt && (
                  <form action={anonymizeUserAction}>
                    <input type="hidden" name="userId" value={user.id} />
                    <SubmitButton className={btnSecondary} confirm="Effacer définitivement les données personnelles de ce compte (nom, email, téléphone, notes) ? Les vols et paiements seront conservés anonymement.">
                      Effacer les données personnelles
                    </SubmitButton>
                  </form>
                )}
              </div>
            </Card>
          </Section>
        </div>
      </div>

      {notes.length > 0 && (
        <Section title="Notes internes et signalements des instructeurs">
          <ul className="space-y-2 text-sm">
            {notes.map((n) => (
              <li key={n.id} className={`rounded-md border p-3 ${n.kind === "SIGNALEMENT" ? "border-red-500/40 bg-red-500/5" : "border-black/10 dark:border-white/10"}`}>
                <p className="text-xs text-black/50 dark:text-white/50">
                  {n.kind === "SIGNALEMENT" ? `Signalement ${n.severity}` : "Note"} · {n.author?.name} · {fmtDateTime.format(n.createdAt)}
                </p>
                <p className="whitespace-pre-line">{n.content}</p>
              </li>
            ))}
          </ul>
        </Section>
      )}

      <Section title="Journal d'activité (connexions et actions sensibles)">
        {logs.length === 0 ? (
          <Empty>Aucune activité journalisée.</Empty>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[640px] text-sm">
              <thead className="text-left text-xs uppercase text-black/50 dark:text-white/50">
                <tr>
                  <th className="py-2">Date</th>
                  <th>Catégorie</th>
                  <th>Action</th>
                  <th>Détail</th>
                  <th>IP</th>
                </tr>
              </thead>
              <tbody>
                {logs.map((l) => (
                  <tr key={l.id} className="border-t border-black/10 align-top dark:border-white/10">
                    <td className="whitespace-nowrap py-1.5">{fmtDateTime.format(l.createdAt)}</td>
                    <td>
                      <Badge tone={l.level === "ERROR" ? "red" : l.level === "WARN" ? "amber" : "gray"}>{l.category}</Badge>
                    </td>
                    <td>
                      {l.action}
                      {l.actorId && l.actorId !== userId && <span className="block text-xs opacity-60">par un administrateur / instructeur</span>}
                    </td>
                    <td className="text-xs">{l.detail}</td>
                    <td className="font-mono text-xs">{l.ip ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Section>

      <Section title="Zone dangereuse">
        <Notice tone="red">
          <form action={deleteUserAction} className="flex flex-wrap items-end gap-2">
            <input type="hidden" name="userId" value={user.id} />
            <label className="flex-1 space-y-1">
              <span className="block text-xs">
                Supprimer définitivement le compte et toutes ses données (réservations, vols, paiements). Préférez « Suspendre » ou « Effacer les
                données personnelles ». Tapez l&apos;email du compte pour confirmer :
              </span>
              <input name="confirmEmail" placeholder={user.email} className={inputClass} />
            </label>
            <SubmitButton className={btnDanger} confirm="Cette suppression est irréversible. Continuer ?">
              Supprimer le compte
            </SubmitButton>
          </form>
        </Notice>
      </Section>
    </div>
  );
}
