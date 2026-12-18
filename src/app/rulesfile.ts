// 규칙 옮기기(Transfer.tsx)의 순수 로직 — 파일 이름은 Transfer.tsx 와 대소문자만 다르면 Windows 에서 겹쳐 따로 지었다 — 테스트 대상. 타입은 Rust transfer::Planned 직렬화와 같다.

export type Planned = { from: string; title: string; domain: string } & (
  | { action: "add"; id: string; renamed: boolean }
  | { action: "skip"; reason: string; existing: string | null }
);

/** 미리보기·결과 한 줄 요약. */
export function summarize(items: Planned[]): { add: number; skip: number; line: string } {
  const add = items.filter((p) => p.action === "add").length;
  const renamed = items.filter((p) => p.action === "add" && p.renamed).length;
  const skip = items.length - add;
  const parts = [`추가 ${add}개`];
  if (skip > 0) parts.push(`건너뜀 ${skip}개`);
  if (renamed > 0) parts.push(`ID 바뀜 ${renamed}개`);
  return { add, skip, line: parts.join(" · ") };
}

/** 항목 옆 작은 글씨: 추가될 ID(바뀌면 원래 → 새), 건너뛰는 이유(이미 있는 규칙 ID). */
export function itemNote(p: Planned): string {
  if (p.action === "add") return p.renamed ? `${p.from} → ${p.id}` : p.id;
  return p.existing ? `${p.reason} · ${p.existing}` : p.reason;
}
