/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { configDefaults } from "vitest/config";
import react from "@vitejs/plugin-react";

// The dev server forwards /api/* to the HTTP API (`make run-api`, 127.0.0.1:8080) and /agent/*
// to the agent chat service (`make run-agent-api`, 127.0.0.1:8090), so the browser only talks
// to one origin and neither needs CORS.
const API_TARGET = "http://127.0.0.1:8080";
const AGENT_TARGET = "http://127.0.0.1:8090";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      "/api": {
        target: API_TARGET,
        rewrite: (path) => path.replace(/^\/api/, ""),
      },
      "/agent": {
        target: AGENT_TARGET,
        rewrite: (path) => path.replace(/^\/agent/, ""),
      },
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    // Playwright runs e2e/ (`pnpm run e2e`), not Vitest.
    exclude: [...configDefaults.exclude, "e2e/**"],
  },
});
