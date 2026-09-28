"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { pollSignalsAction, sendSignalAction } from "@/actions/rtc-actions";

/**
 * Liaison audio instructeur ↔ élève (WebRTC, micro / haut-parleur).
 * L'instructeur appelle ; l'élève accepte (le navigateur exige un geste pour le micro).
 */
type Status = "inactif" | "appel" | "entrant" | "connecte" | "erreur";

export default function AudioLink({
  flightId,
  role,
  iceServers,
  otherName,
}: {
  flightId: string;
  role: "ELEVE" | "INSTRUCTEUR";
  iceServers: RTCIceServer[];
  otherName: string;
}) {
  const [status, setStatus] = useState<Status>("inactif");
  const [muted, setMuted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pcRef = useRef<RTCPeerConnection | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const audioRef = useRef<HTMLAudioElement>(null);
  const pendingOffer = useRef<string | null>(null);
  const pendingCandidates = useRef<RTCIceCandidateInit[]>([]);
  // Chaque nouvel appel efface la signalisation précédente : on peut tout lire depuis le début
  const sinceRef = useRef<string | null>(null);

  const hangup = useCallback(
    async (notify: boolean) => {
      pcRef.current?.close();
      pcRef.current = null;
      streamRef.current?.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
      pendingOffer.current = null;
      pendingCandidates.current = [];
      setStatus("inactif");
      if (notify) await sendSignalAction(flightId, "bye", "{}");
    },
    [flightId]
  );

  const createPeer = useCallback(async () => {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true } });
    streamRef.current = stream;
    const pc = new RTCPeerConnection({ iceServers });
    stream.getTracks().forEach((t) => pc.addTrack(t, stream));
    pc.onicecandidate = (e) => {
      if (e.candidate) void sendSignalAction(flightId, "candidate", JSON.stringify(e.candidate.toJSON()));
    };
    pc.ontrack = (e) => {
      if (audioRef.current) audioRef.current.srcObject = e.streams[0];
    };
    pc.onconnectionstatechange = () => {
      if (pc.connectionState === "connected") setStatus("connecte");
      if (pc.connectionState === "failed") {
        setError("Connexion audio impossible (réseau). Réessayez.");
        void hangup(false);
      }
    };
    pcRef.current = pc;
    return pc;
  }, [flightId, iceServers, hangup]);

  const flushCandidates = useCallback(async () => {
    const pc = pcRef.current;
    if (!pc?.remoteDescription) return;
    for (const c of pendingCandidates.current.splice(0)) await pc.addIceCandidate(c).catch(() => undefined);
  }, []);

  // Réception de la signalisation
  useEffect(() => {
    let stop = false;
    const tick = async () => {
      try {
        const res = await pollSignalsAction(flightId, sinceRef.current);
        for (const s of res.signals) {
          sinceRef.current = s.createdAt;
          if (s.kind === "offer" && role === "ELEVE") {
            pendingOffer.current = s.payload;
            setStatus("entrant");
          } else if (s.kind === "answer" && role === "INSTRUCTEUR" && pcRef.current) {
            await pcRef.current.setRemoteDescription(JSON.parse(s.payload));
            await flushCandidates();
          } else if (s.kind === "candidate") {
            pendingCandidates.current.push(JSON.parse(s.payload));
            await flushCandidates();
          } else if (s.kind === "bye") {
            await hangup(false);
          }
        }
      } catch {
        // réseau instable : on réessaie
      }
      if (!stop) setTimeout(tick, 1500);
    };
    void tick();
    return () => {
      stop = true;
    };
  }, [flightId, role, hangup, flushCandidates]);

  useEffect(() => () => void hangup(false), [hangup]);

  const call = async () => {
    setError(null);
    try {
      const pc = await createPeer();
      const offer = await pc.createOffer();
      await pc.setLocalDescription(offer);
      await sendSignalAction(flightId, "offer", JSON.stringify(offer));
      setStatus("appel");
    } catch {
      setError("Micro indisponible ou refusé.");
      await hangup(false);
    }
  };

  const answer = async () => {
    setError(null);
    if (!pendingOffer.current) return;
    try {
      const pc = await createPeer();
      await pc.setRemoteDescription(JSON.parse(pendingOffer.current));
      const ans = await pc.createAnswer();
      await pc.setLocalDescription(ans);
      await sendSignalAction(flightId, "answer", JSON.stringify(ans));
      await flushCandidates();
      setStatus("appel");
    } catch {
      setError("Micro indisponible ou refusé.");
      await hangup(true);
    }
  };

  const toggleMute = () => {
    const next = !muted;
    streamRef.current?.getAudioTracks().forEach((t) => (t.enabled = !next));
    setMuted(next);
  };

  return (
    <div className="space-y-2 rounded-lg border border-purple-500/30 p-3 text-sm">
      <p className="text-xs font-semibold uppercase text-purple-600">🎧 Audio avec {otherName}</p>
      <audio ref={audioRef} autoPlay />
      {status === "inactif" &&
        (role === "INSTRUCTEUR" ? (
          <button type="button" onClick={call} className="rounded-md bg-purple-600 px-3 py-1.5 text-white">
            Appeler l&apos;élève
          </button>
        ) : (
          <p className="text-xs text-black/60 dark:text-white/60">L&apos;instructeur peut vous appeler pendant le vol.</p>
        ))}
      {status === "entrant" && (
        <div className="space-y-1">
          <p className="font-medium">📞 {otherName} souhaite vous parler.</p>
          <button type="button" onClick={answer} className="rounded-md bg-purple-600 px-3 py-1.5 text-white">
            Activer le micro et répondre
          </button>
        </div>
      )}
      {(status === "appel" || status === "connecte") && (
        <div className="flex flex-wrap items-center gap-2">
          <span>{status === "connecte" ? "🟢 En communication" : "⏳ Connexion…"}</span>
          <button type="button" onClick={toggleMute} className="rounded border border-black/10 px-2 py-1 dark:border-white/10">
            {muted ? "Réactiver le micro" : "Couper le micro"}
          </button>
          <button type="button" onClick={() => hangup(true)} className="rounded bg-red-600 px-2 py-1 text-white">
            Raccrocher
          </button>
        </div>
      )}
      {error && <p className="text-xs text-red-600">{error}</p>}
    </div>
  );
}
