# 一键构建：前端 dist -> exe（debug 或 release）。
#
# 顺序不能反：Tauri 把 ui/dist **内嵌进 exe**（编译期），所以前端必须先构建。
# 本仓库未引入 @tauri-apps/cli（避免额外下载 Rust 二进制），直接走 cargo：
#   - 默认 release：cargo build -p recorder-tauri --release
#   - -DebugBuild ：cargo build -p recorder-tauri --features custom-protocol
#
# 为什么 debug 必须带 --features custom-protocol：
#   不带它时 exe 会按 devUrl 模式找前端（本项目未配 devUrl）——窗口能开、后端能连，
#   界面却是一片白且不报错。
#
# 用法（仓库根）：
#   & .\scripts\build.ps1                 # 前端 + release exe
#   & .\scripts\build.ps1 -DebugBuild     # 前端 + debug exe（带控制台/可调试）
#   & .\scripts\build.ps1 -SkipFrontend   # 只重编后端
#
# 两个 PowerShell 5.1 的坑（沿用 CarRe 的经验）：
#  1. .ps1 不带 BOM 时按 ANSI 读，中文注释会被拆坏语法 —— 本文件存成 UTF-8 BOM；
#  2. `$ErrorActionPreference='Stop'` 下，原生程序往 stderr 写一行会被当成终止错误。
#     所以原生调用统一走 Invoke-Native：合并 stderr、只认退出码。
param(
    [switch]$DebugBuild,
    [switch]$SkipFrontend
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments
    )
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Exe @Arguments 2>&1 | ForEach-Object { "$_" } | Write-Host
        return $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
}

if (-not $SkipFrontend) {
    Write-Host '==> 构建前端（ui/dist）' -ForegroundColor Cyan
    Push-Location (Join-Path $root 'ui')
    try {
        if (-not (Test-Path 'node_modules')) {
            # esbuild 的 postinstall 在某些受限环境会被拦，直接用平台包里的二进制；
            # 若本机可正常跑脚本，也可以手动 `npm install`。
            if ((Invoke-Native npm install --ignore-scripts) -ne 0) { throw 'npm install 失败' }
        }
        if ((Invoke-Native node ./node_modules/vite/bin/vite.js build) -ne 0) { throw '前端构建失败' }
    } finally {
        Pop-Location
    }
}

$cargoArgs = @('build', '-p', 'recorder-tauri')
if ($DebugBuild) {
    $cargoArgs += @('--features', 'custom-protocol')
} else {
    $cargoArgs += '--release'
}

Write-Host "==> cargo $($cargoArgs -join ' ')" -ForegroundColor Cyan
if ((Invoke-Native cargo @cargoArgs) -ne 0) { throw 'Tauri 后端构建失败' }

$profile = if ($DebugBuild) { 'debug' } else { 'release' }
$exe = Join-Path $root "target\$profile\recorder-tauri.exe"
if (Test-Path $exe) {
    $size = [math]::Round((Get-Item $exe).Length / 1MB, 1)
    Write-Host "==> exe: $exe ($size MB)" -ForegroundColor Green
} else {
    Write-Host "==> 未找到 $exe，请检查构建输出" -ForegroundColor Yellow
}