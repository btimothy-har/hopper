import { defineConfig } from "vitest/config";

export default defineConfig({
  build: { emptyOutDir: true },
  server: {
    proxy: {
      // The server only takes a write that comes from its own page, and tells by the `Host` header.
      "/api": { target: "http://127.0.0.1:7430", changeOrigin: false },
    },
  },
  test: { include: ["tests/*.test.{ts,tsx}"] },
});
