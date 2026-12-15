import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const isWin =
  process.env.TAURI_ENV_PLATFORM === "windows" || process.platform === "win32";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: isWin ? "chrome105" : "safari15", outDir: "dist" },
});
