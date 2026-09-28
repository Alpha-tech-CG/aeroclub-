#!/usr/bin/env bash
# Préparation d'une machine GPU (OVH Public Cloud L4-90, Ubuntu 22.04/24.04 avec pilote NVIDIA).
#
#   sudo NOM=gpu-l4-01 DOMAINE_SIM=sim.academie-pilotage.cg IP_PLATEFORME=<IP du VPS> ./installer.sh
#
# Installe : Docker, NVIDIA Container Toolkit, API Docker en TLS mutuel (port 2376, ouverte au seul VPS),
# Caddy (HTTPS) devant les ports de session, image simulateur, cache de relief FlightGear.
# À la fin, copier infra/gpu-host/certs-client/*.pem vers infra/plateforme/certs-docker/ sur le VPS.
set -euo pipefail

NOM=${NOM:?nom de la machine, identique a celui declare dans l admin, ex. gpu-l4-01}
DOMAINE_SIM=${DOMAINE_SIM:?ex. sim.academie-pilotage.cg}
IP_PLATEFORME=${IP_PLATEFORME:?adresse IP publique du VPS plateforme}
SIM_IMAGE=${SIM_IMAGE:-ghcr.io/academie-pilotage/simulateur:latest}
PORT_BASE=${SIM_PORT_BASE:-8100}
PORT_COUNT=${SIM_PORT_COUNT:-20}
FQDN="${NOM}.${DOMAINE_SIM}"
ICI="$(cd "$(dirname "$0")" && pwd)"

echo "== Docker et NVIDIA Container Toolkit"
if ! command -v docker >/dev/null; then curl -fsSL https://get.docker.com | sh; fi
if ! command -v nvidia-ctk >/dev/null; then
  curl -fsSL https://nvidia.github.io/libnvidia-container/gpgkey | gpg --dearmor -o /usr/share/keyrings/nvidia-container-toolkit-keyring.gpg
  curl -s -L https://nvidia.github.io/libnvidia-container/stable/deb/nvidia-container-toolkit.list \
    | sed 's#deb https://#deb [signed-by=/usr/share/keyrings/nvidia-container-toolkit-keyring.gpg] https://#g' \
    > /etc/apt/sources.list.d/nvidia-container-toolkit.list
  apt-get update && apt-get install -y nvidia-container-toolkit
  nvidia-ctk runtime configure --runtime=docker
fi
nvidia-smi >/dev/null || { echo "Pilote NVIDIA absent : utiliser une image OVH « GPU » ou installer le pilote."; exit 1; }

echo "== Certificats TLS de l'API Docker (CA, serveur, client)"
CERTS=/etc/docker/apv-certs
mkdir -p "$CERTS" "$ICI/certs-client"
cd "$CERTS"
if [ ! -f ca.pem ]; then
  openssl genrsa -out ca-key.pem 4096
  openssl req -new -x509 -days 1825 -key ca-key.pem -sha256 -subj "/CN=APV Docker CA" -out ca.pem
  openssl genrsa -out server-key.pem 4096
  openssl req -subj "/CN=$FQDN" -sha256 -new -key server-key.pem -out server.csr
  IP_PUBLIQUE=$(curl -fsS https://api.ipify.org || hostname -I | awk '{print $1}')
  echo "subjectAltName = DNS:$FQDN,IP:$IP_PUBLIQUE,IP:127.0.0.1" > extfile.cnf
  echo "extendedKeyUsage = serverAuth" >> extfile.cnf
  openssl x509 -req -days 1825 -sha256 -in server.csr -CA ca.pem -CAkey ca-key.pem -CAcreateserial -out server-cert.pem -extfile extfile.cnf
  openssl genrsa -out key.pem 4096
  openssl req -subj "/CN=plateforme" -new -key key.pem -out client.csr
  echo "extendedKeyUsage = clientAuth" > extfile-client.cnf
  openssl x509 -req -days 1825 -sha256 -in client.csr -CA ca.pem -CAkey ca-key.pem -CAcreateserial -out cert.pem -extfile extfile-client.cnf
  chmod 0400 ca-key.pem server-key.pem key.pem
fi
cp ca.pem cert.pem key.pem "$ICI/certs-client/"

echo "== Démon Docker : écoute TLS sur 2376"
mkdir -p /etc/systemd/system/docker.service.d
cat > /etc/systemd/system/docker.service.d/apv-tls.conf <<EOF
[Service]
ExecStart=
ExecStart=/usr/bin/dockerd -H fd:// -H tcp://0.0.0.0:2376 --tlsverify --tlscacert=$CERTS/ca.pem --tlscert=$CERTS/server-cert.pem --tlskey=$CERTS/server-key.pem
EOF
systemctl daemon-reload && systemctl restart docker

echo "== Pare-feu : API Docker réservée au VPS, ports de session ouverts, WebRTC"
if command -v ufw >/dev/null; then
  ufw allow OpenSSH
  ufw allow from "$IP_PLATEFORME" to any port 2376 proto tcp
  ufw allow 80,443/tcp
  ufw allow "${PORT_BASE}:$((PORT_BASE + PORT_COUNT - 1))/tcp"
  # Selkies-GStreamer : médias WebRTC en UDP (sinon relayés par le TURN du VPS)
  ufw allow 49152:65535/udp
  ufw --force enable
fi

echo "== Caddy : HTTPS pour ${FQDN} sur les ports ${PORT_BASE}…"
apt-get install -y debian-keyring debian-archive-keyring apt-transport-https curl
if ! command -v caddy >/dev/null; then
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' > /etc/apt/sources.list.d/caddy-stable.list
  apt-get update && apt-get install -y caddy
fi
"$ICI/generer-caddyfile.sh" "$FQDN" "$PORT_BASE" "$PORT_COUNT" > /etc/caddy/Caddyfile
systemctl reload caddy || systemctl restart caddy

echo "== Image simulateur et cache de relief"
docker pull "$SIM_IMAGE" || echo "(image non publiée : la construire avec  docker build -t $SIM_IMAGE infra/simulateur)"
SIM_IMAGE="$SIM_IMAGE" "$ICI/precharger-relief.sh" || echo "Relief non préchargé : TerraSync sera utilisé à chaque session (plus lent)."

echo
echo "Terminé. Sur le VPS :"
echo "  1. copier $ICI/certs-client/{ca,cert,key}.pem vers infra/plateforme/certs-docker/"
echo "  2. DNS : $FQDN → IP publique de cette machine"
echo "  3. Admin → Instances GPU : déclarer « $NOM » (adresse = $FQDN, identifiant OVH de l'instance en mode ovh)"
