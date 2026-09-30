import react from "@vitejs/plugin-react";
import { defineConfig, loadEnv } from "vite";

import { resolveApiBaseUrl, resolveRendererCspSources } from "./src/shared/api-endpoint";

export default defineConfig(({ mode }) => {
  const environment = loadEnv(mode, process.cwd(), "VITE_");
  const apiBaseUrl = resolveApiBaseUrl(mode, environment.VITE_API_BASE_URL);
  const cspSources = resolveRendererCspSources(
    mode,
    apiBaseUrl,
    environment.VITE_PUBLIC_CONNECT_ORIGINS_JSON,
  );

  const endpointCsp = {
    name: "orbitchat-endpoint-csp",
    transformIndexHtml(html: string) {
      return html
        .replace("__ORBITCHAT_CONNECT_ORIGINS__", cspSources.connect.join(" "))
        .replace("__ORBITCHAT_IMAGE_ORIGINS__", cspSources.images.join(" "));
    },
  };

  return {
    root: "src/renderer",
    plugins: [react(), endpointCsp],
    base: "./",
    build: {
      outDir: "../../dist/renderer",
      emptyOutDir: true,
      sourcemap: true,
      rollupOptions: {
        output: {
          manualChunks(id: string) {
            if (
              /[\\/]node_modules[\\/](?:react|react-dom|react-router|react-router-dom)[\\/]/u.test(
                id,
              )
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
  };
});
