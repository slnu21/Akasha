// 첫 실행 마법사(Setup.tsx)의 순수 로직 — 테스트 대상.

export type Candidate = { path: string; repos: number };

const norm = (p: string) => p.trim().replace(/[\\/]+$/, "").replace(/\//g, "\\").toLowerCase();

/** 처음 체크해 둘 후보: 저장소가 두 개 이상인 폴더 전부. 그런 곳이 없으면 가장 많은 한 곳. */
export function initialPicks(cands: Candidate[]): string[] {
  const many = cands.filter((c) => c.repos >= 2).map((c) => c.path);
  return many.length > 0 ? many : cands.slice(0, 1).map((c) => c.path);
}

/** 직접 적은 경로를 목록에 더한다. 빈 값이면 null, 이미 있는 경로(대소문자·구분자·끝 구분자 무시)면 그 항목을 고른다. */
export function addRoot(roots: string[], typed: string): { roots: string[]; added: string } | null {
  const t = typed.trim().replace(/^"(.*)"$/, "$1").trim();
  if (!t) return null;
  const hit = roots.find((r) => norm(r) === norm(t));
  if (hit) return { roots, added: hit };
  return { roots: [...roots, t], added: t };
}
