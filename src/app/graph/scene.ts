// 그래프 그리기·상호작용(명령형). 데이터 계산은 build.ts, 화면 패널은 React(App.tsx).
// 목업 v3 의 boot·drawRings·setDate·bloom·fan·focus 를 옮김.

import cytoscape, { type Core, type NodeSingular, type NodeCollection, type Position } from "cytoscape";
import type { GNode, Graph, NodeType } from "./build";
import { dayMs, DAY, hash, R0, R1 } from "./layout";
import { glyphFor } from "./glyphs";
import { readPalette, stylesheet, type Palette } from "./style";

export type Counts = Record<NodeType, number>;

export interface SceneCallbacks {
  /** 선택이 바뀜(null = 해제). backLabel = 뒤로 갈 항목 이름 */
  onSelect(id: string | null, backLabel: string | null): void;
  onDate(day: number, counts: Counts): void;
  onHintDone?(): void;
}

export interface ViewState {
  zoom: number;
  pan: Position;
  selected: string | null;
}

export interface SceneOptions {
  reduce: boolean;
  /** 처음 열 때 성장 장면 */
  intro: boolean;
  /** 다시 읽은 뒤 이전 화면 복원 */
  view?: ViewState;
}

type FocusMode = "push" | "root" | "back";

function nodeData(n: GNode) {
  return { id: n.id, type: n.type, label: n.label, d: n.d, fresh: n.fresh, size: n.size, rating: n.rating, st: n.st, pend: n.pend ?? 0, dup: n.dup, conf: n.conf, img: glyphFor(n) };
}
const TYPES: NodeType[] = ["rule", "proj", "dec", "ex", "mem", "conf"];

export class Scene {
  readonly cy: Core;
  private C: Palette;
  private curDay: number;
  private playing = 0;
  private timers: number[] = [];
  private navStack: string[] = [];
  private current: string | null = null;
  private fanned: { proj: string; items: [NodeSingular, Position][]; target: Record<string, Position>; side: number } | null = null;
  private restoring: Record<string, Position> = {};
  private rx: CanvasRenderingContext2D;
  private stars: { x: number; y: number; depth: number; r: number; a: string; c: string }[];
  private tag: HTMLDivElement;
  private onResize = () => {
    this.sizeRings();
    this.drawRings();
  };

  constructor(
    container: HTMLElement,
    private rings: HTMLCanvasElement,
    public g: Graph,
    private cb: SceneCallbacks,
    private opts: SceneOptions,
  ) {
    this.C = readPalette();
    this.curDay = g.scale.span;
    this.rx = rings.getContext("2d")!;
    this.stars = Array.from({ length: 240 }, (_, i) => {
      const h = (k: string) => hash("s" + i + k);
      return {
        x: h("x") * 2400, y: h("y") * 1600, depth: 0.08 + h("d") * 0.4, r: 0.4 + h("r") * 1.1,
        a: (0.12 + h("a") * 0.4).toFixed(2),
        c: h("c") > 0.7 ? "255,226,170" : h("c") > 0.35 ? "190,200,255" : "220,215,255",
      };
    });
    this.tag = document.createElement("div");
    this.tag.className = "tag";
    document.body.appendChild(this.tag);

    const elements = [
      ...g.nodes.map((n) => ({ group: "nodes" as const, data: nodeData(n), position: { x: n.x, y: n.y } })),
      ...g.edges.map((e) => ({ group: "edges" as const, data: { ...e } })),
    ];
    this.cy = cytoscape({
      container, elements, layout: { name: "preset" }, minZoom: 0.25, maxZoom: 3.5, wheelSensitivity: 0.22,
      boxSelectionEnabled: false, style: stylesheet(this.C),
    });
    if (opts.view) {
      this.cy.zoom(opts.view.zoom);
      this.cy.pan(opts.view.pan);
    } else this.cy.fit(undefined, 70);

    this.cy.on("viewport render", () => this.drawRings());
    window.addEventListener("resize", this.onResize);
    this.sizeRings();
    this.setupInteraction();
    this.breathe();
    this.flow();
    if (opts.intro && !opts.reduce) this.play(5200);
    else this.setDate(g.scale.span);
    if (opts.view?.selected && this.cy.$id(opts.view.selected).length) this.focus(opts.view.selected, "root", false);
  }

  destroy() {
    this.playing++;
    this.timers.forEach((t) => clearInterval(t));
    window.removeEventListener("resize", this.onResize);
    this.tag.remove();
    this.cy.destroy();
  }

