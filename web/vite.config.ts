/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { configDefaults } from "vitest/config";
import react from "@vitejs/plugin-react";

// The dev server forwards /api/* to the HTTP API (`make run-api`, 127.0.0.1:8080), so the
// browser only talks to one origin and the API needs no CORS.
const API_TARGET = "http://127.0.0.1:8080";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      "/api": {
        target: API_TARGET,
        rewrite: (path) => path.replace(/^\/api/, ""),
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
