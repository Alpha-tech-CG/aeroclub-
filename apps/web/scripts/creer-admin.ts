// Crée (ou réactive) un compte administrateur — à utiliser en production à la place des comptes de démo.
// Usage : ADMIN_PASSWORD='…' npm run admin:creer -- admin@academie-pilotage.cg "Prénom Nom"
// Le mot de passe est lu dans l'environnement (jamais en argument, pour ne pas finir dans l'historique du shell).
import bcrypt from "bcryptjs";
import { PrismaClient } from "@prisma/client";

const [email, ...nameParts] = process.argv.slice(2);
const password = process.env.ADMIN_PASSWORD ?? "";
if (!email || !email.includes("@") || password.length < 12) {
  console.error(
    "Usage : ADMIN_PASSWORD='(12 caractères min.)' npm run admin:creer -- email@domaine \"Nom complet\"",
  );
  process.exit(1);
}

async function main() {
  const prisma = new PrismaClient();
  const passwordHash = await bcrypt.hash(password, 10);
  const user = await prisma.user.upsert({
    where: { email: email.toLowerCase() },
    update: { role: "ADMIN", status: "ACTIF", passwordHash },
    create: {
      email: email.toLowerCase(),
      name: nameParts.join(" ") || "Administrateur",
      role: "ADMIN",
      passwordHash,
    },
  });
  await prisma.activityLog.create({
    data: {
      category: "SECURITE",
      action: "admin_cree_en_ligne_de_commande",
      userId: user.id,
      level: "WARN",
    },
  });
  console.log(`Administrateur prêt : ${user.email}`);
  await prisma.$disconnect();
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
