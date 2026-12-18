// 첫 실행 마법사: 프로젝트 폴더 고르기 → 저장소 만들기(init+scan) → Claude Code 에 연결(install).
// 파일 I/O 는 전부 Rust 커맨드(setup_*)로. 연결은 전역 CLAUDE.md 를 바꾸므로 무엇이 바뀌는지 먼저 보여 준다.
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { initialPicks, addRoot } from "./firstrun";
import { ImportRules } from "./Transfer";

type Candidate = { path: string; repos: number };
type Info = { home: string; candidates: Candidate[]; knowledge: string; claudeCode: boolean; cliBundled: boolean };
type FirstRun = { knowledge: string; configCreated: boolean; projects: number; warnings: string[] };
type Steps = { lines: string[]; warnings: string[] };

export function Setup({ done }: { done(): void }) {
  const [info, setInfo] = useState<Info | null>(null);
  const [roots, setRoots] = useState<string[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [made, setMade] = useState<FirstRun | null>(null);

  useEffect(() => {
    invoke<Info>("setup_suggest")
      .then((i) => {
        setInfo(i);
        setRoots(i.candidates.map((c) => c.path));
        setPicked(new Set(initialPicks(i.candidates)));
      })
      .catch((e) => setErr(String(e)));
  }, []);

  const repos = (p: string) => info?.candidates.find((c) => c.path === p)?.repos;
  const toggle = (p: string) => {
    const n = new Set(picked);
    if (n.has(p)) n.delete(p);
    else n.add(p);
    setPicked(n);
  };
  const add = () => {
    const r = addRoot(roots, typed);
    if (!r) return;
    setRoots(r.roots);
    setPicked(new Set([...picked, r.added]));
    setTyped("");
  };
  const create = async () => {
    setBusy(true);
    setErr(null);
    try {
      setMade(await invoke<FirstRun>("setup_create", { roots: roots.filter((r) => picked.has(r)) }));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (made) return <Connect intro={`프로젝트 ${made.projects}개를 찾았습니다.`} claudeCode={info?.claudeCode ?? false} cliBundled={info?.cliBundled ?? false} done={done} />;

  return (
    <div className="empty" id="setup">
      <div className="card glass">
        <p className="stepno">1 / 2</p>
        <h2>프로젝트가 있는 폴더를 고르세요</h2>
        <p>고른 폴더 <b>바로 아래</b>의 git 저장소가 프로젝트로 등록됩니다. 나중에 저장소 설정(akasha.json)에서 바꿀 수 있습니다.</p>
        {!info && !err && <p className="note">이 PC에서 git 저장소가 있는 폴더를 찾는 중…</p>}
        {info && roots.length === 0 && <p className="note">홈 폴더 아래에서 git 저장소가 있는 폴더를 찾지 못했습니다. 아래에 직접 적어 주세요.</p>}
        <div className="roots">
          {roots.map((p) => (
            <label key={p} className={"qrow" + (picked.has(p) ? " on" : "")}>
              <input type="checkbox" checked={picked.has(p)} onChange={() => toggle(p)} />
              <span className="link">
                {short(p, info?.home)}
                <small>{repos(p) !== undefined ? `저장소 ${repos(p)}개` : "직접 추가"}</small>
              </span>
            </label>
          ))}
        </div>
        <div className="addroot">
          <input
            placeholder="다른 폴더 경로 (예: D:\dev)"
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") add(); }}
          />
          <button className="btn" onClick={add} disabled={!typed.trim()}>추가</button>
        </div>
        {info && <p className="note">저장소는 <code className="inline">{short(info.knowledge, info.home)}</code>에 만들어집니다. 이 PC의 파일만 읽고, 밖으로 보내는 것은 없습니다.</p>}
        {err && <p className="err">{err}</p>}
        <div className="acts">
          <button className="btn go" disabled={busy || picked.size === 0} onClick={create}>
            {busy ? "찾는 중…" : `만들기 (${picked.size}곳)`}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 2단계(또는 나중에 HUD 에서): 무엇이 바뀌는지 보여 주고 연결한다. */
export function Connect({ intro, claudeCode, cliBundled, done }: { intro?: string; claudeCode: boolean; cliBundled: boolean; done(): void }) {
  const [imported, setImported] = useState(0);
  const [busy, setBusy] = useState(false);
  const [res, setRes] = useState<Steps | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const connect = async () => {
    setBusy(true);
    setErr(null);
    try {
      setRes(await invoke<Steps>("setup_connect"));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="empty" id="connect">
      <div className="card glass">
        {intro && <p className="stepno">2 / 2 · {intro}</p>}
        <h2>Claude Code 에 연결</h2>
        {!res ? (
          <>
            {intro && (
              <div className="importbox" id="wizimport">
                <p><b>이전 PC에서 쓰던 규칙이 있나요?</b> (선택) 다른 PC의 Akasha 에서 내보낸 파일을 고르면, 연결하기 전에 승인한 규칙으로 넣어 둡니다.</p>
                <ImportRules onImported={(n) => setImported((x) => x + n)} />
              </div>
            )}
            <p>연결하면 앱에서 승인한 규칙이 이 PC의 <b>모든 Claude Code 세션</b>에 자동으로 들어갑니다. 바뀌는 것:</p>
            <ul className="changes">
              <li><code className="inline">~/.claude/CLAUDE.md</code> 끝에 표식 블록 한 개 (블록 밖은 그대로, 바꾸기 전 원본은 백업)</li>
              <li><code className="inline">~/.claude/akasha/RULES.md</code> — 승인한 규칙 ({imported > 0 ? `가져온 ${imported}개` : "처음엔 비어 있음"})</li>
              <li><code className="inline">~/.claude/skills/akasha-harvest</code> — 「교훈 모아줘」 스킬</li>
              {cliBundled && <li><code className="inline">~/.claude/akasha/bin/akasha.exe</code> — 세션이 쓰는 CLI 복사본</li>}
            </ul>
            {!claudeCode && <p className="note">이 PC에서 아직 Claude Code 를 쓴 흔적(~/.claude)이 없습니다. 지금 연결해 두면 설치 뒤 첫 세션부터 적용됩니다.</p>}
            {!cliBundled && <p className="note">앱 옆에 akasha.exe 가 없어 CLI 는 복사하지 않습니다. 세션이 프로젝트 규칙을 조회하려면 akasha.exe 를 앱과 같은 폴더에 두고 다시 연결하세요.</p>}
            <p className="note">되돌리기: 명령 창에서 <code className="inline">akasha uninstall</code> — 블록·RULES.md·스킬만 지우고 데이터는 남깁니다.</p>
            {err && <p className="err">{err}</p>}
            <div className="acts">
              <button className="btn go" disabled={busy} onClick={connect}>{busy ? "연결 중…" : "연결"}</button>
              <button className="btn" disabled={busy} onClick={done}>나중에</button>
            </div>
          </>
        ) : (
          <>
            <p>연결했습니다. 새로 여는 Claude Code 세션부터 적용됩니다.</p>
            <code>{res.lines.join("\n")}</code>
            {res.warnings.map((w) => <p key={w} className="err">{w}</p>)}
            <div className="acts">
              <button className="btn go" onClick={done}>시작</button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function short(p: string, home?: string): string {
  return home && p.toLowerCase().startsWith(home.toLowerCase()) ? "~" + p.slice(home.length) : p;
}
