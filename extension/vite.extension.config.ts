import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const extSrc = path.resolve(__dirname, "src");
const extDist = path.resolve(__dirname, process.env.EXT_OUT_DIR || "dist");

export default defineConfig({
  root: extSrc,
  base: "/",
  plugins: [react()],
  build: {
    target: "esnext",
    outDir: extDist,
    emptyOutDir: true,
    modulePreload: false,
    rollupOptions: {
      input: {
        popup: path.join(extSrc, "popup/popup.html"),
        options: path.join(extSrc, "options/options.html"),
        log: path.join(extSrc, "log/log.html"),
        blocked: path.join(extSrc, "blocked/blocked.html"),
      },
      output: {
        entryFileNames: "assets/[name]-[hash].js",
        chunkFileNames: "assets/[name]-[hash].js",
        assetFileNames: "assets/[name]-[hash][extname]",
      },
    },
  },
});
