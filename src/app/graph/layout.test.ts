import { describe, expect, it } from "vitest";
import { DAY, dayMs, freshness, hash, overlaps, polar, relax, sectors, timeScale, type RelaxNode } from "./layout";

describe("hash", () => {
  it("결정적이고 [0,1) 범위", () => {
    expect(hash("abc")).toBe(hash("abc"));
    expect(hash("abc")).not.toBe(hash("abd"));
    for (const s of ["", "x", "mem:W/a", "한글"]) {
      expect(hash(s)).toBeGreaterThanOrEqual(0);
      expect(hash(s)).toBeLessThan(1);
    }
  });
});

describe("timeScale", () => {
  it("시작 = R0, 끝 = R1, 중간은 선형", () => {
    const t0 = dayMs("2026-05-01"), t1 = dayMs("2026-05-11");
    const s = timeScale(t0, t1, 100, 200);
    expect(s.span).toBe(10);
    expect(s.r("2026-05-01")).toBe(100);
    expect(s.r("2026-05-11")).toBe(200);
    expect(s.r("2026-05-06T12:00:00Z")).toBe(150); // 시각은 무시하고 날짜만
  });
});

describe("sectors", () => {
  it("폭은 가중치 비례, 합은 2π, 12시에서 시작", () => {
    const m = sectors(["a", "b"], (k) => (k === "a" ? 1 : 3));
    const a = m.get("a")!, b = m.get("b")!;
    expect(a.w + b.w).toBeCloseTo(2 * Math.PI);
    expect(b.w / a.w).toBeCloseTo(3);
    expect(a.a - a.w / 2).toBeCloseTo(-Math.PI / 2);
  });
});

describe("freshness", () => {
  it("오늘 1, 75일 0.5, 150일 이상 0", () => {
    const now = dayMs("2026-11-28");
    expect(freshness("2026-11-28", now)).toBe(1);
    expect(freshness("2026-09-14", now)).toBeCloseTo(0.5);
    expect(freshness("2025-01-01", now)).toBe(0);
    expect(freshness("2026-12-30", now)).toBe(1); // 미래는 1로 자름
  });
});

describe("relax", () => {
  it("겹친 메모리를 떼어 놓되 날짜(±26)와 구역을 지킨다", () => {
    const sec = { key: "p", a: 0, w: 0.6 };
    const nodes: RelaxNode[] = Array.from({ length: 12 }, () => ({ type: "mem", x: 300, y: 0, homeR: 300, sector: sec }));
    // 모두 같은 점에서 시작 — 조금씩 흔들어 방향을 준다
    nodes.forEach((n, i) => { n.y = i * 0.1; });
    expect(overlaps(nodes)).toBeGreaterThan(0);
    relax(nodes);
    expect(overlaps(nodes)).toBe(0);
    for (const n of nodes) {
      const r = Math.hypot(n.x, n.y), a = Math.atan2(n.y, n.x);
      expect(r).toBeGreaterThanOrEqual(300 - 26 - 1e-6);
      expect(r).toBeLessThanOrEqual(300 + 26 + 1e-6);
      expect(Math.abs(a)).toBeLessThanOrEqual(0.6 * 0.48 + 1e-6);
    }
  });

  it("프로젝트는 반지름을 유지하고 각도만 움직인다", () => {
    const a: RelaxNode = { type: "proj", ...polar(400, 0), homeR: 400, baseSize: 30 };
    const b: RelaxNode = { type: "proj", ...polar(400, 0.01), homeR: 400, baseSize: 30 };
    relax([a, b]);
    expect(Math.hypot(a.x, a.y)).toBeCloseTo(400);
    expect(Math.hypot(b.x, b.y)).toBeCloseTo(400);
    expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThanOrEqual(86 - 1);
  });

  it("규칙·결정 노드는 건드리지 않는다", () => {
    const r: RelaxNode = { type: "rule", x: 1, y: 1 };
    const m: RelaxNode = { type: "mem", x: 1, y: 1, homeR: 1.4 };
    relax([r, m]);
    expect(r).toMatchObject({ x: 1, y: 1 });
  });

  it("결정적: 같은 입력 → 같은 결과", () => {
    const mk = () => Array.from({ length: 8 }, (_, i): RelaxNode => ({ type: "mem", x: 200 + i, y: i, homeR: 200, sector: { key: "s", a: 0, w: 1 } }));
    const a = mk(), b = mk();
    relax(a);
    relax(b);
    expect(a).toEqual(b);
  });
});

it("DAY 상수", () => expect(DAY).toBe(86400000));
