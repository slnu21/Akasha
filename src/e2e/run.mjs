// 통합 테스트: 실제 앱(target/release/akasha-app.exe)을 임시 knowledge 로 띄워 CDP 로 조작·확인.
// 실행: npm run e2e  (먼저 `npx tauri build --no-bundle`)
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launchApp, sleep } from "./cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const exe = resolve(here, "../../target/release/akasha-app.exe");
const root = mkdtempSync(join(tmpdir(), "akasha-e2e-"));
const K = join(root, "knowledge"), M = join(root, "memories");
const at = (d) => `${d}T00:00:00Z`;
const put = (p, v) => {
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, typeof v === "string" ? v : JSON.stringify(v, null, 2));
};

// ---- 고정 데이터 ----
// digest 는 반드시 임시 폴더로 — 기본값(~/.claude/…)이면 실제 RULES.md 를 테스트 데이터로 덮는다.
const D = join(root, "digest"), RULES = join(D, "RULES.md"), SKILLS = join(D, "skills");
put(join(K, "akasha.json"), { schemaVersion: 1, scanRoots: [root], memoryRoot: M, digest: { rulesFile: RULES, skillDir: SKILLS } });
put(RULES, "<!-- akasha:generated — 설치된 상태 흉내 -->\n"); // 설치돼 있어야 앱이 판단 뒤 다시 만든다
const proj = (id, name, first, dirs) => ({
  id, type: "project", name, path: join(root, name),
  scan: { at: at("2026-11-28"), stack: ["tauri", "react"], git: { branch: "main", firstCommit: first, lastCommit: "2026-11-20", commits: 40 }, hasTasks: true, memoryDirs: dirs },
});
put(join(K, "projects", "p-alpha.json"), proj("p-alpha", "alpha", "2026-06-01", ["W-alpha"]));
put(join(K, "projects", "p-beta.json"), proj("p-beta", "beta", "2026-08-01", []));
put(join(K, "rules", "R-GIT-001.json"), {
  id: "R-GIT-001", type: "rule", title: "커밋 성공을 확인한 뒤에만 머지", domain: "git", status: "global", scope: { text: "모든 저장소" },
  rationale: "미커밋 작업이 지워진 적이 있다", evidence: [{ ref: "mem:W/guard-merge" }], created: { by: "agent:seed", at: at("2026-10-31") }, approved: { by: "user", at: at("2026-11-01") },
});
put(join(K, "rules", "R-UI-001.json"), {
  id: "R-UI-001", type: "rule", title: "설명은 나열하지 말고 ?에 숨긴다", domain: "ui", status: "candidate", scope: { text: "데스크톱 도구 UI", stacks: ["tauri"] },
  rationale: "한 시야의 밀도를 낮춘다", appliesTo: ["p-alpha"], created: { by: "agent:s1", at: at("2026-11-27") },
});
put(join(K, "conflicts", "C-01.json"), {
  id: "C-01", type: "conflict", topic: "소스 편집에 heredoc 을 써도 되는가", status: "open",
  members: [{ ref: "mem:W/heredoc-ok", claim: "대량 치환은 스크립트로 해도 안전" }, { ref: "mem:W-alpha/edit-first", claim: "Edit 도구가 먼저" }],
  proposal: { text: "소스 편집은 Edit 도구가 기본", by: "agent:s2" }, created: { by: "agent:s2", at: at("2026-11-22") },
});
const mem = (folder, name, desc, body) => put(join(M, folder, "memory", `${name}.md`), `---\nname: ${name}\ndescription: ${desc}\nmetadata:\n  type: feedback\n---\n\n${body}\n`);
mem("W", "guard-merge", "커밋 확인 후 머지", "**Why:** 지워진 적이 있다\n- `git status` 확인\n- 관련: [[edit-first]]");
mem("W", "heredoc-ok", "heredoc 괜찮다", "대량 치환은 스크립트로.");
mem("W-alpha", "edit-first", "Edit 먼저", "Edit 도구가 먼저다. <script>bad()</script>");
mem("W-alpha", "alpha-note", "alpha 메모", "알파 프로젝트 메모");

