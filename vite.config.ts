import path from "path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  optimizeDeps: {
    entries: ["src/main.tsx"],
    include: [
      "react",
      "react-dom",
      "react/jsx-runtime",
      "react-markdown",
      "remark-gfm",
      "jotai",
      "@tauri-apps/api/core",
      "@tauri-apps/api/event",
    ],
  },
  build: {
    // The CSP allows fonts from the app only, so an inlined data: font never loads.
    assetsInlineLimit: (file) => (file.endsWith(".woff2") ? false : undefined),
    // Single bundle on purpose. Manual vendor chunking split React into a chunk
    // that evaluated after a module needing it (createContext of undefined →
    // React never mounts → "loading" forever) — a load-order bug invisible in
    // `tauri dev`, which doesn't bundle. The bundle loads from disk in a desktop
    // app, so its size is a non-issue; raise the warning past it rather than
    // re-introducing fragile manual chunks. For real startup wins, lazy-load
    // heavy views (codemirror) with dynamic import() — safe, unlike manualChunks.
    chunkSizeWarningLimit: 2600,
    // Vite raises its default floor on every major. The system webview is not
    // ours to update (macOS in particular), so the floor stays explicit.
    target: ["chrome107", "edge107", "firefox104", "safari16"],
    // With a Chrome floor below 111, Lightning CSS rewrites every oklch() colour.
    cssTarget: "safari16",
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/vendor/**", "**/target/**", "**/.worktrees/**"] },
  },
});
