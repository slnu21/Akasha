Akasha {VERSION} — 시작하기 / Getting started
================================================

[한국어]

Akasha 는 이 PC의 프로젝트 지도와, Claude Code 세션들이 메모리에 남긴 교훈을
여러 저장소에 걸쳐 모아 보고 다듬는 앱입니다. 승인한 공통 규칙은 이 PC의 모든
Claude Code 세션에 자동으로 들어갑니다. 인터넷에 접속하지 않고, 이 PC의 파일만 읽습니다.

필요한 것
  - Windows 64비트 (Windows 11 에서 확인, Windows 10 은 아직 확인 못함)
  - Microsoft Edge WebView2 런타임 (Windows 11 은 기본 포함. Windows 10 에서 창이
    뜨지 않으면 Microsoft 에서 "WebView2 Runtime" 을 설치)
  - Claude Code (규칙을 세션에 넣고, 교훈을 모으는 재료가 Claude Code 의 메모리입니다)

설치
  1. 압축을 원하는 폴더에 풉니다 (예: %LOCALAPPDATA%\Programs\Akasha).
     akasha-app.exe 와 akasha.exe 는 같은 폴더에 두세요.
  2. akasha-app.exe 를 실행합니다. 서명이 없는 시범판이라 "Windows의 PC 보호"
     경고가 뜨면 [추가 정보] → [실행] 을 누르세요.

첫 실행 (두 단계)
  1. 프로젝트가 있는 폴더를 고릅니다 — git 저장소가 바로 아래에 있는 폴더를 찾아
     미리 골라 둡니다. 다른 드라이브는 경로를 직접 적어 추가하세요.
  2. "Claude Code 에 연결" — 무엇이 바뀌는지 먼저 보여 줍니다.
     (~/.claude/CLAUDE.md 끝의 표식 블록 하나, RULES.md, 교훈 모으기 스킬, CLI 복사본.
      CLAUDE.md 는 바꾸기 전에 ~/.claude/akasha/backup 에 백업합니다)

쓰는 법
  - Claude Code 에서 "교훈 모아줘" → 여러 저장소에서 겹치거나 엇갈리는 교훈이
    규칙 후보·충돌로 올라옵니다.
  - 앱의 [결정 대기] 에서 승격·폐기합니다. 승격한 규칙은 다음 세션부터 적용됩니다.
  - 처음에는 비어 있습니다. Claude Code 를 여러 저장소에서 쓰며 메모리가 쌓이면
    후보가 나옵니다.
  - PC 를 옮길 때: 옛 PC 앱의 [규칙 목록] → [내보내기] (승인한 전역 규칙만,
    Downloads 에 파일 하나) → 새 PC 의 첫 실행 마법사나 [규칙 목록] → [가져오기].

되돌리기 / 지우기
  - 연결 해제: 명령 창에서
      %USERPROFILE%\.claude\akasha\bin\akasha.exe uninstall
    (CLAUDE.md 블록·RULES.md·스킬만 지웁니다. 데이터는 남깁니다)
  - 완전 삭제: 해제한 뒤 %USERPROFILE%\.claude\akasha 폴더와 압축을 푼 폴더를 지웁니다.

데이터 위치
  - 지식 저장소: %USERPROFILE%\.claude\akasha\knowledge (JSON 파일)
  - 읽기만 하는 것: Claude Code 메모리 %USERPROFILE%\.claude\projects


[English]

Akasha maps the projects on this PC and gathers the lessons your Claude Code
sessions left in their memories across repositories. Rules you approve are added
to every Claude Code session on this PC. It works offline and only reads local files.

Requirements
  - Windows 64-bit (tested on Windows 11; Windows 10 not yet verified)
  - Microsoft Edge WebView2 Runtime (built into Windows 11; on Windows 10, install
    "WebView2 Runtime" from Microsoft if the window does not open)
  - Claude Code

Install
  1. Unzip to any folder (e.g. %LOCALAPPDATA%\Programs\Akasha). Keep akasha-app.exe
     and akasha.exe in the same folder.
  2. Run akasha-app.exe. This trial build is unsigned: if "Windows protected your PC"
     appears, choose [More info] -> [Run anyway].

First run (two steps)
  1. Pick the folders that contain your git repositories (folders with repositories
     directly below them are found and pre-selected; add other drives by path).
  2. "Connect to Claude Code" shows what will change before it does anything:
     one marked block at the end of ~/.claude/CLAUDE.md (backed up first), RULES.md,
     the harvest skill and a copy of the CLI.
     Moving from another PC? Import the file you exported there (rule list → Export)
     here before connecting — only approved global rules travel.

Undo / remove
  - Disconnect: %USERPROFILE%\.claude\akasha\bin\akasha.exe uninstall
  - Remove everything: disconnect, then delete %USERPROFILE%\.claude\akasha and the
    unzipped folder.
