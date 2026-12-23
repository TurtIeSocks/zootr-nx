import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// `zootr app` ends this server by closing its input, which Vite only notices
// once something reads it.
if (process.env.ZOOTR_HANDS) process.stdin.resume();

// Port 1620 with strictPort, matching `build.devUrl` in tauri.conf.json.
// `make debug` can pick another and sets both: ZOOTR_DEV_PORT here, devUrl
// through `tauri dev --config`.
export default defineConfig({
  clearScreen: false,
  plugins: [react(), tailwindcss()],
  resolve: { tsconfigPaths: true },
  server: {
    port: Number(process.env.ZOOTR_DEV_PORT) || 1620,
    strictPort: true,
    // src-tauri builds into the root target/, which Vite would watch.
    watch: { ignored: ["**/target/**", "**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2022" },
  test: { environment: "jsdom", setupFiles: ["src/test/setup.ts"] },
});
