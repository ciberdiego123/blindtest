"use client";

const MEDALS = ["🥇", "🥈", "🥉"];

/** Players sorted by score. The host gets +/− and remove buttons. */
export default function Scoreboard({ players, meId, onScore, onRemove }) {
  if (players.length === 0) {
    return <p className="muted">Nobody has joined yet.</p>;
  }
  return (
    <ol className="list">
      {players.map((player, index) => (
        <li
          key={player.id}
          className={`${player.id === meId ? "me" : ""} ${player.lockedOut ? "out" : ""}`}
        >
          <span className="rank">{player.score > 0 && MEDALS[index] ? MEDALS[index] : index + 1}</span>
          <span className="grow">
            {player.name}
            {player.lockedOut && <span className="muted"> · out this song</span>}
          </span>
          {onScore && (
            <>
              <button className="small" onClick={() => onScore(player.id, -1)} aria-label={`Remove a point from ${player.name}`}>
                −
              </button>
              <button className="small" onClick={() => onScore(player.id, 1)} aria-label={`Add a point to ${player.name}`}>
                +
              </button>
            </>
          )}
          <span className="points">{player.score}</span>
          {onRemove && (
            <button className="small link-button" onClick={() => onRemove(player)} aria-label={`Remove ${player.name}`}>
              ✕
            </button>
          )}
        </li>
      ))}
    </ol>
  );
}
