// 결정 대기열(순수): 후보 규칙을 「여러 저장소에서 반복된 정도」 순으로.
import type { Rule } from "./types";

/** `mem:<폴더 키>/<이름>` → 폴더 키. 메모리 참조가 아니면 null. */
export function memFolder(ref: string): string | null {
  if (!ref.startsWith("mem:")) return null;
  const rest = ref.slice(4);
  const i = rest.indexOf("/");
  return i > 0 ? rest.slice(0, i) : null;
}

/** 근거 메모리가 나온 저장소(메모리 폴더) 수. */
export function repoCount(rule: Pick<Rule, "evidence">): number {
  const s = new Set<string>();
  for (const e of rule.evidence ?? []) {
    const f = memFolder(e.ref);
    if (f) s.add(f);
  }
  return s.size;
}

/** 후보만, 저장소 수 ↓ → 근거 수 ↓ → 먼저 올라온 것 → ID. */
export function candidateQueue<R extends Pick<Rule, "id" | "status" | "evidence" | "created">>(rules: R[]): R[] {
  return rules
    .filter((r) => r.status === "candidate")
    .map((r) => ({ r, repos: repoCount(r), ev: (r.evidence ?? []).length }))
    .sort((a, b) => b.repos - a.repos || b.ev - a.ev || a.r.created.at.localeCompare(b.r.created.at) || a.r.id.localeCompare(b.r.id))
    .map((x) => x.r);
}
