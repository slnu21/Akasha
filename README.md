<div align="center">

# Akasha

[![Release](https://img.shields.io/github/v/release/slnu21/Akasha?label=release)](https://github.com/slnu21/Akasha/releases/latest) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](./LICENSE) ![Windows](https://img.shields.io/badge/platform-Windows-0078d4) ![Offline](https://img.shields.io/badge/offline-local--first-2ea44f) [![Claude Code](https://img.shields.io/badge/for-Claude%20Code-d97757)](https://claude.com/claude-code)

내 컴퓨터와 내 결정의 온톨로지 — 프로젝트 지도 · 공통 규칙 · 결정 · 모범 사례를 한 곳에서 보고, 에이전트와 함께 키워 가는 로컬 앱<br>*An ontology of my machine and my decisions — project map, shared rules, decisions and exemplars, grown together with coding agents. Local-first.*

<img src="assets/screenshots/map.png" alt="Akasha 프로젝트 지도 — 가운데 공통 규칙, 둘레에 프로젝트와 메모리가 시간순 나이테로 놓인다 / Akasha project map" width="900">

<sub>화면은 가상의 샘플 데이터 · Screens use fictional sample data</sub>

</div>

## 왜

프로젝트를 거치며 쌓인 규칙(예: UI 설명은 나열하지 않고 ?에 숨긴다)이 세션·폴더마다 흩어져, 무엇이 등록돼 있는지 알기 어렵고 에이전트도 다른 프로젝트의 교훈을 못 본다. Akasha는 그것을 한 곳에 구조화하고(JSON + 스키마), 에이전트는 CLI로 읽고 쓰며, 사람은 카탈로그·그래프로 보고 승격을 승인한다.

## 시작하기

- **요구사항:** Windows 64비트(Windows 11 에서 확인 · Windows 10 은 아직 확인 못함) · WebView2 런타임(Windows 11 기본) · Claude Code
- **설치:** [Releases](https://github.com/slnu21/Akasha/releases/latest)에서 `akasha-<버전>-win-x64.zip`을 받아 원하는 폴더에 풀고 `akasha-app.exe`를 실행한다(`akasha.exe`와 같은 폴더에). 서명 없는 시범판이라 SmartScreen 경고가 뜨면 [추가 정보] → [실행].
- **첫 실행:** ① 프로젝트가 있는 폴더 고르기(git 저장소가 바로 아래에 있는 폴더를 찾아 미리 골라 둔다) ② Claude Code에 연결(무엇이 바뀌는지 먼저 보여 주고, 전역 CLAUDE.md는 백업 후 표식 블록 하나만 더한다).
- **데이터 위치:** `%USERPROFILE%\.claude\akasha\knowledge`. Claude Code 메모리(`~/.claude/projects`)는 읽기만 한다. 오프라인 — 밖으로 보내는 것이 없다.
- **PC 옮기기:** 옛 PC 앱의 규칙 목록 → 「내보내기」(승인한 전역 규칙만, `Downloads`에 파일 하나) → 새 PC의 첫 실행 마법사나 규칙 목록 → 「가져오기」. 근거 메모리·프로젝트 연결은 옮기지 않고, 글 속의 옛 홈 경로는 `~`로 바뀐다.
- **되돌리기:** `%USERPROFILE%\.claude\akasha\bin\akasha.exe uninstall` (데이터는 남김).

## 주요 기능

- **프로젝트 지도:** 고른 폴더 아래 git 저장소를 스캔해 스택·최근 커밋·worktree·메모리 폴더를 한 장의 그래프로 보여 준다.
- **공통 규칙:** 승인한 규칙을 `RULES.md`로 만들어 전역 CLAUDE.md에서 `@` 임포트 — 어느 폴더에서 연 세션이든 같은 규칙을 받는다. 저장소 한정 규칙은 CLI로 조회.
- **결정 대기열:** 에이전트가 `akasha rule propose`로 올린 후보와 충돌을 반복된 저장소 수 순으로 보고, 여러 개를 한 번에 승격·한정·폐기한다. 승인은 사람만.
- **교훈 모으기:** 여러 저장소의 Claude Code 메모리에서 겹치거나 엇갈리는 교훈을 찾는 에이전트 스킬(`akasha-harvest`). 한 저장소의 교훈은 그 저장소에 둔다.
- **근거 보기:** 규칙마다 출처 메모리 본문을 서랍에서 바로 읽는다(메모리는 읽기만).
- **PC 옮기기:** 승인한 전역 규칙만 파일 하나로 내보내고 새 PC에서 미리 보고 가져온다.

| 규칙과 그 뿌리 | 근거 메모리 | 결정 대기열 |
|---|---|---|
| ![규칙을 누르면 근거가 된 세 저장소의 메모리만 남는다](assets/screenshots/rule.png) | ![메모리 본문과, 다른 폴더에도 같은 내용이 있다는 안내](assets/screenshots/memory.png) | ![두 저장소에서 반복된 후보를 골라 한꺼번에 승격](assets/screenshots/queue.png) |
| 세 저장소에서 따로 나온 교훈이 규칙 하나로 | 메모리는 읽기만 — 같은 내용이 다른 폴더에도 있으면 알려 준다 | 에이전트가 올린 후보를 사람이 승격·한정·폐기 |

## 개발

- core·CLI: `cargo test --workspace` · `cargo build --release -p akasha-cli`
- 앱(`src/`): `npm test` · `npx tauri build --no-bundle` · `npm run e2e`
- zip 배포본: `powershell -NoProfile -ExecutionPolicy Bypass -File packaging\pack-zip.ps1` → `release\`

- 오픈소스 고지 다시 만들기(`src/`): `npm run notices` → `THIRD-PARTY-NOTICES.md`
- README 스크린샷 다시 찍기(`src/`, 앱 빌드 후): `npm run screenshots` → `assets/screenshots/` (가상 샘플 데이터, 실제 `~/.claude` 는 안 읽음)

## 라이선스

[MIT](./LICENSE) © 2026 slnu21 · 개인정보: [PRIVACY.md](./PRIVACY.md) · 오픈소스 고지: [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md)

---

<div align="center">

## English

</div>

## Why

Rules learned across projects end up scattered per session and folder, so it is hard to see what is registered and agents miss lessons from other projects. Akasha structures them in one place (JSON + schema); agents read and write through a CLI, and you browse a catalog and graph and approve promotions.

## Getting started

- **Requirements:** Windows 64-bit (tested on Windows 11; Windows 10 not yet verified) · WebView2 Runtime (built into Windows 11) · Claude Code
- **Install:** download `akasha-<version>-win-x64.zip` from [Releases](https://github.com/slnu21/Akasha/releases/latest), unzip it anywhere and run `akasha-app.exe` (keep `akasha.exe` next to it). The trial build is unsigned: on the SmartScreen prompt choose [More info] → [Run anyway].
- **First run:** ① pick the folders that hold your git repositories (pre-selected for you) ② connect to Claude Code (shows what will change first; the global CLAUDE.md is backed up and gets one marked block).
- **Data:** `%USERPROFILE%\.claude\akasha\knowledge`. Claude Code memories (`~/.claude/projects`) are only read. Offline — nothing leaves the PC.
- **Moving to a new PC:** on the old PC, rule list → "Export" (approved global rules only, one file in `Downloads`); on the new PC, "Import" in the first-run wizard or the rule list. Evidence memories and project links stay behind, and the old home path in rule text becomes `~`.
- **Undo:** `%USERPROFILE%\.claude\akasha\bin\akasha.exe uninstall` (keeps your data).

## Features

- **Project map:** scans the git repositories under the folders you pick and shows their stack, recent commits, worktrees and memory folders in one graph.
- **Shared rules:** approved rules become `RULES.md`, which the global CLAUDE.md pulls in with an `@` import, so every session gets the same rules whatever folder it opens in. Repository-only rules are looked up through the CLI.
- **Decision queue:** candidates and conflicts that agents raise with `akasha rule propose`, ordered by how many repositories repeat them; promote, scope or retire several at once. Only you approve.
- **Harvest:** an agent skill (`akasha-harvest`) that finds lessons repeated or contradicted across the Claude Code memories of several repositories. Single-repository lessons stay in that repository.
- **Evidence:** read the source memory behind each rule in a side drawer (memories are only read).
- **Moving PCs:** export only your approved global rules to one file, then preview and import them on the new PC.

| A rule and its roots | Evidence memory | Decision queue |
|---|---|---|
| ![Selecting a rule leaves only the memories from three repositories it came from](assets/screenshots/rule.png) | ![A memory body, with a note that another folder says the same](assets/screenshots/memory.png) | ![Candidates repeated in two repositories, picked and promoted together](assets/screenshots/queue.png) |
| Lessons found separately in three repositories become one rule | Memories are only read; Akasha tells you when another folder says the same | You promote, scope or retire what agents propose |

## Development

- core/CLI: `cargo test --workspace` · `cargo build --release -p akasha-cli`
- app (`src/`): `npm test` · `npx tauri build --no-bundle` · `npm run e2e`
- zip package: `powershell -NoProfile -ExecutionPolicy Bypass -File packaging\pack-zip.ps1` → `release\`

- regenerate open-source notices (`src/`): `npm run notices` → `THIRD-PARTY-NOTICES.md`
- retake README screenshots (`src/`, after building the app): `npm run screenshots` → `assets/screenshots/` (fictional sample data; your real `~/.claude` is not read)

## License

[MIT](./LICENSE) © 2026 slnu21 · Privacy: [PRIVACY.md](./PRIVACY.md) · Open-source notices: [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md)
