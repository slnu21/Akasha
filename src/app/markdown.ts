// 메모리 본문용 아주 작은 마크다운 렌더러: 문단·목록·`코드`·**굵게**·[[링크]]만.
// 모든 텍스트를 먼저 이스케이프한다(본문은 신뢰하지 않는 입력으로 취급).

export const esc = (s: string) =>
  String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/**
 * @param resolve [[이름]] → 이동할 노드 ID (없으면 null → 흐린 표시)
 */
export function renderMarkdown(text: string, resolve: (name: string) => string | null): string {
  const inline = (s: string) =>
    esc(s)
      .replace(/`([^`]+)`/g, "<code>$1</code>")
      .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
      .replace(/\[\[([^\]]+)\]\]/g, (_, name: string) => {
        const id = resolve(name);
        return id ? `<a href="#" data-go="${esc(id)}">${name}</a>` : `<span class="dead">${name}</span>`;
      });
  let html = "";
  let list: "ul" | "ol" | null = null;
  let fence = false;
  let code: string[] = [];
  for (const raw of text.replace(/\r\n/g, "\n").split("\n")) {
    const line = raw.trimEnd();
    if (line.trim().startsWith("```")) {
      if (fence) {
        html += `<pre><code>${esc(code.join("\n"))}</code></pre>`;
        code = [];
      } else if (list) {
        html += `</${list}>`;
        list = null;
      }
      fence = !fence;
      continue;
    }
    if (fence) {
      code.push(raw);
      continue;
    }
    const li = line.match(/^\s*(?:-|\*|\d+\.)\s+(.*)$/);
    if (li) {
      const kind = /^\s*\d/.test(line) ? "ol" : "ul";
      if (list !== kind) {
        if (list) html += `</${list}>`;
        list = kind;
        html += `<${list}>`;
      }
      html += `<li>${inline(li[1])}</li>`;
      continue;
    }
    if (list) {
      html += `</${list}>`;
      list = null;
    }
    const h = line.match(/^(#{1,6})\s+(.*)$/);
    if (h) html += `<p><b>${inline(h[2])}</b></p>`;
    else if (line.trim()) html += `<p>${inline(line)}</p>`;
  }
  if (fence) html += `<pre><code>${esc(code.join("\n"))}</code></pre>`;
  if (list) html += `</${list}>`;
  return html;
}
