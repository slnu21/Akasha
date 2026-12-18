// 오른쪽 서랍: 선택한 노드의 내용. 읽기 전용(M2) — 승격·해소·평가는 쓰기 단계(M3)에서.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import type { Graph, GNode, NodeType } from "./graph/build";
import { neighbors } from "./graph/build";
import { renderMarkdown } from "./markdown";
import type { Snapshot } from "./types";
import { fmtDate } from "./format";

const KIND: Record<NodeType, string> = { proj: "프로젝트", rule: "규칙", dec: "결정", ex: "모범 사례", mem: "메모리", conf: "충돌" };
const ST: Record<string, string> = { global: "전역", cand: "후보", local: "프로젝트 한정" };
const TYPE_KO: Record<string, string> = { feedback: "피드백", project: "프로젝트", user: "사용자", reference: "참조" };
const RATING_KO: Record<string, string> = { exemplary: "모범", ok: "보통", problem: "문제" };
const COLOR: Record<NodeType, string> = { proj: "var(--proj)", rule: "var(--rule)", dec: "var(--dec)", ex: "var(--ex)", mem: "var(--mem)", conf: "var(--bad)" };

interface Props {
  snap: Snapshot;
  graph: Graph;
  id: string | null;
  backLabel: string | null;
  go(id: string): void;
  back(): void;
  close(): void;
  loadBody(ref: string): Promise<string | null>;
  /** 사람의 판단(쓰기). 실패하면 throw(메시지 문자열). */
  act(cmd: string, args: Record<string, unknown>, originFrom?: string): Promise<{ newRule: string | null }>;
}

const DOMAINS: [string, string][] = [
  ["env", "환경(env)"], ["git", "Git"], ["workflow", "작업 방식(workflow)"], ["verify", "검증(verify)"],
  ["ui", "UI"], ["comm", "소통(comm)"], ["data", "데이터(data)"], ["other", "기타"],
];

