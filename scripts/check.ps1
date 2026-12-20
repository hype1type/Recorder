# 交付前的统一检查门（AGENTS.md §5）。
#
# 用法（仓库根）：
#   ./scripts/check.ps1
#
# 任何一项失败，整体退出码非 0。**不要**绕过它交付。
# 注意：前端命令直接调 node 入口（node ./node_modules/...），不经过 npx，
# 因为 npx 会 spawn cmd.exe，在受限环境/部分终端里会被拦截。

$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$results = @()
function Step($name, $block) {
    Write-Host ""
    Write-Host "=== $name ===" -ForegroundColor Cyan
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $block
    $code = $LASTEXITCODE
    $sw.Stop()
    $script:results += [pscustomobject]@{
        Name   = $name
        Ok     = ($code -eq 0)
        Second = [math]::Round($sw.Elapsed.TotalSeconds, 1)
    }
    if ($code -ne 0) {
        Write-Host "失败：$name（退出码 $code）" -ForegroundColor Red
    }
}

# ---------- 分层守卫（AGENTS.md §2） ----------
Write-Host ""
Write-Host "=== 分层守卫 ===" -ForegroundColor Cyan
$guardFailed = $false

# 1) recorder-core 不得依赖 tauri
$coreTauri = Get-ChildItem -Path 'crates/recorder-core/src' -Filter '*.rs' -Recurse -File -ErrorAction SilentlyContinue |
    Select-String -Pattern '^\s*use\s+tauri\b|tauri::' -List
if ($coreTauri) {
    Write-Host "  [FAIL] recorder-core 中出现了 tauri 依赖：" -ForegroundColor Red
    $coreTauri | ForEach-Object { Write-Host "    $($_.Path):$($_.LineNumber)" }
    $guardFailed = $true
}

# 2) 前端 .vue 不得直接 invoke(（只能通过 ui/src/api/*.ts）
$vueInvoke = Get-ChildItem -Path 'ui/src' -Include '*.vue' -Recurse -File -ErrorAction SilentlyContinue |
    Select-String -Pattern '\binvoke\s*[<(]' -List
if ($vueInvoke) {
    Write-Host "  [FAIL] .vue 文件里直接调用了 invoke（应放到 ui/src/api/<域>.ts）：" -ForegroundColor Red
    $vueInvoke | ForEach-Object { Write-Host "    $($_.Path):$($_.LineNumber)" }
    $guardFailed = $true
}

# 3) 非 api 目录的 .ts 不得直接 invoke(（main.ts 除外，它不 invoke）
$tsInvoke = Get-ChildItem -Path 'ui/src' -Include '*.ts' -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch '\\api\\' } |
    Select-String -Pattern '\binvoke\s*[<(]' -List
if ($tsInvoke) {
    Write-Host "  [FAIL] api 目录之外出现了 invoke（命令封装必须集中在 ui/src/api/）：" -ForegroundColor Red
    $tsInvoke | ForEach-Object { Write-Host "    $($_.Path):$($_.LineNumber)" }
    $guardFailed = $true
}

# 4) 命令层不得直接 fs::write 数据文件（必须走 MemoryStore::update_*）
$cmdWrites = Get-ChildItem -Path 'crates/recorder-tauri/src/commands' -Filter '*.rs' -Recurse -File -ErrorAction SilentlyContinue |
    Select-String -Pattern 'fs::write|File::create' -List
if ($cmdWrites) {
    Write-Host "  [FAIL] commands 中直接写文件（应通过 MemoryStore 的 update_* 原子写）：" -ForegroundColor Red
    $cmdWrites | ForEach-Object { Write-Host "    $($_.Path):$($_.LineNumber)" }
    $guardFailed = $true
}

if (-not $guardFailed) {
    Write-Host "  分层守卫通过。" -ForegroundColor Green
}
$results += [pscustomobject]@{ Name = '分层守卫'; Ok = (-not $guardFailed); Second = 0 }

# ---------- 规模盘点（只报告，不判失败） ----------
Write-Host ""
Write-Host "=== 规模盘点 ===" -ForegroundColor Cyan
$limits = @(
    @{ Dir = 'ui/src/components';            Filter = '*.vue'; Max = 1200 },
    @{ Dir = 'ui/src/windows';               Filter = '*.vue'; Max = 900 },
    @{ Dir = 'crates/recorder-core/src';     Filter = '*.rs';  Max = 900 },
    @{ Dir = 'crates/recorder-tauri/src/commands'; Filter = '*.rs'; Max = 800 }
)
$over = @()
foreach ($limit in $limits) {
    Get-ChildItem -Path $limit.Dir -Filter $limit.Filter -Recurse -File -ErrorAction SilentlyContinue |
        ForEach-Object {
            $lines = [System.IO.File]::ReadAllLines($_.FullName).Count
            if ($lines -gt $limit.Max) {
                $over += [pscustomobject]@{
                    Lines = $lines
                    Max   = $limit.Max
                    File  = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
                }
            }
        }
}
if ($over.Count -eq 0) {
    Write-Host "  没有超限文件。" -ForegroundColor Green
} else {
    $over | Sort-Object Lines -Descending | ForEach-Object {
        Write-Host ("  {0,5} 行（上限 {1}）  {2}" -f $_.Lines, $_.Max, $_.File) -ForegroundColor Yellow
    }
    Write-Host "  超限请先拆再加功能。" -ForegroundColor Yellow
}

# ---------- 后端（纯领域层，不依赖前端） ----------
Step 'core 测试' { cargo test -p recorder-core --quiet }

# ---------- 前端 ----------
# 注意：必须先构建 ui/dist，再跑 tauri 单测/编译。
# Tauri 的 build.rs 在编译期把 frontendDist 内嵌进产物；干净 checkout 下
# 没有 ui/dist 时直接编译 recorder-tauri 会失败。
$ui = Join-Path $root 'ui'
Step '前端单测' {
    Push-Location $ui
    node ./node_modules/vitest/vitest.mjs run --reporter=dot
    Pop-Location
}
Step '前端类型检查' {
    Push-Location $ui
    node ./node_modules/vue-tsc/bin/vue-tsc.js --noEmit
    Pop-Location
}
Step '前端构建' {
    Push-Location $ui
    node ./node_modules/vite/bin/vite.js build
    Pop-Location
}

# ---------- 后端（Tauri 外壳，依赖 ui/dist） ----------
Step 'tauri 单测' { cargo test -p recorder-tauri --lib --quiet }

Write-Host ""
Write-Host "===== 汇总 =====" -ForegroundColor Cyan
$results | ForEach-Object {
    $mark = if ($_.Ok) { 'OK  ' } else { 'FAIL' }
    $color = if ($_.Ok) { 'Green' } else { 'Red' }
    Write-Host ("  [{0}] {1,-14} {2,6}s" -f $mark, $_.Name, $_.Second) -ForegroundColor $color
}

$failed = @($results | Where-Object { -not $_.Ok })
if ($failed.Count -gt 0) {
    Write-Host ""
    Write-Host "$($failed.Count) 项失败，不要交付。" -ForegroundColor Red
    exit 1
}

Write-Host ""
Write-Host "全部通过。" -ForegroundColor Green
exit 0