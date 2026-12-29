import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: { port: 1440, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  clearScreen: false,
  build: { target: "chrome120" },
  test: { include: ["tests/**/*.test.js"] },
});
