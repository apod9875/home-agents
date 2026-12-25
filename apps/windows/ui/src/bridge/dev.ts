// Development only: runs the interface in a browser against a real server, through
// the proxy in vite.config.ts. The credential sits in the page here, so this file is
// never part of a built app.

import type { Account, Attachment, LiveEvent } from "../types";
import { type Bridge, Failure, type Opened, pairs } from ".";

const KEY = "home-agents-dev-token";
const token = () => localStorage.getItem(KEY) ?? "";

async function send(method: string, path: string, body?: BodyInit, type = "application/json"): Promise<Response> {
  const headers: Record<string, string> = {};
  if (token()) headers.authorization = `Bearer ${token()}`;
  if (body !== undefined) headers["content-type"] = type;
  let response: Response;
  try {
    response = await fetch(`/api/v1/${path}`, { method, headers, body });
  } catch {
    throw new Failure("network", "Couldn't reach the server.");
  }
  if (!response.ok) {
    const answer = await response.json().catch(() => null);
    throw answer?.error ? Failure.from(answer.error) : new Failure("network", "Couldn't reach the server.");
  }
  return response;
}

async function opened(): Promise<Opened> {
  const { account }: { account: Account } = await (await send("GET", "me")).json();
  return { server: location.origin, account };
}

async function keep(path: string, body: object): Promise<Opened> {
  const session = await (await send("POST", path, JSON.stringify(body))).json();
  localStorage.setItem(KEY, session.token);
  return opened();
}

let opening: Promise<Opened> | null = null;

export const devBridge: Bridge = {
  open: () => {
    // React asks twice during development, and only one account may be made.
    opening ??= (token() ? opened() : keep("accounts", { deviceName: "Browser" })).finally(() => (opening = null));
    return opening;
  },
  startOver: () => keep("accounts", { deviceName: "Browser" }),
  link: (code) => keep("devices/link", { code, deviceName: "Browser" }),
  recover: (recoveryKey) => keep("accounts/recover", { recoveryKey, deviceName: "Browser" }),
  useServer: opened,
  async api<T>(method: string, path: string[], options: { query?: Record<string, string | number | undefined>; body?: unknown } = {}) {
    const query = new URLSearchParams(pairs(options.query)).toString();
    const body = options.body === undefined ? undefined : JSON.stringify(options.body);
    const response = await send(method, path.map(encodeURIComponent).join("/") + (query && `?${query}`), body);
    const text = await response.text();
    return (text ? JSON.parse(text) : null) as T;
  },
  async upload(file): Promise<Attachment> {
    const type = file.type || "application/octet-stream";
    return (await send("POST", `uploads?name=${encodeURIComponent(file.name)}`, file, type)).json();
  },
  file: async (id) => (await send("GET", `uploads/${id}`)).arrayBuffer(),
  async saveFile(id, name) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([await devBridge.file(id)]));
    link.download = name;
    link.click();
    URL.revokeObjectURL(link.href);
    return true;
  },
  openLink: async (url) => void window.open(url, "_blank", "noopener"),
  startsAtLogin: async () => false,
  startAtLogin: async () => undefined,
  listen(onEvent, onConnection) {
    let socket: WebSocket | undefined;
    let retry: number | undefined;
    let stopped = false;
    const connect = () => {
      if (!token()) return void (retry = window.setTimeout(connect, 200));
      socket = new WebSocket(`ws://${location.host}/api/v1/ws?token=${token()}`);
      socket.onmessage = ({ data }) => {
        const event = JSON.parse(data) as LiveEvent;
        if (event.type === "ready") onConnection(true);
        onEvent(event.type === "ready" ? { type: "resync" } : event);
      };
      socket.onclose = () => {
        if (stopped) return;
        onConnection(false);
        retry = window.setTimeout(connect, 1000);
      };
    };
    connect();
    return () => {
      stopped = true;
      window.clearTimeout(retry);
      socket?.close();
    };
  },
};
