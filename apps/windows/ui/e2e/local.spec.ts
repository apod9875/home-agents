// The interface with a stand-in for the app's Rust side, so everything that goes through
// Tauri's commands is used here too. The stand-in plays a program that answers in capitals.

import { expect, test } from "@playwright/test";
import { picture } from "./picture";

test("an agent runs on this computer, answers, and can be switched off", async ({ page }) => {
  await page.addInitScript(() => {
    let token = "";
    let next = 1;
    const calls = new Map<number, (payload: unknown) => void>();
    const listeners = new Map<string, number>();
    const agents: any[] = [];
    const tell = (event: string, payload: unknown) => calls.get(listeners.get(event) ?? 0)?.({ event, id: 0, payload });
    const send = async (method: string, path: string, body?: unknown, as = token) => {
      const response = await fetch(`/api/v1/${path}`, { method, headers: { ...(as && { authorization: `Bearer ${as}` }), "content-type": "application/json" }, body: body == null ? undefined : JSON.stringify(body) });
      const text = await response.text();
      const answer = text ? JSON.parse(text) : null;
      if (!response.ok) throw answer.error;
      return answer;
    };
    const answerMessages = async (agent: any, credential: string) => {
      for (let since = ""; ; ) {
        const inbox = await send("GET", `inbox?wait=5${since}`, undefined, credential);
        for (const { message, cursor } of inbox.items) {
          since = `&since=${cursor}`;
          if (agent.on) await send("POST", `chats/${message.chatId}/messages`, { text: message.text.toUpperCase(), replyTo: message.id }, credential);
        }
      }
    };
    const commands: Record<string, (args: any) => unknown> = {
      "plugin:event|listen": ({ event, handler }) => { listeners.set(event, handler); return handler; },
      "plugin:event|unlisten": () => null,
      open: async () => {
        const session = await send("POST", "accounts", {});
        token = session.token;
        const socket = new WebSocket(`ws://${location.host}/api/v1/ws?token=${token}`);
        socket.onmessage = ({ data }) => { const event = JSON.parse(data); tell("live", event.type === "ready" ? { type: "resync" } : event); };
        return { server: location.origin, account: session.account };
      },
      api: ({ method, path, query, body }) => send(method, path.map(encodeURIComponent).join("/") + (query.length ? `?${new URLSearchParams(query)}` : ""), body),
      starts_at_login: () => false,
      known_programs: () => [{ kind: "claude_code", name: "Claude Code", command: "claude -p", installed: false }, { kind: "codex", name: "Codex", command: "codex exec -", installed: true }],
      local_agents: () => agents.map((agent) => ({ ...agent })),
      choose_folder: () => "/work/website",
      add_local_agent: async ({ input }) => {
        if (input.command.startsWith("missing")) throw { code: "program", message: 'Couldn\'t start "missing": it wasn\'t found. Install it, or enter its full path.' };
        const { code } = await send("POST", "pairing-codes");
        const paired = await send("POST", "pair", { code, name: input.name, kind: input.kind }, "");
        const agent = { id: paired.agent.id, command: input.command, folder: input.folder, on: true, problem: null };
        agents.push(agent);
        void answerMessages(agent, paired.token);
        tell("local-agents", null);
        return agent.id;
      },
      switch_local_agent: ({ id, on }) => { agents.find((agent) => agent.id === id).on = on; tell("local-agents", null); return null; },
    };
    Object.assign(window, {
      __TAURI_INTERNALS__: {
        invoke: async (name: string, args: any) => { const run = commands[name]; if (!run) throw { code: "unknown", message: `no command ${name}` }; return run(args ?? {}); },
        transformCallback: (callback: (payload: unknown) => void) => { calls.set(next, callback); return next++; },
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    });
  });

  await page.goto("/");
  await page.getByText("Or run one on this computer").click();
  await expect(page.getByRole("combobox", { name: "Program" })).toHaveValue("codex");
  await expect(page.getByRole("textbox", { name: "Command" })).toHaveValue("codex exec -");
  await page.getByRole("textbox", { name: "Name" }).fill("Local helper");
  await page.getByRole("button", { name: "Run on this computer" }).click();
  await expect(page.getByRole("alert")).toHaveText(/Choose a folder/);
  await page.getByRole("button", { name: "Choose a folder" }).click();
  await expect(page.getByText("/work/website")).toBeVisible();
  await page.getByRole("textbox", { name: "Command" }).fill("missing --now");
  await page.getByRole("button", { name: "Run on this computer" }).click();
  await expect(page.getByRole("alert")).toHaveText(/Install it, or enter its full path/);
  // The open form is taller than the window. Both of its ends can be reached.
  const main = page.getByRole("main");
  for (const [size, width, height] of [["small", 760, 600], ["light", 1180, 760]] as const) {
    await page.setViewportSize({ width, height });
    await main.evaluate((element) => element.scrollTo(0, 0));
    await expect(page.getByRole("heading", { name: "Connect your first agent" })).toBeInViewport({ ratio: 1 });
    await picture(page, `${size}-local-top`);
    await main.evaluate((element) => element.scrollTo(0, element.scrollHeight));
    await expect(page.getByRole("button", { name: "Run on this computer" })).toBeInViewport({ ratio: 1 });
    await picture(page, `${size}-local-end`);
  }
  await page.getByRole("textbox", { name: "Command" }).fill("codex exec -");
  await page.getByRole("button", { name: "Run on this computer" }).click();

  await page.getByRole("button", { name: "Message Local helper" }).click();
  await page.getByRole("combobox", { name: "Message" }).fill("ship it");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("log").getByText("SHIP IT", { exact: true })).toBeVisible();

  await page.getByRole("button", { name: "Agents", exact: true }).click();
  await page.getByRole("main").getByRole("button", { name: /Local helper.*On this computer/ }).click();
  const sheet = page.getByRole("dialog");
  await expect(sheet).toContainText("codex exec -");
  await picture(page, "light-local-agent");
  const answers = sheet.getByRole("checkbox", { name: "Answer while Home Agents is open" });
  await expect(answers).toBeChecked();
  await answers.click();
  await expect(answers).not.toBeChecked();
  await sheet.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("main").getByRole("button", { name: /Local helper.*Switched off/ })).toBeVisible();
});
