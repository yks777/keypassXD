import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

/**
 * `dev.html` is the standalone, self-contained build (no server needed).
 * The Vite dev entry lives in `dev.html`; this plugin serves it at `/` so
 * `npm run dev` keeps working exactly as before.
 */
function devEntry(): Plugin {
  return {
    name: "keypassxd-dev-entry",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req: { url?: string }, _res, next) => {
        if (req.url === "/" || req.url === "/index.html" || req.url?.startsWith("/index.html?")) {
          req.url = "/dev.html";
        }
        next();
      });
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), devEntry()],
  server: { host: "0.0.0.0", port: 5173, strictPort: true, allowedHosts: [".e2b.app", "localhost"] },
  preview: { host: "0.0.0.0", port: 4173 },
  build: {
    rollupOptions: {
      input: [
        new URL("dev.html", import.meta.url).pathname,
        new URL("index.html", import.meta.url).pathname,
      ],
    },
    // Inline every asset (fonts, favicon) so the output can be collapsed into a single HTML file.
    assetsInlineLimit: Number.MAX_SAFE_INTEGER,
    cssCodeSplit: false,
  },
});