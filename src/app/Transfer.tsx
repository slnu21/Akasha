// 규칙 옮기기: 내보내기(승인한 전역 규칙 → ~/Downloads 의 파일) · 가져오기(파일 고르기 → 미리보기 → 사람이 확인).
// 파일 선택은 웹 input 으로 내용만 읽고, 검증·쓰기는 Rust 커맨드(rules_*)가 한다.
import { useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { itemNote, summarize, type Planned } from "./rulesfile";

type ExportResult = { path: string; rules: number; homeReplaced: string[]; warnings: string[]; skippedProject: number };
type ImportResult = { items: Planned[]; digestError: string | null };

/** 파일 고르기 → 미리보기 → 가져오기. 가져온 개수를 onImported 로 알린다. */
export function ImportRules({ onImported }: { onImported?(n: number): void }) {
  const input = useRef<HTMLInputElement>(null);
  const [content, setContent] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [items, setItems] = useState<Planned[] | null>(null);
  const [res, setRes] = useState<ImportResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const pick = async (f: File | undefined) => {
    if (!f) return;
    setErr(null);
    setRes(null);
    setItems(null);
    try {
      const text = await f.text();
      setItems(await invoke<Planned[]>("rules_import_preview", { content: text }));
      setContent(text);
      setName(f.name);
    } catch (e) {
      setErr(String(e));
    } finally {
      if (input.current) input.current.value = "";
    }
  };
  const run = async () => {
    if (!content) return;
    setBusy(true);
    setErr(null);
    try {
      const r = await invoke<ImportResult>("rules_import", { content });
      setRes(r);
      setItems(null);
      onImported?.(summarize(r.items).add);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const shown = res?.items ?? items;
  const sum = shown ? summarize(shown) : null;
  return (
    <div className="import">
      <input ref={input} type="file" accept=".json,application/json" hidden onChange={(e) => pick(e.target.files?.[0])} />
      {shown && sum && (
        <>
          <p className="note">
            {res ? "가져왔습니다" : "미리보기"} · <b>{name}</b> · {sum.line}
          </p>
          <div className="roots">
            {shown.map((p, i) => (
              <div key={i} className={"link irow" + (p.action === "add" ? " on" : " off")}>
                <span className="sw" style={{ background: p.action === "add" ? "var(--rule)" : "var(--mist-dim)" }} />
                {p.title}
                <small>{itemNote(p)}</small>
              </div>
            ))}
          </div>
        </>
      )}
      {res && <p className="note">가져온 규칙은 이 PC에서 승인한 전역 규칙이 됩니다. 연결돼 있으면 다음 세션부터 들어갑니다.</p>}
      {res?.digestError && <p className="err">RULES.md 갱신 실패: {res.digestError}</p>}
      {err && <p className="err">{err}</p>}
      <div className="acts">
        {items && sum && (
          <button className="btn go" disabled={busy || sum.add === 0} onClick={run}>
            {busy ? "가져오는 중…" : `가져오기 (${sum.add}개)`}
          </button>
        )}
        <button className="btn" id="importpick" disabled={busy} onClick={() => input.current?.click()}>
          {shown ? "다른 파일 고르기" : "규칙 파일 고르기…"}
        </button>
      </div>
    </div>
  );
}

/** 규칙 목록 아래: 내보내기 · 가져오기(창). */
export function TransferBar({ globals }: { globals: number }) {
  const [out, setOut] = useState<ExportResult | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);

  const exportRules = async () => {
    setErr(null);
    try {
      setOut(await invoke<ExportResult>("rules_export"));
    } catch (e) {
      setErr(String(e));
    }
  };

  return (
    <div id="transfer">
      <div className="sec">다른 PC로 옮기기</div>
      <p className="note">승인한 전역 규칙만 파일 하나로 옮깁니다. 근거 메모리·프로젝트 연결·후보는 이 PC에 남습니다.</p>
      <div className="acts">
        <button className="btn" id="exportbtn" disabled={globals === 0} onClick={exportRules}>내보내기 ({globals}개)</button>
        <button className="btn" id="importbtn" onClick={() => setImporting(true)}>가져오기</button>
      </div>
      {out && (
        <div className="note">
          전역 규칙 {out.rules}개를 저장했습니다:
          <code className="path">{out.path}</code>
          {out.homeReplaced.length > 0 && <>이 PC 홈 경로를 ~ 로 바꿈: {out.homeReplaced.join(", ")}<br /></>}
          {out.skippedProject > 0 && <>프로젝트 한정 규칙 {out.skippedProject}개는 이 PC 프로젝트에 묶여 있어 뺐습니다.</>}
          {out.warnings.map((w) => <p key={w} className="err">{w}</p>)}
        </div>
      )}
      {err && <p className="err">{err}</p>}
      {/* 규칙 목록 패널(backdrop-filter)이 fixed 의 기준이 되지 않게 body 에 그린다 */}
      {importing && createPortal(
        <div className="empty" id="importdlg">
          <div className="card glass">
            <h2>이전 PC 규칙 가져오기</h2>
            <p>다른 PC의 Akasha 에서 <b>내보내기</b>로 만든 파일(akasha-rules-….json)을 고르세요. 같은 제목의 규칙은 건너뛰고, 가져오기 전에 목록을 먼저 보여 줍니다.</p>
            <ImportRules />
            <div className="acts">
              <button className="btn" id="importclose" onClick={() => setImporting(false)}>닫기</button>
            </div>
          </div>
        </div>,
        document.body,
      )}
    </div>
  );
}
