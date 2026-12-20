# Smoke-test screenshot helper (ASCII only: Windows PowerShell 5.1 reads .ps1 without BOM as ANSI).
#
# Usage (from repo root):
#   & .\scripts\shot.ps1
#   & .\scripts\shot.ps1 -Wait 8 -Keep
#   & .\scripts\shot.ps1 -Out target\shot2.png -Steps "click 320 130;keys T123;sleep 300"
#
# -Steps grammar (semicolon separated, coordinates relative to the main window):
#   click X Y | rightclick X Y | drag X1 Y1 X2 Y2 | keys TEXT | sleep MS
param(
    [int]$Wait = 6,
    [string]$Out = "",
    [string]$Exe = "",
    [string]$Steps = "",
    [int]$OffsetX = 0,
    [int]$OffsetY = 0,
    [switch]$Keep
)

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

$root = Split-Path -Parent $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $root 'target\debug\recorder-tauri.exe' }
if (-not $Out) { $Out = Join-Path $root 'target\shot.png' }
if (-not (Test-Path $Exe)) { throw "missing exe: $Exe" }

$dataDir = Join-Path $root 'data'
$env:RECORDER_HOME = $dataDir

function Window-Rect($proc) {
    $proc.Refresh()
    $handle = $proc.MainWindowHandle
    if ($handle -eq [IntPtr]::Zero) { throw "no main window handle yet" }
    $rect = New-Object Win+RECT
    [void][Win]::GetWindowRect($handle, [ref]$rect)
    return $rect
}

function Capture($proc, [string]$path) {
    $rect = Window-Rect $proc
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    if ($w -le 0 -or $h -le 0) { throw "bad window size: $w x $h" }
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
    $dir = Split-Path -Parent $path
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
    "screenshot: $path ($w x $h) at $($rect.Left),$($rect.Top)"
}

function Run-Steps($proc, [string]$steps) {
    $rect = Window-Rect $proc
    [void][Win]::SetForegroundWindow($proc.MainWindowHandle)
    Start-Sleep -Milliseconds 300
    foreach ($raw in $steps.Split(';')) {
        $step = $raw.Trim()
        if (-not $step) { continue }
        $parts = $step.Split(' ')
        switch ($parts[0]) {
            'click' {
                $x = $rect.Left + [int]$parts[1] + $OffsetX
                $y = $rect.Top + [int]$parts[2] + $OffsetY
                [void][Win]::SetCursorPos($x, $y)
                Start-Sleep -Milliseconds 60
                [Win]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
                Start-Sleep -Milliseconds 40
                [Win]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
                "click $($parts[1]),$($parts[2])"
            }
            'rightclick' {
                $x = $rect.Left + [int]$parts[1] + $OffsetX
                $y = $rect.Top + [int]$parts[2] + $OffsetY
                [void][Win]::SetCursorPos($x, $y)
                Start-Sleep -Milliseconds 60
                [Win]::mouse_event(0x0008, 0, 0, 0, [IntPtr]::Zero)
                Start-Sleep -Milliseconds 40
                [Win]::mouse_event(0x0010, 0, 0, 0, [IntPtr]::Zero)
                "rightclick $($parts[1]),$($parts[2])"
            }
            'drag' {
                $x1 = $rect.Left + [int]$parts[1] + $OffsetX
                $y1 = $rect.Top + [int]$parts[2] + $OffsetY
                $x2 = $rect.Left + [int]$parts[3] + $OffsetX
                $y2 = $rect.Top + [int]$parts[4] + $OffsetY
                [void][Win]::SetCursorPos($x1, $y1)
                Start-Sleep -Milliseconds 80
                [Win]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
                Start-Sleep -Milliseconds 80
                for ($i = 1; $i -le 6; $i++) {
                    $mx = $x1 + [int](($x2 - $x1) * $i / 6)
                    $my = $y1 + [int](($y2 - $y1) * $i / 6)
                    [void][Win]::SetCursorPos($mx, $my)
                    Start-Sleep -Milliseconds 40
                }
                [Win]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
                "drag $($parts[1]),$($parts[2]) -> $($parts[3]),$($parts[4])"
            }
            'keys' {
                $text = $step.Substring(5)
                [System.Windows.Forms.SendKeys]::SendWait($text)
                "keys $text"
            }
            'sleep' {
                Start-Sleep -Milliseconds ([int]$parts[1])
            }
            default { "unknown step: $step" }
        }
    }
}

$proc = Start-Process -FilePath $Exe -WorkingDirectory $dataDir -PassThru
try {
    Start-Sleep -Seconds $Wait
    $proc.Refresh()
    if ($proc.HasExited) {
        "process exited, code=$($proc.ExitCode)"
        Get-Content (Join-Path $dataDir 'logs\crash.log') -Tail 20 -ErrorAction SilentlyContinue
        exit 1
    }
    if ($Steps) {
        Run-Steps $proc $Steps
        Start-Sleep -Milliseconds 500
    }
    Capture $proc $Out
} finally {
    if (-not $Keep) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
}