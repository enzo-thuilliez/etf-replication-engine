import { defineConfig, devices } from "@playwright/test";

// End-to-end run of the dashboard: the real HTTP API (`mcp-server http`), the real Vite dev
// server and a real Chromium, all on localhost. `pnpm run e2e` starts both servers itself.
const API_PORT = 8080; // the dev proxy's target, see vite.config.ts
const WEB_PORT = 5179;

export default defineConfig({
  testDir: "./e2e",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [["list"], ["github"]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${WEB_PORT}`,
    trace: "off",
    ...devices["Desktop Chrome"],
    // A preinstalled Chromium can stand in for the one Playwright downloads.
    launchOptions: process.env.PLAYWRIGHT_CHROMIUM_PATH
      ? { executablePath: process.env.PLAYWRIGHT_CHROMIUM_PATH }
      : {},
  },
  webServer: [
    {
      // Builds the server on first run, hence the long timeout.
      command: `cargo run --quiet -p mcp-server -- http --port ${API_PORT}`,
      cwd: "..",
      url: `http://127.0.0.1:${API_PORT}/securities`,
      timeout: 600_000,
      reuseExistingServer: !process.env.CI,
    },
    {
      command: `pnpm exec vite --host 127.0.0.1 --port ${WEB_PORT} --strictPort`,
      url: `http://127.0.0.1:${WEB_PORT}`,
      timeout: 60_000,
      reuseExistingServer: !process.env.CI,
    },
  ],
});
