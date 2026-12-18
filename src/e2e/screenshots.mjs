// README 스크린샷: 가상의 샘플 데이터로 실제 앱을 띄워 CDP 로 찍는다 → assets/screenshots/*.png
// 실행(src/ 에서): npm run screenshots  (먼저 `npx tauri build --no-bundle`)
// 실제 ~/.claude·knowledge 는 읽지도 쓰지도 않는다(AKASHA_KNOWLEDGE·AKASHA_USER_HOME 을 임시 폴더로).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launchApp, sleep } from "./cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const exe = resolve(here, "../../target/release/akasha-app.exe");
const out = resolve(here, "../../assets/screenshots");
const root = mkdtempSync(join(tmpdir(), "akasha-shots-"));
const K = join(root, "knowledge"), M = join(root, ".claude", "projects"), H = join(root, "home");
// 화면에 파일 경로가 보이므로 임시 폴더(사용자 이름이 들어감)를 빈 드라이브 문자로 연결해 보여 준다(subst, 끝나면 해제).
const drive = [..."ZYXWVUTSRQPONMLKJIHG"].find((l) => !existsSync(`${l}:\\`));
if (!drive) throw new Error("빈 드라이브 문자가 없음");
mkdirSync(M, { recursive: true });
execFileSync("subst", [`${drive}:`, root]);
process.on("exit", () => {
  try {
    execFileSync("subst", [`${drive}:`, "/D"]);
  } catch {
    /* 이미 해제됨 */
  }
});
const shownM = `${drive}:\\.claude\\projects`;
const D = join(root, "digest");
const at = (d) => `${d}T09:00:00+09:00`;
const put = (p, v) => {
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, typeof v === "string" ? v : JSON.stringify(v, null, 2));
};

// ---- 가상의 샘플 데이터(실존 프로젝트·사람과 무관) ----
put(join(K, "akasha.json"), { schemaVersion: 1, scanRoots: ["D:\\Workspace"], memoryRoot: shownM, digest: { rulesFile: join(D, "RULES.md"), skillDir: join(D, "skills") } });
put(join(H, ".claude", "CLAUDE.md"), "# 내 전역 지침\n\n<!-- akasha:begin -->\n@~/.claude/akasha/RULES.md\n<!-- akasha:end -->\n"); // 연결된 상태로 보이게

const projects = [
  ["ledger-desk", ["tauri", "react"], "2026-02-10", "2026-12-15", 412, "가계부 데스크톱"],
  ["trail-notes", ["jekyll"], "2026-03-05", "2026-11-02", 96, "등산 기록 블로그"],
  ["photo-sorter", ["python"], "2026-04-12", "2026-12-09", 158, "사진 정리 도구"],
  ["pocket-cli", ["rust"], "2026-05-20", "2026-12-11", 203, "메모 CLI"],
  ["focus-timer", ["dotnet", "wpf"], "2026-06-08", "2026-12-01", 177, "집중 타이머"],
  ["recipe-box", ["expo", "react"], "2026-08-15", "2026-12-16", 134, "레시피 앱"],
  ["home-dash", ["svelte", "node"], "2026-10-02", "2026-12-17", 61, "집 대시보드"],
];
const key = (name) => `Workspace-${name}`;
for (const [name, stack, first, last, commits] of projects)
  put(join(K, "projects", `p-${name}.json`), {
    id: `p-${name}`, type: "project", name, path: `D:\\Workspace\\${name}`,
    scan: { at: at("2026-12-17"), stack, git: { branch: "main", firstCommit: first, lastCommit: last, commits }, hasTasks: true, memoryDirs: [key(name)] },
  });