// ---- 실행 ----
let failures = 0;
const check = async (label, fn) => {
  try {
    await fn();
    console.log("PASS", label);
  } catch (e) {
    failures++;
    console.log("FAIL", label, "—", e.message);
  }
};
// 홈도 임시 폴더로 — 실제 ~/.claude 를 읽거나(연결 상태) 쓰지 않게.
const H = join(root, "home");
mkdirSync(join(H, "Downloads"), { recursive: true }); // 내보내기 위치
// USERPROFILE 을 바꾸면 WebView2 가 뜨지 않는다 → Akasha 만 보는 AKASHA_USER_HOME 으로.
const app = await launchApp(exe, { env: { AKASHA_KNOWLEDGE: K, AKASHA_USER_HOME: H }, profileDir: root });
const p = app.page;
const text = (sel) => `(document.querySelector(${JSON.stringify(sel)})?.textContent ?? "")`;
const drawerTitle = () => p.eval(text("#drawer.open h2"));

try {
  await check("그래프가 뜨고 레이어 개수가 맞다", async () => {
    await p.waitFor(`window.__akasha?.scene() && ${text("#layers")}.includes("프로젝트")`);
    const counts = await p.eval(`window.__akasha.scene().counts()`);
    if (counts.proj !== 2 || counts.mem !== 4 || counts.rule !== 2 || counts.conf !== 1) throw new Error(JSON.stringify(counts));
  });

  await check("Claude Code 에 연결 안 됨 → HUD 에 연결 버튼, 누르면 바뀌는 것을 먼저 보여 준다", async () => {
    await p.waitFor(`${text("#connbtn")}.includes("Claude Code 에 연결")`);
    await p.eval(`document.querySelector("#connbtn").click()`);
    await p.waitFor(`${text("#connect")}.includes("CLAUDE.md")`);
    // 「나중에」 — 아무것도 쓰지 않고 닫힌다
    await p.eval(`[...document.querySelectorAll("#connect .btn")].find((b) => b.textContent === "나중에").click()`);
    await p.waitFor(`!document.querySelector("#connect")`);
    if (existsSync(join(H, ".claude"))) throw new Error("나중에를 눌렀는데 ~/.claude 가 생김");
  });

  await check("결정 대기 = 2 (충돌 + 후보 규칙)", async () => {
    await p.waitFor(`${text("#pending .orb")} === "2"`);
  });

  await check("결정 대기를 누르면 충돌 서랍이 열린다", async () => {
    await p.eval(`document.querySelector("#pending").click()`);
    await p.waitFor(`${text("#drawer.open h2")}.includes("heredoc")`);
    const claims = await p.eval(`document.querySelectorAll("#drawer .claim").length`);
    if (claims !== 2) throw new Error("주장 " + claims);
  });

  await check("주장 → 메모리로 이동, 뒤로 가기 표시, 본문 렌더(스크립트 이스케이프)", async () => {
    await p.eval(`[...document.querySelectorAll("#drawer .claim .link")].find(b => b.textContent.includes("edit-first")).click()`);
    await p.waitFor(`${text("#drawer.open h2")} === "edit-first"`);
    await p.waitFor(`document.querySelector("#drawer .back") !== null`);
    await p.waitFor(`${text("#drawer .mdbody")}.includes("Edit 도구가 먼저다")`);
    const injected = await p.eval(`document.querySelector("#drawer .mdbody script") !== null`);
    if (injected) throw new Error("본문의 <script> 가 실행 가능한 요소로 들어감");
  });

  await check("Backspace 로 뒤로 → 충돌", async () => {
    await p.key("Backspace");
    await p.waitFor(`${text("#drawer.open h2")}.includes("heredoc")`);
  });

  await check("[[링크]]로 다른 폴더의 메모리로 이동", async () => {
    await p.eval(`window.__akasha.scene().focus("mem:W/guard-merge", "root")`);
    await p.waitFor(`document.querySelector('#drawer .mdbody a[data-go]') !== null`);
    await p.eval(`document.querySelector('#drawer .mdbody a[data-go]').click()`);
    await p.waitFor(`${text("#drawer.open h2")} === "edit-first"`);
  });

  await check("프로젝트를 누르면 메모리를 펼치고, 적용 규칙을 보여 준다", async () => {
    await p.eval(`window.__akasha.scene().cy.$id("p-alpha").emit("tap")`);
    await p.waitFor(`${text("#drawer.open h2")} === "alpha"`);
    const fanned = await p.eval(`window.__akasha.scene().cy.nodes(".fanr, .fanl").length`);
    if (fanned !== 2) throw new Error("펼친 메모리 " + fanned);
    const body = await p.eval(text("#drawer"));
    if (!body.includes("설명은 나열하지 말고")) throw new Error("적용 규칙 없음");
    const dimmed = await p.eval(`window.__akasha.scene().cy.$id("p-beta").hasClass("dim")`);
    if (!dimmed) throw new Error("관계 없는 노드가 흐려지지 않음");
  });

  await check("Escape 로 서랍 닫기", async () => {
    await p.key("Escape");
    await p.waitFor(`document.querySelector("#drawer.open") === null`);
  });

  await check("규칙 목록: 결정 대기 1 · 전역 1", async () => {
    await p.eval(`document.querySelector("#listbtn").click()`);
    await p.waitFor(`${text("#list")}.includes("결정 대기 1") && ${text("#list")}.includes("전역 1")`);
    await p.eval(`document.querySelector("#listbtn").click()`);
  });

  await check("검색: 이름이 맞는 노드를 강조", async () => {
    const n = await p.eval(`window.__akasha.scene().search("alpha")`);
    if (n < 2) throw new Error("hit " + n);
    await p.eval(`window.__akasha.scene().search("")`);
  });

  await check("파일 감시: 규칙 파일을 넣으면 다시 읽는다", async () => {
    put(join(K, "rules", "R-VER-001.json"), {
      id: "R-VER-001", type: "rule", title: "화면을 확인하기 전에 된다고 말하지 않는다", domain: "verify", status: "candidate",
      scope: { text: "UI 가 있는 프로젝트" }, rationale: "반복된 실수", created: { by: "agent:s3", at: at("2026-11-28") },
    });
    await p.waitFor(`${text("#pending .orb")} === "3"`, 8000);
  });

  await check("타임라인: 6월 초로 돌리면 alpha 만 남는다", async () => {
    const shown = await p.eval(`(() => { const s = window.__akasha.scene(); const t0 = s.cy.nodes().map(n => n.data("d")).sort()[0]; const day = (Date.parse("2026-06-15T00:00:00Z") - Date.parse(t0 + "T00:00:00Z")) / 864e5 + 3; s.setDate(day); return s.counts(); })()`);
    if (shown.proj !== 1) throw new Error(JSON.stringify(shown));
    await p.eval(`window.__akasha.scene().setDate(window.__akasha.scene().span)`);
  });

  /* ---------- 사람의 판단(M3 쓰기) ---------- */
  const readJson = (rel) => JSON.parse(readFileSync(join(K, rel), "utf8"));
  const clickBtn = (label) => p.eval(`(() => { const b = [...document.querySelectorAll("#drawer .btn")].find(b => b.textContent.trim() === ${JSON.stringify(label)}); if (!b) throw new Error("버튼 없음: ${label}"); b.click(); return true; })()`);
  const setValue = async (sel, v) => { await p.eval(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype; Object.getOwnPropertyDescriptor(proto, "value").set.call(el, ${JSON.stringify(v)}); el.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`); await sleep(120); /* React 가 새 값으로 다시 그릴 때까지 */ };
  const pendingCount = () => p.eval(`document.querySelector("#pending .orb")?.textContent ?? "0"`);

  await check("승격: 후보 → 전역, 안쪽 고리(112)로 이동, 결정 대기 감소", async () => {
    await p.eval(`window.__akasha.scene().focus("R-UI-001", "root")`);
    await p.waitFor(`${text("#drawer.open h2")}.includes("?에 숨긴다")`);
    await clickBtn("전역으로 승격");
    await p.waitFor(`${text("#drawer .chip")} === "전역"`, 8000);
    const raw = readJson("rules/R-UI-001.json");
    if (raw.status !== "global" || raw.approved.by !== "user") throw new Error(JSON.stringify(raw.approved));
    const r = await p.eval(`(() => { const q = window.__akasha.scene().cy.$id("R-UI-001").position(); return Math.hypot(q.x, q.y); })()`);
    if (Math.abs(r - 112) > 1) throw new Error("반지름 " + r);
    await p.waitFor(`${text("#pending .orb")} === "2"`);
  });

  await check("범위 고치기", async () => {
    await p.eval(`window.__akasha.scene().focus("R-GIT-001", "root")`);
    await p.waitFor(`${text("#drawer.open h2")}.includes("커밋 성공")`);
    await clickBtn("범위 고치기");
    await setValue("#drawer textarea.proposal", "모든 git 저장소(worktree 포함)");
    await clickBtn("범위 저장");
    await p.waitFor(`[...document.querySelectorAll("#drawer dd")].some(d => d.textContent.includes("worktree 포함")) || document.querySelector("#drawer .err")?.textContent`, 8000);
    const st = readJson("rules/R-GIT-001.json").scope.text; if (st !== "모든 git 저장소(worktree 포함)") throw new Error("파일 미반영: " + JSON.stringify(st) + " / err: " + (await p.eval(`document.querySelector("#drawer .err")?.textContent`)) + " / dd: " + (await p.eval(`[...document.querySelectorAll("#drawer dd")].map(d => d.textContent).join(" | ")`)));
  });

  await check("충돌 해소: 해소안으로 규칙 → 매듭이 사라지고 새 전역 규칙에 초점", async () => {
    await p.eval(`window.__akasha.scene().focus("C-01", "root")`);
    await p.waitFor(`document.querySelector("#drawer textarea.proposal")?.value === "소스 편집은 Edit 도구가 기본"`);
    await clickBtn("이 해소안으로 규칙 만들기");
    await p.waitFor(`${text("#drawer.open h2")} === "소스 편집은 Edit 도구가 기본"`, 8000);
    const conf = readJson("conflicts/C-01.json");
    if (conf.status !== "resolved" || conf.resolution.by !== "user") throw new Error(JSON.stringify(conf.resolution));
    const rid = conf.resolution.rules[0];
    const gone = await p.eval(`window.__akasha.scene().cy.$id("C-01").length === 0 && window.__akasha.scene().cy.$id(${JSON.stringify(rid)}).data("st") === "global"`);
    if (!gone) throw new Error("그래프 미반영");
    const roots = await p.eval(`window.__akasha.scene().cy.edges('[kind="root"][target="${rid}"]').length`);
    if (roots !== 2) throw new Error("뿌리 연결 " + roots);
    await p.waitFor(`${text("#pending .orb")} === "1"`);
  });

  await check("프로젝트 평가(이유 포함)", async () => {
    await p.eval(`window.__akasha.scene().focus("p-beta", "root")`);
    await p.waitFor(`${text("#drawer.open h2")} === "beta"`);
    await setValue("#drawer input.field", "입력이 한 화면에 너무 많음");
    await clickBtn("문제");
    await p.waitFor(`[...document.querySelectorAll("#rate .btn.on")].map(b => b.textContent).join() === "문제"`, 8000);
    const r = readJson("projects/p-beta.json").rating;
    if (r.ui !== "problem" || r.reason !== "입력이 한 화면에 너무 많음" || r.by !== "user") throw new Error(JSON.stringify(r));
  });

  await check("폐기는 두 번 눌러야 하고, 폐기되면 그래프에서 빠진다", async () => {
    await p.eval(`window.__akasha.scene().focus("R-VER-001", "root")`);
    await p.waitFor(`${text("#drawer.open h2")}.includes("화면을 확인하기")`);
    await clickBtn("폐기");
    if (readJson("rules/R-VER-001.json").status !== "candidate") throw new Error("한 번에 폐기됨");
    await clickBtn("한 번 더 누르면 폐기");
    await p.waitFor(`window.__akasha.scene().cy.$id("R-VER-001").length === 0`, 8000);
    if (readJson("rules/R-VER-001.json").status !== "retired") throw new Error("파일 미반영");
    await p.waitFor(`document.querySelector("#pending") === null`);
    await p.waitFor(`document.querySelector("#drawer.open") === null`);
  });

  await check("결정 대기열: 반복 저장소 수 순, 여러 개 골라 한꺼번에 승격", async () => {
    // 교훈 모으기(harvest)가 올린 것처럼 후보 둘 — 하나는 두 저장소, 하나는 한 저장소
    put(join(K, "rules", "R-ENV-001.json"), {
      id: "R-ENV-001", type: "rule", title: "한 저장소에서만 본 교훈", domain: "env", status: "candidate", scope: { text: "이 PC" },
      rationale: "한 곳", evidence: [{ ref: "mem:W-alpha/alpha-note" }], created: { by: "agent:harvest", at: at("2026-11-29") },
    });
    put(join(K, "rules", "R-ENV-002.json"), {
      id: "R-ENV-002", type: "rule", title: "두 저장소에서 반복된 교훈", domain: "env", status: "candidate", scope: { text: "이 PC" },
      rationale: "두 곳", evidence: [{ ref: "mem:W/heredoc-ok" }, { ref: "mem:W-alpha/alpha-note" }], created: { by: "agent:harvest", at: at("2026-11-30") },
    });
    await p.waitFor(`${text("#pending .orb")} === "2"`, 8000);
    await p.eval(`document.querySelector("#listbtn").click()`);
    await p.waitFor(`document.querySelectorAll("#queue .qrow").length === 2`);
    const order = await p.eval(`[...document.querySelectorAll("#queue .qrow .link")].map(b => b.textContent).join(" | ")`);
    if (!order.startsWith("두 저장소에서 반복된 교훈2곳에서 반복")) throw new Error("순서·표시: " + order);
    await p.eval(`document.querySelector("#queue .pickall").click()`);
    await p.waitFor(`${text("#queue .bulk")}.includes("2개 선택")`);
    await p.eval(`[...document.querySelectorAll("#queue .bulk .btn")].find(b => b.textContent === "전역으로 승격").click()`);
    await p.waitFor(`document.querySelector("#queue") === null && document.querySelector("#pending") === null`, 10000);
    for (const id of ["R-ENV-001", "R-ENV-002"]) {
      const raw = readJson(`rules/${id}.json`);
      if (raw.status !== "global" || raw.approved?.by !== "user") throw new Error(id + " " + JSON.stringify(raw.approved));
    }
    await p.eval(`document.querySelector("#listbtn").click()`);
  });

  await check("digest: 판단 뒤 RULES.md·UI 스킬이 다시 만들어진다", async () => {
    const rules = readFileSync(RULES, "utf8");
    const conf = readJson("conflicts/C-01.json");
    if (!rules.includes("`R-GIT-001`") || !rules.includes(`\`${conf.resolution.rules[0]}\``)) throw new Error("전역 규칙 누락:\n" + rules);
    if (!rules.includes("worktree 포함")) throw new Error("범위 고치기 미반영");
    if (rules.includes("R-VER-001")) throw new Error("폐기된 규칙이 남음");
    if (!rules.includes("`akasha-ui` 스킬")) throw new Error("UI 스킬 안내 없음");
    const skill = readFileSync(join(SKILLS, "akasha-ui", "SKILL.md"), "utf8");
    if (!skill.includes("?에 숨긴다")) throw new Error("UI 스킬에 승격 규칙 없음");
    if (!rules.includes("`R-ENV-002`")) throw new Error("한꺼번에 승격한 규칙 누락");
    const harvest = readFileSync(join(SKILLS, "akasha-harvest", "SKILL.md"), "utf8");
    if (!harvest.includes("memory list --unused")) throw new Error("교훈 모으기 스킬 없음");
  });

  /* ---------- 규칙 옮기기(다른 PC) ---------- */
  await check("내보내기: 전역 규칙만 ~/Downloads 파일로(근거·프로젝트 연결 없음)", async () => {
    await p.eval(`document.querySelector("#listbtn").click()`);
    await p.waitFor(`!!document.querySelector("#exportbtn")`);
    await p.eval(`document.querySelector("#exportbtn").click()`);
    const shown = await p.waitFor(`document.querySelector("#transfer code.path")?.textContent`, 8000);
    if (!shown.startsWith(join(H, "Downloads"))) throw new Error("위치: " + shown);
    const f = JSON.parse(readFileSync(shown, "utf8"));
    const globals = readdirSync(join(K, "rules")).map((n) => readJson(`rules/${n}`)).filter((r) => r.status === "global");
    if (f.format !== "akasha-rules" || f.rules.length !== globals.length) throw new Error(`규칙 ${f.rules.length} / 전역 ${globals.length}`);
    if (f.rules.some((r) => r.evidence || r.appliesTo || r.approved)) throw new Error("이 PC에 묶인 칸이 들어감");
  });

  await check("가져오기: 미리보기(같은 제목 건너뜀·ID 바뀜) → 가져오면 전역 규칙 + RULES.md 반영", async () => {
    const file = join(root, "from-old-pc.json");
    put(file, {
      format: "akasha-rules", version: 1, exported: at("2026-12-01"),
      rules: [
        { id: "R-GIT-001", domain: "git", title: "커밋 성공을 확인한 뒤에만 머지", scope: "모든 저장소", rationale: "옛 PC" },
        { id: "R-UI-001", domain: "ui", title: "모달은 Esc 로 닫힌다", scope: "데스크톱 앱", rationale: "옛 PC" },
        { id: "R-WF-001", domain: "workflow", title: "작업을 마치면 다음 세션 메모를 남긴다", scope: "모든 프로젝트", rationale: "옛 PC" },
      ],
    });
    await p.eval(`document.querySelector("#importbtn").click()`);
    await p.waitFor(`!!document.querySelector("#importdlg")`);
    await p.setFiles("#importdlg input[type=file]", [file]);
    await p.waitFor(`${text("#importdlg")}.includes("추가 2개 · 건너뜀 1개 · ID 바뀜 1개")`, 8000);
    if (existsSync(join(K, "rules", "R-WF-001.json"))) throw new Error("미리보기에서 써 버림");
    const row = await p.eval(`[...document.querySelectorAll("#importdlg .irow")].map((r) => r.textContent).join(" | ")`);
    if (!row.includes("R-UI-001 → R-UI-002") || !row.includes("같은 제목이 이미 있음 · R-GIT-001")) throw new Error(row);
    writeFileSync(join(here, "..", "..", "target", "e2e-import.png"), await p.screenshot());
    await p.eval(`[...document.querySelectorAll("#importdlg .btn")].find((b) => b.textContent === "가져오기 (2개)").click()`);
    await p.waitFor(`${text("#importdlg")}.includes("가져왔습니다")`, 8000);
    for (const id of ["R-UI-002", "R-WF-001"]) {
      const raw = readJson(`rules/${id}.json`);
      if (raw.status !== "global" || raw.approved?.by !== "user") throw new Error(id + " " + JSON.stringify(raw));
    }
    await p.waitFor(`window.__akasha.scene().cy.$id("R-WF-001").data("st") === "global"`, 8000);
    if (!readFileSync(RULES, "utf8").includes("`R-WF-001`")) throw new Error("RULES.md 미반영");
    if (!readFileSync(join(SKILLS, "akasha-ui", "SKILL.md"), "utf8").includes("Esc")) throw new Error("UI 스킬 미반영");
    await p.eval(`document.querySelector("#importclose").click()`);
    await p.waitFor(`!document.querySelector("#importdlg")`);
    await p.eval(`document.querySelector("#listbtn").click()`);
  });

  await check("이벤트 기록: 판단은 모두 user", async () => {
    const lines = readFileSync(join(K, "events.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    const ops = lines.map((e) => `${e.op}:${e.actor}`);
    for (const want of ["promote:user", "update:user", "create:user", "conflict-resolve:user", "rate:user", "retire:user"])
      if (!ops.includes(want)) throw new Error("없음 " + want + " — " + ops.join(", "));
  });

  const shot = await p.screenshot();
  writeFileSync(join(here, "..", "..", "target", "e2e-last.png"), shot);
} finally {
  await app.close();
  try {
    rmSync(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    /* WebView2 가 프로필을 잠깐 쥐고 있을 수 있음 — 임시 폴더라 무해 */
  }
}

// ---- 첫 실행: 아무 설정 없는 새 PC(빈 홈 + git 저장소 둘) ----
{
  const root2 = mkdtempSync(join(tmpdir(), "akasha-e2e-new-"));
  const H2 = join(root2, "home");
  for (const r of ["alpha", "beta"]) {
    mkdirSync(join(H2, "Work", r), { recursive: true });
    execFileSync("git", ["init", "-q", join(H2, "Work", r)]);
  }
  await sleep(500); // 앞 앱이 디버깅 포트를 놓을 때까지
  const app2 = await launchApp(exe, { env: { AKASHA_USER_HOME: H2, AKASHA_KNOWLEDGE: "" }, profileDir: root2 });
  const q = app2.page;
  const t2 = (sel) => `(document.querySelector(${JSON.stringify(sel)})?.textContent ?? "")`;
  try {
    await check("새 PC: 마법사가 저장소 있는 폴더를 찾아 미리 골라 둔다", async () => {
      await q.waitFor(`${t2("#setup .roots")}.includes("저장소 2개")`);
      const row = await q.eval(`[...document.querySelectorAll("#setup .qrow")].map((r) => [r.textContent, r.querySelector("input").checked])`);
      if (!row.some(([t, on]) => t.includes("Work") && on)) throw new Error(JSON.stringify(row));
      writeFileSync(join(here, "..", "..", "target", "e2e-setup1.png"), await q.screenshot());
    });
    await check("새 PC: 만들기 → 프로젝트 2개 → 연결 화면", async () => {
      await q.eval(`[...document.querySelectorAll("#setup .btn")].find((b) => b.textContent.startsWith("만들기")).click()`);
      await q.waitFor(`${t2("#connect .stepno")}.includes("프로젝트 2개")`);
      const k = join(H2, ".claude", "akasha", "knowledge");
      if (!existsSync(join(k, "projects", "p-alpha.json"))) throw new Error("p-alpha.json 없음");
      if (readFileSync(join(H2, ".claude", "akasha", "knowledge-path"), "utf8").trim() !== k) throw new Error("위치 파일");
      writeFileSync(join(here, "..", "..", "target", "e2e-setup2.png"), await q.screenshot());
    });
    await check("새 PC: 연결 전에 이전 PC 규칙 가져오기(선택)", async () => {
      const file = join(root2, "akasha-rules-old.json");
      writeFileSync(file, JSON.stringify({
        format: "akasha-rules", version: 1, exported: "2026-12-01T00:00:00Z",
        rules: [{ id: "R-GIT-002", domain: "git", title: "여러 줄 커밋 메시지는 파일로 넘긴다", scope: "PowerShell 세션", rationale: "옛 PC" }],
      }));
      await q.setFiles("#wizimport input[type=file]", [file]);
      await q.waitFor(`${t2("#wizimport")}.includes("추가 1개")`, 8000);
      await q.eval(`[...document.querySelectorAll("#wizimport .btn")].find((b) => b.textContent === "가져오기 (1개)").click()`);
      await q.waitFor(`${t2("#wizimport")}.includes("가져왔습니다") && ${t2("#connect .changes")}.includes("가져온 1개")`, 8000);
    });
    await check("새 PC: 연결 → CLAUDE.md 임포트 블록 · RULES.md(가져온 규칙) · CLI 복사 → 시작하면 그래프", async () => {
      await q.eval(`[...document.querySelectorAll("#connect .btn")].find((b) => b.textContent === "연결").click()`);
      await q.waitFor(`${t2("#connect")}.includes("연결했습니다")`);
      const md = readFileSync(join(H2, ".claude", "CLAUDE.md"), "utf8");
      if (!md.includes("@~/.claude/akasha/RULES.md")) throw new Error(md);
      const rulesMd = readFileSync(join(H2, ".claude", "akasha", "RULES.md"), "utf8");
      if (!rulesMd.includes("`R-GIT-002`")) throw new Error("가져온 규칙이 RULES.md 에 없음:\n" + rulesMd);
      if (!existsSync(join(H2, ".claude", "akasha", "bin", "akasha.exe"))) throw new Error("앱 옆 akasha.exe 를 복사하지 않음");
      await q.eval(`[...document.querySelectorAll("#connect .btn")].find((b) => b.textContent === "시작").click()`);
      await q.waitFor(`window.__akasha?.scene() && window.__akasha.scene().counts().proj === 2`);
      await q.waitFor(`!document.querySelector("#connbtn")`);
    });
    writeFileSync(join(here, "..", "..", "target", "e2e-firstrun.png"), await q.screenshot());
  } finally {
    await app2.close();
    try {
      rmSync(root2, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    } catch {
      /* 위와 같음 */
    }
  }
}

console.log(failures ? `FAILURES: ${failures}` : "ALL PASS");
process.exit(failures ? 1 : 0);
