import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  base: "./",
  build: {
    assetsInlineLimit: 0,
    license: true,
    ...(mode === "roster" ? { rolldownOptions: { input: "roster.html" } } : {}),
  },
}));