  /**
   * 데이터가 바뀌었을 때 장면을 새로 만들지 않고 옮겨 간다.
   * 바뀐 노드는 새 자리로 움직이고(승격 → 안쪽 고리), 사라진 노드는 흐려지며 빠지고,
   * 새 노드는 `origins`[새 ID] = 출발 노드 자리에서 태어나 제자리로 간다(충돌 매듭 → 규칙 결정체).
   */
  update(g: Graph, origins: Record<string, string> = {}) {
    const cy = this.cy, ms = this.opts.reduce ? 0 : 1100;
    const atEnd = this.curDay >= this.span - 0.01;
    const sel = this.current;
    this.unfan();
    this.restoring = {};
    const start: Record<string, Position> = {};
    for (const [nid, from] of Object.entries(origins)) {
      const o = cy.$id(from);
      if (o.length) start[nid] = { ...o.position() };
    }
    const keep = new Set(g.nodes.map((n) => n.id));
    const keepEdges = new Set(g.edges.map((e) => e.id));
    const born: NodeSingular[] = [];
    cy.batch(() => {
      cy.edges().filter((e) => !keepEdges.has(e.id())).remove();
      cy.nodes()
        .filter((n) => !keep.has(n.id()))
        .forEach((n) => {
          if (this.opts.reduce) n.remove();
          else n.animate({ style: { "background-image-opacity": 0, opacity: 0 } } as never, { duration: 500, complete: () => { n.remove(); } });
        });
      for (const n of g.nodes) {
        const el = cy.$id(n.id) as NodeSingular;
        const pos = { x: n.x, y: n.y };
        if (el.length) {
          el.data(nodeData(n));
          const p = el.position();
          if (Math.hypot(p.x - pos.x, p.y - pos.y) > 0.5) this.move(el, pos, ms);
        } else {
          const added = cy.add({ group: "nodes", data: nodeData(n), position: start[n.id] ?? pos }) as unknown as NodeSingular;
          if (start[n.id]) this.move(added, pos, ms);
          born.push(added);
        }
      }
      for (const e of g.edges) if (!cy.$id(e.id).length) cy.add({ group: "edges", data: { ...e } });
    });
    this.g = g;
    if (atEnd) this.curDay = this.span;
    this.setDate(this.curDay);
    if (born.length && !this.opts.reduce) this.bloom(born.reduce((c, n) => c.union(n), cy.collection()) as NodeCollection);
    if (this.opts.reduce) cy.nodes("[pend=1]").addClass("pulse");
    else cy.nodes("[pend=0]").removeClass("pulse");
    const next = sel && keep.has(sel) ? sel : Object.keys(origins).find((nid) => origins[nid] === sel) ?? null;
    if (next) {
      // 움직임이 끝날 즈음 새 자리 기준으로 다시 맞춤
      window.setTimeout(() => { if (!cy.destroyed() && cy.$id(next).length) this.focus(next, "back"); }, ms ? ms + 60 : 0);
    } else if (sel) this.clear();
  }

  viewState(): ViewState {
    return { zoom: this.cy.zoom(), pan: { ...this.cy.pan() }, selected: this.current };
  }

  get span() {
    return this.g.scale.span;
  }

  /* ---------- 나이테 배경 ---------- */
  private sizeRings() {
    const d = devicePixelRatio || 1;
    this.rings.width = innerWidth * d;
    this.rings.height = innerHeight * d;
    this.rings.style.width = innerWidth + "px";
    this.rings.style.height = innerHeight + "px";
    this.rx.setTransform(d, 0, 0, d, 0, 0);
  }

