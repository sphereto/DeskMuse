import { createReadStream } from "node:fs";
import { resolve } from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import type { Connect, Plugin } from "vite";
import { defineConfig } from "vitest/config";

/** Lets a plain browser show Koharu. The app has her built in, so she is not copied into the build. */
const koharu = (): Plugin => {
  const serve = (server: { middlewares: Connect.Server }): void => {
    server.middlewares.use("/koharu.vrm", (_request, response) => {
      createReadStream(resolve(__dirname, "../../characters/koharu/model.vrm")).pipe(response);
    });
  };
  return { name: "koharu", configureServer: serve, configurePreviewServer: serve };
};

// Tauri expects a fixed dev port (see apps/stage/src-tauri/tauri.conf.json).
export default defineConfig({
  clearScreen: false,
  plugins: [svelte(), koharu()],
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
