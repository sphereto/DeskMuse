import { resolve } from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

// Tauri expects a fixed dev port (see apps/stage/src-tauri/tauri.conf.json).
export default defineConfig({
  clearScreen: false,
  plugins: [svelte()],
  server: { port: 1420, strictPort: true },
  build: {
    target: "es2022",
    chunkSizeWarningLimit: 1200,
    // Two pages: the transparent Stage (index.html) and the ordinary Chat window (companion.html).
    rollupOptions: {
      input: {
        stage: resolve(__dirname, "index.html"),
        companion: resolve(__dirname, "companion.html"),
        bar: resolve(__dirname, "bar.html"),
        history: resolve(__dirname, "history.html"),
        panel: resolve(__dirname, "panel.html"),
      },
    },
  },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
});