  private drawRings() {
    const rx = this.rx, cy = this.cy, g = this.g;
    if (cy.destroyed()) return;
    const z = cy.zoom(), p = cy.pan(), W = innerWidth, H = innerHeight;
    rx.clearRect(0, 0, W, H);
    const curR = g.scale.rDay(this.curDay);
    // 시차 먼지: 깊이마다 이동 비율이 달라 화면을 움직이면 공간감이 생긴다
    for (const s of this.stars) {
      const k = s.depth;
      const sx = (((s.x * (0.7 + 0.3 * z) + p.x * k + W * (1 - k) * 0.5) % W) + W) % W;
      const sy = (((s.y * (0.7 + 0.3 * z) + p.y * k + H * (1 - k) * 0.5) % H) + H) % H;
      rx.fillStyle = `rgba(${s.c},${s.a})`;
      rx.beginPath();
      rx.arc(sx, sy, s.r, 0, Math.PI * 2);
      rx.fill();
    }
    // 심재: 전역 규칙이 늘수록 짙어지고, 결정 대기가 쌓이면 흐려진다
    const heart = Math.max(0.04, 0.05 + 0.16 * g.globalRatio - 0.012 * g.pending.length);
    const grad = rx.createRadialGradient(p.x, p.y, 0, p.x, p.y, R0 * z * 1.05);
    grad.addColorStop(0, `rgba(170,225,255,${heart + 0.05})`);
    grad.addColorStop(0.55, `rgba(143,211,255,${heart * 0.6})`);
    grad.addColorStop(1, "rgba(143,211,255,0)");
    rx.fillStyle = grad;
    rx.beginPath();
    rx.arc(p.x, p.y, R0 * z, 0, Math.PI * 2);
    rx.fill();
    // 달 나이테
    rx.font = '12px "Gowun Batang", serif';
    rx.textAlign = "center";
    for (const m of g.months) {
      const r = g.scale.rDay(m.day);
      if (r > curR + 1) break;
      rx.strokeStyle = "rgba(200,190,255,.075)";
      rx.lineWidth = 1;
      rx.beginPath();
      rx.arc(p.x, p.y, r * z, 0, Math.PI * 2);
      rx.stroke();
      rx.fillStyle = "rgba(200,195,240,.38)";
      rx.fillText(m.label, p.x, p.y - r * z - 6);
    }
    // 생장 전선
    rx.strokeStyle = "rgba(242,196,109,.35)";
    rx.lineWidth = 1.4;
    rx.setLineDash([2, 6]);
    rx.beginPath();
    rx.arc(p.x, p.y, curR * z, 0, Math.PI * 2);
    rx.stroke();
    rx.setLineDash([]);
    // 구역 경계(아주 옅게)
    rx.strokeStyle = "rgba(200,190,255,.03)";
    for (const s of g.sectors.values()) {
      const a = s.a - s.w / 2;
      rx.beginPath();
      rx.moveTo(p.x + Math.cos(a) * R0 * z, p.y + Math.sin(a) * R0 * z);
      rx.lineTo(p.x + Math.cos(a) * R1 * z, p.y + Math.sin(a) * R1 * z);
      rx.stroke();
    }
  }

  /* ---------- 타임라인 ---------- */
  counts(): Counts {
    const c = {} as Counts;
    for (const t of TYPES) c[t] = this.cy.nodes(`[type="${t}"]`).not(".future").length;
    return c;
  }

  setDate(day: number, birth = false) {
    this.curDay = day;
    const cut = this.g.scale.t0 + day * DAY;
    const born: NodeSingular[] = [];
    this.cy.batch(() =>
      this.cy.nodes().forEach((n) => {
        const fut = dayMs(n.data("d")) > cut;
        if (n.hasClass("future") && !fut) born.push(n);
        n.toggleClass("future", fut);
      }),
    );
    if (birth && !this.opts.reduce && born.length && born.length < 40) this.bloom(born.reduce((c, n) => c.union(n), this.cy.collection()) as NodeCollection);
    this.cb.onDate(day, this.counts());
    this.drawRings();
  }

  /** 태어남: 빛이 번졌다 가라앉고, 연결선이 뿌리처럼 뻗어 나간다 */
  private bloom(nodes: NodeCollection) {
    nodes.addClass("born");
    window.setTimeout(() => {
      nodes.addClass("settle").removeClass("born");
      window.setTimeout(() => nodes.removeClass("settle"), 950);
    }, 90);
    nodes.connectedEdges().forEach((e) => {
      if (e.source().hasClass("future") || e.target().hasClass("future")) return;
      const a = e.source().position(), b = e.target().position();
      const L = Math.hypot(a.x - b.x, a.y - b.y) * 1.25 + 20;
      e.style({ "line-style": "dashed", "line-dash-pattern": [L, L + 40], "line-dash-offset": L });
      e.animate({ style: { "line-dash-offset": 0 } } as never, {
        duration: 850, easing: "ease-out-cubic",
        complete: () => { e.removeStyle("line-style line-dash-pattern line-dash-offset"); },
      });
    });
  }

