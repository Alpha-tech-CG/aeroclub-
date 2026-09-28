"""
Pont de session — Académie de Pilotage Virtuelle.

Tourne dans le conteneur simulateur, à côté de FlightGear et de Selkies-GStreamer.

1. Télémétrie (FDR) : FlightGear émet le « protocole générique » apv-telemetrie
   en UDP (5 Hz). Le pont regroupe les échantillons et les envoie chaque seconde à
   la plateforme (POST /api/sim/<vol>/telemetrie), avec les métriques de la
   machine (GPU, images/s). La plateforme y applique le moteur de règles de
   l'IA instructeur et répond par des consignes (fin de session, instructeur aux
   commandes).

2. Commandes : WebSocket /controles. L'élève y envoie l'inclinaison du téléphone
   et les commandes à l'écran (clavier et joystick passent directement par
   Selkies). L'instructeur y envoie ses commandes en double commande. Le pont les
   écrit dans le property tree via l'interface telnet de FlightGear. Quand
   l'instructeur a pris les commandes, seules les siennes sont appliquées ; sans
   commande de sa part, le pont stabilise l'avion (ailes à plat, palier).

3. Accès au flux : proxy HTTP + WebSocket vers Selkies (port interne 8080),
   n'acceptant que les jetons de visionnage de la session (chemin /t/<jeton>/…).

Variables : APV_PLATFORM_URL, APV_FLIGHT_ID, APV_BRIDGE_TOKEN, APV_VIEW_TOKENS
(élève,instructeur), APV_TELEMETRY_PORT (5500), APV_TELNET_PORT (5401),
SELKIES_INTERNAL_PORT (8080), APV_BRIDGE_PORT (8000).
"""

import asyncio
import json
import logging
import os
import shutil
import time

import aiohttp
from aiohttp import web

log = logging.getLogger("pont")
logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")

PLATFORM = os.environ.get("APV_PLATFORM_URL", "http://localhost:3000").rstrip("/")
FLIGHT_ID = os.environ["APV_FLIGHT_ID"]
BRIDGE_TOKEN = os.environ["APV_BRIDGE_TOKEN"]
VIEW_TOKENS = [t for t in os.environ.get("APV_VIEW_TOKENS", "").split(",") if t]
STUDENT_TOKEN = VIEW_TOKENS[0] if VIEW_TOKENS else None
INSTRUCTOR_TOKEN = VIEW_TOKENS[1] if len(VIEW_TOKENS) > 1 else None
TELEMETRY_PORT = int(os.environ.get("APV_TELEMETRY_PORT", "5500"))
TELNET_PORT = int(os.environ.get("APV_TELNET_PORT", "5401"))
SELKIES = f"http://127.0.0.1:{os.environ.get('SELKIES_INTERNAL_PORT', '8080')}"
BRIDGE_PORT = int(os.environ.get("APV_BRIDGE_PORT", "8000"))

# Champs du protocole apv-telemetrie.xml, dans l'ordre
FIELDS = [
    "elapsed", "lat", "lon", "agl", "ias", "heading", "pitch", "roll", "alpha", "vs_fps", "rpm",
    "throttle", "flaps", "mixture", "elevator", "aileron", "rudder", "brake", "scenery", "wow", "fps",
]


class State:
    def __init__(self):
        self.latest = None  # dernier échantillon brut
        self.buffer = []  # échantillons au format plateforme en attente d'envoi
        self.t0 = None
        self.ready_sent = False
        self.instructor_control = False
        self.instructor_cmd = None  # dernières commandes de l'instructeur
        self.instructor_cmd_at = 0.0
        self.stop = False


S = State()


# ---------------------------------------------------------------------------
# 1. Télémétrie FlightGear → plateforme
# ---------------------------------------------------------------------------

def to_sample(v):
    """Convertit un échantillon FlightGear en point de télémétrie de la plateforme."""
    if S.t0 is None:
        S.t0 = v["elapsed"]
    on_ground = v["wow"] > 0.5
    return {
        "t": round(max(0.0, v["elapsed"] - S.t0), 1),
        "lat": v["lat"],
        "lon": v["lon"],
        # Hauteur au-dessus du sol (altimètre calé au QFE en tour de piste) ; 0 roues au sol
        "altitudeFt": 0.0 if on_ground else round(max(0.0, v["agl"]), 0),
        "iasKt": round(v["ias"], 1),
        "headingDeg": round(v["heading"], 0),
        "pitchDeg": round(v["pitch"], 1),
        "rollDeg": round(v["roll"], 1),
        "aoaDeg": round(v["alpha"], 1),
        "vsFpm": round(v["vs_fps"] * 60, 0),
        "rpm": round(v["rpm"], 0),
        "throttle": round(v["throttle"], 2),
        "flaps": round(v["flaps"], 2),
        "mixture": round(v["mixture"], 2),
        "elevator": round(-v["elevator"], 2),  # FlightGear : négatif = manche tiré
        "aileron": round(v["aileron"], 2),
        "rudder": round(v["rudder"], 2),
        "brakes": round(v["brake"], 2),
    }


