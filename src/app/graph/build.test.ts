import { describe, expect, it } from "vitest";
import type { Snapshot } from "../types";
import { buildGraph, monthMarks, neighbors } from "./build";
import { dayMs, overlaps } from "./layout";

const NOW = dayMs("2026-11-28");
const stamp = (at: string, by = "user") => ({ by, at: at + "T00:00:00Z" });

function snapshot(): Snapshot {
  const projects = ["deck", "md-reader", "tilebound"].map((n, i) => ({
    id: "p-" + n, name: n, path: "C:\\W\\" + n, stack: ["tauri"], firstCommit: `2026-0${6 + i}-01`, lastCommit: "2026-11-20",
    commits: 100 * (i + 1), branch: "main", hasTasks: true, missing: false, rating: i === 1 ? ("exemplary" as const) : null, ratingReason: null,
    scanned: "2026-11-28T00:00:00Z",
  }));
  const memories = Array.from({ length: 30 }, (_, i) => ({
    ref: `mem:W-${i % 3 === 0 ? "deck" : "root"}/m${i}`, short: i % 3 === 0 ? "W-deck" : "W", name: "m" + i,
    description: "설명 " + i, kind: "feedback", modified: `2026-${String(5 + (i % 6)).padStart(2, "0")}-1${i % 9}`, path: "x",
    project: i % 3 === 0 ? "p-deck" : null,
  }));
  return {
    knowledgeDir: "K",
    projects,
    memories,
    rules: [
      { id: "R-GIT-001", title: "커밋 확인 후 머지", domain: "git", status: "global", scope: { text: "모든 저장소" }, rationale: "r", evidence: [{ ref: "mem:W-root/m1" }], created: stamp("2026-10-31", "agent:seed"), approved: stamp("2026-11-01") },
      { id: "R-UI-001", title: "설명은 ?에", domain: "ui", status: "candidate", scope: { text: "UI", stacks: ["tauri"] }, rationale: "r", evidence: [{ ref: "mem:W-root/m2" }, { ref: "mem:W-root/m4" }], appliesTo: ["p-md-reader"], weakAt: ["p-tilebound"], created: stamp("2026-11-27") },
      { id: "R-WF-001", title: "폐기됨", domain: "workflow", status: "retired", scope: { text: "x" }, rationale: "r", created: stamp("2026-07-01") },
    ],
    decisions: [{ id: "D-01", title: "오프라인 우선", rationale: "r", status: "active", affects: ["p-deck", "p-없음"], decided: stamp("2026-05-11") }],
    exemplars: [{ id: "X-01", title: "Manuscript", project: "p-md-reader", demonstrates: ["R-UI-001"], created: stamp("2026-07-01") }],
    conflicts: [
      { id: "C-01", topic: "heredoc 써도 되나", members: [{ ref: "mem:W-root/m5", claim: "a" }, { ref: "mem:W-root/m7", claim: "b" }], status: "open", created: stamp("2026-11-22", "agent") },
      { id: "C-02", topic: "끝난 충돌", members: [{ ref: "mem:W-root/m8", claim: "a" }, { ref: "mem:W-root/m10", claim: "b" }], status: "resolved", created: stamp("2026-11-01", "agent"), resolution: { kind: "dismiss", by: "user", at: "2026-11-02T00:00:00Z" } },
    ],
    warnings: [],
  };
}

