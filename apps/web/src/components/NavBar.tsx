import Link from "next/link";
import type { User } from "@prisma/client";
import { logoutAction } from "@/actions/auth-actions";
import Icon from "@/components/Icon";
import { SideRail, CurrentSection } from "@/components/SideRail";
import { NAV } from "@/lib/navigation";
import { fmtTime, fmtDayHeader, localDayKey } from "@/lib/format";
import { prisma } from "@/lib/prisma";

/** Prochaine séance de vol de l'utilisateur : sa réservation ou son créneau instructeur. */
async function nextSession(userId: string, role: User["role"]) {
  const now = new Date();
  if (role === "ELEVE") {
    const booking = await prisma.booking.findFirst({
      where: { userId, status: "PAYE", slot: { endsAt: { gt: now } } },
      include: { slot: true },
      orderBy: { slot: { startsAt: "asc" } },
    });
    return booking?.slot.startsAt ?? null;
  }
  if (role === "INSTRUCTEUR") {
    const slot = await prisma.slot.findFirst({
      where: { instructorId: userId, status: "RESERVE", endsAt: { gt: now } },
      orderBy: { startsAt: "asc" },
    });
    return slot?.startsAt ?? null;
  }
  return null;
}

export default async function NavBar({ user }: { user: User | null }) {
  if (!user) {
    return (
      <header className="sticky top-0 z-40 border-b border-[#282f38] bg-[#12151a]/95 px-4 backdrop-blur print:hidden">
        <div className="mx-auto flex min-h-16 max-w-6xl items-center justify-between gap-4">
          <Link href="/" className="flex items-center gap-2.5">
            <span className="flex size-9 items-center justify-center rounded-lg bg-[#00d0bf] text-xs font-black text-[#06231f]">APV</span>
            <span className="text-sm font-semibold text-white">Flight Academy</span>
          </Link>
          <div className="flex items-center gap-2">
            <Link href="/connexion" className="rounded-md px-3 py-2 text-sm text-slate-300 hover:text-white">
              Connexion
            </Link>
            <Link href="/inscription" className="rounded-lg bg-[#00d0bf] px-3.5 py-2.5 text-sm font-semibold text-[#06231f] transition-colors hover:bg-[#00b8a8]">
              Créer un compte
            </Link>
          </div>
        </div>
      </header>
    );
  }

  const nav = NAV[user.role];
  const [unread, session] = await Promise.all([
    prisma.notification.count({ where: { userId: user.id, readAt: null } }),
    nextSession(user.id, user.role),
  ]);
  const sessionLabel =
    session && (localDayKey(session) === localDayKey(new Date()) ? `Séance à ${fmtTime.format(session)}` : `Séance ${fmtDayHeader.format(session)} · ${fmtTime.format(session)}`);

  return (
    <>
      <SideRail links={nav.links} userName={user.name} />
      <header className="sticky top-0 z-20 border-b border-[#282f38] bg-[#12151a]/90 px-4 backdrop-blur print:hidden lg:ml-[68px]">
        <div className="mx-auto flex min-h-16 max-w-[1600px] items-center gap-3 pl-12 sm:gap-4 lg:pl-2">
          <CurrentSection links={nav.links} role={user.role} />

          <div className="ml-auto flex shrink-0 items-center gap-1 sm:gap-2">
            {sessionLabel && user.role !== "ELEVE" && (
              <Link
                href="/instructeur/planning"
                className="hidden items-center gap-2 rounded-lg px-2.5 py-2 text-xs text-slate-400 transition-colors hover:bg-[#1a1e24] hover:text-slate-200 xl:flex"
              >
                <Icon name="clock-circle-bold" size={15} className="text-teal-300" />
                {sessionLabel}
              </Link>
            )}
            <Link
              href="/notifications"
              className="relative flex size-9 items-center justify-center rounded-lg text-slate-400 transition-colors hover:bg-[#1a1e24] hover:text-white"
              aria-label={`Notifications (${unread} non lue(s))`}
            >
              <Icon name="bell-bold" size={18} />
              {unread > 0 && (
                <span className="absolute right-0.5 top-0.5 min-w-4 rounded-full bg-red-500 px-1 text-center font-sans text-[9px] font-semibold leading-4 text-white">
                  {unread > 99 ? "99+" : unread}
                </span>
              )}
            </Link>
            <div className="flex min-w-0 items-center gap-2">
              <span
                role="img"
                title={user.name}
                aria-label={`Profil de ${user.name}`}
                className="flex size-8 shrink-0 items-center justify-center rounded-full bg-[#222830] text-[10px] font-semibold text-slate-200"
              >
                {user.name
                  .trim()
                  .split(/\s+/)
                  .slice(0, 2)
                  .map((part) => part[0])
                  .join("")
                  .toUpperCase()}
              </span>
              <span className="hidden max-w-40 truncate text-sm text-slate-300 sm:inline">{user.name}</span>
            </div>
            {user.role !== "ELEVE" && (
              <Link
                href={nav.cta.href}
                className="hidden items-center gap-2 rounded-lg bg-[#00d0bf] px-3.5 py-2.5 text-sm font-semibold text-[#06231f] transition-colors hover:bg-[#00b8a8] sm:inline-flex"
              >
                <Icon name={nav.cta.icon} size={16} />
                {nav.cta.label}
              </Link>
            )}
            <form action={logoutAction}>
              <button type="submit" className="rounded-md px-2.5 py-2 text-xs font-medium text-slate-400 transition-colors hover:bg-[#1a1e24] hover:text-white">
                Quitter
              </button>
            </form>
          </div>
        </div>
      </header>
    </>
  );
}
