import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// https://vitejs.dev/config/
export default defineConfig({
  // Tauri expects a fixed port and fails if it is already taken.
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 9245,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  plugins: [vue()],
  build: {
    target: "chrome105",
    // Keep CSS prefixes used by Tauri's WebKit builds.
    cssTarget: ["chrome105", "safari16.4"],
    sourcemap: false,
  },
});
