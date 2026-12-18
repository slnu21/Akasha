import { describe, expect, it } from "vitest";
import { itemNote, summarize, type Planned } from "./rulesfile";

const add = (from: string, id: string): Planned => ({ from, id, title: "t", domain: "git", action: "add", renamed: from !== id });
const skip = (existing: string | null): Planned => ({ from: "R-GIT-001", title: "t", domain: "git", action: "skip", reason: "같은 제목이 이미 있음", existing });

describe("summarize", () => {
  it("추가·건너뜀·ID 바뀜을 센다", () => {
    expect(summarize([add("R-GIT-001", "R-GIT-001"), add("R-UI-001", "R-UI-002"), skip("R-ENV-001")])).toEqual({
      add: 2,
      skip: 1,
      line: "추가 2개 · 건너뜀 1개 · ID 바뀜 1개",
    });
  });
  it("없는 항목은 말하지 않는다", () => {
    expect(summarize([add("R-GIT-001", "R-GIT-001")]).line).toBe("추가 1개");
    expect(summarize([]).line).toBe("추가 0개");
  });
});

describe("itemNote", () => {
  it("추가는 ID, 바뀌면 원래 → 새", () => {
    expect(itemNote(add("R-GIT-001", "R-GIT-001"))).toBe("R-GIT-001");
    expect(itemNote(add("R-UI-001", "R-UI-002"))).toBe("R-UI-001 → R-UI-002");
  });
  it("건너뜀은 이유와 이미 있는 규칙", () => {
    expect(itemNote(skip("R-ENV-001"))).toBe("같은 제목이 이미 있음 · R-ENV-001");
    expect(itemNote(skip(null))).toBe("같은 제목이 이미 있음");
  });
});
