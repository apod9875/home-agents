import { invoke, type InvokeArgs, type InvokeOptions } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { LiveEvent } from "../types";
import { type Bridge, Failure, pairs } from ".";

async function call<T>(command: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  try {
    return await invoke<T>(command, args, options);
  } catch (error) {
    throw Failure.from(error);
  }
}

export const tauriBridge: Bridge = {
  open: () => call("open"),
  startOver: () => call("start_over"),
  link: (code) => call("link", { code }),
  recover: (recoveryKey) => call("recover", { recoveryKey }),
  useServer: (address) => call("use_server", { address }),
  api: (method, path, { query, body } = {}) => call("api", { method, path, query: pairs(query), body: body ?? null }),
  upload: async (file) => {
    // Headers carry plain ASCII only, so other letters are escaped the way JSON does it.
    const name = JSON.stringify(file.name).replace(
      /[^\x20-\x7e]/g,
      (letter) => `\\u${letter.charCodeAt(0).toString(16).padStart(4, "0")}`,
    );
    const headers = { "file-name": name, "file-type": file.type || "application/octet-stream" };
    return call("upload", new Uint8Array(await file.arrayBuffer()), { headers });
  },
  file: (id) => call("file", { id }),
  saveFile: (id, name) => call("save_file", { id, name }),
  openLink: (url) => call("open_link", { url }),
  startsAtLogin: () => call("starts_at_login"),
  startAtLogin: (on) => call("start_at_login", { on }),
  local: {
    programs: () => call("known_programs"),
    list: () => call("local_agents"),
    chooseFolder: () => call("choose_folder"),
    add: (input) => call("add_local_agent", { input }),
    switch: (id, on) => call("switch_local_agent", { id, on }),
    listen(onChange) {
      const stop = listen("local-agents", onChange);
      return () => void stop.then((unlisten) => unlisten());
    },
  },
  listen(onEvent, onConnection) {
    const stops = [
      listen<LiveEvent>("live", ({ payload }) => onEvent(payload)),
      listen<boolean>("connection", ({ payload }) => onConnection(payload)),
    ];
    return () => stops.forEach((stop) => void stop.then((unlisten) => unlisten()));
  },
};