  /** 성장 과정 재생 */
  play(ms: number) {
    const id = ++this.playing, t0 = performance.now();
    const step = (t: number) => {
      if (id !== this.playing || this.cy.destroyed()) return;
      const k = Math.min(1, (t - t0) / ms), e = 1 - Math.pow(1 - k, 2.2);
      this.setDate(e * this.span, true);
      if (k < 1) requestAnimationFrame(step);
      else window.setTimeout(() => this.cb.onHintDone?.(), 2500);
    };
    requestAnimationFrame(step);
  }

  stopPlay() {
    this.playing++;
  }

  /* ---------- 레이어·검색 ---------- */
  toggleLayer(type: NodeType, off: boolean) {
    this.cy.nodes(`[type="${type}"]`).toggleClass("layer-off", off);
  }

  search(q: string): number {
    this.cy.nodes().removeClass("hit");
    const s = q.trim().toLowerCase();
    if (!s) return 0;
    const hits = this.cy.nodes().filter((n) => String(n.data("label")).toLowerCase().includes(s) && !n.hasClass("future"));
    hits.addClass("hit");
    if (hits.length) this.cy.animate({ fit: { eles: hits, padding: 160 } }, { duration: this.opts.reduce ? 0 : 400 });
    return hits.length;
  }

  focusFirstHit() {
    const h = this.cy.nodes(".hit");
    if (h.length) this.focus(h[0].id());
  }

  /* ---------- 숨쉬기·흐름 ---------- */
  private breathe() {
    const nodes = () => this.cy.nodes("[pend=1]");
    if (this.opts.reduce) {
      nodes().addClass("pulse");
      return;
    }
    let on = false;
    this.timers.push(window.setInterval(() => { on = !on; nodes().toggleClass("pulse", on); }, 1500));
  }

  private flow() {
    if (this.opts.reduce) return;
    let o = 0, t = 0;
    this.timers.push(
      window.setInterval(() => {
        o = (o - 1) % 110;
        t++;
        const lit = this.cy.edges(".lit").not('[kind="conflict"]');
        if (lit.length) lit.style("line-dash-offset", o);
        // 충돌선: 미세하게 떨린다
        this.cy.edges('[kind="conflict"]').forEach((e, i) => { e.style("control-point-distances", e.data("cpd") + Math.sin(t * 0.35 + i * 2) * 6); });
      }, 40),
    );
  }

  /* ---------- 상호작용 ---------- */
  private setupInteraction() {
    const tag = this.tag, cy = this.cy;
    cy.on("mouseover", "node", (e) => {
      const n = e.target as NodeSingular;
      cy.container()!.style.cursor = "pointer";
      if (n.data("type") === "proj" && !n.hasClass("dim")) return;
      tag.textContent = n.data("label");
      tag.style.display = "block";
    });
    cy.on("mousemove", "node", (e) => {
      const ev = e.originalEvent as MouseEvent;
      tag.style.left = ev.clientX + 14 + "px";
      tag.style.top = ev.clientY + 12 + "px";
    });
    cy.on("mouseout", "node", () => {
      tag.style.display = "none";
      cy.container()!.style.cursor = "";
    });
    cy.on("tap", "node", (e) => this.focus((e.target as NodeSingular).id()));
    cy.on("tap", (e) => {
      if (e.target === cy) this.clear();
    });
  }

  private move(n: NodeSingular, pos: Position, ms: number, done?: () => void) {
    n.stop();
    if (this.opts.reduce || ms === 0) {
      n.position(pos);
      done?.();
      return;
    }
    n.animate({ position: pos }, { duration: ms, easing: "ease-out-cubic", complete: done });
  }

  /** 프로젝트 메모리 펼치기 / 충돌 관련 메모리 모으기 */
  private fan(p: NodeSingular) {
    const mems = p.neighborhood('node[type="mem"]').sort((a, b) => (a.data("d") < b.data("d") ? -1 : 1));
    if (!mems.length) return;
    const pp = p.position(), items: [NodeSingular, Position][] = [], target: Record<string, Position> = {};
    if (p.data("type") === "conf") {
      mems.forEach((m, i) => {
        const a = -Math.PI / 2 + (i * 2 * Math.PI) / mems.length;
        const pos = { x: pp.x + Math.cos(a) * 130, y: pp.y + Math.sin(a) * 110 };
        items.push([m, { ...m.position() }]);
        target[m.id()] = pos;
        m.addClass(Math.cos(a) < -0.2 ? "fanl" : "fanr");
        this.move(m, pos, 480);
      });
      this.fanned = { proj: p.id(), items, target, side: 1 };
      return;
    }
    const side = pp.x >= 0 ? 1 : -1, per = 15, gap = 27, colW = 230;
    mems.forEach((m, i) => {
      const col = Math.floor(i / per), row = i % per, inCol = Math.min(per, mems.length - col * per);
      const pos = { x: pp.x + side * (120 + col * colW), y: pp.y + (row - (inCol - 1) / 2) * gap };
      items.push([m, { ...m.position() }]);
      target[m.id()] = pos;
      m.addClass(side > 0 ? "fanr" : "fanl");
      this.move(m, pos, 480);
    });
    this.fanned = { proj: p.id(), items, target, side };
  }

