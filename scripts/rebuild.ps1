<#
.SYNOPSIS
Gracefully closes any running Glint.exe, builds the single release binary, and restores Glint with its open tabs.

.DESCRIPTION
Glint flushes open tabs, panes, and window placement to state.json/window.json on clean window close,
and automatically restores them when started with no folder arguments (when restoreTabs is enabled).
Even if the build fails, Glint is relaunched if it was running before the script started.
#>
[CmdletBinding()]
param(
    [switch]$NoRelaunch,
    [int]$CloseTimeoutSeconds = 8
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $repoRoot 'target\ui\release\Glint.exe'

$running = @(Get-Process -Name 'Glint' -ErrorAction SilentlyContinue)
$wasRunning = $running.Count -gt 0

if ($wasRunning) {
    Write-Host "Closing running Glint gracefully ($($running.Count) process(es))..."
    foreach ($proc in $running) {
        if (-not $proc.HasExited -and $proc.MainWindowHandle -ne [IntPtr]::Zero) {
            [void]$proc.CloseMainWindow()
        }
    }

    $deadline = (Get-Date).AddSeconds($CloseTimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        $alive = @(Get-Process -Name 'Glint' -ErrorAction SilentlyContinue)
        if ($alive.Count -eq 0) {
            break
        }
        Start-Sleep -Milliseconds 150
    }

    $stillAlive = @(Get-Process -Name 'Glint' -ErrorAction SilentlyContinue)
    if ($stillAlive.Count -gt 0) {
        Write-Warning "Glint did not exit within $CloseTimeoutSeconds s (tray mode may be enabled). Waiting 1s for debounced state save, then stopping..."
        Start-Sleep -Seconds 1
        $stillAlive | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
    }
}

$buildExit = 0
Push-Location $repoRoot
try {
    Write-Host 'Building release Glint.exe and glint-index.exe...'
    & cargo build --release -p glint -p glint-index
    $buildExit = $LASTEXITCODE
} finally {
    Pop-Location
    if ($wasRunning -and -not $NoRelaunch) {
        if (Test-Path $exePath) {
            Write-Host 'Restoring Glint (session and open tabs)...'
            # Launch via WMI Win32_Process.Create so Glint starts outside any caller job object
            # (otherwise automated command runners terminate child processes on script exit).
            $launched = $false
            try {
                $res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$exePath`"" } -ErrorAction Stop
                $launched = ($res.ReturnValue -eq 0)
            } catch {
                $launched = $false
            }
            if (-not $launched) {
                Start-Process -FilePath $exePath
            }
        } else {
            Write-Warning "Cannot restore Glint: $exePath was not found."
        }
    }
}

exit $buildExit
