import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig({
  root: __dirname,
  base: "./",
  publicDir: resolve(__dirname, "../../../characters/koharu"),
  resolve: { dedupe: ["three"] },
  server: { port: 1430, fs: { allow: [resolve(__dirname, "../../..")] } },
  build: {
    target: "es2022",
    outDir: resolve(__dirname, "../dist-demo"),
    emptyOutDir: true,
    copyPublicDir: false,
    assetsInlineLimit: 10_000_000,
    chunkSizeWarningLimit: 2000,
    modulePreload: { polyfill: false },
  },
});