class TelemetryProtocol(asyncio.DatagramProtocol):
    def datagram_received(self, data, addr):
        try:
            values = [float(x) for x in data.decode().strip().split(",")]
        except ValueError:
            return
        if len(values) != len(FIELDS):
            return
        v = dict(zip(FIELDS, values))
        S.latest = v
        if v["scenery"] > 0.5:
            S.buffer.append(to_sample(v))
            S.buffer = S.buffer[-3000:]  # 10 min max si la plateforme est injoignable


def gpu_metrics():
    metrics = {"cpuLoad": round(os.getloadavg()[0], 2)} if hasattr(os, "getloadavg") else {}
    if S.latest:
        metrics["fps"] = round(S.latest["fps"], 1)
    if shutil.which("nvidia-smi"):
        try:
            out = os.popen("nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits").read()
            gpu, used, total = [float(x) for x in out.strip().splitlines()[0].split(",")]
            metrics.update({"gpuPct": gpu, "gpuMemPct": round(used / total * 100, 1)})
        except Exception:  # noqa: BLE001 — métriques facultatives
            pass
    return metrics


async def platform_loop(session: aiohttp.ClientSession):
    headers = {"Authorization": f"Bearer {BRIDGE_TOKEN}"}
    base = f"{PLATFORM}/api/sim/{FLIGHT_ID}"
    while not S.stop:
        await asyncio.sleep(1)
        try:
            if not S.ready_sent and S.latest and S.latest["scenery"] > 0.5:
                async with session.post(f"{base}/pret", headers=headers) as r:
                    S.ready_sent = r.status == 200
                    log.info("Session prête signalée (%s)", r.status)
            batch, S.buffer = S.buffer, []
            async with session.post(f"{base}/telemetrie", headers=headers, json={"samples": batch, "metrics": gpu_metrics()}) as r:
                if r.status != 200:
                    S.buffer = batch + S.buffer  # renvoi au prochain tour
                    log.warning("Plateforme : HTTP %s", r.status)
                    continue
                reply = await r.json()
                S.instructor_control = bool(reply.get("instructorControl"))
                if reply.get("stop"):
                    log.info("Fin de session demandée par la plateforme")
                    S.stop = True
        except aiohttp.ClientError as e:
            log.warning("Plateforme injoignable : %s", e)


# ---------------------------------------------------------------------------
# 2. Commandes → property tree FlightGear (telnet)
# ---------------------------------------------------------------------------

PROPS = {
    "elevator": ("/controls/flight/elevator", -1),  # la plateforme : positif = tirer
    "aileron": ("/controls/flight/aileron", 1),
    "rudder": ("/controls/flight/rudder", 1),
    "throttle": ("/controls/engines/engine/throttle", 1),
    "flaps": ("/controls/flight/flaps", 1),
    "mixture": ("/controls/engines/engine/mixture", 1),
    "brakes": ("/controls/gear/brake-left", 1),
}


class Telnet:
    def __init__(self):
        self.writer = None

    async def ensure(self):
        if self.writer and not self.writer.is_closing():
            return True
        try:
            _, self.writer = await asyncio.open_connection("127.0.0.1", TELNET_PORT)
            self.writer.write(b"data\r\n")  # mode données : pas d'invite, pas d'écho
            return True
        except OSError:
            return False

    async def set(self, values: dict):
        if not await self.ensure():
            return
        lines = []
        for key, value in values.items():
            if key not in PROPS or not isinstance(value, (int, float)):
                continue
            path, sign = PROPS[key]
            v = max(-1.0, min(1.0, float(value) * sign))
            if key == "brakes":
                lines.append(f"set /controls/gear/brake-right {v:.3f}\r\n")
            lines.append(f"set {path} {v:.3f}\r\n")
        self.writer.write("".join(lines).encode())
        await self.writer.drain()


TELNET = Telnet()


