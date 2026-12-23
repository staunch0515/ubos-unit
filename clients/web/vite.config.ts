import { defineConfig, loadEnv } from "vite";
import react from "@vitejs/plugin-react";

// The Server serves the build at /app (`server.web_root`, `ubos-server --web clients/web/dist`).
// `npm run dev` proxies the API to a Server on UBOS_SERVER (default http://127.0.0.1:8080).
export default defineConfig(({ mode }) => ({
  base: "/app/",
  plugins: [react()],
  build: { outDir: "dist", sourcemap: false, target: "es2022", chunkSizeWarningLimit: 700 },
  server: {
    // the design tokens are read from the specification (docs/50-system/40-systems/06-wsp/design)
    fs: { allow: ["../.."] },
    proxy: { "/api": loadEnv(mode, ".", "UBOS_").UBOS_SERVER ?? "http://127.0.0.1:8080" },
  },
}));