describe("buildGraph", () => {
  const g = buildGraph(snapshot(), NOW);
  const node = (id: string) => g.nodes.find((n) => n.id === id)!;

  it("노드 종류와 개수: 폐기 규칙·해소된 충돌은 빠진다", () => {
    const count = (t: string) => g.nodes.filter((n) => n.type === t).length;
    expect([count("proj"), count("mem"), count("rule"), count("dec"), count("ex"), count("conf")]).toEqual([3, 30, 2, 1, 1, 1]);
  });

  it("결정 대기 = 열린 충돌 → 후보 규칙 순", () => {
    expect(g.pending).toEqual(["C-01", "R-UI-001"]);
    expect(node("R-UI-001").pend).toBe(1);
    expect(node("R-GIT-001").pend).toBe(0);
  });

  it("규칙은 중심: 전역 112, 후보 142", () => {
    expect(Math.hypot(node("R-GIT-001").x, node("R-GIT-001").y)).toBeCloseTo(112);
    expect(Math.hypot(node("R-UI-001").x, node("R-UI-001").y)).toBeCloseTo(142);
    expect(node("R-GIT-001").st).toBe("global");
    expect(node("R-UI-001").st).toBe("cand");
  });

  it("프로젝트 반지름 = 처음 커밋 날짜", () => {
    const p = node("p-tilebound");
    expect(Math.hypot(p.x, p.y)).toBeCloseTo(g.scale.r("2026-08-01"));
    expect(node("p-md-reader").rating).toBe("exemplary");
  });

  it("관계: 근거·적용·반례·결정·모범·충돌, 끊긴 참조는 버린다", () => {
    const has = (kind: string, s: string, t: string) => g.edges.some((e) => e.kind === kind && e.source === s && e.target === t);
    expect(has("root", "mem:W-root/m1", "R-GIT-001")).toBe(true);
    expect(has("apply", "R-UI-001", "p-md-reader")).toBe(true);
    expect(has("weak", "R-UI-001", "p-tilebound")).toBe(true);
    expect(has("dec", "D-01", "p-deck")).toBe(true);
    expect(g.edges.some((e) => e.target === "p-없음")).toBe(false);
    expect(has("ex", "X-01", "R-UI-001")).toBe(true);
    expect(has("conflict", "mem:W-root/m5", "C-01")).toBe(true);
    expect(has("hypha", "mem:W-deck/m0", "p-deck")).toBe(true);
  });

  it("근거가 여럿인 규칙의 메모리는 중복 표시, 충돌 구성원 표시", () => {
    expect(node("mem:W-root/m2").dup).toBe(1);
    expect(node("mem:W-root/m1").dup).toBeUndefined();
    expect(node("mem:W-root/m5").conf).toBe(1);
  });

  it("겹침 0, 메모리는 자기 날짜 ±26 안", () => {
    expect(overlaps(g.nodes)).toBe(0);
    for (const n of g.nodes.filter((x) => x.type === "mem")) {
      expect(Math.abs(Math.hypot(n.x, n.y) - g.scale.r(n.d))).toBeLessThanOrEqual(26 + 1e-6);
    }
  });

  it("결정적: 같은 스냅샷 → 같은 배치", () => {
    const h = buildGraph(snapshot(), NOW);
    expect(h.nodes.map((n) => [n.id, n.x, n.y])).toEqual(g.nodes.map((n) => [n.id, n.x, n.y]));
  });

  it("이웃 조회", () => {
    expect(neighbors(g, "p-deck", "mem")).toHaveLength(10);
    expect(neighbors(g, "R-UI-001").map((n) => n.id).sort()).toEqual(["X-01", "mem:W-root/m2", "mem:W-root/m4", "p-md-reader", "p-tilebound"]);
  });

  it("나이테는 오늘이 속한 달까지만", () => {
    expect(g.months.at(-1)!.label).toBe("11월");
  });

  it("빈 저장소도 그린다", () => {
    const e = buildGraph({ ...snapshot(), projects: [], memories: [], rules: [], decisions: [], exemplars: [], conflicts: [] }, NOW);
    expect(e.nodes).toHaveLength(0);
    expect(e.scale.span).toBeGreaterThan(0);
    expect(e.globalRatio).toBe(0);
  });
});

describe("monthMarks", () => {
  it("달 1일마다, 첫 달과 1월엔 연도", () => {
    const m = monthMarks(dayMs("2025-11-15"), dayMs("2026-02-10"));
    expect(m.map((x) => x.label)).toEqual(["2025년 12월", "2026년 1월", "2월"]);
    expect(m[0].day).toBe(16);
  });
});
