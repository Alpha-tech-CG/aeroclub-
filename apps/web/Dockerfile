# Plateforme (frontend + backend Next.js) — image de production, base PostgreSQL.
# Construction depuis apps/web :  docker build -t academie-plateforme .
FROM node:22-bookworm-slim AS base
RUN apt-get update && apt-get install -y --no-install-recommends openssl ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app

FROM base AS build
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
# Client Prisma généré pour PostgreSQL (prisma/postgres/schema.prisma, cf. npm run db:postgres:sync)
RUN npx prisma generate --schema prisma/postgres/schema.prisma
ENV NEXT_TELEMETRY_DISABLED=1
RUN npm run build

FROM base AS run
ENV NODE_ENV=production NEXT_TELEMETRY_DISABLED=1 PORT=3000
COPY --from=build /app /app
USER node
EXPOSE 3000
# Migrations appliquées au démarrage, puis serveur
CMD ["sh", "-c", "npx prisma migrate deploy --schema prisma/postgres/schema.prisma && npx next start -p ${PORT}"]
