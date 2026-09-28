// Génère prisma/postgres/schema.prisma (production, PostgreSQL) à partir du schéma de
// développement (SQLite), puis la migration SQL correspondante.
// Usage : npm run db:postgres:sync   — à relancer après chaque changement de schema.prisma.
//
// Première mise en production : la migration 0_init crée tout le schéma.
// Changements ultérieurs : générer une migration incrémentale contre la base de prod,
//   npx prisma migrate diff --from-url "$DATABASE_URL" --to-schema-datamodel prisma/postgres/schema.prisma --script
import { execSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";

const source = readFileSync("prisma/schema.prisma", "utf8");
const pg = source
  .replace('provider = "sqlite"', 'provider = "postgresql"')
  .replace(
    'provider = "prisma-client-js"',
    'provider = "prisma-client-js"\n  binaryTargets = ["native", "debian-openssl-3.0.x"]'
  )
  .replace(/^\/\/ SQLite en local.*$/m, "// GÉNÉRÉ par scripts/postgres-schema.mjs — ne pas modifier à la main (modifier prisma/schema.prisma).");

mkdirSync("prisma/postgres/migrations/0_init", { recursive: true });
writeFileSync("prisma/postgres/schema.prisma", pg);
writeFileSync("prisma/postgres/migrations/migration_lock.toml", 'provider = "postgresql"\n');

const initPath = "prisma/postgres/migrations/0_init/migration.sql";
if (!existsSync(initPath) || process.argv.includes("--reinit")) {
  const sql = execSync("npx prisma migrate diff --from-empty --to-schema-datamodel prisma/postgres/schema.prisma --script", { encoding: "utf8" });
  writeFileSync(initPath, sql);
  console.log("Migration initiale PostgreSQL écrite :", initPath);
} else {
  console.log("Schéma PostgreSQL mis à jour. Migration 0_init conservée (utiliser --reinit avant la première mise en production).");
}