async def stabilizer_loop():
    """Instructeur aux commandes sans consigne récente : ailes à plat, palier, puissance de croisière."""
    while not S.stop:
        await asyncio.sleep(0.05)
        if not S.instructor_control or not S.latest:
            continue
        if S.instructor_cmd and time.monotonic() - S.instructor_cmd_at < 0.5:
            await TELNET.set(S.instructor_cmd)
            continue
        roll, vs, ias = S.latest["roll"], S.latest["vs_fps"] * 60, S.latest["ias"]
        await TELNET.set({
            "aileron": max(-1, min(1, -roll / 20)),
            "elevator": max(-0.6, min(0.6, -vs / 800 + (-0.3 if ias < 70 else 0))),
            "rudder": 0,
            "throttle": 0.75,
            "mixture": 1,
        })


async def controls_ws(request: web.Request):
    token = request.query.get("jeton")
    role = "ELEVE" if token and token == STUDENT_TOKEN else "INSTRUCTEUR" if token and token == INSTRUCTOR_TOKEN else None
    if role is None:
        raise web.HTTPUnauthorized()
    ws = web.WebSocketResponse(heartbeat=20)
    await ws.prepare(request)
    log.info("Commandes : connexion %s", role)
    async for msg in ws:
        if msg.type != aiohttp.WSMsgType.TEXT:
            continue
        try:
            cmd = json.loads(msg.data)
        except ValueError:
            continue
        if role == "INSTRUCTEUR":
            S.instructor_cmd, S.instructor_cmd_at = cmd, time.monotonic()
        elif not S.instructor_control:
            await TELNET.set(cmd)
    return ws


# ---------------------------------------------------------------------------
# 3. Proxy authentifié vers Selkies-GStreamer
# ---------------------------------------------------------------------------

def token_ok(token):
    return bool(token) and token in VIEW_TOKENS


async def proxy(request: web.Request):
    token = request.match_info["jeton"]
    if not token_ok(token):
        raise web.HTTPUnauthorized(text="Jeton de session invalide ou expiré.")
    path = "/" + request.match_info.get("reste", "")
    target = f"{SELKIES}{path}"
    if request.query_string:
        target += "?" + request.query_string
    headers = {k: v for k, v in request.headers.items() if k.lower() not in ("host", "connection", "upgrade", "authorization")}

    session: aiohttp.ClientSession = request.app["http"]
    if request.headers.get("upgrade", "").lower() == "websocket":
        ws_client = web.WebSocketResponse()
        await ws_client.prepare(request)
        async with session.ws_connect(target.replace("http", "ws", 1), headers=headers) as ws_upstream:
            async def pipe(src, dst):
                async for m in src:
                    if m.type == aiohttp.WSMsgType.TEXT:
                        await dst.send_str(m.data)
                    elif m.type == aiohttp.WSMsgType.BINARY:
                        await dst.send_bytes(m.data)
                    else:
                        break
            await asyncio.gather(pipe(ws_client, ws_upstream), pipe(ws_upstream, ws_client), return_exceptions=True)
        return ws_client

    async with session.request(request.method, target, headers=headers, data=await request.read(), allow_redirects=False) as upstream:
        body = await upstream.read()
        out_headers = {k: v for k, v in upstream.headers.items() if k.lower() not in ("content-length", "transfer-encoding", "content-encoding", "connection")}
        # Le flux est intégré dans la plateforme (iframe) : autorisation explicite
        out_headers["Content-Security-Policy"] = f"frame-ancestors {PLATFORM}"
        return web.Response(status=upstream.status, body=body, headers=out_headers)


async def root(_request):
    return web.Response(text="Pont de session APV", status=200)


async def main():
    loop = asyncio.get_running_loop()
    await loop.create_datagram_endpoint(TelemetryProtocol, local_addr=("127.0.0.1", TELEMETRY_PORT))

    app = web.Application(client_max_size=16 * 1024 * 1024)
    http = aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=15))
    app["http"] = http
    app.router.add_get("/", root)
    app.router.add_get("/controles", controls_ws)
    app.router.add_route("*", "/t/{jeton}/{reste:.*}", proxy)
    runner = web.AppRunner(app)
    await runner.setup()
    await web.TCPSite(runner, "0.0.0.0", BRIDGE_PORT).start()
    log.info("Pont démarré : vol %s, port %s", FLIGHT_ID, BRIDGE_PORT)

    await asyncio.gather(platform_loop(http), stabilizer_loop())
    await runner.cleanup()
    await http.close()


if __name__ == "__main__":
    asyncio.run(main())
