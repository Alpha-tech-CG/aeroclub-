import Link from "next/link";
import { getCurrentUser, homeForRole } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { logoutAction } from "@/actions/auth-actions";

const ROLE_LABEL = { ELEVE: "Élève", INSTRUCTEUR: "Instructeur", ADMIN: "Admin" } as const;

export default async function NavBar() {
  const user = await getCurrentUser();
  const unread = user ? await prisma.notification.count({ where: { userId: user.id, readAt: null } }) : 0;

  return (
    <header className="border-b border-black/10 dark:border-white/10 print:hidden">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-2 px-4 py-3">
        <Link href="/" className="font-semibold tracking-tight">
          Académie de Pilotage Virtuelle
        </Link>
        <nav className="flex flex-wrap items-center gap-3 text-sm">
          {user ? (
            <>
              <Link href={homeForRole(user.role)} className="hover:underline">
                Mon espace
              </Link>
              <Link href="/notifications" className="relative hover:underline" aria-label={`Notifications (${unread} non lue(s))`}>
                🔔
                {unread > 0 && (
                  <span className="absolute -right-2.5 -top-1.5 rounded-full bg-red-600 px-1.5 text-[10px] font-semibold text-white">
                    {unread > 99 ? "99+" : unread}
                  </span>
                )}
              </Link>
              <span className="text-black/50 dark:text-white/50">
                {user.name} · {ROLE_LABEL[user.role]}
              </span>
              <form action={logoutAction}>
                <button
                  type="submit"
                  className="rounded-md border border-black/10 px-3 py-1 hover:bg-black/5 dark:border-white/10 dark:hover:bg-white/10"
                >
                  Déconnexion
                </button>
              </form>
            </>
          ) : (
            <>
              <Link href="/connexion" className="hover:underline">
                Connexion
              </Link>
              <Link href="/inscription" className="rounded-md bg-blue-600 px-3 py-1 text-white hover:bg-blue-700">
                Créer un compte
              </Link>
            </>
          )}
        </nav>
      </div>
    </header>
  );
}
