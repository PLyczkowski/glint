<#
.SYNOPSIS
Builds the single release binary with near-zero downtime and restores Slate Files with its open tabs.

.DESCRIPTION
Windows allows renaming a running executable in place. While Cargo builds the new Glint.exe,
the currently running instance stays open under a temporary name (Glint.prev.exe) so the user
keeps working without interruption and Cargo never hits an Access Denied file lock at link time.
Once the build finishes, the script gracefully closes the old instance (flushing open tabs,
panes, and window placement to state.json/window.json), removes the old file, and launches the
new Glint.exe with no folder arguments so it restores the previous session. If the build fails,
Glint.prev.exe is renamed back to Glint.exe and the running window stays untouched.
#>
[CmdletBinding()]
param(
    [switch]$NoRelaunch,
    [int]$CloseTimeoutSeconds = 8
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $repoRoot 'target\ui\release'
$exePath = Join-Path $releaseDir 'Glint.exe'
$prevPath = Join-Path $releaseDir 'Glint.prev.exe'

function Close-GlintGracefully {
    param([int]$TimeoutSeconds)
    $procs = @(Get-Process -Name 'Glint', 'Glint.prev' -ErrorAction SilentlyContinue)
    if ($procs.Count -eq 0) {
        return $false
    }
    Write-Host "Closing running Glint gracefully ($($procs.Count) process(es))..."
    foreach ($proc in $procs) {
        if (-not $proc.HasExited -and $proc.MainWindowHandle -ne [IntPtr]::Zero) {
            [void]$proc.CloseMainWindow()
        }
    }
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        $alive = @(Get-Process -Name 'Glint', 'Glint.prev' -ErrorAction SilentlyContinue)
        if ($alive.Count -eq 0) {
            break
        }
        Start-Sleep -Milliseconds 150
    }
    $stillAlive = @(Get-Process -Name 'Glint', 'Glint.prev' -ErrorAction SilentlyContinue)
    if ($stillAlive.Count -gt 0) {
        Write-Warning "Glint did not exit within $TimeoutSeconds s (tray mode may be enabled). Waiting 1s for debounced state save, then stopping..."
        Start-Sleep -Seconds 1
        $stillAlive | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
    }
    return $true
}

function Start-GlintDetached {
    param([string]$Path)
    if (-not (Test-Path $Path)) {
        Write-Warning "Cannot restore Glint: $Path was not found."
        return
    }
    Write-Host 'Restoring Glint (session and open tabs)...'
    # Launch via WMI Win32_Process.Create so Glint starts outside any caller job object
    # (otherwise automated command runners terminate child processes on script exit).
    $launched = $false
    try {
        $res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$Path`"" } -ErrorAction Stop
        $launched = ($res.ReturnValue -eq 0)
    } catch {
        $launched = $false
    }
    if (-not $launched) {
        Start-Process -FilePath $Path
    }
}

# Clean up any stale backup executable from an interrupted prior run.
if (Test-Path $prevPath) {
    Remove-Item -LiteralPath $prevPath -Force -ErrorAction SilentlyContinue
}

$running = @(Get-Process -Name 'Glint', 'Glint.prev' -ErrorAction SilentlyContinue)
$wasRunning = $running.Count -gt 0
$movedAside = $false

if ($wasRunning -and (Test-Path $exePath)) {
    try {
        Move-Item -LiteralPath $exePath -Destination $prevPath -Force -ErrorAction Stop
        $movedAside = $true
        Write-Host 'Kept running Glint open while building (staged aside for seamless swap)...'
    } catch {
        # Fallback if rename failed (e.g., stale Glint.prev.exe still locked): close gracefully first.
        [void](Close-GlintGracefully -TimeoutSeconds $CloseTimeoutSeconds)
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
    if ($buildExit -eq 0) {
        if ($movedAside) {
            [void](Close-GlintGracefully -TimeoutSeconds $CloseTimeoutSeconds)
            Remove-Item -LiteralPath $prevPath -Force -ErrorAction SilentlyContinue
        }
        if ($wasRunning -and -not $NoRelaunch) {
            Start-GlintDetached -Path $exePath
        }
    } else {
        if ($movedAside -and (Test-Path $prevPath) -and -not (Test-Path $exePath)) {
            Move-Item -LiteralPath $prevPath -Destination $exePath -Force -ErrorAction SilentlyContinue
        } elseif ($wasRunning -and -not $movedAside -and -not $NoRelaunch) {
            Start-GlintDetached -Path $exePath
        }
    }
}

exit $buildExit
