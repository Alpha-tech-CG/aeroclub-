#!/usr/bin/env bash
# Lance FlightGear dans le bureau Selkies, configuré pour la session (variables APV_*).
set -euo pipefail

# Attendre que le serveur d'affichage du bureau soit prêt
until xdpyinfo -display "${DISPLAY:-:0}" >/dev/null 2>&1; do sleep 1; done

SCENERY_ARGS=(--disable-terrasync)
if [ -d /scenery ] && [ -n "$(ls -A /scenery 2>/dev/null)" ]; then
  # Relief pré-téléchargé sur la machine GPU (monté en lecture seule, voir infra/gpu-host)
  SCENERY_ARGS+=(--fg-scenery=/scenery)
else
  # Sans cache local : téléchargement TerraSync à la volée (plus lent au premier vol)
  SCENERY_ARGS=(--enable-terrasync --terrasync-dir=/tmp/terrasync)
fi

exec vglrun -d "${VGL_DISPLAY:-egl}" fgfs \
  --aircraft="${APV_AIRCRAFT:-c172p}" \
  --airport="${APV_AIRPORT:-FCBB}" \
  --runway="${APV_RUNWAY:-23}" \
  --metar="${APV_METAR:-FCBB 000000Z 25008KT CAVOK 28/20 Q1012}" \
  --disable-real-weather-fetch \
  --timeofday=noon \
  --disable-ai-traffic \
  --enable-fullscreen \
  --geometry="${DISPLAY_SIZEW:-1280}x${DISPLAY_SIZEH:-720}" \
  --prop:/sim/startup/splash-screen=false \
  --prop:/sim/menubar/visibility=false \
  --generic=socket,out,5,127.0.0.1,"${APV_TELEMETRY_PORT:-5500}",udp,apv-telemetrie \
  --telnet=socket,bi,10,127.0.0.1,"${APV_TELNET_PORT:-5401}",tcp \
  "${SCENERY_ARGS[@]}"
