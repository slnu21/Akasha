// 스냅샷 → 그래프(노드·엣지·위치). 순수 함수 — 뷰어(scene.ts)는 결과를 그리기만 한다.

import type { Snapshot } from "../types";
import { DAY, dayMs, freshness, hash, isoDay, polar, R0, R1, relax, sectors, timeScale, type RelaxNode, type Sector, type TimeScale } from "./layout";

export type NodeType = "proj" | "rule" | "dec" | "ex" | "mem" | "conf";
export type EdgeKind = "hypha" | "root" | "apply" | "weak" | "dec" | "ex" | "conflict";
/** 화면용 규칙 상태: 전역 · 후보 · 프로젝트 한정 */
export type RuleState = "global" | "cand" | "local";

export interface GNode extends RelaxNode {
  id: string;
  type: NodeType;
  label: string;
  /** 생긴 날(YYYY-MM-DD) — 타임라인에서 이 날 이후에 나타난다 */
  d: string;
  fresh: number;
  /** 화면 크기(프로젝트) */
  size?: number;
  rating?: string;
  st?: RuleState;
  /** 결정 대기 */
  pend?: 0 | 1;
  /** 여러 폴더에 같은 내용(규칙 근거가 여럿) */
  dup?: 1;
  /** 충돌에 연루됨 */
  conf?: 1;
}

export interface GEdge {
  id: string;
  source: string;
  target: string;
  kind: EdgeKind;
  /** 곡선 휨(결정적) */
  cpd: number;
}

export interface Graph {
  nodes: GNode[];
  edges: GEdge[];
  scale: TimeScale;
  sectors: Map<string, Sector>;
  /** 결정 대기 순서: 충돌 → 후보 규칙 */
  pending: string[];
  /** 달 경계 나이테 */
  months: { day: number; label: string }[];
  /** 전역 규칙 비율(심재 밝기) */
  globalRatio: number;
  nowMs: number;
}

export const GLOBAL_SECTOR = "*";
const INNER_GLOBAL = 112;
const INNER_OTHER = 142;

function ruleState(status: string): RuleState {
  return status === "global" ? "global" : status === "project" ? "local" : "cand";
}

/** 달 경계(1일) 목록. 해가 바뀌는 1월과 첫 달에는 연도를 붙인다. */
export function monthMarks(t0: number, t1: number): { day: number; label: string }[] {
  const out: { day: number; label: string }[] = [];
  const s = new Date(t0);
  let y = s.getUTCFullYear(), m = s.getUTCMonth() + 1; // 다음 달 1일부터
  for (let guard = 0; guard < 240; guard++) {
    if (m > 11) {
      m = 0;
      y++;
    }
    const ms = Date.UTC(y, m, 1);
    if (ms > t1) break;
    if (ms >= t0) {
      const label = m === 0 || out.length === 0 ? `${y}년 ${m + 1}월` : `${m + 1}월`;
      out.push({ day: (ms - t0) / DAY, label });
    }
    m++;
  }
  return out;
}

