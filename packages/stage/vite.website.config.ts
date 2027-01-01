import { resolve } from "node:path";
import { defineConfig } from "vite";

// The live Koharu of the website: one file that `website/site.js` loads when it can (docs/guides/website.md).
export default defineConfig({
  publicDir: false,
  build: {
    target: "es2022",
    outDir: resolve(__dirname, "../../website/live"),
    emptyOutDir: false,
    chunkSizeWarningLimit: 1200,
    // The letters of her words come inside the file, decoded there (the site allows no data: fonts).
    assetsInlineLimit: 40_000,
    modulePreload: false,
    rollupOptions: {
      input: resolve(__dirname, "src/website.ts"),
      preserveEntrySignatures: "strict",
      output: { format: "es", entryFileNames: "koharu.min.js", inlineDynamicImports: true },
    },
  },
});