const mem = (folder, name, desc, body, day) => {
  const p = join(M, folder, "memory", `${name}.md`);
  put(p, `---\nname: ${name}\ndescription: ${desc}\nmetadata:\n  type: feedback\n---\n\n${body}\n`);
  const t = new Date(`${day}T10:00:00+09:00`);
  utimesSync(p, t, t);
};
const L = key("ledger-desk"), T = key("trail-notes"), P = key("photo-sorter"), C = key("pocket-cli"), F = key("focus-timer"), R = key("recipe-box"), Hd = key("home-dash");
mem(L, "report-in-korean", "보고는 한국어로", "진행 보고가 영어로 흘러 사용자가 지적했다.\n\n**Why:** 사용자는 한국어로 읽는다.\n**How to apply:** 짧은 진행 보고까지 한국어로.", "2026-03-02");
mem(R, "korean-replies", "답은 한국어", "영어로 답했다가 「한글로」 지적을 받았다. 같은 일이 [[report-in-korean]] 에도 있었다.", "2026-09-01");
mem(C, "lang-ko", "한국어 우선", "커밋 본문·문서·보고는 한국어 우선.", "2026-06-02");
mem(L, "check-commit-before-merge", "커밋 확인 후 머지", "add 실패를 확인하지 않고 worktree 를 지워 미커밋 작업을 잃었다.\n\n- `git status` 로 커밋을 확인한 뒤 머지\n- worktree 삭제는 맨 마지막", "2026-04-20");
mem(F, "merge-after-commit", "머지는 커밋 성공 뒤", "훅이 커밋을 거부했는데 머지까지 이어서 실행됐다.", "2026-07-11");
mem(L, "see-the-screen", "화면을 보고 말하기", "자동 검증은 통과했는데 모달 포커스가 깨져 있었다. 스크린샷으로 직접 확인한 뒤에 「된다」고 말한다.", "2026-05-08");
mem(R, "render-before-done", "렌더 확인", "탭 전환 애니메이션이 dev 서버에서만 정상이었다. 배포 빌드에서 화면을 확인한다.", "2026-10-03");
mem(F, "release-build-focus", "배포 빌드에서 포커스", "dev 에서는 재현되지 않는 포커스 문제가 배포 빌드에서 나왔다.", "2026-08-21");
mem(L, "bom-for-korean", "한글 스크립트는 BOM", "PowerShell 5.1 이 BOM 없는 한글 스크립트를 깨뜨렸다.", "2026-03-18");
mem(P, "utf8-stdout", "표준출력 UTF-8", "파이썬 출력의 한글이 콘솔에서 깨졌다. 표준입출력을 UTF-8 로 명시.", "2026-05-02");
mem(F, "tooltip-not-list", "설명은 ? 에", "설정 화면에 설명을 늘어놓았더니 밀도가 높아 읽히지 않았다. ? 툴팁으로 숨겼다.", "2026-07-30");
mem(L, "help-in-tooltip", "도움말 툴팁", "필터 설명을 ? 아이콘 안으로 옮겼다.", "2026-06-14");
mem(L, "money-as-integer", "금액은 정수", "부동소수 오차로 합계가 1원 어긋났다. 금액은 원 단위 정수로 저장.", "2026-02-25");
mem(R, "four-tabs", "하단 탭 4개", "탭이 5개가 되자 라벨이 잘렸다.", "2026-09-20");
mem(P, "commit-fixtures", "테스트 사진 커밋", "작은 샘플 사진은 fixtures/ 로 커밋해 두면 테스트가 단순하다.", "2026-06-30");
mem(C, "generate-fixtures", "테스트 데이터는 생성", "테스트 데이터는 커밋하지 않고 생성 스크립트만 커밋한다 — 저장소가 커졌다.", "2026-08-05");
mem(Hd, "background-long-jobs", "긴 작업은 백그라운드", "빌드를 앞에서 기다리느라 세션이 멈췄다. 백그라운드로 돌리고 끝나면 알림.", "2026-11-12");
mem(P, "long-scan-background", "긴 스캔", "사진 1만 장 스캔은 백그라운드로.", "2026-10-22");
mem(T, "next-session-note", "다음 세션 메모", "마무리할 때 다음 세션 시작 메시지를 남겨 두니 이어 가기가 빨랐다.", "2026-04-02");
mem(Hd, "handoff-note", "인계 메모", "TASKS.md 의 다음 단계를 갱신하고 끝낸다.", "2026-11-28");
mem(T, "image-alt", "이미지 alt", "모든 사진에 alt 를 단다.", "2026-03-22");
mem(C, "clap-derive", "clap derive", "인자 파싱은 clap derive 로 통일.", "2026-07-04");

const user = (d) => ({ by: "user", at: at(d) });
const rule = (id, domain, title, scope, rationale, ev, created, approved, extra = {}) =>
  put(join(K, "rules", `${id}.json`), {
    id, type: "rule", title, domain, status: extra.status ?? (approved ? "global" : "candidate"), scope, rationale,
    evidence: ev.map((ref) => ({ ref })), ...(extra.appliesTo ? { appliesTo: extra.appliesTo } : {}),
    created: { by: "agent:claude", at: at(created) }, ...(approved ? { approved: user(approved) } : {}),
  });
