// 날짜 표시: 올해면 "11월 3일", 다른 해면 "2025년 11월 3일".

export function fmtDate(d: string, nowMs: number): string {
  const ms = Date.parse(d.slice(0, 10) + "T00:00:00Z");
  if (Number.isNaN(ms)) return d;
  const t = new Date(ms);
  const sameYear = t.getUTCFullYear() === new Date(nowMs).getUTCFullYear();
  return `${sameYear ? "" : t.getUTCFullYear() + "년 "}${t.getUTCMonth() + 1}월 ${t.getUTCDate()}일`;
}

/** "2026년 5월" — 제목의 시작 시점. */
export function fmtMonth(ms: number): string {
  const t = new Date(ms);
  return `${t.getUTCFullYear()}년 ${t.getUTCMonth() + 1}월`;
}
