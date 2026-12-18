import { defineConfig } from "vitest/config";

// 프론트 순수 로직(배치·겹침 완화·신선도·마크다운)만. 데이터 읽기·검증은 Rust core(`cargo test`).
export default defineConfig({
  test: {
    environment: "node",
    include: ["app/**/*.test.ts", "scripts/**/*.test.mjs"],
  },
});