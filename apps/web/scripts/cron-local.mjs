// Développement : appelle /api/cron chaque minute (en production : conteneur « cron » du docker-compose).
// Usage : npm run cron   (lit CRON_SECRET et PLATFORM_URL dans l'environnement ou .env)
import { readFileSync, existsSync } from "node:fs";

if (existsSync(".env")) {
  for (const line of readFileSync(".env", "utf8").split("\n")) {
    const m = line.match(/^\s*([A-Z_]+)\s*=\s*"?([^"]*)"?\s*$/);
    if (m && !process.env[m[1]]) process.env[m[1]] = m[2];
  }
}
const url = `${(process.env.PLATFORM_URL ?? "http://localhost:3000").replace(/\/$/, "")}/api/cron`;
const secret = process.env.CRON_SECRET;
if (!secret) {
  console.error("CRON_SECRET manquant (.env)");
  process.exit(1);
}

async function tick() {
  try {
    const res = await fetch(url, { method: "POST", headers: { Authorization: `Bearer ${secret}` } });
    console.log(new Date().toISOString(), res.status, JSON.stringify(await res.json()));
  } catch (e) {
    console.error(new Date().toISOString(), "échec :", e.message);
  }
}
await tick();
setInterval(tick, 60_000);
