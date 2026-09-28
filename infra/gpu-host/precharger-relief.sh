#!/usr/bin/env bash
# Précharge le relief FlightGear (TerraSync) de la zone de Brazzaville dans /opt/apv/scenery,
# monté ensuite en lecture seule dans chaque conteneur de session (SIM_SCENERY_DIR).
# Lance une session FlightGear temporaire avec TerraSync activé, positionnée à FCBB,
# et attend la fin du téléchargement des tuiles.
set -euo pipefail
DEST=${SIM_SCENERY_DIR:-/opt/apv/scenery}
SIM_IMAGE=${SIM_IMAGE:-ghcr.io/academie-pilotage/simulateur:latest}
DUREE=${DUREE:-900} # secondes laissées à TerraSync

mkdir -p "$DEST"
chown 1000:1000 "$DEST"
echo "Téléchargement du relief autour de FCBB vers $DEST (≈ $((DUREE / 60)) min)…"
# Le conteneur démarre normalement (bureau + FlightGear) ; le relief étant absent de /scenery,
# FlightGear utilise TerraSync vers /tmp/terrasync, monté ici sur le cache de la machine.
ID=$(docker run -d --rm --gpus all --shm-size=2g   -v "$DEST:/tmp/terrasync"   -e APV_FLIGHT_ID=prechargement -e APV_BRIDGE_TOKEN=inutile -e APV_PLATFORM_URL=http://127.0.0.1:9   -e APV_AIRPORT=FCBB   "$SIM_IMAGE")
sleep "$DUREE"
docker stop "$ID" >/dev/null
echo "Relief préchargé : $(du -sh "$DEST" | cut -f1)"
