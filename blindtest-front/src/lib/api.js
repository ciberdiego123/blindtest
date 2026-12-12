"use client";

import { useEffect, useRef, useState } from "react";

export const API_BASE = process.env.NEXT_PUBLIC_API_BASE ?? "";

export class ApiError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

/** Calls the backend and throws ApiError with the server's message when it fails. */
export async function api(path, { method = "GET", body, hostToken, playerToken } = {}) {
  const headers = {};
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (hostToken) headers["X-Host-Token"] = hostToken;
  if (playerToken) headers["X-Player-Token"] = playerToken;

  let response;
  try {
    response = await fetch(`${API_BASE}/api${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "Can't reach the server. Check your connection.");
  }
  const data = await response.json().catch(() => null);
  if (!response.ok) {
    throw new ApiError(response.status, data?.error ?? "Something went wrong");
  }
  return data;
}

const STREAM_RETRY_MS = 3000;

/**
 * Live state of a room. Opens a Server-Sent Events stream and keeps the newest
 * version, so a slow response can never overwrite a newer update.
 * Calls onGone() if the room no longer exists (e.g. the server restarted).
 * Returns [room, applyView, connected].
 */
export function useRoom(code, onGone) {
  const [room, setRoom] = useState(null);
  const [connected, setConnected] = useState(false);
  const latest = useRef(-1);
  const onGoneRef = useRef(onGone);

  useEffect(() => {
    onGoneRef.current = onGone;
  });

  const apply = (view) => {
    if (!view || view.version < latest.current) return;
    latest.current = view.version;
    setRoom(view);
  };

  useEffect(() => {
    if (!code) return;
    latest.current = -1;
    let source = null;
    let retryTimer = null;
    let stopped = false;

    const retryLater = () => {
      if (!stopped) retryTimer = setTimeout(connect, STREAM_RETRY_MS);
    };

    // The browser gave up on the stream: find out whether the room still exists
    const checkRoom = async () => {
      try {
        await api(`/rooms/${code}`);
        retryLater(); // the room is fine, the stream failed for another reason
      } catch (e) {
        if (stopped) return;
        if (e.status === 404) onGoneRef.current?.();
        else retryLater(); // server unreachable or restarting: try again soon
      }
    };

    function connect() {
      source = new EventSource(`${API_BASE}/api/rooms/${code}/events`);
      source.addEventListener("room", (event) => apply(JSON.parse(event.data)));
      source.onopen = () => setConnected(true);
      source.onerror = () => {
        setConnected(false);
        // CONNECTING: the browser retries on its own after a network drop.
        // CLOSED: it got an error response (like 404) and will never retry by itself.
        if (source.readyState === EventSource.CLOSED) checkRoom();
      };
    }

    connect();
    return () => {
      stopped = true;
      clearTimeout(retryTimer);
      source?.close();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [code]);

  return [room, apply, connected];
}

/** Small wrapper around localStorage that is safe during the static build. */
export const storage = {
  get(key) {
    try {
      return JSON.parse(window.localStorage.getItem(key));
    } catch {
      return null;
    }
  },
  set(key, value) {
    window.localStorage.setItem(key, JSON.stringify(value));
  },
  remove(key) {
    window.localStorage.removeItem(key);
  },
};

export const PLAYER_KEY = "blindtest.player";
export const HOST_KEY = "blindtest.host";
