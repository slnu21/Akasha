import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// Tauri 개발 서버: 고정 포트, Rust 폴더는 감시 제외
export default defineConfig(async () => ({
  plugins: [react()],
  clearScreen: false,
  // 데스크톱 앱이 로컬에서 읽는 번들 — 코드 분할 이득이 없어 경고 기준만 올린다(cytoscape ≈ 450KB)
  build: { chunkSizeWarningLimit: 1024 },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/target/**"] },
  },
}));