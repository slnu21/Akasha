// 앱 셸: 데이터 읽기(invoke) → 그래프 계산(build) → 그리기(Scene) + HUD·서랍(React).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { buildGraph, type Graph, type NodeType } from "./graph/build";
import { DAY } from "./graph/layout";
import { Scene, type Counts } from "./graph/scene";
import { Drawer } from "./Drawer";
import { Queue } from "./Queue";
import { Connect, Setup } from "./Setup";
import { TransferBar } from "./Transfer";
import { fmtDate, fmtMonth } from "./format";
import type { LoadResult, Snapshot } from "./types";

const LAYERS: [NodeType, string, string][] = [
  ["rule", "규칙", "var(--rule)"],
  ["proj", "프로젝트", "var(--proj)"],
  ["dec", "결정", "var(--dec)"],
  ["ex", "모범 사례", "var(--ex)"],
  ["mem", "메모리", "var(--mem)"],
  ["conf", "충돌", "var(--bad)"],
];

const fontsReady: Promise<unknown> = document.fonts
  ? Promise.all(['400 12px "Gowun Batang"', '700 12px "Gowun Batang"', "400 12px Pretendard"].map((f) => document.fonts.load(f))).catch(() => undefined)
  : Promise.resolve();

export default function App() {
  const [load, setLoad] = useState<LoadResult | null>(null);
  const [graph, setGraph] = useState<Graph | null>(null);
  const [sel, setSel] = useState<{ id: string | null; back: string | null }>({ id: null, back: null });
  const [day, setDay] = useState(0);
  const [counts, setCounts] = useState<Counts | null>(null);
  const [off, setOff] = useState<Set<NodeType>>(new Set());
  const [listOpen, setListOpen] = useState(false);
  const [hint, setHint] = useState(true);
  // 첫 실행 마법사: 저장소가 없을 때 시작해 「시작」을 누를 때까지 유지(중간에 감시 알림으로 다시 읽어도 그대로)
  const [setupMode, setSetupMode] = useState(false);
  const [conn, setConn] = useState<{ connected: boolean; claudeCode: boolean; cliBundled: boolean } | null>(null);
  const [showConnect, setShowConnect] = useState(false);
  const sceneRef = useRef<Scene | null>(null);
  const cyRef = useRef<HTMLDivElement>(null);
  const ringsRef = useRef<HTMLCanvasElement>(null);
  const pendIdx = useRef(0);
  const firstScene = useRef(true);
  const reduce = useMemo(() => matchMedia("(prefers-reduced-motion: reduce)").matches, []);

  const lastSnap = useRef("");
  const origins = useRef<Record<string, string>>({});
  const offRef = useRef(off);
  offRef.current = off;

  const reload = useCallback(async () => {
    try {
      const r = await invoke<LoadResult>("load_graph");
      const key = JSON.stringify(r);
      if (key === lastSnap.current) return; // 내 쓰기 직후 감시 알림 등 — 바뀐 게 없으면 그대로
      lastSnap.current = key;
      if (r.status === "notConfigured") setSetupMode(true);
      setLoad(r);
      if (r.status === "ok") setGraph(buildGraph(r.snapshot, Date.now()));
    } catch (e) {
      setLoad({ status: "error", message: String(e) });
    }
  }, []);

  /** 사람의 판단(쓰기) → 다시 읽기. 충돌 해소로 생긴 규칙은 매듭 자리에서 태어난다. */
  const act = useCallback(
    async (cmd: string, args: Record<string, unknown>, originFrom?: string) => {
      const r = await invoke<{ newRule: string | null; digestError: string | null }>(cmd, args);
      if (r.newRule && originFrom) origins.current = { [r.newRule]: originFrom };
      // 판단은 저장됨 — RULES.md 갱신만 실패. `akasha doctor`·`akasha digest` 로 확인.
      if (r.digestError) console.warn("[akasha] digest:", r.digestError);
      await reload();
      return r;
    },
    [reload],
  );

  const refreshConn = useCallback(() => {
    invoke<{ connected: boolean; claudeCode: boolean; cliBundled: boolean }>("connection_status").then(setConn, () => setConn(null));
  }, []);
  const isOk = load?.status === "ok";
  useEffect(() => {
    if (isOk && !setupMode) refreshConn();
  }, [isOk, setupMode, refreshConn]);

  useEffect(() => {
    reload();
    const un = listen("akasha://changed", () => reload());
    return () => {
      un.then((f) => f());
    };
  }, [reload]);

  // 처음엔 장면을 만들고, 이후엔 같은 장면을 새 데이터로 옮겨 간다(승격·해소 장면)
  useEffect(() => {
    if (!graph) return;
    const live = sceneRef.current;
    if (live && !live.cy.destroyed()) {
      live.update(graph, origins.current);
      origins.current = {};
      offRef.current.forEach((t) => live.toggleLayer(t, true));
      return;
    }
    let cancelled = false;
    fontsReady.then(() => {
      if (cancelled || !cyRef.current || !ringsRef.current) return;
      const prev = sceneRef.current;
      const view = prev && !prev.cy.destroyed() ? prev.viewState() : undefined;
      prev?.destroy();
      sceneRef.current = new Scene(
        cyRef.current,
        ringsRef.current,
        graph,
        {
          onSelect: (id, back) => setSel({ id, back }),
          onDate: (d, c) => {
            setDay(d);
            setCounts(c);
          },
          onHintDone: () => setHint(false),
        },
        { reduce, intro: firstScene.current, view },
      );
      firstScene.current = false;
      off.forEach((t) => sceneRef.current!.toggleLayer(t, true));
    });
    return () => {
      cancelled = true;
    };
    // off 는 장면을 새로 만들 때만 반영(토글은 아래 핸들러가 직접)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [graph, reduce]);

  useEffect(() => {
    // 통합 테스트(CDP)가 그래프 상태를 확인하는 창구. 읽기만 하는 앱이라 노출해도 위험 없음.
    (window as unknown as { __akasha: unknown }).__akasha = { scene: () => sceneRef.current };
    return () => sceneRef.current?.destroy();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = sceneRef.current;
      if (!s) return;
      if (e.key === "Escape") s.clear();
      const typing = document.activeElement && ["INPUT", "TEXTAREA"].includes(document.activeElement.tagName);
      if (!typing && (e.key === "Backspace" || (e.altKey && e.key === "ArrowLeft"))) {
        e.preventDefault();
        s.back();
      }
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  const loadBody = useCallback((reference: string) => invoke<string | null>("memory_body", { reference }), []);
  const go = useCallback((id: string) => sceneRef.current?.focus(id), []);

  if (setupMode)
    return (
      <Setup
        done={() => {
          setSetupMode(false);
          lastSnap.current = "";
          reload();
        }}
      />
    );
  if (load?.status === "error") return <ErrorCard message={load.message} retry={reload} />;

  const snap: Snapshot | null = load?.status === "ok" ? load.snapshot : null;
  const span = graph?.scale.span ?? 1;
  const now = graph ? (day >= span - 3 ? "오늘" : fmtDate(new Date(graph.scale.t0 + day * DAY).toISOString(), graph.nowMs)) : "";
  const months = graph ? thin(graph.months.map((m) => m.label.replace(/^\d+년 /, "")), 8) : [];
  const pending = graph?.pending ?? [];

  return (
    <>
      <canvas id="rings" ref={ringsRef} />
      <div id="cy" ref={cyRef} />

      <div className="hud" id="title">
        <h1>Akasha</h1>
        {graph && <p><b>{fmtMonth(graph.scale.t0 + 3 * DAY)}</b>부터 쌓인 내 작업과 결정</p>}
      </div>

      {conn && !conn.connected && (
        <button className="hud glass" id="connbtn" title="승인한 규칙을 Claude Code 세션에 넣습니다" onClick={() => setShowConnect(true)}>
          규칙이 아직 세션에 닿지 않습니다 · <b>Claude Code 에 연결</b>
        </button>
      )}
      {showConnect && conn && (
        <Connect
          claudeCode={conn.claudeCode}
          cliBundled={conn.cliBundled}
          done={() => {
            setShowConnect(false);
            refreshConn();
          }}
        />
      )}

      <label className="hud glass" id="search">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><circle cx="11" cy="11" r="7" /><path d="m20 20-4-4" /></svg>
        <input
          placeholder="규칙, 프로젝트, 메모리 찾기"
          autoComplete="off"
          onChange={(e) => sceneRef.current?.search(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") sceneRef.current?.focusFirstHit(); }}
        />
      </label>

      {pending.length > 0 && (
        <button
          className="hud glass"
          id="pending"
          title="내 판단을 기다리는 항목을 하나씩 보여 줍니다"
          onClick={() => {
            sceneRef.current?.focus(pending[pendIdx.current % pending.length], "root");
            pendIdx.current++;
          }}
        >
          <span className="orb">{pending.length}</span>결정 대기
        </button>
      )}

      {!listOpen && (
        <div className="hud glass" id="layers">
          {LAYERS.map(([k, l, c]) => (
            <button
              key={k}
              className={off.has(k) ? "off" : ""}
              onClick={() => {
                const next = new Set(off);
                if (next.has(k)) next.delete(k);
                else next.add(k);
                setOff(next);
                sceneRef.current?.toggleLayer(k, next.has(k));
              }}
            >
              <span className="sw" style={{ background: c, boxShadow: `0 0 8px ${c}` }} />
              <span>{l}</span>
              <span>{counts ? counts[k] : ""}</span>
            </button>
          ))}
        </div>
      )}
      <button className="hud glass" id="listbtn" onClick={() => setListOpen(!listOpen)}>
        {listOpen ? "규칙 목록 접기" : "규칙 목록 펼치기"}
      </button>
      {listOpen && snap && <RuleList snap={snap} go={(id) => sceneRef.current?.focus(id, "root")} act={act} />}

      {hint && graph && <div className="hud" id="hint">노드를 누르면 연결된 것만 남습니다 · 빈 곳을 누르면 돌아갑니다</div>}

      {graph && (
        <div className="hud glass" id="timeline">
          <button id="play" aria-label="성장 과정 다시 보기" onClick={() => sceneRef.current?.play(6500)}>
            <svg width="12" height="14" viewBox="0 0 12 14"><path d="M1 1l10 6-10 6z" fill="currentColor" /></svg>
          </button>
          <div id="track">
            <input
              type="range"
              min={0}
              max={span}
              step="any"
              value={day}
              aria-label="날짜"
              onChange={(e) => {
                sceneRef.current?.stopPlay();
                sceneRef.current?.setDate(+e.target.value);
              }}
            />
            <div id="months">{months.map((m, i) => <span key={i}>{m}</span>)}</div>
          </div>
          <div id="now">{now}</div>
        </div>
      )}

      {snap && graph && (
        <Drawer
          snap={snap}
          graph={graph}
          id={sel.id}
          backLabel={sel.back}
          go={go}
          back={() => sceneRef.current?.back()}
          close={() => sceneRef.current?.clear()}
          loadBody={loadBody}
          act={act}
        />
      )}
    </>
  );
}

/** 라벨이 많으면 고르게 솎는다. */
function thin<T>(xs: T[], max: number): T[] {
  if (xs.length <= max) return xs;
  const step = xs.length / max;
  return Array.from({ length: max }, (_, i) => xs[Math.floor(i * step)]);
}

function RuleList({ snap, go, act }: { snap: Snapshot; go(id: string): void; act(cmd: string, args: Record<string, unknown>): Promise<unknown> }) {
  const sec = (title: string, rules: Snapshot["rules"]) =>
    rules.length > 0 && (
      <div key={title}>
        <div className="sec">{title} {rules.length}</div>
        {rules.map((r) => (
          <button key={r.id} className="link" onClick={() => go(r.id)}>
            <span className="sw" style={{ background: "var(--rule)" }} />
            {r.title}
            <small>{r.scope.text}</small>
          </button>
        ))}
      </div>
    );
  const rules = snap.rules;
  return (
    <div className="hud glass" id="list">
      <h2>등록된 규칙</h2>
      {rules.length === 0 && <p className="note" style={{ margin: "0 4px" }}>아직 규칙이 없습니다. 에이전트가 후보를 올리면 여기와 그래프 중심에 나타납니다. 이전 PC에서 쓰던 규칙은 아래 「가져오기」로 옮길 수 있습니다.</p>}
      <Queue rules={rules} go={go} act={act} />
      {sec("전역", rules.filter((r) => r.status === "global"))}
      {sec("프로젝트 한정", rules.filter((r) => r.status === "project"))}
      <TransferBar globals={rules.filter((r) => r.status === "global").length} />
    </div>
  );
}

function ErrorCard({ message, retry }: { message: string; retry(): void }) {
  return (
    <div className="empty">
      <div className="card glass">
        <h2>저장소를 읽지 못했습니다</h2>
        <code>{message}</code>
        <p>파일을 고친 뒤 다시 읽어 보세요. 어떤 파일이 문제인지는 <b>akasha doctor</b>가 알려 줍니다.</p>
        <button className="link" style={{ width: "auto" }} onClick={retry}>다시 읽기</button>
      </div>
    </div>
  );
}
