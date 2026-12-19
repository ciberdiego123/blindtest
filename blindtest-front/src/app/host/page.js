"use client";

import { useEffect, useState } from "react";
import Scoreboard from "@/components/Scoreboard";
import { api, storage, useRoom, HOST_KEY } from "@/lib/api";

export default function HostPage() {
  const [session, setSession] = useState(undefined); // undefined = still loading
  const [notice, setNotice] = useState("");

  useEffect(() => {
    setSession(storage.get(HOST_KEY));
  }, []);

  const save = (next) => {
    if (next) storage.set(HOST_KEY, next);
    else storage.remove(HOST_KEY);
    setSession(next);
  };

  if (session === undefined) return null;
  if (!session?.token) return <Login notice={notice} onLogin={(token) => { setNotice(""); save({ token }); }} />;
  if (!session.code) {
    return <CreateRoom session={session} onCreated={(code) => save({ ...session, code })} onLogout={() => save(null)} />;
  }
  // A room only disappears when the server restarts, and that also ends the host login
  const roomGone = () => {
    setNotice("This game has ended because the server restarted. Log in to start a new one.");
    save(null);
  };
  return <Dashboard session={session} onLeave={() => save({ token: session.token })} onLogout={() => save(null)} onGone={roomGone} />;
}

function Login({ notice, onLogin }) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (event) => {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const { token } = await api("/host/login", { method: "POST", body: { password } });
      onLogin(token);
    } catch (e) {
      setError(e.message);
      setBusy(false);
    }
  };

  return (
    <main className="narrow">
      <div className="brand">
        <span aria-hidden>🎅</span>
        <div>
          <h1>Host login</h1>
          <p className="subtitle">Only the game host needs this.</p>
        </div>
      </div>
      {notice && <p className="notice">{notice}</p>}
      <form className="panel stack" onSubmit={submit}>
        <label>
          Password
          <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoFocus required />
        </label>
        {error && <p className="error">{error}</p>}
        <button className="primary big" type="submit" disabled={busy}>
          {busy ? "Checking…" : "Log in"}
        </button>
      </form>
      <p className="muted" style={{ marginTop: 20, textAlign: "center" }}>
        <a href="/">← Join as a guest instead</a>
      </p>
    </main>
  );
}

function CreateRoom({ session, onCreated, onLogout }) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const create = async () => {
    setBusy(true);
    setError("");
    try {
      const room = await api("/rooms", { method: "POST", hostToken: session.token });
      onCreated(room.code);
    } catch (e) {
      if (e.status === 403) onLogout(); // server restarted: log in again
      setError(e.message);
      setBusy(false);
    }
  };

  return (
    <main className="narrow">
      <div className="brand">
        <span aria-hidden>🎅</span>
        <div>
          <h1>Ready to play?</h1>
          <p className="subtitle">Create a room and share its code with your guests.</p>
        </div>
      </div>
      <div className="panel stack">
        {error && <p className="error">{error}</p>}
        <button className="primary big" onClick={create} disabled={busy}>
          {busy ? "Creating…" : "Create a room"}
        </button>
        <button className="link-button" onClick={onLogout}>
          Log out
        </button>
      </div>
    </main>
  );
}

