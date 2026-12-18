import { describe, expect, it } from "vitest";
import { cargoRuntime, isLicenseFile, nonPermissive, npmRuntime, renderNotices, weakCopyleft } from "./notices-core.mjs";

describe("npm 런타임 의존", () => {
  it("devDependencies 는 빼고, 중첩 node_modules 를 먼저 찾는다", () => {
    const lock = {
      packages: {
        "": { dependencies: { a: "^1" }, devDependencies: { vite: "^7" } },
        "node_modules/a": { version: "1.0.0", license: "MIT", dependencies: { b: "^2" } },
        "node_modules/b": { version: "1.0.0", license: "ISC" },
        "node_modules/a/node_modules/b": { version: "2.0.0", license: "MIT" },
        "node_modules/vite": { version: "7.0.0", license: "MIT", dev: true },
      },
    };
    expect(npmRuntime(lock).map((p) => `${p.name}@${p.version}`)).toEqual(["a@1.0.0", "b@2.0.0"]);
  });
});

const pkg = (name) => ({ id: name, name, version: "1.0.0", license: "MIT", manifest_path: `C:\\r\\${name}\\Cargo.toml` });

describe("Rust 일반 의존", () => {
  it("dev·build 의존과 루트는 뺀다", () => {
    const meta = {
      packages: ["app", "x", "y", "bld", "dv"].map(pkg),
      resolve: {
        root: "app",
        nodes: [
          { id: "app", deps: [{ pkg: "x", dep_kinds: [{ kind: null }] }, { pkg: "bld", dep_kinds: [{ kind: "build" }] }, { pkg: "dv", dep_kinds: [{ kind: "dev" }] }] },
          { id: "x", deps: [{ pkg: "y", dep_kinds: [{ kind: null, target: "cfg(windows)" }] }] },
          { id: "y", deps: [] },
        ],
      },
    };
    const r = cargoRuntime(meta);
    expect(r.map((p) => p.name)).toEqual(["x", "y"]);
    expect(r[0].dir).toBe("C:\\r\\x");
  });
  it("가상 워크스페이스 — 멤버 전부가 루트, 멤버끼리의 의존은 싣지 않는다", () => {
    const meta = {
      packages: ["core", "cli", "app", "serde", "clap", "tauri", "tst"].map(pkg),
      workspace_members: ["core", "cli", "app"],
      resolve: {
        root: null,
        nodes: [
          { id: "core", deps: [{ pkg: "serde", dep_kinds: [{ kind: null }] }, { pkg: "tst", dep_kinds: [{ kind: "dev" }] }] },
          { id: "cli", deps: [{ pkg: "core", dep_kinds: [{ kind: null }] }, { pkg: "clap", dep_kinds: [{ kind: null }] }] },
          { id: "app", deps: [{ pkg: "core", dep_kinds: [{ kind: null }] }, { pkg: "tauri", dep_kinds: [{ kind: null }] }] },
          { id: "serde", deps: [] },
          { id: "clap", deps: [] },
          { id: "tauri", deps: [] },
        ],
      },
    };
    expect(cargoRuntime(meta).map((p) => p.name)).toEqual(["clap", "serde", "tauri"]);
  });
});

describe("라이선스", () => {
  it("전문 파일 이름", () => {
    for (const f of ["LICENSE", "LICENSE-MIT", "LICENSE-APACHE", "license.md", "COPYING", "NOTICE", "LICENCE.txt"]) expect(isLicenseFile(f), f).toBe(true);
    for (const f of ["license.rs", "README.md", "Cargo.toml", "licensed.json"]) expect(isLicenseFile(f), f).toBe(false);
  });
  it("permissive 판정 — OR 중 하나면 통과, AND 는 모두, 글꼴 OFL 은 통과", () => {
    for (const ok of ["MIT", "MIT OR Apache-2.0", "Apache-2.0 / MIT", "(MIT OR Apache-2.0) AND Unicode-3.0", "Unlicense/MIT", "MPL-2.0", "GPL-3.0 OR MIT", "OFL-1.1"]) expect(nonPermissive(ok), ok).toBe(false);
    for (const bad of ["GPL-3.0", "LGPL-2.1", "MIT AND GPL-2.0", "UNKNOWN"]) expect(nonPermissive(bad), bad).toBe(true);
    expect(weakCopyleft("MPL-2.0")).toBe(true);
    expect(weakCopyleft("MPL-2.0 OR MIT")).toBe(false);
  });
  it("문서 — 같은 전문은 한 번, 전문 없는 것·MPL 은 따로", () => {
    const md = renderNotices({
      npm: [{ name: "a", version: "1", license: "MIT" }],
      cargo: [
        { name: "x", version: "1", license: "MIT" },
        { name: "m", version: "2", license: "MPL-2.0" },
      ],
      texts: { "npm:a@1": [{ file: "LICENSE", text: "MIT text\r\n" }], "cargo:x@1": [{ file: "LICENSE", text: "MIT text" }] },
    });
    expect(md.split("MIT text").length - 1).toBe(1);
    expect(md).toContain("### a 1, x 1");
    expect(md).toContain("- m 2 (MPL-2.0)");
    expect(md).toContain("- m 2 — https://crates.io/crates/m/2");
    expect(md).toContain("| x | 1 | MIT |");
    expect(md).not.toContain("## 글꼴");
  });
  it("글꼴 — 표와 전문을 싣는다", () => {
    const md = renderNotices({ npm: [], cargo: [], fonts: [{ name: "Pretendard", license: "OFL-1.1" }], texts: { "font:Pretendard": [{ file: "LICENSE-Pretendard.txt", text: "SIL OPEN FONT LICENSE" }] } });
    expect(md).toContain("## 글꼴 (1개, 앱에 내장)");
    expect(md).toContain("| Pretendard | - | OFL-1.1 |");
    expect(md).toContain("### Pretendard");
    expect(md).toContain("SIL OPEN FONT LICENSE");
  });
});

describe("Akasha 머리말", () => {
  it("제품 이름과 배포물 범위를 적는다", () => {
    const md = renderNotices({ npm: [], cargo: [], texts: {} });
    expect(md.startsWith("# Third-Party Notices — Akasha")).toBe(true);
    expect(md).toContain("`akasha.exe`");
    expect(md).not.toContain("Cairn");
  });
});
