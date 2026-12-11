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

/**
 * Live state of a room. Opens a Server-Sent Events stream and keeps the newest
 * version, so a slow response can never overwrite a newer update.
 * Returns [room, applyView, connected].
 */
export function useRoom(code) {
  const [room, setRoom] = useState(null);
  const [connected, setConnected] = useState(false);
  const latest = useRef(-1);

  const apply = (view) => {
    if (!view || view.version < latest.current) return;
    latest.current = view.version;
    setRoom(view);
  };

  useEffect(() => {
    if (!code) return;
    latest.current = -1;
    const source = new EventSource(`${API_BASE}/api/rooms/${code}/events`);
    source.addEventListener("room", (event) => apply(JSON.parse(event.data)));
    source.onopen = () => setConnected(true);
    // The browser reconnects on its own; we only show that we're offline meanwhile
    source.onerror = () => setConnected(false);
    return () => source.close();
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
