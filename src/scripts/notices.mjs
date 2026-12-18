// THIRD-PARTY-NOTICES.md 만들기 — `npm run notices` (src/ 에서). 새 도구 없이 package-lock.json + `cargo metadata`.
// 카피레프트만으로 된 라이선스가 끼면 실패한다(종료 코드 1).

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { cargoRuntime, isLicenseFile, nonPermissive, npmRuntime, renderNotices } from "./notices-core.mjs";

const src = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const repo = path.join(src, "..");
const out = path.join(repo, "THIRD-PARTY-NOTICES.md");

const npm = npmRuntime(JSON.parse(fs.readFileSync(path.join(src, "package-lock.json"), "utf8")));
// 저장소 루트 = 가상 워크스페이스(core · cli · app) — 세 크레이트의 일반 의존을 모두 모은다
const meta = spawnSync("cargo", ["metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], { cwd: repo, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, shell: false });
if (meta.status !== 0) {
  console.error(meta.stderr);
  process.exit(2);
}
const cargo = cargoRuntime(JSON.parse(meta.stdout));

// 앱에 내장하는 글꼴(src/app/fonts) — 전문은 옆의 LICENSE-<이름>.txt
const fontDir = path.join(src, "app", "fonts");
const fonts = [
  { name: "Pretendard", license: "OFL-1.1", file: "LICENSE-Pretendard.txt" },
  { name: "Gowun Batang", license: "OFL-1.1", file: "LICENSE-GowunBatang.txt" },
];

const read = (dir) => {
  try {
    return fs
      .readdirSync(dir)
      .filter(isLicenseFile)
      .sort()
      .map((file) => ({ file, text: fs.readFileSync(path.join(dir, file), "utf8") }));
  } catch {
    return [];
  }
};
const texts = {};
for (const p of npm) texts[`npm:${p.name}@${p.version}`] = read(path.join(src, p.path));
for (const p of cargo) texts[`cargo:${p.name}@${p.version}`] = read(p.dir);
for (const f of fonts) texts[`font:${f.name}`] = [{ file: f.file, text: fs.readFileSync(path.join(fontDir, f.file), "utf8") }];

const bad = [...npm, ...cargo, ...fonts].filter((p) => nonPermissive(p.license));
fs.writeFileSync(out, renderNotices({ npm, cargo, fonts, texts }));
console.log(`THIRD-PARTY-NOTICES.md — npm ${npm.length} · cargo ${cargo.length} · 글꼴 ${fonts.length} · ${Math.round(fs.statSync(out).size / 1024)} KB`);
console.log("licenses:", [...new Set([...npm, ...cargo, ...fonts].map((p) => p.license))].sort().join(" | "));
if (bad.length) {
  console.error("permissive 가 아닌 라이선스:", bad.map((p) => `${p.name} ${p.version ?? ""} (${p.license})`).join(", "));
  process.exit(1);
}
