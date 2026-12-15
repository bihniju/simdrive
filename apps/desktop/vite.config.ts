import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  build: { target: "es2021", outDir: "dist", emptyOutDir: true },
  server: { port: 1420, strictPort: true },
});
