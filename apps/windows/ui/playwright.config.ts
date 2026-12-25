import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "@playwright/test";

// The real server and the real interface, on ports of their own. Another port lets two runs work side by side.
const port = Number(process.env.HA_STAGE_PORT ?? 8791);
const server = `http://127.0.0.1:${port}`;
const app = `http://localhost:${port + 1}`;
// Every worker loads this file too, and finds the folder here.
const data = (process.env.HA_STAGE_DATA ??= mkdtempSync(join(tmpdir(), "home-agents-e2e-")));
const program = join(import.meta.dirname, "../../../target/debug", process.platform === "win32" ? "ha-server.exe" : "ha-server");

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  timeout: 30_000,
  expect: { timeout: 7_000 },
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  outputDir: `test-results/${port}`,
  use: {
    baseURL: app,
    actionTimeout: 7_000,
    channel: process.env.CI ? undefined : "chrome",
    viewport: { width: 1180, height: 760 },
    permissions: ["clipboard-read", "clipboard-write"],
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: [
    {
      command: `"${program}"`,
      url: `${server}/healthz`,
      // Every story starts with a new account, all from this one address.
      env: { HA_ADDR: `127.0.0.1:${port}`, HA_DB: join(data, "e2e.sqlite"), HA_ACCOUNTS_PER_HOUR: "200" },
    },
    { command: "npx vite", url: app, env: { HA_SERVER: server, PORT: String(port + 1) } },
  ],
});