export function buildGraph(s: Snapshot, nowMs: number): Graph {
  const today = isoDay(nowMs);
  const projDate = (p: Snapshot["projects"][number]) => p.firstCommit ?? p.scanned.slice(0, 10);
  const memDate = (m: Snapshot["memories"][number]) => m.modified ?? today;
  const ruleDate = (r: Snapshot["rules"][number]) => r.created.at.slice(0, 10);

  // 시간 범위: 가장 이른 기록 ~ 오늘
  const dates = [
    ...s.projects.map(projDate),
    ...s.memories.map(memDate),
    ...s.rules.map(ruleDate),
    ...s.decisions.map((d) => d.decided.at.slice(0, 10)),
  ].map(dayMs).filter((x) => !Number.isNaN(x));
  const t0 = (dates.length ? Math.min(...dates) : nowMs - 30 * DAY) - 3 * DAY;
  const t1 = Math.max(nowMs, ...dates) + 3 * DAY;
  const scale = timeScale(t0, t1, R0, R1);

  // 구역: 전역 + 프로젝트(처음 커밋 순)
  const projects = [...s.projects].sort((a, b) => projDate(a).localeCompare(projDate(b)) || a.id.localeCompare(b.id));
  const memCount = new Map<string, number>();
  for (const m of s.memories) {
    const k = m.project ?? GLOBAL_SECTOR;
    memCount.set(k, (memCount.get(k) ?? 0) + 1);
  }
  const secs = sectors([GLOBAL_SECTOR, ...projects.map((p) => p.id)], (k) => 1 + (memCount.get(k) ?? 0) * 0.55);

  const nodes: GNode[] = [];
  const edges: GEdge[] = [];
  const has = new Set<string>();
  const add = (n: GNode) => {
    nodes.push(n);
    has.add(n.id);
  };
  const edge = (source: string, target: string, kind: EdgeKind, cpd: number) => {
    if (!has.has(source) || !has.has(target)) return; // 끊긴 참조는 그리지 않음(doctor 가 알려 줌)
    const id = `${kind}:${source}>${target}`;
    if (edges.some((e) => e.id === id)) return;
    edges.push({ id, source, target, kind, cpd });
  };

  for (const p of projects) {
    const d = projDate(p);
    const sec = secs.get(p.id)!;
    const base = 14 + Math.log2((p.commits ?? 0) + 1) * 3.4;
    const pos = polar(scale.r(d), sec.a);
    add({
      id: p.id, type: "proj", label: p.name, d, fresh: freshness(p.lastCommit ?? d, nowMs),
      x: pos.x, y: pos.y, baseSize: base, size: base * 2.1, homeR: scale.r(d), rating: p.rating ?? "none",
    });
  }

  for (const m of s.memories) {
    const sec = secs.get(m.project ?? GLOBAL_SECTOR)!;
    const d = memDate(m);
    const a = sec.a + (hash(m.ref) - 0.5) * sec.w * 0.82;
    const r = scale.r(d) + (hash(m.ref + "r") - 0.5) * 30;
    const pos = polar(r, a);
    add({ id: m.ref, type: "mem", label: m.name, d, fresh: freshness(d, nowMs), x: pos.x, y: pos.y, homeR: scale.r(d), sector: sec });
    if (m.project) edge(m.ref, m.project, "hypha", (hash(m.ref + "c") - 0.5) * 40);
  }

  const rules = s.rules.filter((r) => r.status !== "retired");
  rules.forEach((r, i) => {
    const st = ruleState(r.status);
    const a = -Math.PI / 2 + ((i + 0.5) * 2 * Math.PI) / rules.length;
    const pos = polar(st === "global" ? INNER_GLOBAL : INNER_OTHER, a);
    const d = ruleDate(r);
    const touched = (r.updated ?? r.approved ?? r.created).at.slice(0, 10);
    add({ id: r.id, type: "rule", label: r.title, d, fresh: freshness(touched, nowMs), x: pos.x, y: pos.y, st, pend: r.status === "candidate" ? 1 : 0 });
  });

  s.decisions.forEach((dc, i) => {
    const pos = polar(52, Math.PI * 1.15 + (i * 2 * Math.PI) / Math.max(1, s.decisions.length));
    const d = dc.decided.at.slice(0, 10);
    add({ id: dc.id, type: "dec", label: dc.title, d, fresh: freshness(d, nowMs), x: pos.x, y: pos.y });
  });

  for (const x of s.exemplars) {
    const sec = secs.get(x.project) ?? secs.get(GLOBAL_SECTOR)!;
    const d = x.created.at.slice(0, 10);
    const pos = polar(scale.r(d) + 40, sec.a + sec.w * 0.3);
    add({ id: x.id, type: "ex", label: x.title, d, fresh: freshness(d, nowMs), x: pos.x, y: pos.y });
  }

  // 관계(노드가 모두 생긴 뒤)
  for (const r of rules) {
    for (const ev of r.evidence ?? []) edge(ev.ref, r.id, "root", (hash(ev.ref + r.id) - 0.5) * 90);
    for (const p of new Set([...(r.appliesTo ?? []), ...(r.scope.projects ?? [])])) edge(r.id, p, "apply", (hash(p + r.id) - 0.5) * 70);
    for (const p of r.weakAt ?? []) edge(r.id, p, "weak", 30);
  }
  for (const dc of s.decisions) for (const p of dc.affects ?? []) edge(dc.id, p, "dec", (hash(p + dc.id) - 0.5) * 60);
  for (const x of s.exemplars) {
    for (const r of x.demonstrates) edge(x.id, r, "ex", -40);
    edge(x.id, x.project, "hypha", 0);
  }

  // 중복 표시: 근거가 여럿인 규칙의 메모리
  const dup = new Set(rules.filter((r) => (r.evidence ?? []).length > 1).flatMap((r) => r.evidence!.map((e) => e.ref)));
  for (const n of nodes) if (n.type === "mem" && dup.has(n.id)) n.dup = 1;

  // 충돌 매듭(열린 것만): 엇갈린 기록들의 무게중심 안쪽
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const open = s.conflicts.filter((c) => c.status === "open");
  for (const c of open) {
    const ps = c.members.map((m) => byId.get(m.ref)).filter((n): n is GNode => !!n);
    const cx = ps.length ? ps.reduce((a, p) => a + p.x, 0) / ps.length : 0;
    const cyy = ps.length ? ps.reduce((a, p) => a + p.y, 0) / ps.length : -160;
    const d = c.created.at.slice(0, 10);
    add({ id: c.id, type: "conf", label: "충돌: " + c.topic, d, fresh: freshness(d, nowMs), x: cx * 0.82, y: cyy * 0.82, pend: 1 });
    for (const m of c.members) {
      edge(m.ref, c.id, "conflict", (hash(m.ref) - 0.5) * 50);
      const n = byId.get(m.ref);
      if (n) n.conf = 1;
    }
  }

  relax(nodes);

  const pending = [
    ...open.map((c) => c.id),
    ...rules.filter((r) => r.status === "candidate").map((r) => r.id),
  ];
  return {
    nodes, edges, scale, sectors: secs, pending,
    months: monthMarks(t0, nowMs), // 아직 오지 않은 달의 나이테는 그리지 않는다
    globalRatio: rules.length ? rules.filter((r) => r.status === "global").length / rules.length : 0,
    nowMs,
  };
}

/** 이웃(양방향) 중 특정 종류. 서랍에서 "이 프로젝트의 메모리" 등을 만들 때. */
export function neighbors(g: Graph, id: string, type?: NodeType): GNode[] {
  const ids = new Set<string>();
  for (const e of g.edges) {
    if (e.source === id) ids.add(e.target);
    if (e.target === id) ids.add(e.source);
  }
  return g.nodes.filter((n) => ids.has(n.id) && (!type || n.type === type));
}
