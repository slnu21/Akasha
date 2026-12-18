import { describe, expect, it } from "vitest";
import { candidateQueue, memFolder, repoCount } from "./candidates";

const at = (d: string) => ({ by: "agent:harvest", at: `2026-12-${d}T00:00:00Z` });
const ev = (...refs: string[]) => refs.map((ref) => ({ ref }));

describe("memFolder", () => {
  it("메모리 참조에서 폴더 키만", () => {
    expect(memFolder("mem:Workspace-claude/always-korean")).toBe("Workspace-claude");
    expect(memFolder("R-GIT-001")).toBeNull();
    expect(memFolder("mem:/x")).toBeNull();
  });
});

describe("repoCount", () => {
  it("같은 폴더는 한 번, 메모리 아닌 근거는 세지 않음", () => {
    expect(repoCount({ evidence: ev("mem:A/x", "mem:A/y", "mem:B/z", "R-ENV-001") })).toBe(2);
    expect(repoCount({})).toBe(0);
  });
});

describe("candidateQueue", () => {
  it("후보만, 저장소 수 → 근거 수 → 먼저 올라온 순", () => {
    const rules = [
      { id: "R-A", status: "candidate" as const, evidence: ev("mem:A/x"), created: at("01") },
      { id: "R-B", status: "candidate" as const, evidence: ev("mem:A/x", "mem:B/y", "mem:C/z"), created: at("05") },
      { id: "R-C", status: "global" as const, evidence: ev("mem:A/x", "mem:B/y", "mem:C/z", "mem:D/w"), created: at("01") },
      { id: "R-D", status: "candidate" as const, evidence: ev("mem:A/x", "mem:A/y"), created: at("03") },
      { id: "R-E", status: "candidate" as const, evidence: ev("mem:Q/x"), created: at("02") },
    ];
    expect(candidateQueue(rules).map((r) => r.id)).toEqual(["R-B", "R-D", "R-A", "R-E"]);
  });
});
