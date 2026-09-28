# Conteneur de session simulateur — un par élève en vol (CONTEXTE_ARCHITECTURE.md §5.1)
#
#   FlightGear 2024.1 + JSBSim (Cessna 172P) · Selkies-GStreamer (WebRTC, encodage NVENC)
#   + pont de session (télémétrie → plateforme, commandes → FlightGear, proxy du flux)
#
# Base : bureau Selkies accéléré NVIDIA (EGL + VirtualGL), sans serveur X sur l'hôte.
# Construction (sur la machine GPU ou en CI) :
#   docker build -t ghcr.io/academie-pilotage/simulateur:latest infra/simulateur
ARG BASE=ghcr.io/selkies-project/nvidia-egl-desktop:latest
FROM ${BASE}

USER root
ENV DEBIAN_FRONTEND=noninteractive

# FlightGear (PPA officieux maintenu par la communauté) + Python pour le pont
RUN apt-get update \
 && apt-get install -y --no-install-recommends software-properties-common \
 && add-apt-repository -y ppa:saiarcot895/flightgear \
 && apt-get update \
 && apt-get install -y --no-install-recommends flightgear flightgear-data-all python3 python3-pip python3-venv \
 && rm -rf /var/lib/apt/lists/*

COPY pont/requirements.txt /opt/apv/pont/requirements.txt
RUN python3 -m venv /opt/apv/venv && /opt/apv/venv/bin/pip install --no-cache-dir -r /opt/apv/pont/requirements.txt

COPY apv-telemetrie.xml /usr/share/games/flightgear/Protocol/apv-telemetrie.xml
COPY pont/pont.py /opt/apv/pont/pont.py
COPY lancer-flightgear.sh /opt/apv/lancer-flightgear.sh
COPY supervisord-apv.conf /etc/supervisor/conf.d/apv.conf
RUN chmod +x /opt/apv/lancer-flightgear.sh

# Selkies : pas d'authentification HTTP (le pont filtre par jeton de session), port interne 8080
ENV SELKIES_ENABLE_BASIC_AUTH=false \
    SELKIES_PORT=8080 \
    SELKIES_ENABLE_RESIZE=false \
    DISPLAY_SIZEW=1280 \
    DISPLAY_SIZEH=720 \
    APV_BRIDGE_PORT=8000

# Seul le pont est exposé (proxy authentifié vers Selkies + WebSocket de commandes)
EXPOSE 8000

USER 1000