const m = (folder, name) => `mem:${folder}/${name}`;
rule("R-COM-001", "comm", "사용자에게 보이는 텍스트는 짧은 진행 보고까지 한국어로", { text: "모든 세션" }, "세 저장소에서 따로 지적받았다", [m(L, "report-in-korean"), m(R, "korean-replies"), m(C, "lang-ko")], "2026-09-02", "2026-09-03");
rule("R-GIT-001", "git", "커밋 성공을 확인한 뒤에만 머지·worktree 삭제", { text: "모든 저장소" }, "미커밋 작업을 잃은 적이 있다", [m(L, "check-commit-before-merge"), m(F, "merge-after-commit")], "2026-07-12", "2026-07-13");
rule("R-VER-001", "verify", "화면을 직접 확인하기 전에 「된다」고 말하지 않는다", { text: "UI 가 있는 모든 프로젝트" }, "자동 검증이 못 잡는 모달·포커스 문제가 반복됐다", [m(L, "see-the-screen"), m(R, "render-before-done")], "2026-10-04", "2026-10-05", { appliesTo: ["p-ledger-desk", "p-recipe-box", "p-focus-timer"] });
rule("R-ENV-001", "env", "PowerShell 5.1 한글: 스크립트는 BOM, 표준입출력은 UTF-8 명시", { text: "이 PC 의 모든 세션" }, "한글이 조용히 깨지는 사고가 두 저장소에서 났다", [m(L, "bom-for-korean"), m(P, "utf8-stdout")], "2026-05-03", "2026-05-04");
rule("R-UI-001", "ui", "설명은 나열하지 말고 ? 툴팁에 숨긴다", { text: "데스크톱 도구 UI", stacks: ["tauri", "wpf"] }, "한 시야의 밀도를 낮춘다", [m(F, "tooltip-not-list"), m(L, "help-in-tooltip")], "2026-07-31", "2026-08-01", { appliesTo: ["p-ledger-desk", "p-focus-timer"] });
rule("R-WF-001", "workflow", "작업 단위를 마무리할 때 다음 세션 시작 메시지를 남긴다", { text: "모든 프로젝트" }, "새 세션이 맥락 없이 시작하는 비용이 크다", [m(T, "next-session-note"), m(Hd, "handoff-note")], "2026-11-29", "2026-11-30");
rule("R-DAT-001", "data", "금액은 원 단위 정수로 저장한다", { text: "ledger-desk", projects: ["p-ledger-desk"] }, "부동소수 오차로 합계가 어긋났다", [m(L, "money-as-integer")], "2026-02-26", "2026-02-27", { status: "project" });
rule("R-UI-002", "ui", "모바일 하단 탭은 4개까지", { text: "recipe-box", projects: ["p-recipe-box"] }, "5개부터 라벨이 잘렸다", [m(R, "four-tabs")], "2026-09-21", "2026-09-22", { status: "project" });
rule("R-VER-002", "verify", "UI 상호작용 변경(모달·포커스·키보드)은 배포 빌드에서도 확인한다", { text: "패키징하는 데스크톱·모바일 앱" }, "dev 서버에서 재현되지 않는 문제가 두 저장소에서 나왔다", [m(F, "release-build-focus"), m(R, "render-before-done")], "2026-12-10", null);
rule("R-ENV-002", "env", "오래 걸리는 빌드·스캔은 백그라운드로 돌리고 끝나면 알린다", { text: "이 PC 의 모든 세션" }, "앞에서 기다리느라 세션이 멈췄다", [m(Hd, "background-long-jobs"), m(P, "long-scan-background")], "2026-12-14", null);
put(join(K, "conflicts", "C-01.json"), {
  id: "C-01", type: "conflict", topic: "테스트 데이터를 저장소에 커밋하는가", status: "open",
  members: [{ ref: m(P, "commit-fixtures"), claim: "작은 샘플은 fixtures/ 로 커밋" }, { ref: m(C, "generate-fixtures"), claim: "생성 스크립트만 커밋" }],
  proposal: { text: "1MB 이하 샘플만 커밋하고, 큰 데이터는 생성 스크립트로", by: "agent:claude" }, created: { by: "agent:claude", at: at("2026-12-12") },
});

// ---- 찍기 ----
mkdirSync(out, { recursive: true });
const app = await launchApp(exe, { env: { AKASHA_KNOWLEDGE: K, AKASHA_USER_HOME: H }, profileDir: root });
const p = app.page;
const text = (sel) => `(document.querySelector(${JSON.stringify(sel)})?.textContent ?? "")`;
const shot = async (name) => {
  await sleep(900);
  writeFileSync(join(out, `${name}.png`), await p.screenshot());
  console.log("찍음", `assets/screenshots/${name}.png`);
};
try {
  await p.waitFor(`window.__akasha?.scene() && ${text("#layers")}.includes("프로젝트")`, 20000);
  const counts = await p.eval(`window.__akasha.scene().counts()`);
  console.log("그래프", JSON.stringify(counts));
  await p.waitFor(`!${text("#connbtn")}.includes("연결")`, 5000).catch(() => console.log("경고: 연결 버튼이 보임"));
  await shot("map");

  // 규칙 하나 → 연결된 것만 남고 서랍에 근거
  await p.eval(`window.__akasha.scene().focus("R-COM-001", "root")`);
  await p.waitFor(`${text("#drawer.open h2")}.includes("한국어")`);
  await shot("rule");

  // 근거 메모리 본문
  await p.eval(`window.__akasha.scene().focus("mem:${R}/korean-replies", "root")`);
  await p.waitFor(`${text("#drawer .mdbody")}.includes("한글로")`);
  await shot("memory");

  // 결정 대기열(규칙 목록)
  await p.key("Escape");
  await p.eval(`document.querySelector("#listbtn").click()`);
  await p.waitFor(`document.querySelectorAll("#queue .qrow").length >= 2`);
  await shot("queue");
} finally {
  await app.close();
}
execFileSync("subst", [`${drive}:`, "/D"]);
rmSync(root, { recursive: true, force: true });
