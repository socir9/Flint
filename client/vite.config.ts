import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => ({
  root: "src/renderer",
  plugins: [react()],
  base: "./",
  build: {
    outDir: "../../dist/renderer",
    emptyOutDir: true,
    sourcemap: true,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (
            /[\\/]node_modules[\\/](?:react|react-dom|react-router|react-router-dom)[\\/]/u.test(id)
          ) {
            return "react";
          }
          if (/[\\/]node_modules[\\/](?:@tanstack|zustand|zod)[\\/]/u.test(id)) {
            return "state";
          }
          return undefined;
        },
      },
    },
  },
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
  },
  ...(mode === "test"
    ? { define: { "import.meta.env.VITE_SERVICE_MODE": JSON.stringify("mock") } }
    : {}),
}));
