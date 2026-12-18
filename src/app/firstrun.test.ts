import { describe, expect, it } from "vitest";
import { addRoot, initialPicks } from "./firstrun";

describe("initialPicks", () => {
  it("저장소가 두 개 이상인 폴더를 모두 고른다", () => {
    const c = [
      { path: "C:\\h\\Work", repos: 5 },
      { path: "C:\\h\\Work\\claude", repos: 3 },
      { path: "C:\\h\\tmp", repos: 1 },
    ];
    expect(initialPicks(c)).toEqual(["C:\\h\\Work", "C:\\h\\Work\\claude"]);
  });
  it("그런 곳이 없으면 첫 후보 하나, 후보가 없으면 빈 목록", () => {
    expect(initialPicks([{ path: "a", repos: 1 }, { path: "b", repos: 1 }])).toEqual(["a"]);
    expect(initialPicks([])).toEqual([]);
  });
});

describe("addRoot", () => {
  it("빈 값은 무시, 따옴표는 벗긴다", () => {
    expect(addRoot([], "   ")).toBeNull();
    expect(addRoot([], ' "D:\\dev" ')).toEqual({ roots: ["D:\\dev"], added: "D:\\dev" });
  });
  it("이미 있는 경로는 대소문자·구분자·끝 구분자를 무시하고 그 항목을 고른다", () => {
    const roots = ["C:\\h\\Work"];
    expect(addRoot(roots, "c:/h/work/")).toEqual({ roots, added: "C:\\h\\Work" });
  });
});
