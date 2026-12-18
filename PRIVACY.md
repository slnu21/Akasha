# 개인정보 처리방침 / Privacy Policy

- **제품 / Product:** Akasha (Windows 데스크톱 앱 `akasha-app.exe` · 에이전트용 CLI `akasha.exe`)
- **시행일 / Effective date:** 2026-12-18
- **게시자 / Publisher:** `SlnU`
- **문의 / Contact:** https://github.com/slnu21/Akasha/issues

---

## 한국어

**Akasha**(이하 "본 앱")는 내 PC의 프로젝트와, 코딩 에이전트와 일하며 쌓인 규칙·결정을 한 곳에서 보고 다듬는 **오프라인** 도구입니다. 본 앱은 사용자의 개인정보를 **수집하거나 외부로 전송하지 않습니다.**

### 1. 수집하는 정보
본 앱은 어떠한 개인정보도 수집하지 않습니다. 계정 생성이나 로그인이 없으며, 이름·이메일·전화번호·위치 등 개인 식별 정보를 요구하지 않습니다.

### 2. 데이터 저장 (사용자 기기에만)
- 프로젝트 목록·규칙·결정·충돌 기록은 사용자 기기의 데이터 폴더(기본 `%USERPROFILE%\.claude\akasha\knowledge`, CLI `akasha init` 으로 다른 위치를 쓸 수 있음)에 항목마다 JSON 파일 하나로 저장됩니다. 변경 내역은 같은 폴더의 `events.jsonl`에 남습니다.
- 「Claude Code에 연결」을 하면 `%USERPROFILE%\.claude\` 아래에 다음을 씁니다: 공통 규칙 파일(`akasha\RULES.md`), 에이전트용 스킬(`skills\akasha-*`), CLI 사본(`akasha\bin\akasha.exe`), 그리고 전역 `CLAUDE.md` 끝의 표식 블록 하나. `CLAUDE.md`는 바꾸기 전에 `akasha\backup\`에 백업하며, 블록 밖 내용은 바꾸지 않습니다. `akasha uninstall` 로 모두 되돌릴 수 있습니다(데이터는 남김).
- 「내보내기」는 사용자의 `Downloads` 폴더에 규칙 파일 하나를 만듭니다. 이 파일은 사용자가 직접 옮기기 전까지 기기를 벗어나지 않습니다.
- 위 데이터는 사용자 기기를 벗어나지 않으며, 사용자가 직접 지울 수 있습니다.

### 3. 파일 접근 (읽기)
- **프로젝트 스캔:** 사용자가 고른 폴더 바로 아래의 git 저장소에서 폴더 구성(스택 판단용 파일 이름)과 git 정보(브랜치, 커밋 수·날짜, 원격 주소, worktree)를 읽습니다. 원격 주소에 토큰이나 아이디가 들어 있으면 지우고 저장합니다. 소스 코드 내용은 읽지 않습니다.
- **Claude Code 메모리:** `%USERPROFILE%\.claude\projects`의 메모리 파일을 **읽기만** 합니다(목록·본문 표시, 규칙의 근거 연결). 고치거나 지우지 않습니다.
- 변경을 바로 보여 주기 위해 데이터 폴더와 메모리 폴더만 감시합니다.

### 4. 감시하지 않습니다
본 앱은 키보드·마우스 입력, 활동 중인 창, 다른 프로그램을 감시하지 않습니다.

### 5. 네트워크 통신
본 앱과 CLI는 **외부 서버와 통신하지 않습니다.** 업데이트 확인·오류 보고·사용 통계 기능이 없으며, 콘텐츠 보안 정책(CSP)으로 원격 리소스의 로드·전송을 차단합니다.

### 6. AI 코딩 에이전트
- 본 앱이 만든 규칙 파일과 스킬은 사용자 PC의 Claude Code 등 에이전트가 읽습니다. 에이전트가 읽은 규칙·데이터를 자기 서비스로 보내는지는 **그 에이전트와 서비스 제공자의 정책**을 따르며, 본 방침의 적용 범위 밖입니다.
- 에이전트는 CLI로 규칙 후보를 **제안**만 할 수 있습니다. 승격·폐기·수정·가져오기는 사용자가 앱에서만 할 수 있습니다.

### 7. 제3자 구성요소
- 본 앱은 화면 표시를 위해 Windows의 **Microsoft Edge WebView2 런타임**을 사용합니다. WebView2 자체의 데이터 처리는 Microsoft의 정책을 따릅니다. 본 앱은 WebView2를 통해 사용자 데이터를 외부로 전송하지 않습니다.
- 글꼴(Pretendard, 고운바탕)은 앱에 들어 있으며 인터넷에서 내려받지 않습니다.
- 본 앱에는 **분석(analytics)·광고·추적 SDK가 없습니다.**
- 포함된 오픈소스 구성요소의 라이선스 고지는 THIRD-PARTY-NOTICES.md를 따릅니다.

### 8. 아동의 개인정보
본 앱은 개인정보를 수집하지 않으므로, 아동을 포함한 어떤 사용자로부터도 개인정보를 수집하지 않습니다.

### 9. 방침의 변경
외부와 통신하거나 위에 적지 않은 파일에 쓰는 기능을 도입할 경우, 본 방침을 사전에 갱신하고 릴리스 노트에서 고지합니다.

### 10. 문의
개인정보 관련 문의는 https://github.com/slnu21/Akasha/issues 로 남겨 주시기 바랍니다.

---

## English

**Akasha** (the "App") is an **offline** tool for viewing and refining, in one place, the projects on your PC and the rules and decisions built up while working with coding agents. The App does **not collect or transmit** any personal information.

### 1. Information We Collect
The App collects no personal information. There is no account or sign-in, and it never asks for your name, email, phone number, location or any other identifying information.

### 2. Data Storage (On Your Device Only)
- Projects, rules, decisions and conflicts are stored as one JSON file per item in a data folder on your device (by default `%USERPROFILE%\.claude\akasha\knowledge`; the CLI `akasha init` can use another location). A change log is kept in `events.jsonl` in the same folder.
- "Connect to Claude Code" writes the following under `%USERPROFILE%\.claude\`: the shared rules file (`akasha\RULES.md`), agent skills (`skills\akasha-*`), a copy of the CLI (`akasha\bin\akasha.exe`) and one marked block at the end of the global `CLAUDE.md`. `CLAUDE.md` is backed up to `akasha\backup\` before it is changed, and nothing outside the block is modified. `akasha uninstall` reverses all of this (your data is kept).
- "Export" creates one rules file in your `Downloads` folder. It does not leave your device unless you move it yourself.
- This data never leaves your device, and you can delete it yourself.

### 3. File Access (Reading)
- **Project scan:** for the git repositories directly inside the folders you pick, the App reads the folder layout (file names, to tell the tech stack) and git information (branch, commit count and dates, remote URL, worktrees). Tokens or user names in a remote URL are removed before saving. Source code contents are not read.
- **Claude Code memories:** memory files in `%USERPROFILE%\.claude\projects` are **only read** (to list and show them, and to link them as evidence for rules). They are never changed or deleted.
- To show changes right away, the App watches only the data folder and the memory folder.

### 4. No Monitoring
The App does not monitor keyboard or mouse input, the active window, or other programs.

### 5. Network Communication
The App and the CLI **do not communicate with any external server.** There is no update check, crash reporting or usage statistics, and the Content Security Policy blocks loading or sending remote resources.

### 6. AI Coding Agents
- The rules file and skills the App creates are read by agents such as Claude Code on your PC. Whether an agent sends the rules or data it reads to its own service is governed by **that agent's and its provider's policies**, outside the scope of this policy.
- Agents can only **propose** rule candidates through the CLI. Promoting, retiring, editing and importing rules can only be done by you in the App.

### 7. Third-Party Components
- The App uses the **Microsoft Edge WebView2 Runtime** on Windows to draw its interface. WebView2's own data handling follows Microsoft's policies. The App does not send your data anywhere through WebView2.
- Fonts (Pretendard, Gowun Batang) are bundled in the App; nothing is downloaded from the internet.
- The App contains **no analytics, advertising or tracking SDKs.**
- Licenses of bundled open-source components are listed in THIRD-PARTY-NOTICES.md.

### 8. Children's Privacy
Because the App collects no personal information, it collects none from anyone, including children.

### 9. Changes to This Policy
If we add any feature that communicates externally or writes to files not described above, we will update this policy in advance and announce it in the release notes.

### 10. Contact
For privacy questions, please open an issue at https://github.com/slnu21/Akasha/issues.
