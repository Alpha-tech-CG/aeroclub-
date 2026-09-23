import { prisma } from "@/lib/prisma";
import { setUserRoleAction } from "@/actions/admin-actions";

const ROLES = ["ELEVE", "INSTRUCTEUR", "ADMIN"] as const;

export default async function AdminUtilisateursPage() {
  const users = await prisma.user.findMany({ orderBy: { createdAt: "asc" } });

  return (
    <div className="space-y-4">
      <h1 className="text-2xl font-bold">Utilisateurs</h1>
      <div className="space-y-2">
        {users.map((u) => (
          <div
            key={u.id}
            className="flex items-center justify-between rounded-md border border-black/10 px-4 py-3 text-sm dark:border-white/10"
          >
            <div>
              <p className="font-medium">{u.name}</p>
              <p className="text-xs text-black/50 dark:text-white/50">{u.email}</p>
            </div>
            <form action={setUserRoleAction} className="flex items-center gap-2">
              <input type="hidden" name="userId" value={u.id} />
              <select
                name="role"
                defaultValue={u.role}
                className="rounded-md border border-black/10 bg-transparent px-2 py-1 text-xs dark:border-white/10"
              >
                {ROLES.map((r) => (
                  <option key={r} value={r}>
                    {r}
                  </option>
                ))}
              </select>
              <button
                type="submit"
                className="rounded-md border border-black/10 px-3 py-1 text-xs hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
              >
                Mettre à jour
              </button>
            </form>
          </div>
        ))}
      </div>
    </div>
  );
}
