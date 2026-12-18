// 「나이테 기록」 배치의 순수 계산: 반지름 = 시간, 각도 = 프로젝트 구역, 중심 = 규칙·결정.
// 같은 데이터 → 같은 그림(결정적). 목업 v3(docs/design/mockups/akasha-v3.html)에서 옮김.

export const DAY = 864e5;
export const R0 = 190;
export const R1 = 760;

/** 문자열 → [0,1) 고정 난수 (FNV-1a). */
export function hash(s: string): number {
  let h = 2166136261;
  for (const c of s) {
    h ^= c.charCodeAt(0);
    h = Math.imul(h, 16777619);
  }
  return ((h >>> 0) % 10000) / 10000;
}

/** "YYYY-MM-DD…" → UTC 자정 밀리초. */
export function dayMs(d: string): number {
  return Date.parse(d.slice(0, 10) + "T00:00:00Z");
}

export function isoDay(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10);
}

export interface TimeScale {
  t0: number;
  t1: number;
  /** 전체 기간(일) */
  span: number;
  /** 날짜 → 반지름 */
  r(d: string): number;
  /** 0..span 일 → 반지름 */
  rDay(day: number): number;
}

export function timeScale(t0: number, t1: number, r0 = R0, r1 = R1): TimeScale {
  const span = Math.max(1, (t1 - t0) / DAY);
  const rDay = (day: number) => r0 + (day / span) * (r1 - r0);
  return { t0, t1, span, rDay, r: (d) => rDay((dayMs(d) - t0) / DAY) };
}

export interface Sector {
  key: string;
  /** 가운데 각도 */
  a: number;
  /** 폭(라디안) */
  w: number;
}

/** 구역 폭 = 가중치 비례(메모리가 많은 프로젝트가 더 넓은 부채꼴). 12시 방향부터 시계 방향. */
export function sectors(keys: string[], weight: (k: string) => number): Map<string, Sector> {
  const total = keys.reduce((a, k) => a + weight(k), 0) || 1;
  const out = new Map<string, Sector>();
  let acc = 0;
  for (const k of keys) {
    const w = (weight(k) / total) * 2 * Math.PI;
    out.set(k, { key: k, a: -Math.PI / 2 + acc + w / 2, w });
    acc += w;
  }
  return out;
}

export const polar = (r: number, a: number) => ({ x: r * Math.cos(a), y: r * Math.sin(a) });

/** 신선도: 오늘 = 1, 150일 이상 = 0 (식은 불씨처럼 어두워짐). */
export function freshness(d: string, nowMs: number): number {
  return Math.max(0, Math.min(1, 1 - (nowMs - dayMs(d)) / DAY / 150));
}

export interface RelaxNode {
  type: string;
  x: number;
  y: number;
  /** 프로젝트: 기본 크기(배율 적용 전) */
  baseSize?: number;
  /** 메모리: 날짜 반지름과 구역 */
  homeR?: number;
  sector?: Sector;
}

/**
 * 겹침 완화: 시간(반지름) 규칙은 지키면서 충돌을 밀어낸다.
 * 프로젝트 = 반지름 고정·각도만 이동, 메모리 = 자기 날짜 ±26 안 + 자기 구역(폭의 48%) 안.
 */
export function relax(nodes: RelaxNode[], iterations = 220): number {
  const N = nodes.filter((n) => ["proj", "mem", "ex", "conf"].includes(n.type));
  const rad = (n: RelaxNode) => (n.type === "proj" ? (n.baseSize ?? 20) * 0.3 : n.type === "mem" ? 7 : 14);
  const minD = (a: RelaxNode, b: RelaxNode) => {
    if (a.type === "proj" && b.type === "proj") return Math.max(86, rad(a) + rad(b) + 46); // 라벨끼리 안 닿게
    if (a.type === "proj" || b.type === "proj") return rad(a) + rad(b) + 22;
    return rad(a) + rad(b) + 10;
  };
  let it = 0;
  for (; it < iterations; it++) {
    let moved = 0;
    for (let i = 0; i < N.length; i++)
      for (let j = i + 1; j < N.length; j++) {
        const A = N[i], B = N[j];
        let dx = B.x - A.x, dy = B.y - A.y;
        const d = Math.hypot(dx, dy) || 0.01;
        const need = minD(A, B);
        if (d >= need) continue;
        const push = (need - d) / 2;
        dx /= d;
        dy /= d;
        const wa = A.type === "proj" ? 0.35 : 1, wb = B.type === "proj" ? 0.35 : 1;
        A.x -= dx * push * wa;
        A.y -= dy * push * wa;
        B.x += dx * push * wb;
        B.y += dy * push * wb;
        moved++;
      }
    // 제약 복원
    for (const n of N) {
      if (n.homeR === undefined) continue;
      let r = Math.hypot(n.x, n.y), a = Math.atan2(n.y, n.x);
      if (n.type === "proj") r = n.homeR;
      else if (n.type === "mem") {
        r = Math.max(n.homeR - 26, Math.min(n.homeR + 26, r));
        if (n.sector) {
          let da = Math.atan2(Math.sin(a - n.sector.a), Math.cos(a - n.sector.a));
          const lim = n.sector.w * 0.48;
          da = Math.max(-lim, Math.min(lim, da));
          a = n.sector.a + da;
        }
      } else continue;
      n.x = r * Math.cos(a);
      n.y = r * Math.sin(a);
    }
    if (!moved) break;
  }
  return it;
}

/** 겹친 쌍 수(검증용): relax 와 같은 최소 거리 기준에서 `slack` 이상 모자란 쌍. */
export function overlaps(nodes: RelaxNode[], slack = 1): number {
  const N = nodes.filter((n) => ["proj", "mem"].includes(n.type));
  const rad = (n: RelaxNode) => (n.type === "proj" ? (n.baseSize ?? 20) * 0.3 : 7);
  let c = 0;
  for (let i = 0; i < N.length; i++)
    for (let j = i + 1; j < N.length; j++) {
      const d = Math.hypot(N[i].x - N[j].x, N[i].y - N[j].y);
      if (d + slack < rad(N[i]) + rad(N[j])) c++;
    }
  return c;
}
