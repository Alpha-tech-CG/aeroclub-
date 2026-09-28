import { getCurrentUser } from "@/lib/auth";
import { prisma } from "@/lib/prisma";

/** Téléchargement de la fiche pédagogique au format texte (lisible hors ligne, léger en 3G). */
export async function GET(_request: Request, { params }: { params: Promise<{ slug: string }> }) {
  const user = await getCurrentUser();
  if (!user) return new Response("Non authentifié", { status: 401 });
  const { slug } = await params;
  const mod = await prisma.module.findUnique({ where: { slug } });
  if (!mod || mod.archived || !mod.fiche) return new Response("Fiche introuvable", { status: 404 });

  const text =
    `${mod.title}\n${"=".repeat(mod.title.length)}\n\n` +
    (mod.objective ? `Objectif : ${mod.objective}\n\n` : "") +
    `${mod.fiche.replace(/\*\*/g, "")}\n\n` +
    "— Académie de Pilotage Virtuelle (préparation au pilotage, pas une formation certifiée)\n";
  return new Response(text, {
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
      "Content-Disposition": `attachment; filename="fiche-${slug}.txt"`,
    },
  });
}
