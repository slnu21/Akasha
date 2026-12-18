// 결정 대기열: 후보를 반복 저장소 수 순으로 보이고, 여러 개를 골라 한꺼번에 판단한다.
import { useState } from "react";
import { ConfirmButton } from "./Drawer";
import { candidateQueue, repoCount } from "./candidates";
import type { Snapshot } from "./types";

interface Props {
  rules: Snapshot["rules"];
  go(id: string): void;
  act(cmd: string, args: Record<string, unknown>): Promise<unknown>;
}

export function Queue({ rules, go, act }: Props) {
  const list = candidateQueue(rules);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  // 판단 뒤 사라진 후보는 선택에서도 뺀다
  const sel = list.filter((r) => picked.has(r.id)).map((r) => r.id);
  if (list.length === 0) return null;

  const toggle = (id: string) => {
    const next = new Set(picked);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setPicked(next);
  };
  const all = sel.length === list.length;

  /** 하나씩 차례로 — 중간에 실패하면 거기서 멈추고 알린다(앞의 것은 저장됨). */
  const bulk = async (cmd: string, args: Record<string, unknown>) => {
    setBusy(true);
    setErr(null);
    let done = 0;
    try {
      for (const id of sel) {
        await act(cmd, { id, ...args });
        done++;
      }
      setPicked(new Set());
    } catch (e) {
      setErr(`${done}개 처리 후 멈춤: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div id="queue">
      <div className="sec">
        결정 대기 {list.length}
        <button className="pickall" onClick={() => setPicked(all ? new Set() : new Set(list.map((r) => r.id)))}>{all ? "선택 해제" : "모두 선택"}</button>
      </div>
      {list.map((r) => {
        const n = repoCount(r);
        return (
          <div key={r.id} className={"qrow" + (picked.has(r.id) ? " on" : "")}>
            <input type="checkbox" aria-label={`${r.title} 선택`} checked={picked.has(r.id)} onChange={() => toggle(r.id)} />
            <button className="link" onClick={() => go(r.id)}>
              <span className="sw" style={{ background: "var(--rule)" }} />
              {r.title}
              <small>{n > 1 ? `${n}곳에서 반복` : n === 1 ? "1곳" : r.scope.text}</small>
            </button>
          </div>
        );
      })}
      {sel.length > 0 && (
        <div className="acts bulk">
          <span>{sel.length}개 선택</span>
          <button className="btn go" disabled={busy} onClick={() => bulk("promote_rule", { to: "global" })}>전역으로 승격</button>
          <button className="btn" disabled={busy} onClick={() => bulk("promote_rule", { to: "project" })}>프로젝트 한정으로</button>
          <ConfirmButton label="폐기" confirm={`한 번 더 누르면 ${sel.length}개 폐기`} disabled={busy} onConfirm={() => bulk("retire_rule", {})} />
        </div>
      )}
      {err && <p className="err">{err}</p>}
    </div>
  );
}
