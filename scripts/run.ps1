# 跑本仓库构建出来的 Recorder（debug / release），数据目录默认用仓库下的 data\。
#
# 数据目录解析顺序（crates/recorder-tauri/src/lib.rs）：
#   1. 环境变量 RECORDER_HOME 指定的目录
#   2. exe 向上找到含 data\memory.json 的仓库根（开发时）
#   3. exe 所在目录（发布版）
# 为避免误改 raw\ 里的原始数据，本脚本默认显式把 RECORDER_HOME 指到 <repo>\data。
# 首次运行且 data\memory.json 不存在时，会从 raw\memory.json 复制一份作为开发数据。
#
# 用法（仓库根）：
#   & .\scripts\run.ps1                   # 跑 target\debug
#   & .\scripts\run.ps1 -Release          # 跑 target\release
#   & .\scripts\run.ps1 -DataDir "D:\x"   # 换一份数据目录
#
# 注意：本文件必须存成 UTF-8 BOM，否则 PowerShell 5.1 按 ANSI 读会把中文注释拆坏。

param(
    [switch]$Release,
    [string]$DataDir = ''
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
if ($Release) {
    $exe = Join-Path $root 'target\release\recorder-tauri.exe'
} else {
    $exe = Join-Path $root 'target\debug\recorder-tauri.exe'
}

if (-not (Test-Path $exe)) {
    Write-Host "找不到 $exe" -ForegroundColor Red
    Write-Host "先构建：& .\scripts\build.ps1 -DebugBuild" -ForegroundColor Yellow
    exit 1
}

if (-not $DataDir) {
    $DataDir = Join-Path $root 'data'
}
if (-not (Test-Path $DataDir)) {
    New-Item -ItemType Directory -Path $DataDir | Out-Null
}

$memFile = Join-Path $DataDir 'memory.json'
if (-not (Test-Path $memFile)) {
    $rawMem = Join-Path $root 'raw\memory.json'
    if (Test-Path $rawMem) {
        Copy-Item -LiteralPath $rawMem -Destination $memFile
        Write-Host "已从 raw\\memory.json 复制开发数据到 $memFile" -ForegroundColor Yellow
    }
}

$built = (Get-Item $exe).LastWriteTime
Write-Host "exe    : $exe" -ForegroundColor DarkGray
Write-Host "构建于 : $built" -ForegroundColor DarkGray
Write-Host "数据   : $DataDir" -ForegroundColor DarkGray

$env:RECORDER_HOME = $DataDir
Start-Process -FilePath $exe -WorkingDirectory $DataDir