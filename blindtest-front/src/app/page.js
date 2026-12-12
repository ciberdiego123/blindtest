"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { api, storage, PLAYER_KEY } from "@/lib/api";

export default function JoinPage() {
  const router = useRouter();
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(null);
  const [ended, setEnded] = useState(false);

  useEffect(() => {
    // A shared link like /?code=XMAS fills in the room code
    const params = new URLSearchParams(window.location.search);
    const fromLink = params.get("code");
    setEnded(params.has("ended"));
    const player = storage.get(PLAYER_KEY);
    // After a restart the old code no longer works, so don't fill it in
    if (fromLink && !params.has("ended")) setCode(fromLink.toUpperCase());
    if (player) {
      setName(player.name);
      if (!fromLink || fromLink.toUpperCase() === player.code) setSaved(player);
    }
  }, []);

  const join = async (event) => {
    event.preventDefault();
    setError("");
    setBusy(true);
    const roomCode = code.trim().toUpperCase();
    try {
      const player = await api(`/rooms/${roomCode}/players`, {
        method: "POST",
        body: { name },
      });
      storage.set(PLAYER_KEY, { ...player, code: roomCode });
      router.push("/play");
    } catch (e) {
      setError(e.message);
      setBusy(false);
    }
  };

  return (
    <main className="narrow">
      <div className="brand">
        <span aria-hidden>🎄</span>
        <div>
          <h1>Blind Test</h1>
          <p className="subtitle">Hear the song. Buzz first. Name it.</p>
        </div>
      </div>

      {ended && (
        <p className="notice">
          This game has ended because the server restarted. Ask the host for the new room code.
        </p>
      )}

      {saved && (
        <div className="panel stack" style={{ marginBottom: 16 }}>
          <p>
            You are <strong>{saved.name}</strong> in room <strong>{saved.code}</strong>.
          </p>
          <button className="primary big" onClick={() => router.push("/play")}>
            Back to my buzzer
          </button>
        </div>
      )}

      <form className="panel stack" onSubmit={join}>
        <label>
          Room code
          <input
            className="code-input"
            value={code}
            onChange={(e) => setCode(e.target.value.toUpperCase())}
            placeholder="ABCD"
            maxLength={4}
            autoCapitalize="characters"
            autoComplete="off"
            required
          />
        </label>
        <label>
          Your name
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="e.g. Grandma"
            maxLength={20}
            autoComplete="nickname"
            required
          />
        </label>
        {error && <p className="error">{error}</p>}
        <button className="primary big" type="submit" disabled={busy}>
          {busy ? "Joining…" : "Join the game"}
        </button>
      </form>

      <p className="muted" style={{ marginTop: 20, textAlign: "center" }}>
        Running the game? <a href="/host">Host login</a>
      </p>
    </main>
  );
}
