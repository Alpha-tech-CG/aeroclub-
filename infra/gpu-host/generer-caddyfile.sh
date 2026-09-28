#!/usr/bin/env bash
# Génère la configuration Caddy d'une machine GPU : chaque port public de session (HTTPS)
# est relayé vers le pont du conteneur, publié sur 127.0.0.1:(port + 1000).
#   ./generer-caddyfile.sh gpu-l4-01.sim.academie-pilotage.cg 8100 20
set -euo pipefail
FQDN=$1
BASE=${2:-8100}
COUNT=${3:-20}

cat <<EOF
# GÉNÉRÉ par infra/gpu-host/generer-caddyfile.sh
{
	# Le certificat est obtenu une fois pour le nom de la machine (port 443 / 80 pour le défi ACME)
}

${FQDN} {
	respond "Serveur de simulation de l'Académie de Pilotage Virtuelle" 200
}
EOF

for ((i = 0; i < COUNT; i++)); do
  PORT=$((BASE + i))
  cat <<EOF

${FQDN}:${PORT} {
	reverse_proxy 127.0.0.1:$((PORT + 1000))
}
EOF
done
