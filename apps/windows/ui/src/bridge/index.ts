import type { Account, Attachment, LiveEvent } from "../types";

export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
export type Query = Record<string, string | number | undefined>;
export interface Opened { server: string; account: Account }

/** An agent whose answers come from a program on this computer. */
export interface LocalAgent {
  id: string; command: string; folder: string; on: boolean;
  /** Why the last message got no answer. */
  problem: string | null;
}
export interface KnownProgram { kind: string; name: string; command: string; installed: boolean }

export interface LocalAgents {
  programs(): Promise<KnownProgram[]>;
  list(): Promise<LocalAgent[]>;
  chooseFolder(): Promise<string | null>;
  /** The system asks the person first. Null if they say no. */
  add(input: { name: string; kind: string; command: string; folder: string }): Promise<string | null>;
  switch(id: string, on: boolean): Promise<void>;
  /** Returns a function that stops listening. */
  listen(onChange: () => void): () => void;
}

/** Everything the interface needs from outside itself. Rust provides it in the app. */
export interface Bridge {
  open(): Promise<Opened>;
  startOver(): Promise<Opened>;
  link(code: string): Promise<Opened>;
  recover(recoveryKey: string): Promise<Opened>;
  useServer(address: string): Promise<Opened>;
  api<T>(method: Method, path: string[], options?: { query?: Query; body?: unknown }): Promise<T>;
  upload(file: File): Promise<Attachment>;
  file(id: string): Promise<ArrayBuffer>;
  /** False if the person decided not to save it. */
  saveFile(id: string, name: string): Promise<boolean>;
  openLink(url: string): Promise<void>;
  startsAtLogin(): Promise<boolean>;
  startAtLogin(on: boolean): Promise<void>;
  /** Missing where programs can't run, as in a browser. */
  local?: LocalAgents;
  /** Returns a function that stops listening. */
  listen(onEvent: (event: LiveEvent) => void, onConnection: (open: boolean) => void): () => void;
}

export class Failure extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.code = code;
  }

  /** The bridge fails with `{ code, message }`. Anything else is a fault in the app. */
  static from(error: unknown): Failure {
    if (error instanceof Failure) return error;
    if (typeof error === "object" && error && "code" in error && "message" in error) {
      return new Failure(String(error.code), String(error.message));
    }
    return new Failure("unknown", error instanceof Error ? error.message : String(error));
  }
}

export function pairs(query: Query = {}): [string, string][] {
  return Object.entries(query).flatMap(([name, value]) => (value === undefined ? [] : [[name, String(value)]]));
}

export let bridge: Bridge;

export async function connectBridge(): Promise<void> {
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    bridge = (await import("./dev")).devBridge;
  } else {
    bridge = (await import("./tauri")).tauriBridge;
  }
}

export function useBridge(replacement: Bridge): void {
  bridge = replacement;
}
