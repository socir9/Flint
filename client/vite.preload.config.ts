import { defineConfig } from "vite";

export default defineConfig({
  build: {
    outDir: "dist/electron/preload",
    emptyOutDir: true,
    sourcemap: true,
    lib: {
      entry: "src/preload/index.ts",
      formats: ["cjs"],
      fileName: () => "index.cjs",
    },
    rollupOptions: {
      external: ["electron"],
    },
  },
});
