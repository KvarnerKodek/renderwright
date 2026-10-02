import { defineConfig } from "vitest/config";

export default defineConfig({
  server: {
    proxy: { "/v1": process.env.RENDERWRIGHT_API ?? "http://127.0.0.1:8097" },
  },
  test: { environment: "node", include: ["test/**/*.test.ts"], reporters: ["verbose"] },
});