  private unfan() {
    if (!this.fanned) return;
    for (const [m, pos] of this.fanned.items) {
      m.removeClass("fanl fanr");
      this.restoring[m.id()] = pos;
      this.move(m, pos, 380, () => { delete this.restoring[m.id()]; });
    }
    this.fanned = null;
  }

  focus(id: string, mode: FocusMode = "push", animate = true) {
    const n = this.cy.$id(id) as NodeSingular;
    if (!n.length) return;
    if (mode === "root" || !this.current) this.navStack = [];
    else if (mode === "push" && this.current !== id) this.navStack.push(this.current);
    this.current = id;
    this.playing++;
    if (this.curDay < this.span) this.setDate(this.span);
    n.removeClass("layer-off");
    const f = this.fanned;
    const keep = f && (id === f.proj || f.items.some(([m]) => m.id() === id));
    if (!keep) {
      this.unfan();
      if (["proj", "conf"].includes(n.data("type"))) this.fan(n);
    }
    const hood = n.closedNeighborhood();
    this.cy.batch(() => {
      this.cy.elements().removeClass("lit focus").addClass("dim");
      hood.removeClass("dim");
      hood.edges().addClass("lit");
      hood.nodes().addClass("lit");
      n.addClass("focus");
      if (this.fanned) {
        this.cy.$id(this.fanned.proj).removeClass("dim").addClass("lit");
        this.fanned.items.forEach(([m]) => m.removeClass("dim").addClass("lit"));
      }
    });
    // 목표 위치 기준으로 화면 맞춤(펼친 메모리 라벨 폭 포함), 오른쪽 서랍만큼 비켜서
    const fn = this.fanned;
    const pts: Position[] = hood.nodes().map((x) => (fn && fn.target[x.id()]) || this.restoring[x.id()] || x.position());
    // 펼친 메모리 라벨 폭: 왼쪽 라벨(fanl)은 왼쪽으로, 오른쪽 라벨은 오른쪽으로
    if (fn && hood.getElementById(fn.proj).nonempty())
      for (const [m] of fn.items) { const q = fn.target[m.id()]; pts.push({ x: q.x + (m.hasClass("fanl") ? -190 : 190), y: q.y }); }
    const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
    const x1 = Math.min(...xs), x2 = Math.max(...xs), y1 = Math.min(...ys), y2 = Math.max(...ys);
    const w = x2 - x1, h = y2 - y1;
    const dw = innerWidth > 900 ? 400 : 0, pad = 110;
    const z = Math.max(0.35, Math.min(1.5, (innerWidth - dw - pad * 2) / Math.max(w, 1), (innerHeight - pad * 2 - 60) / Math.max(h, 1)));
    const cx = x1 + w / 2, cyy = y1 + h / 2;
    const view = { zoom: z, pan: { x: (innerWidth - dw) / 2 - cx * z, y: (innerHeight - 60) / 2 - cyy * z } };
    if (animate && !this.opts.reduce) this.cy.animate(view, { duration: 560, easing: "ease-in-out-cubic" });
    else this.cy.viewport(view);
    const prev = this.navStack.length ? this.cy.$id(this.navStack[this.navStack.length - 1]) : null;
    this.cb.onSelect(id, prev && prev.length ? String(prev.data("label")) : null);
  }

  back() {
    const id = this.navStack.pop();
    if (id) this.focus(id, "back");
  }

  clear() {
    this.navStack = [];
    this.current = null;
    this.unfan();
    this.cy.elements().removeClass("dim lit focus");
    this.cy.animate({ fit: { eles: this.cy.elements(":visible"), padding: 90 } }, { duration: this.opts.reduce ? 0 : 500 });
    this.cb.onSelect(null, null);
  }
}
