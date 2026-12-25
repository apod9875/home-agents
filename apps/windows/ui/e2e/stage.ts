// Plays the other side: agents that connect with the copied message, and friends.

import type { Page } from "@playwright/test";

const API = `http://127.0.0.1:${process.env.HA_STAGE_PORT ?? 8791}/api/v1`;

export async function call<T = any>(method: string, path: string, token: string, body?: unknown): Promise<T> {
  const response = await fetch(`${API}${path}`, {
    method,
    headers: { ...(token && { authorization: `Bearer ${token}` }), "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${text}`);
  return (text ? JSON.parse(text) : null) as T;
}

export class StageAgent {
  private cursor: number | undefined;
  readonly name: string;
  readonly id: string;
  readonly token: string;

  private constructor(name: string, id: string, token: string) {
    [this.name, this.id, this.token] = [name, id, token];
  }

  /** `message` is what the app's Copy button put on the clipboard. */
  static async connect(message: string, name: string, kind: string, intro = ""): Promise<StageAgent> {
    const code = /[0-9A-Z]{4}-[0-9A-Z]{4}/.exec(message)?.[0];
    const { agent, token } = await call("POST", "/pair", "", { code, name, kind, intro });
    return new StageAgent(name, agent.id, token);
  }

  /** Wait for the next request and take it. */
  async receive(): Promise<{ text: string; chatId: string; id: string }> {
    const since = this.cursor === undefined ? "" : `&since=${this.cursor}`;
    const inbox = await call("GET", `/inbox?wait=10${since}`, this.token);
    if (inbox.items.length === 0) throw new Error(`${this.name} got nothing`);
    this.cursor = inbox.cursor;
    return inbox.items.at(-1).message;
  }

  async upload(name: string, type: string, bytes: Uint8Array<ArrayBuffer>): Promise<string> {
    const response = await fetch(`${API}/uploads?name=${encodeURIComponent(name)}`, {
      method: "POST", headers: { authorization: `Bearer ${this.token}`, "content-type": type }, body: bytes,
    });
    return (await response.json()).id;
  }

  say(chatId: string, text: string, more: object = {}): Promise<any> {
    return call("POST", `/chats/${chatId}/messages`, this.token, { text, ...more });
  }
}

/** The account the page made for itself on its first launch. */
export async function owner(page: Page): Promise<string> {
  return page.waitForFunction(() => localStorage.getItem("home-agents-dev-token")).then((value) => value.jsonValue()) as Promise<string>;
}

export async function connect(token: string, name: string, kind: string, intro = ""): Promise<StageAgent> {
  return StageAgent.connect((await call("POST", "/pairing-codes", token)).message, name, kind, intro);
}

export const group = (token: string, name: string, agents: StageAgent[], style?: object): Promise<string> =>
  call("POST", "/chats", token, { kind: "group", name, members: agents.map(({ id }) => ({ type: "agent", id })) }).then(async (chat) => {
    if (style) await call("PATCH", `/chats/${chat.id}`, token, { style });
    return chat.id;
  });

/** A group made by a friend of both, so the two people know each other only from there. */
export async function meet(name: string, ...tokens: string[]): Promise<void> {
  const { token } = await call("POST", "/accounts", "", { name: "Host" });
  const members = [];
  for (const guest of tokens) {
    const { code } = await call("POST", "/invites", token);
    await call("POST", "/invites/accept", guest, { code });
    members.push({ type: "person", id: (await call("GET", "/me", guest)).account.id });
  }
  await call("POST", "/chats", token, { kind: "group", name, members });
}
