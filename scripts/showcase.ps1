<#
.SYNOPSIS
Rebuilds screenshots/showcase.png using isolated Light and Dark debug captures of Slate Files.

.DESCRIPTION
Prepares temporary demo folders and curated Creative Commons photos under .tmp\showcase\,
builds the debug binary (unless -SkipBuild is passed), captures both themes on a separate
Windows virtual desktop without stealing focus or touching your live app, and composites
screenshots\showcase.png on a dark grey background with layered drop shadows.

.EXAMPLE
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\showcase.ps1

.EXAMPLE
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\showcase.ps1 -SkipBuild
#>
param(
    [switch]$SkipBuild,
    [switch]$Refetch,
    [int]$WaitSec = 6,
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$workDir = Join-Path $root ".tmp\showcase"
$exe = Join-Path $root "target\ui\debug\Glint.exe"
$outPath = if ($Out) { $Out } else { Join-Path $root "screenshots\showcase.png" }

if (-not (Get-Command python -ErrorAction SilentlyContinue)) {
    throw "Python is required (with Pillow installed) to prepare assets and composite the showcase image."
}
python -c "import PIL" 2>$null
if ($LASTEXITCODE -ne 0) {
    throw "Pillow is required: install it with 'python -m pip install pillow'."
}

if (-not $SkipBuild) {
    Write-Host "Building debug Slate binary..."
    Push-Location $root
    try {
        cargo build -p glint
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build -p glint failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $exe)) {
    throw "Debug binary not found at $exe. Re-run without -SkipBuild."
}

$setupArgs = @((Join-Path $PSScriptRoot "showcase\setup.py"))
if ($Refetch) { $setupArgs += "--refetch" }
Write-Host "Preparing temporary showcase folders and Creative Commons photos..."
python @setupArgs
if ($LASTEXITCODE -ne 0) {
    throw "showcase setup failed with exit code $LASTEXITCODE"
}

$hasVirtualDesktop = [bool](Get-Module -ListAvailable VirtualDesktop)
if ($hasVirtualDesktop) {
    Import-Module VirtualDesktop -WarningAction SilentlyContinue
}

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class ShowcaseWinCap {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
}
"@

function Capture-Theme {
    param([string]$Theme, [string]$OutPng)

    $base = Join-Path $workDir $Theme
    $roaming = Join-Path $base "roaming"
    $local = Join-Path $base "local"
    $prevFg = [ShowcaseWinCap]::GetForegroundWindow()
    $bgDesktop = if ($hasVirtualDesktop) { New-Desktop } else { $null }
    $proc = $null

    try {
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $exe
        $psi.WorkingDirectory = $root
        $psi.UseShellExecute = $false
        $psi.EnvironmentVariables["APPDATA"] = $roaming
        $psi.EnvironmentVariables["LOCALAPPDATA"] = $local

        $proc = [System.Diagnostics.Process]::Start($psi)

        $hwnd = [IntPtr]::Zero
        for ($i = 0; $i -lt 300; $i++) {
            $proc.Refresh()
            if ($proc.HasExited) {
                throw "Debug Slate exited early ($Theme). If you recently renamed the repo folder, run 'cargo clean -p gpui-pre-windows' and re-run."
            }
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
                $hwnd = $proc.MainWindowHandle
                break
            }
            Start-Sleep -Milliseconds 30
        }
        if ($hwnd -eq [IntPtr]::Zero) {
            throw "Timed out waiting for debug Slate window ($Theme)."
        }

        if ($null -ne $bgDesktop) {
            Move-Window -Desktop $bgDesktop -Hwnd $hwnd | Out-Null
            if ($prevFg -ne [IntPtr]::Zero) {
                [ShowcaseWinCap]::SetForegroundWindow($prevFg) | Out-Null
            }
        }

        # 1576x908 outer size yields a 1560x900 client area after trimming Windows 10's 8 px DWM border.
        [ShowcaseWinCap]::SetWindowPos($hwnd, [IntPtr]::Zero, 100, 60, 1576, 908, 0x0014) | Out-Null
        Start-Sleep -Seconds $WaitSec

        $r = New-Object ShowcaseWinCap+RECT
        [ShowcaseWinCap]::GetWindowRect($hwnd, [ref]$r) | Out-Null
        $w = $r.Right - $r.Left
        $h = $r.Bottom - $r.Top
        if ($w -le 0 -or $h -le 0) {
            throw "Invalid window rect for ${Theme}: $w x $h"
        }

        $bmp = New-Object System.Drawing.Bitmap($w, $h)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $hdc = $g.GetHdc()
        [ShowcaseWinCap]::PrintWindow($hwnd, $hdc, 2) | Out-Null
        $g.ReleaseHdc($hdc)
        $g.Dispose()
        $bmp.Save($OutPng, [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
        Write-Host "Captured $Theme ($w x $h)"
    } finally {
        if ($proc -and -not $proc.HasExited) {
            $proc.CloseMainWindow() | Out-Null
            if (-not $proc.WaitForExit(4000)) {
                $proc.Kill()
            }
        }
        if ($null -ne $bgDesktop) {
            try { Remove-Desktop -Desktop $bgDesktop | Out-Null } catch {}
        }
    }
}

$lightRaw = Join-Path $workDir "light_raw.png"
$darkRaw = Join-Path $workDir "dark_raw.png"

Capture-Theme -Theme "light" -OutPng $lightRaw
Capture-Theme -Theme "dark" -OutPng $darkRaw

Write-Host "Compositing showcase screenshot..."
python (Join-Path $PSScriptRoot "showcase\compose.py") --light $lightRaw --dark $darkRaw --out $outPath
if ($LASTEXITCODE -ne 0) {
    throw "showcase compose failed with exit code $LASTEXITCODE"
}
