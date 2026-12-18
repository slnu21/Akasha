import { describe, expect, it } from "vitest";
import { esc, renderMarkdown } from "./markdown";
import { fmtDate, fmtMonth } from "./format";

const none = () => null;

describe("renderMarkdown", () => {
  it("문단·굵게·코드", () => {
    expect(renderMarkdown("**Why:** `git commit -F` 사용", none)).toBe("<p><b>Why:</b> <code>git commit -F</code> 사용</p>");
  });

  it("목록: 순서 없음/있음 전환", () => {
    expect(renderMarkdown("- a\n- b\n1. c\n\n끝", none)).toBe("<ul><li>a</li><li>b</li></ul><ol><li>c</li></ol><p>끝</p>");
  });

  it("[[링크]]는 찾으면 이동 링크, 없으면 흐린 표시", () => {
    const html = renderMarkdown("[[a]] [[b]]", (n) => (n === "a" ? "mem:W/a" : null));
    expect(html).toBe('<p><a href="#" data-go="mem:W/a">a</a> <span class="dead">b</span></p>');
  });

  it("HTML 은 이스케이프(본문은 신뢰하지 않음)", () => {
    const html = renderMarkdown('<script>alert(1)</script> <img src=x onerror="y">', none);
    expect(html).not.toContain("<script");
    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;script&gt;");
  });

  it("코드 블록은 그대로(이스케이프), 제목은 굵게", () => {
    expect(renderMarkdown("# 제목\n```\n<a> **x**\n```", none)).toBe("<p><b>제목</b></p><pre><code>&lt;a&gt; **x**</code></pre>");
  });

  it("CRLF", () => {
    expect(renderMarkdown("a\r\nb", none)).toBe("<p>a</p><p>b</p>");
  });

  it("esc", () => expect(esc(`<"'&>`)).toBe("&lt;&quot;&#39;&amp;&gt;"));
});

describe("format", () => {
  const now = Date.parse("2026-11-28T00:00:00Z");
  it("올해는 연도 생략", () => {
    expect(fmtDate("2026-05-08", now)).toBe("5월 8일");
    expect(fmtDate("2025-12-31T10:00:00Z", now)).toBe("2025년 12월 31일");
    expect(fmtDate("모름", now)).toBe("모름");
  });
  it("달", () => expect(fmtMonth(Date.parse("2026-05-08T00:00:00Z"))).toBe("2026년 5월"));
});
