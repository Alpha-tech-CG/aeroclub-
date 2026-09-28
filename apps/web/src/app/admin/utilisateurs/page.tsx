import { prisma } from "@/lib/prisma";
import { createUserAction } from "@/actions/admin-actions";
import { fmtDate } from "@/lib/format";
import { ROLE_LABEL, USER_STATUS } from "@/lib/labels";
import { Badge, btnPrimary, btnSecondary, Empty, FlashMessage, inputClass, labelClass, PageHeader, Row, Section } from "@/components/ui";
import { SubmitButton } from "@/components/client-ui";
import type { Prisma } from "@prisma/client";

const MESSAGES: Record<string, string> = {
  formulaire_invalide: "Formulaire invalide (email, nom, mot de passe trop court ?).",
  email_existant: "Un compte existe déjà avec cet email.",
  compte_supprime: "Compte supprimé (action journalisée).",
};

type Search = { q?: string; role?: string; statut?: string; depuis?: string; ok?: string; erreur?: string };

export default async function AdminUtilisateursPage({ searchParams }: { searchParams: Promise<Search> }) {
  const sp = await searchParams;
  const q = sp.q?.trim();

  const where: Prisma.UserWhereInput = {
    ...(q ? { OR: [{ name: { contains: q } }, { email: { contains: q } }, { id: { startsWith: q } }, { phone: { contains: q } }] } : {}),
    ...(sp.role ? { role: sp.role as Prisma.EnumRoleFilter["equals"] } : {}),
    ...(sp.statut ? { status: sp.statut as Prisma.EnumUserStatusFilter["equals"] } : {}),
    ...(sp.depuis ? { createdAt: { gte: new Date(`${sp.depuis}T00:00:00+01:00`) } } : {}),
  };
  const users = await prisma.user.findMany({ where, orderBy: { createdAt: "desc" }, take: 200 });

  return (
    <div className="space-y-8">
      <PageHeader title="Comptes" subtitle={`${users.length} compte(s) affiché(s).`} />
      <FlashMessage ok={sp.ok} erreur={sp.erreur} messages={MESSAGES} />

      <form className="flex flex-wrap items-end gap-2 rounded-lg border border-black/10 p-3 text-sm dark:border-white/10" action="/admin/utilisateurs">
        <label className="flex-1 space-y-1">
          <span className="block text-xs">Recherche (nom, email, identifiant, téléphone)</span>
          <input name="q" defaultValue={q} className={inputClass} />
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Rôle</span>
          <select name="role" defaultValue={sp.role ?? ""} className={inputClass}>
            <option value="">Tous</option>
            {Object.entries(ROLE_LABEL).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Statut</span>
          <select name="statut" defaultValue={sp.statut ?? ""} className={inputClass}>
            <option value="">Tous</option>
            {Object.entries(USER_STATUS).map(([k, v]) => (
              <option key={k} value={k}>
                {v.label}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1">
          <span className="block text-xs">Inscrit depuis le</span>
          <input type="date" name="depuis" defaultValue={sp.depuis} className={inputClass} />
        </label>
        <button className={btnSecondary}>Filtrer</button>
      </form>

      {users.length === 0 ? (
        <Empty>Aucun compte ne correspond.</Empty>
      ) : (
        <div className="space-y-2">
          {users.map((u) => (
            <Row key={u.id} href={`/admin/utilisateurs/${u.id}`}>
              <span>
                <strong>{u.name}</strong> <span className="text-xs text-black/50 dark:text-white/50">{u.email}</span>
                <span className="block text-xs text-black/50 dark:text-white/50">
                  {ROLE_LABEL[u.role]} · inscrit le {fmtDate.format(u.createdAt)}
                  {u.lastLoginAt && ` · dernière connexion ${fmtDate.format(u.lastLoginAt)}`}
                </span>
              </span>
              <Badge tone={USER_STATUS[u.status].tone}>{u.anonymizedAt ? "Anonymisé" : USER_STATUS[u.status].label}</Badge>
            </Row>
          ))}
        </div>
      )}

      <Section title="Créer un compte">
        <form action={createUserAction} className="grid max-w-2xl gap-3 rounded-lg border border-black/10 p-4 sm:grid-cols-2 dark:border-white/10">
          <label className="space-y-1">
            <span className={labelClass}>Nom complet</span>
            <input name="name" required className={inputClass} />
          </label>
          <label className="space-y-1">
            <span className={labelClass}>Email</span>
            <input name="email" type="email" required className={inputClass} />
          </label>
          <label className="space-y-1">
            <span className={labelClass}>Mot de passe provisoire</span>
            <input name="password" type="text" required minLength={8} autoComplete="new-password" className={inputClass} />
          </label>
          <label className="space-y-1">
            <span className={labelClass}>Téléphone (facultatif)</span>
            <input name="phone" type="tel" className={inputClass} />
          </label>
          <label className="space-y-1">
            <span className={labelClass}>Rôle</span>
            <select name="role" defaultValue="ELEVE" className={inputClass}>
              {Object.entries(ROLE_LABEL).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </select>
          </label>
          <div className="flex items-end">
            <SubmitButton className={btnPrimary}>Créer le compte</SubmitButton>
          </div>
        </form>
      </Section>
    </div>
  );
}
