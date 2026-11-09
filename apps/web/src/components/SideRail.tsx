"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useState } from "react";
import Icon from "@/components/Icon";
import type { Role } from "@prisma/client";
import type { NavLink } from "@/lib/navigation";

function isCurrentPage(pathname: string, href: string, links: NavLink[]) {
  const activeHref = links
    .filter((link) => pathname === link.href || pathname.startsWith(`${link.href}/`))
    .sort((a, b) => b.href.length - a.href.length)[0]?.href;
  return activeHref === href;
}

function Rail({
  links,
  userName,
  onNavigate,
  expanded = false,
}: {
  links: NavLink[];
  userName: string;
  onNavigate?: () => void;
  expanded?: boolean;
}) {
  const pathname = usePathname();
  const initials = userName
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((part) => part[0])
    .join("")
    .toUpperCase();

  return (
    <div className={`flex h-full flex-col border-r border-[#282f38] bg-[#1a1e24] py-3 ${expanded ? "w-64 px-3" : "w-[68px] items-center"}`}>
      <Link
        href={links[0]?.href ?? "/"}
        onClick={onNavigate}
        title="APV Flight Academy"
        aria-label="APV Flight Academy — tableau de bord"
        className={`mb-4 flex h-10 shrink-0 items-center justify-center rounded-lg bg-[#00d0bf] font-bold text-[#06231f] ${expanded ? "w-full gap-2 text-sm" : "w-10 text-xs"}`}
      >
        <span className="font-black">APV</span>
        {expanded && <span>Flight Academy</span>}
      </Link>

      <nav aria-label="Navigation principale" className={`flex flex-1 flex-col gap-1 overflow-y-auto ${expanded ? "w-full" : "items-center"}`}>
        {links.map((link) => {
          const active = isCurrentPage(pathname, link.href, links);
          return (
            <Link
              key={link.href}
              href={link.href}
              title={expanded ? undefined : link.label}
              aria-label={link.label}
              aria-current={active ? "page" : undefined}
              onClick={onNavigate}
              className={`relative flex h-11 shrink-0 items-center rounded-lg transition-colors ${
                expanded ? "w-full gap-3 px-3 text-sm" : "w-11 justify-center"
              } ${
                active ? "bg-teal-400/10 text-teal-300" : "text-slate-400 hover:bg-[#222830] hover:text-slate-100"
              }`}
            >
              {active && <span className={`absolute h-6 w-0.5 rounded-r bg-[#00d0bf] ${expanded ? "left-0" : "-left-[10px]"}`} />}
              <Icon name={link.icon} size={20} />
              {expanded && <span>{link.label}</span>}
            </Link>
          );
        })}
      </nav>
      <div
        role="img"
        title={userName}
        aria-label={`Profil de ${userName}`}
        className={`mt-2 flex shrink-0 items-center justify-center rounded-full border-2 border-[#282f38] bg-[#222830] font-semibold text-slate-200 ${
          expanded ? "size-10 self-center text-xs" : "size-[38px] text-[11px]"
        }`}
      >
        {initials || "APV"}
      </div>
    </div>
  );
}

export function SideRail({ links, userName }: { links: NavLink[]; userName: string }) {
  const [openMobile, setOpenMobile] = useState(false);

  return (
    <>
      <aside className="fixed inset-y-0 left-0 z-30 hidden lg:block">
        <Rail links={links} userName={userName} />
      </aside>

      <button
        type="button"
        onClick={() => setOpenMobile(true)}
        aria-label="Ouvrir le menu"
        aria-expanded={openMobile}
        className="fixed left-3 top-3 z-40 flex size-10 items-center justify-center rounded-lg border border-[#282f38] bg-[#1a1e24] text-slate-200 lg:hidden"
      >
        <span className="flex flex-col gap-1" aria-hidden>
          <span className="h-0.5 w-4 rounded bg-current" />
          <span className="h-0.5 w-4 rounded bg-current" />
          <span className="h-0.5 w-4 rounded bg-current" />
        </span>
      </button>

      {openMobile && (
        <div className="fixed inset-0 z-50 lg:hidden" onClick={() => setOpenMobile(false)}>
          <div className="absolute inset-0 bg-black/60" />
          <div className="absolute inset-y-0 left-0" onClick={(event) => event.stopPropagation()}>
            <Rail links={links} userName={userName} onNavigate={() => setOpenMobile(false)} expanded />
          </div>
          <button
            type="button"
            onClick={() => setOpenMobile(false)}
            aria-label="Fermer le menu"
            className="absolute right-4 top-4 flex size-10 items-center justify-center rounded-lg border border-[#282f38] bg-[#1a1e24] text-slate-200"
          >
            ×
          </button>
        </div>
      )}
    </>
  );
}

export function CurrentSection({ links, role }: { links: NavLink[]; role: Role }) {
  const pathname = usePathname();
  const active = links
    .filter((link) => pathname === link.href || pathname.startsWith(`${link.href}/`))
    .sort((a, b) => b.href.length - a.href.length)[0];
  const roleLabel = { ELEVE: "Espace élève", INSTRUCTEUR: "Espace instructeur", ADMIN: "Administration" }[role];

  return (
    <div className="min-w-0">
      <p className="truncate text-sm font-medium text-slate-100">{active?.label ?? roleLabel}</p>
      <p className="hidden text-xs text-slate-500 sm:block">{roleLabel}</p>
    </div>
  );
}
