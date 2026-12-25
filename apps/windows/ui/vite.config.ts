import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const server = process.env.HA_SERVER ?? "http://localhost:8787";

export default defineConfig({
  plugins: [react()],
  build: { target: "chrome120" },
  server: {
    port: Number(process.env.PORT ?? 1420),
    strictPort: true,
    // Lets the interface run in a browser during development. See src/bridge/dev.ts.
    proxy: {
      "/api": {
        target: server,
        ws: true,
        configure(proxy) {
          proxy.on("proxyReqWs", (outgoing, incoming) => {
            const token = new URL(incoming.url ?? "", server).searchParams.get("token");
            if (token) outgoing.setHeader("authorization", `Bearer ${token}`);
          });
        },
      },
    },
  },
  test: { environment: "jsdom", include: ["tests/**/*.test.{ts,tsx}"], setupFiles: "tests/setup.ts", restoreMocks: true },
});
