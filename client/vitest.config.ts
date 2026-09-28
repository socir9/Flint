import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    setupFiles: ["./tests/setup.ts"],
    include: ["tests/**/*.test.{ts,tsx}"],
    exclude: ["tests/e2e/**", "node_modules/**", "dist/**", "release/**"],
    maxWorkers: 2,
    clearMocks: true,
    restoreMocks: true,
    coverage: {
      provider: "v8",
      reporter: ["text", "json-summary", "html", "lcov"],
      reportsDirectory: "artifacts/coverage",
      include: [
        "src/main/environment.ts",
        "src/main/security.ts",
        "src/main/token-vault.ts",
        "src/shared/**/*.ts",
        "src/renderer/domain/**/*.ts",
        "src/renderer/features/messages/optimistic.ts",
        "src/renderer/features/messages/typing-throttle.ts",
        "src/renderer/features/uploads/upload-queue.ts",
        "src/renderer/features/voice-messages/recording-machine.ts",
        "src/renderer/services/**/*.ts",
        "src/renderer/state/**/*.ts",
      ],
      exclude: [
        "**/*.d.ts",
        "**/index.ts",
        "**/*.test.ts",
        "src/renderer/services/livekit/browser-driver.ts",
      ],
      thresholds: {
        statements: 85,
        branches: 85,
        functions: 85,
        lines: 85,
      },
    },
  },
});