function Dashboard({ session, onLeave, onLogout, onGone }) {
  const { token, code } = session;
  const [room, applyView, connected] = useRoom(code, onGone);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const [joinLink, setJoinLink] = useState("");

  useEffect(() => {
    setJoinLink(`${window.location.origin}/?code=${code}`);
    // Check we still own this room (the server forgets everything when it restarts)
    api(`/rooms/${code}/host`, { hostToken: token })
      .then(applyView)
      .catch((e) => {
        if (e.status === 403) onLogout();
        else if (e.status === 404) onGone();
        else setError(e.message);
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [code, token]);

  const act = async (path, options = {}) => {
    setBusy(true);
    setError("");
    try {
      applyView(await api(`/rooms/${code}${path}`, { method: "POST", hostToken: token, ...options }));
    } catch (e) {
      setError(e.message);
    } finally {
      setBusy(false);
    }
  };

  const copyLink = async () => {
    try {
      await navigator.clipboard.writeText(joinLink);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // clipboard not allowed; the link is visible anyway
    }
  };

  const removePlayer = (player) => {
    if (window.confirm(`Remove ${player.name} from the game?`)) {
      act(`/players/${player.id}`, { method: "DELETE" });
    }
  };

  if (!room) {
    return (
      <main>
        <p className="muted">Loading room {code}…</p>
      </main>
    );
  }

  const lastBuzz = room.buzzes.at(-1);
  const winner = room.buzzes.find((b) => b.result === "CORRECT");

  return (
    <main>
      {!connected && <div className="offline">Reconnecting…</div>}

      <div className="row host-header">
        <div>
          <p className="muted">Room code</p>
          <div className="room-code">{room.code}</div>
        </div>
        <div className="stack join-box">
          <p className="muted">Guests join at</p>
          <a className="join-link" href={joinLink} target="_blank" rel="noreferrer">
            {joinLink}
          </a>
          <div className="row">
            <button className="small" onClick={copyLink}>
              {copied ? "Copied!" : "Copy link"}
            </button>
            <button className="small link-button" onClick={() => window.confirm("Start a new room? This one will be left behind.") && onLeave()}>
              New room
            </button>
            <button className="small link-button" onClick={onLogout}>
              Log out
            </button>
          </div>
        </div>
      </div>

      <div className="host-grid">
        <section>
          <div className={`spotlight ${room.state === "LOCKED" ? "alert" : ""}`}>
            {room.state === "WAITING" && (
              <>
                <p className="muted">{room.players.length} player{room.players.length === 1 ? "" : "s"} joined</p>
                <p className="who">Waiting to start</p>
                <button className="primary big" onClick={() => act("/round/next")} disabled={busy}>
                  ▶ Start first song
                </button>
              </>
            )}

            {room.state === "OPEN" && (
              <>
                <p className="muted">Song {room.songNumber} · buzzers are open</p>
                <p className="who">🎵 Listening…</p>
                <button onClick={() => act("/round/skip")} disabled={busy}>
                  Nobody knows it, skip song
                </button>
              </>
            )}

            {room.state === "LOCKED" && (
              <>
                <p className="muted">Song {room.songNumber} · buzzed first</p>
                <p className="who">🔔 {lastBuzz.name}</p>
                <div className="row" style={{ justifyContent: "center" }}>
                  <button className="good big" onClick={() => act("/round/correct")} disabled={busy}>
                    ✓ Correct
                  </button>
                  <button className="bad big" onClick={() => act("/round/wrong")} disabled={busy}>
                    ✗ Wrong
                  </button>
                </div>
              </>
            )}

            {room.state === "REVEALED" && (
              <>
                <p className="muted">Song {room.songNumber} is over</p>
                <p className="who">{winner ? `🎉 ${winner.name} got it!` : "Nobody found it"}</p>
                <button className="primary big" onClick={() => act("/round/next")} disabled={busy}>
                  ▶ Next song
                </button>
              </>
            )}
          </div>

          {error && <p className="error" style={{ marginBottom: 16 }}>{error}</p>}

          <div className="panel">
            <h2>Buzzes this song</h2>
            {room.buzzes.length === 0 ? (
              <p className="muted">No buzzes yet.</p>
            ) : (
              <ol className="list">
                {room.buzzes.map((b, i) => (
                  <li key={`${b.playerId}-${i}`}>
                    <span className="rank">{i + 1}</span>
                    <span className="grow">{b.name}</span>
                    <span className="muted">{new Date(b.at).toLocaleTimeString()}</span>
                    <span className={`tag ${b.result.toLowerCase()}`}>{RESULT_LABEL[b.result]}</span>
                  </li>
                ))}
              </ol>
            )}
          </div>
        </section>

        <section className="panel">
          <h2>Scoreboard</h2>
          <Scoreboard
            players={room.players}
            onScore={(playerId, delta) => act(`/players/${playerId}/score`, { body: { delta } })}
            onRemove={removePlayer}
          />
        </section>
      </div>
    </main>
  );
}

const RESULT_LABEL = { PENDING: "answering", CORRECT: "correct", WRONG: "wrong" };
