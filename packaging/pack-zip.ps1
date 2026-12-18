<#
  Akasha zip 배포본(시범용, 서명 없음): 앱 + CLI + README.txt → release\akasha-<버전>-win-x64.zip
  실행: powershell -NoProfile -ExecutionPolicy Bypass -File packaging\pack-zip.ps1 [-NoBuild]
  확인: 압축을 임시 폴더에 다시 풀어 CLI 버전·VC++ 런타임 의존 없음·앱 selftest(빈 홈 → 설정 필요)를 본다.
#>
param([switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent

# 버전 단일원: package.json — tauri.conf.json · Cargo.toml 과 같아야 한다
$ver = (Get-Content "$repo\src\package.json" -Raw -Encoding UTF8 | ConvertFrom-Json).version
$tauriVer = (Get-Content "$repo\src\src-tauri\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json).version
$cargoVer = (Select-String -Path "$repo\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
if ($tauriVer -ne $ver -or $cargoVer -ne $ver) { throw "버전 불일치: package.json $ver · tauri.conf.json $tauriVer · Cargo.toml $cargoVer" }

if (-not $NoBuild) {
    # 실행 파일에 빌드 경로(패닉 위치 등)가 박히므로 사용자 이름이 든 경로를 지운다 — 홈 → ~, 레지스트리·저장소는 짧은 이름으로.
    # 뒤에 적은 것이 우선한다. 공백이 있는 경로도 깨지지 않게 CARGO_ENCODED_RUSTFLAGS(구분자 0x1f).
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "--remap-path-prefix=$env:USERPROFILE=~",
        "--remap-path-prefix=$cargoHome\registry\src=/cargo/registry/src",
        "--remap-path-prefix=$cargoHome\git\checkouts=/cargo/git",
        "--remap-path-prefix=$repo=/akasha"
    ) -join [char]0x1f
    Push-Location $repo
    try {
        cargo build --release -p akasha-cli
        if ($LASTEXITCODE) { throw "CLI 빌드 실패" }
        Push-Location src
        try {
            npx tauri build --no-bundle
            if ($LASTEXITCODE) { throw "앱 빌드 실패" }
        } finally { Pop-Location }
    } finally { Pop-Location }
}

$bin = "$repo\target\release"
foreach ($f in 'akasha-app.exe', 'akasha.exe') {
    if (-not (Test-Path "$bin\$f")) { throw "$f 없음 — -NoBuild 없이 다시 실행" }
}

# 모으기 — 앱 이름은 akasha-app.exe 그대로(Akasha.exe 로 바꾸면 대소문자만 다른 akasha.exe 와 겹친다)
$name = "akasha-$ver-win-x64"
$out = "$repo\release"
$stage = "$out\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$bin\akasha-app.exe", "$bin\akasha.exe" $stage
# 라이선스·개인정보·오픈소스 고지를 함께 — 고지는 `npm run notices` 로 미리 만들어 둔다
foreach ($f in 'LICENSE', 'PRIVACY.md', 'THIRD-PARTY-NOTICES.md') {
    if (-not (Test-Path "$repo\$f")) { throw "$f 없음 — 저장소 루트에 있어야 한다(고지는 src 에서 npm run notices)" }
    Copy-Item "$repo\$f" $stage
}
$readme = [IO.File]::ReadAllText("$PSScriptRoot\README.txt", [Text.Encoding]::UTF8).Replace('{VERSION}', $ver).Replace("`r`n", "`n").Replace("`n", "`r`n")
[IO.File]::WriteAllText("$stage\README.txt", $readme, (New-Object Text.UTF8Encoding $true))   # 메모장 호환: BOM + CRLF

$zip = "$out\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path "$stage\*" -DestinationPath $zip

# 확인: 다시 풀어서 실행해 본다
$check = Join-Path ([IO.Path]::GetTempPath()) "akasha-zipcheck-$PID"
if (Test-Path $check) { Remove-Item -Recurse -Force $check }
Expand-Archive $zip $check
try {
    $files = (Get-ChildItem $check -Name) -join ', '
    $cliVer = & "$check\akasha.exe" --version
    if ($LASTEXITCODE) { throw "akasha.exe 실행 실패" }
    foreach ($exe in 'akasha.exe', 'akasha-app.exe') {
        $ascii = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$check\$exe"))
        if ($ascii -match '(?i)vcruntime140\.dll') { throw "$exe 가 vcruntime140.dll 에 의존 — VC++ 재배포 패키지 없는 PC에서 안 뜬다" }
        # 빌드한 PC 의 홈 경로(사용자 이름)가 남았으면 배포하지 않는다 — -NoBuild 로 경로 정리 없이 만든 실행 파일이면 여기서 걸린다
        $homeHits = [regex]::Matches($ascii, [regex]::Escape($env:USERPROFILE), 'IgnoreCase').Count
        if ($homeHits) { throw "$exe 에 빌드 PC 의 홈 경로가 $homeHits 곳 남아 있다 — -NoBuild 없이 다시 실행" }
    }
    # 빈 홈: 설정이 없으면 selftest 는 1 과 함께 「설정 필요」 안내(창 없이)
    $home2 = Join-Path $check 'emptyhome'
    New-Item -ItemType Directory -Force $home2 | Out-Null
    $env:AKASHA_USER_HOME = $home2
    Remove-Item env:AKASHA_KNOWLEDGE -ErrorAction SilentlyContinue
    # PS 5.1: Stop 상태에서 네이티브 stderr 를 받으면 예외가 되므로 이 호출만 Continue
    $ErrorActionPreference = 'Continue'
    $self = & "$check\akasha-app.exe" --selftest 2>&1 | Out-String
    $selfCode = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    Remove-Item env:AKASHA_USER_HOME
    if ($selfCode -ne 1 -or $self -notmatch 'knowledge') { throw "앱 selftest 예상과 다름(코드 $selfCode): $self" }
} finally {
    Remove-Item -Recurse -Force $check -ErrorAction SilentlyContinue
}

$size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash
Write-Output "만듦: $zip ($size MB)"
Write-Output "  들어 있는 것: $files"
Write-Output "  CLI: $cliVer · VC++ 런타임 의존 없음 · 앱 selftest(빈 홈) 정상"
Write-Output "  SHA256: $hash"