/** 버튼 하나가 쓰기를 실행: 진행 중 표시·오류 표시·두 번 눌러 확정(위험한 것). */
function useAct(act: Props["act"]) {
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const run = async (cmd: string, args: Record<string, unknown>, originFrom?: string) => {
    setBusy(true);
    setErr(null);
    try {
      await act(cmd, args, originFrom);
      return true;
    } catch (e) {
      setErr(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, err, run };
}

export function ConfirmButton({ label, confirm, onConfirm, disabled }: { label: string; confirm: string; onConfirm(): void; disabled?: boolean }) {
  const [armed, setArmed] = useState(false);
  return (
    <button className={"btn" + (armed ? " warn" : "")} disabled={disabled} onClick={() => (armed ? onConfirm() : setArmed(true))} onBlur={() => setArmed(false)}>
      {armed ? confirm : label}
    </button>
  );
}

function RuleActions({ rule, act }: { rule: Snapshot["rules"][number]; act: Props["act"] }) {
  const { busy, err, run } = useAct(act);
  const [editing, setEditing] = useState(false);
  const [scope, setScope] = useState(rule.scope.text);
  const canProject = (rule.scope.projects ?? []).length > 0 || (rule.appliesTo ?? []).length > 0;
  if (editing)
    return (
      <div className="group">
        <h3>범위 고치기</h3>
        <textarea className="proposal" rows={2} value={scope} onChange={(e) => setScope(e.target.value)} aria-label="범위" />
        <div className="acts">
          <button className="btn go" disabled={busy || scope.trim().length < 2} onClick={() => run("edit_rule", { id: rule.id, scopeText: scope }).then((ok) => ok && setEditing(false))}>범위 저장</button>
          <button className="btn" onClick={() => setEditing(false)}>취소</button>
        </div>
        {err && <p className="err">{err}</p>}
      </div>
    );
  return (
    <>
      <div className="acts">
        {rule.status === "candidate" && (
          <button className="btn go" disabled={busy} onClick={() => run("promote_rule", { id: rule.id, to: "global" })}>전역으로 승격</button>
        )}
        {rule.status !== "project" && canProject && (
          <button className="btn" disabled={busy} onClick={() => run("promote_rule", { id: rule.id, to: "project" })}>프로젝트 한정으로</button>
        )}
        <button className="btn" disabled={busy} onClick={() => setEditing(true)}>범위 고치기</button>
        <ConfirmButton label="폐기" confirm="한 번 더 누르면 폐기" disabled={busy} onConfirm={() => run("retire_rule", { id: rule.id })} />
      </div>
      {err && <p className="err">{err}</p>}
    </>
  );
}

function ConflictActions({ c, label, memSmall, go, act }: { c: Snapshot["conflicts"][number]; label(id: string): string; memSmall(ref: string): string; go(id: string): void; act: Props["act"] }) {
  const { busy, err, run } = useAct(act);
  const [text, setText] = useState(c.proposal?.text ?? "");
  const [scope, setScope] = useState(c.proposal?.scope ?? "모든 세션");
  const [domain, setDomain] = useState("env");
  const [picking, setPicking] = useState(false);
  return (
    <>
      <Group title="각 기록의 주장">
        {c.members.map((m) => (
          <div className="claim" key={m.ref}>
            <Link id={m.ref} label={label(m.ref)} small={memSmall(m.ref)} color="var(--warn)" go={go} />
            <p>{m.claim}</p>
            {picking && (
              <button className="btn pick" disabled={busy} onClick={() => run("resolve_conflict", { id: c.id, kind: "adopt-one", adopted: m.ref })}>이 주장을 채택</button>
            )}
          </div>
        ))}
      </Group>
      <Group title={<>해소안 {c.proposal ? <span className="note" style={{ margin: 0 }}>— 에이전트 초안, 고쳐 써도 됩니다</span> : null}</>}>
        <textarea className="proposal" rows={4} value={text} placeholder="모든 세션이 따를 규칙 한 문장" onChange={(e) => setText(e.target.value)} aria-label="해소안" />
        <dl className="facts" style={{ marginTop: 10 }}>
          <dt>범위</dt>
          <dd><input className="field" value={scope} onChange={(e) => setScope(e.target.value)} aria-label="범위" /></dd>
          <dt>영역</dt>
          <dd>
            <select className="field" value={domain} onChange={(e) => setDomain(e.target.value)} aria-label="영역">
              {DOMAINS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
            </select>
          </dd>
        </dl>
      </Group>
      <div className="acts">
        <button
          className="btn go"
          disabled={busy || text.trim().length < 4}
          onClick={() => run("resolve_conflict", { id: c.id, kind: "rule", title: text, domain, scopeText: scope }, c.id)}
        >
          이 해소안으로 규칙 만들기
        </button>
        <button className={"btn" + (picking ? " on" : "")} disabled={busy} onClick={() => setPicking(!picking)}>한쪽만 맞음</button>
        <ConfirmButton label="충돌 아님" confirm="한 번 더 누르면 기각" disabled={busy} onConfirm={() => run("resolve_conflict", { id: c.id, kind: "dismiss" })} />
      </div>
      {err && <p className="err">{err}</p>}
    </>
  );
}

function RateActions({ p, act }: { p: Snapshot["projects"][number]; act: Props["act"] }) {
  const { busy, err, run } = useAct(act);
  const [reason, setReason] = useState(p.ratingReason ?? "");
  const rate = (ui: string) => run("rate_project", { id: p.id, ui, reason });
  return (
    <Group title="UI 평가">
      <input className="field" value={reason} placeholder="이유 (선택)" onChange={(e) => setReason(e.target.value)} aria-label="평가 이유" />
      <div className="acts" style={{ marginTop: 8 }} id="rate">
        {(["exemplary", "ok", "problem"] as const).map((ui) => (
          <button key={ui} className={"btn" + (p.rating === ui ? " on" : "")} disabled={busy} onClick={() => rate(ui)}>{RATING_KO[ui]}</button>
        ))}
      </div>
      {err && <p className="err">{err}</p>}
    </Group>
  );
}

function Link({ id, label, small, color, go }: { id: string; label: string; small?: string; color: string; go(id: string): void }) {
  return (
    <button className="link" onClick={() => go(id)}>
      <span className="sw" style={{ background: color }} />
      {label}
      <small>{small ?? ""}</small>
    </button>
  );
}

function Group({ title, children }: { title: ReactNode; children: ReactNode }) {
  return (
    <div className="group">
      <h3>{title}</h3>
      {children}
    </div>
  );
}

export function Drawer(p: Props) {
  const { snap, graph, id, go } = p;
  const node = useMemo(() => graph.nodes.find((n) => n.id === id) ?? null, [graph, id]);
  return (
    <aside className={"hud glass" + (node ? " open" : "")} id="drawer" aria-live="polite">
      {node && (
        <>
          <button className="close" aria-label="닫기" onClick={p.close}>×</button>
          {p.backLabel && (
            <button className="back" title="이전 항목으로 (Backspace)" onClick={p.back}>
              <svg width="8" height="12" viewBox="0 0 8 12"><path d="M7 1 2 6l5 5" fill="none" stroke="currentColor" strokeWidth="1.6" /></svg>
              <span>{p.backLabel.length > 26 ? p.backLabel.slice(0, 26) + "…" : p.backLabel}</span>
            </button>
          )}
          <Body {...p} node={node} snap={snap} go={go} />
        </>
      )}
    </aside>
  );
}

function Kind({ type, chip }: { type: NodeType; chip?: ReactNode }) {
  const c = COLOR[type];
  return (
    <div className="kind">
      <span className="sw" style={{ background: c, boxShadow: `0 0 8px ${c}` }} />
      {KIND[type]} {chip}
    </div>
  );
}

function Body({ node, snap, graph, go, loadBody, act }: Props & { node: GNode }) {
  const label = (rid: string) => graph.nodes.find((n) => n.id === rid)?.label ?? rid;
  const memSmall = (ref: string) => snap.memories.find((m) => m.ref === ref)?.short ?? "";
  const refLink = (ref: string, small?: string) => {
    const n = graph.nodes.find((x) => x.id === ref);
    return <Link key={ref} id={ref} label={n?.label ?? ref} small={small ?? (n?.type === "mem" ? memSmall(ref) : "")} color={n ? COLOR[n.type] : "var(--mist-dim)"} go={go} />;
  };

  if (node.type === "rule") {
    const r = snap.rules.find((x) => x.id === node.id)!;
    const ev = r.evidence ?? [];
    const memEv = ev.filter((e) => e.ref.startsWith("mem:"));
    const exs = new Set([...(r.exemplars ?? []), ...snap.exemplars.filter((x) => x.demonstrates.includes(r.id)).map((x) => x.id)]);
    const applies = [...new Set([...(r.appliesTo ?? []), ...(r.scope.projects ?? [])])];
    const stacks = r.scope.stacks ?? [];
    return (
      <>
        <Kind type="rule" chip={<span className={"chip " + node.st}>{ST[node.st!]}</span>} />
        <h2>{r.title}</h2>
        {r.status === "candidate" && memEv.length > 1 && (
          <div className="pend"><b>병합 결정 대기</b>같은 내용의 메모리가 {memEv.length}곳에 흩어져 있습니다. 전역 규칙 하나로 합치면 모든 세션이 보게 됩니다.</div>
        )}
        {r.status === "candidate" && memEv.length <= 1 && (
          <div className="pend"><b>승격 결정 대기</b>아직 후보입니다. 승격하면 범위 안의 모든 세션이 이 규칙을 따릅니다.</div>
        )}
        <dl className="facts">
          <dt>범위</dt><dd>{r.scope.text}{stacks.length ? ` (스택: ${stacks.join(", ")})` : ""}</dd>
          <dt>근거</dt><dd>{r.rationale}</dd>
          <dt>영역</dt><dd>{r.domain}</dd>
          <dt>처음 기록</dt><dd>{fmtDate(r.created.at, graph.nowMs)}</dd>
          {r.approved && (<><dt>승인</dt><dd>{fmtDate(r.approved.at, graph.nowMs)}</dd></>)}
        </dl>
        {r.body && <Group title="세부"><div className="mdbody" dangerouslySetInnerHTML={{ __html: renderMarkdown(r.body, () => null) }} /></Group>}
        {ev.length > 0 && <Group title="뿌리가 된 기록">{ev.map((e) => refLink(e.ref, e.note))}</Group>}
        {exs.size > 0 && <Group title="모범 사례">{[...exs].map((x) => refLink(x))}</Group>}
        {applies.length || (r.weakAt ?? []).length ? (
          <Group title="적용되는 프로젝트">
            {applies.map((pid) => refLink(pid, "적용"))}
            {(r.weakAt ?? []).map((pid) => <Link key={"w" + pid} id={pid} label={label(pid)} small="어긋남" color="var(--bad)" go={go} />)}
          </Group>
        ) : (
          <p className="note">{stacks.length ? `${stacks.join(", ")} 스택 프로젝트에 적용됩니다.` : "특정 프로젝트가 아니라 모든 세션에 적용됩니다."}</p>
        )}
        <RuleActions key={r.id + r.status} rule={r} act={act} />
      </>
    );
  }

  if (node.type === "conf") {
    const c = snap.conflicts.find((x) => x.id === node.id)!;
    return (
      <>
        <Kind type="conf" />
        <h2>{c.topic}</h2>
        <div className="pend conflict"><b>충돌 해소 대기</b>같은 상황에 기록 {c.members.length}개가 서로 다른 권고를 합니다. 이대로 두면 세션마다 다르게 행동합니다.</div>
        <ConflictActions key={c.id} c={c} label={label} memSmall={memSmall} go={go} act={act} />
        <p className="note" style={{ marginTop: 12 }}>해소해도 원래 메모리는 그대로 두고, 새 규칙이 "이 기록들에서 나왔다"는 연결을 갖습니다.</p>
      </>
    );
  }

  if (node.type === "proj") {
    const pr = snap.projects.find((x) => x.id === node.id)!;
    const mems = neighbors(graph, node.id, "mem").sort((a, b) => b.d.localeCompare(a.d));
    const rules = neighbors(graph, node.id, "rule");
    const decs = neighbors(graph, node.id, "dec");
    return (
      <>
        <Kind type="proj" />
        <h2>{pr.name}</h2>
        {pr.missing && <div className="pend"><b>경로가 사라졌습니다</b>폴더가 옮겨졌거나 지워졌습니다. 기록은 남겨 둡니다.</div>}
        <dl className="facts">
          <dt>위치</dt><dd>{pr.path}</dd>
          {pr.stack.length > 0 && (<><dt>스택</dt><dd>{pr.stack.join(", ")}</dd></>)}
          {pr.firstCommit && (<><dt>기간</dt><dd>{fmtDate(pr.firstCommit, graph.nowMs)} – {pr.lastCommit ? fmtDate(pr.lastCommit, graph.nowMs) : "?"}</dd></>)}
          {pr.commits != null && (<><dt>커밋</dt><dd>{pr.commits}{pr.branch ? ` · ${pr.branch}` : ""}</dd></>)}
          {pr.rating && (<><dt>UI</dt><dd>{RATING_KO[pr.rating]}{pr.ratingReason ? ` · ${pr.ratingReason}` : ""}</dd></>)}
          {pr.hasTasks && (<><dt>작업</dt><dd>docs/TASKS.md</dd></>)}
        </dl>
        {rules.length > 0 && <Group title="따르는 규칙">{rules.map((r) => <Link key={r.id} id={r.id} label={r.label} small={ST[r.st!]} color="var(--rule)" go={go} />)}</Group>}
        {decs.length > 0 && <Group title="따르는 결정">{decs.map((d) => <Link key={d.id} id={d.id} label={d.label} color="var(--dec)" go={go} />)}</Group>}
        {mems.length > 0 && (
          <Group title={`이 프로젝트의 메모리 ${mems.length}개`}>
            {mems.slice(0, 8).map((m) => <Link key={m.id} id={m.id} label={m.label} small={m.d} color="var(--mem)" go={go} />)}
            {mems.length > 8 && <p className="note">그 밖에 {mems.length - 8}개 — 그래프에 펼쳐 두었습니다</p>}
          </Group>
        )}
        <RateActions key={pr.id + (pr.rating ?? "")} p={pr} act={act} />
      </>
    );
  }

  if (node.type === "mem") {
    const m = snap.memories.find((x) => x.ref === node.id)!;
    const conf = snap.conflicts.find((c) => c.status === "open" && c.members.some((x) => x.ref === m.ref));
    const rules = neighbors(graph, node.id, "rule");
    return (
      <>
        <Kind type="mem" chip={m.kind ? <span className="chip local">{TYPE_KO[m.kind] ?? m.kind}</span> : null} />
        <h2>{m.name}</h2>
        {m.description && <p className="note">{m.description}</p>}
        {conf && (
          <div className="pend conflict"><b>다른 기록과 내용이 어긋납니다</b>{conf.topic}
            <Link id={conf.id} label="충돌 보러 가기" color="var(--bad)" go={go} />
          </div>
        )}
        <MemoryBody refId={m.ref} short={m.short} snap={snap} go={go} loadBody={loadBody} />
        <dl className="facts">
          <dt>저장 위치</dt><dd>{m.short}</dd>
          <dt>수정</dt><dd>{m.modified ? fmtDate(m.modified, graph.nowMs) : "?"}</dd>
          <dt>파일</dt><dd>{m.path}</dd>
        </dl>
        {node.dup && <div className="pend"><b>다른 폴더에도 같은 내용이 있습니다</b>규칙 하나로 합치면 모든 세션이 보게 됩니다.</div>}
        {rules.length > 0 && <Group title="이 메모리에서 나온 규칙">{rules.map((r) => <Link key={r.id} id={r.id} label={r.label} small={ST[r.st!]} color="var(--rule)" go={go} />)}</Group>}
        {m.project && <Group title="프로젝트">{refLink(m.project)}</Group>}
      </>
    );
  }

  if (node.type === "dec") {
    const d = snap.decisions.find((x) => x.id === node.id)!;
    return (
      <>
        <Kind type="dec" />
        <h2>{d.title}</h2>
        <dl className="facts">
          <dt>이유</dt><dd>{d.rationale}</dd>
          <dt>정한 때</dt><dd>{fmtDate(d.decided.at, graph.nowMs)}</dd>
          {d.status === "superseded" && (<><dt>상태</dt><dd>대체됨 → {d.supersededBy}</dd></>)}
        </dl>
        {(d.affects ?? []).length > 0 && <Group title="이 결정을 따르는 프로젝트">{d.affects!.map((pid) => refLink(pid))}</Group>}
        {(d.justifies ?? []).length > 0 && <Group title="이 결정에서 나온 규칙">{d.justifies!.map((rid) => refLink(rid))}</Group>}
      </>
    );
  }

  // 모범 사례
  const x = snap.exemplars.find((e) => e.id === node.id)!;
  return (
    <>
      <Kind type="ex" />
      <h2>{x.title}</h2>
      <p className="note">다른 프로젝트가 UI를 고칠 때 "이 화면처럼"이라고 가리킬 기준입니다.</p>
      <Group title="보여 주는 규칙">{x.demonstrates.map((rid) => refLink(rid))}</Group>
      <Group title="출처">
        {refLink(x.project)}
        {(x.evidence ?? []).map((r) => refLink(r))}
      </Group>
      {x.location && (
        <dl className="facts">
          {x.location.screen && (<><dt>화면</dt><dd>{x.location.screen}</dd></>)}
          {(x.location.files ?? []).length > 0 && (<><dt>파일</dt><dd>{x.location.files!.join(", ")}</dd></>)}
        </dl>
      )}
    </>
  );
}

function MemoryBody({ refId, short, snap, go, loadBody }: { refId: string; short: string; snap: Snapshot; go(id: string): void; loadBody(ref: string): Promise<string | null> }) {
  const [body, setBody] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    let alive = true;
    setBody(undefined);
    loadBody(refId).then((b) => alive && setBody(b));
    return () => {
      alive = false;
    };
  }, [refId, loadBody]);
  const html = useMemo(() => {
    if (!body) return "";
    // [[이름]]: 같은 폴더의 메모리를 먼저, 없으면 다른 폴더
    const resolve = (name: string) =>
      (snap.memories.find((m) => m.name === name && m.short === short) ?? snap.memories.find((m) => m.name === name))?.ref ?? null;
    return renderMarkdown(body, resolve);
  }, [body, snap, short]);
  if (body === undefined) return <p className="note">본문을 읽는 중…</p>;
  if (!body) return <p className="note">본문을 읽지 못했습니다.</p>;
  return (
    <Group title="본문">
      <div
        className="mdbody"
        onClick={(e) => {
          const a = (e.target as HTMLElement).closest("[data-go]") as HTMLElement | null;
          if (a) {
            e.preventDefault();
            go(a.dataset.go!);
          }
        }}
        dangerouslySetInnerHTML={{ __html: html }}
      />
    </Group>
  );
}
