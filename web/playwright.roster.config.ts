import { defineConfig } from "@playwright/test";
import ledger from "./playwright.config";
export default defineConfig({
  ...ledger,
  webServer: undefined,
  testMatch: "**/*.roster.ts",
});
