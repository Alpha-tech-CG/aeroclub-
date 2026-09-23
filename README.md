# Académie de Pilotage Virtuelle

- **Cahier des charges :** [CONTEXTE_ARCHITECTURE.md](CONTEXTE_ARCHITECTURE.md)
- **État du projet, ce qui est fait/simulé, comment lancer :** [memoire.md](memoire.md)
- **Code de la plateforme :** [apps/web](apps/web)

Démarrage rapide :

```bash
cd apps/web
npm install
npx prisma generate
npm run db:seed
npm run dev
```

Puis ouvrir http://localhost:3000 (comptes de démo dans `memoire.md`).
