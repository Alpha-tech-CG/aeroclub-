import Link from "next/link";
import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";
import { fmtDate } from "@/lib/format";
import { USER_STATUS } from "@/lib/labels";
import { Badge, btnSecondary, btnSmall, Empty, inputClass, PageHeader, Row } from "@/components/ui";

export default async function ElevesPage({ searchParams }: { searchParams: Promise<{ q?: string; tous?: string }> }) {
  const me = (await getCurrentUser())!;
  const { q = "", tous } = await searchParams;
  const all = tous === "1";
  const query = q.trim();

  const students = await prisma.user.findMany({
    where: {
      role: "ELEVE",
      anonymizedAt: null,
      ...(all || query ? {} : { assignedInstructorId: me.id }),
      ...(query
        ? { OR: [{ name: { contains: query } }, { email: { contains: query } }, { id: { startsWith: query } }, { phone: { contains: query } }] }
        : {}),
    },
    include: {
      _count: { select: { flights: { where: { status: "TERMINE" } } } },
      progressionSteps: { where: { status: { in: ["FAIT", "VALIDE_INSTRUCTEUR"] } }, select: { id: true } },
      assignedInstructor: { select: { name: true } },
    },
    orderBy: { name: "asc" },
    take: 100,
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title={all || query ? "Tous les élèves" : "Mes élèves"}
        subtitle="Recherche par nom, prénom, email, téléphone ou identifiant."
        actions={
          <Link href={all ? "/instructeur/eleves" : "/instructeur/eleves?tous=1"} className={btnSmall}>
            {all ? "Voir seulement mes élèves" : "Voir tous les élèves"}
          </Link>
        }
      />
      <form className="flex gap-2" action="/instructeur/eleves">
        {all && <input type="hidden" name="tous" value="1" />}
        <input name="q" defaultValue={query} placeholder="Rechercher un élève…" className={inputClass} />
        <button className={btnSecondary}>Rechercher</button>
      </form>

      {students.length === 0 ? (
        <Empty>{all || query ? "Aucun élève trouvé." : "Aucun élève ne vous est assigné (l'administrateur gère les affectations). Consultez « tous les élèves »."}</Empty>
      ) : (
        <div className="space-y-2">
          {students.map((s) => (
            <Row key={s.id} href={`/instructeur/eleves/${s.id}`}>
              <span>
                <strong>{s.name}</strong> <span className="text-xs text-black/50 dark:text-white/50">{s.email}</span>
                <span className="block text-xs text-black/50 dark:text-white/50">
                  Inscrit(e) le {fmtDate.format(s.createdAt)} · {s._count.flights} vol(s) · {s.progressionSteps.length} module(s) réussi(s)
                  {s.assignedInstructor && ` · référent : ${s.assignedInstructor.name}`}
                </span>
              </span>
              <Badge tone={USER_STATUS[s.status].tone}>{USER_STATUS[s.status].label}</Badge>
            </Row>
          ))}
        </div>
      )}
    </div>
  );
}
