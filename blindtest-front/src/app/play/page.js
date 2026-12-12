"use client";

import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import Scoreboard from "@/components/Scoreboard";
import { api, storage, useRoom, PLAYER_KEY } from "@/lib/api";

export default function PlayPage() {
  const router = useRouter();
  const [me, setMe] = useState(null);
  const [room, applyView, connected] = useRoom(me?.code, () => {
    // The room no longer exists (the server restarted): back to the join page
    storage.remove(PLAYER_KEY);
    router.replace(`/?code=${me.code}&ended=1`);
  });
  const [error, setError] = useState("");
  const [pressing, setPressing] = useState(false);

  useEffect(() => {
    const player = storage.get(PLAYER_KEY);
    if (!player) {
      router.replace("/");
      return;
    }
    // Make sure the server still knows us (rooms are lost when the server restarts)
    api(`/rooms/${player.code}/me`, { playerToken: player.token })
      .then(() => setMe(player))
      .catch(async (e) => {
        if (e.status === 404 || e.status === 403) {
          storage.remove(PLAYER_KEY);
          // Either the room is gone (server restarted) or the host removed us from it
          const roomExists = await api(`/rooms/${player.code}`).then(() => true, () => false);
          router.replace(roomExists ? `/?code=${player.code}` : `/?code=${player.code}&ended=1`);
        } else {
          setMe(player); // network hiccup: try anyway, the stream will reconnect
        }
      });
  }, [router]);

  // If the host removes us, go back to the join page
  useEffect(() => {
    if (room && me && !room.players.some((p) => p.id === me.playerId)) {
      storage.remove(PLAYER_KEY);
      router.replace(`/?code=${me.code}`);
    }
  }, [room, me, router]);

  // Errors like "too late" only matter for the moment they happen
  useEffect(() => {
    setError("");
  }, [room?.state, room?.songNumber]);

  if (!me || !room) {
    return (
      <main className="narrow">
        <p className="muted">Connecting…</p>
      </main>
    );
  }

  const player = room.players.find((p) => p.id === me.playerId);
  const rank = room.players.findIndex((p) => p.id === me.playerId) + 1;
  const lastBuzz = room.buzzes.at(-1);
  const iBuzzed = lastBuzz?.playerId === me.playerId;
  const canBuzz = room.state === "OPEN" && player && !player.lockedOut;

  const buzz = async () => {
    if (!canBuzz || pressing) return;
    setPressing(true);
    navigator.vibrate?.(60);
    try {
      applyView(await api(`/rooms/${me.code}/buzz`, { method: "POST", playerToken: me.token }));
    } catch (e) {
      setError(e.message);
    } finally {
      setPressing(false);
    }
  };

  const leave = () => {
    storage.remove(PLAYER_KEY);
    router.replace("/");
  };

  return (
    <main className="narrow">
      {!connected && <div className="offline">Reconnecting…</div>}

      <div className="player-bar">
        <div>
          <strong>{me.name}</strong>
          <div className="muted">
            Room {room.code}
            {room.songNumber > 0 && ` · Song ${room.songNumber}`}
          </div>
        </div>
        <span className="score-pill">
          {player?.score ?? 0} pt{player?.score === 1 ? "" : "s"} · #{rank}
        </span>
      </div>

      <div className="buzzer-area">
        <button className="buzzer" onClick={buzz} disabled={!canBuzz || pressing}>
          BUZZ
        </button>
        <p className={`status ${iBuzzed && lastBuzz.result === "CORRECT" ? "win" : ""}`}>
          {statusText(room, me, player, lastBuzz, iBuzzed)}
        </p>
        {error && <p className="error">{error}</p>}
      </div>

      <section className="panel">
        <h2>Scores</h2>
        <Scoreboard players={room.players} meId={me.playerId} />
      </section>

      <p style={{ textAlign: "center", marginTop: 16 }}>
        <button className="link-button" onClick={leave}>
          Leave this room
        </button>
      </p>
    </main>
  );
}

function statusText(room, me, player, lastBuzz, iBuzzed) {
  switch (room.state) {
    case "WAITING":
      return "Get ready! Waiting for the host to start the first song…";
    case "OPEN":
      if (player?.lockedOut) return "Not this time. Wait for the next song.";
      if (lastBuzz?.result === "WRONG") return `${lastBuzz.name} got it wrong. Buzz now!`;
      return "Listen… and buzz when you know it!";
    case "LOCKED":
      return iBuzzed ? "You buzzed first! Say your answer 🎤" : `${lastBuzz?.name} buzzed first…`;
    case "REVEALED": {
      const winner = room.buzzes.find((b) => b.result === "CORRECT");
      if (!winner) return "Nobody found it! Next song coming…";
      return winner.playerId === me.playerId ? "Correct! +1 point 🎉" : `${winner.name} got it!`;
    }
    default:
      return "";
  }
}
