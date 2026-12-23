import { defineConfig } from "@playwright/test";
const port = Number(process.env.FJELL_DEMO_PORT ?? 4317);
if (!Number.isInteger(port) || port < 1024 || port > 65535)
  throw new Error("Choose a local, unprivileged test port.");
export default defineConfig({
  webServer: {
    command: "npm run preview:guide",
    url: "http://127.0.0.1:4318",
    reuseExistingServer: false,
  },
  testDir: "tests",
  timeout: 120_000,
  workers: 1,
  reporter: "list",
  use: {
    baseURL: `http://127.0.0.1:${port}/`,
    reducedMotion: "reduce",
    trace: "retain-on-failure",
    launchOptions: {
      executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
    },
  },
});
