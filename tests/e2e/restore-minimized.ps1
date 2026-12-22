<#
.SYNOPSIS
Checks that a minimized window draws again once it is restored, and at the size it comes back at.

.DESCRIPTION
Two cases, each in an app of its own: Windows sends WM_SIZE/SIZE_MINIMIZED again to a window that is minimized
already (after sleep, say), and a minimized window is maximized without being restored first.
The debug app runs on a Win32 desktop of its own, never shown, with its own profile, so nothing here takes
the mouse, the keyboard or the foreground. Frames, and the size they are drawn at, are read from the app's frame log
(GLINT_FRAME_LOG). Exit code 0 when both cases pass, 1 when one doesn't or couldn't run.
#>
[CmdletBinding()]
param([string]$Exe = (Join-Path $PSScriptRoot '..\..\target\ui\debug\Glint.exe'))

$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class RestoreCheck {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct STARTUPINFO {
        public int cb; public string reserved, desktop, title; public int x, y, xSize, ySize, xChars, yChars, fill, flags;
        public short showWindow, reserved2; public IntPtr reserved2Ptr, stdIn, stdOut, stdErr;
    }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION { public IntPtr process, thread; public int pid, tid; }
    delegate bool EnumProc(IntPtr hwnd, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, uint flags, uint access, IntPtr security);
    [DllImport("user32", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr desktop);
    [DllImport("user32")] static extern bool CloseDesktop(IntPtr desktop);
    [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, StringBuilder line, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string cwd, ref STARTUPINFO si, out PROCESS_INFORMATION pi);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32")] static extern bool TerminateProcess(IntPtr process, uint code);
    [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr handle, uint ms);
    [DllImport("user32")] static extern bool EnumWindows(EnumProc proc, IntPtr l);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out int pid);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32")] static extern bool IsIconic(IntPtr hwnd);
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int left, top, right, bottom; }
    [DllImport("user32")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32")] static extern bool IsZoomed(IntPtr hwnd);
    [DllImport("user32")] static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32")] static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr w, IntPtr l);

    const uint WM_SIZE = 0x0005, WM_MOUSEMOVE = 0x0200;
    const int SIZE_MINIMIZED = 1, SW_MAXIMIZE = 3, SW_MINIMIZE = 6, SW_RESTORE = 9;

    static void Need(bool ok, string what) { if (!ok) throw new InvalidOperationException(what); }
    static void NeedWin32(bool ok, string what) { if (!ok) throw new Win32Exception(Marshal.GetLastWin32Error(), what); }

    static bool WaitFor(int ms, Func<bool> done) {
        for (int waited = 0; waited < ms; waited += 50) { if (done()) return true; Thread.Sleep(50); }
        return done();
    }

    static string[] Lines(string log, string start) {
        using (var reader = new StreamReader(new FileStream(log, FileMode.Open, FileAccess.Read, FileShare.ReadWrite)))
            return Array.FindAll(reader.ReadToEnd().Split('\n'), line => line.StartsWith(start));
    }

    static int Frames(string log) { return Lines(log, "frame ").Length; }

    // The size the app last made its drawing surface, as the frame log has it.
    static string DrawnSize(string log) {
        string[] sizes = Lines(log, "target ");
        return sizes.Length == 0 ? "" : sizes[sizes.Length - 1].Trim();
    }

    static string ClientSize(IntPtr hwnd) {
        RECT rect; GetClientRect(hwnd, out rect);
        return "target width=" + rect.right + " height=" + rect.bottom;
    }

    static IntPtr MainWindow(int pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, l) => {
            int owner; GetWindowThreadProcessId(hwnd, out owner);
            var name = new StringBuilder(64); GetClassNameW(hwnd, name, name.Capacity);
            if (owner == pid && IsWindowVisible(hwnd) && name.ToString() == "Zed::Window") found = hwnd;
            return true;
        }, IntPtr.Zero);
        return found;
    }

    // Runs the pointer over the list until a row's hover is drawn.
    static bool DrawsOnHover(IntPtr hwnd, string log) {
        Thread.Sleep(700);   // what was still being drawn is not counted
        int before = Frames(log), step = 0;
        return WaitFor(3000, () => {
            step = (step + 1) % 12;
            PostMessageW(hwnd, WM_MOUSEMOVE, IntPtr.Zero, (IntPtr)(((150 + step * 20) << 16) | (60 + step * 30)));
            return Frames(log) > before;
        });
    }

    static void Check(string exe, string folder, string log, bool maximize) {
        SetThreadDpiAwarenessContext((IntPtr)(-4));   // per monitor: sizes in real pixels
        string name = "glint-restore-" + Guid.NewGuid().ToString("N");
        IntPtr desktop = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
        NeedWin32(desktop != IntPtr.Zero, "creating the hidden desktop");
        var pi = new PROCESS_INFORMATION();
        try {
            NeedWin32(SetThreadDesktop(desktop), "moving to the hidden desktop");
            using (var output = new FileStream(log, FileMode.Create, FileAccess.Write, FileShare.ReadWrite | FileShare.Inheritable)) {
                IntPtr handle = output.SafeFileHandle.DangerousGetHandle();
                var si = new STARTUPINFO { cb = Marshal.SizeOf(typeof(STARTUPINFO)), desktop = "WinSta0\\" + name, flags = 0x100, stdOut = handle, stdErr = handle };
                NeedWin32(CreateProcessW(exe, new StringBuilder("\"" + exe + "\" \"" + folder + "\""), IntPtr.Zero, IntPtr.Zero, true, 0x08000000, IntPtr.Zero, Path.GetDirectoryName(exe), ref si, out pi), "starting the app");
            }
            IntPtr hwnd = IntPtr.Zero;
            Need(WaitFor(20000, () => (hwnd = MainWindow(pi.pid)) != IntPtr.Zero), "the app showed no window");
            Need(WaitFor(10000, () => Frames(log) > 0), "the app drew nothing on starting");
            Need(DrawsOnHover(hwnd, log), "the window doesn't draw even before it is minimized");

            ShowWindow(hwnd, SW_MINIMIZE);
            Need(WaitFor(3000, () => IsIconic(hwnd)), "the window didn't minimize");
            if (maximize) {
                ShowWindow(hwnd, SW_MAXIMIZE);
                Need(WaitFor(3000, () => IsZoomed(hwnd) && !IsIconic(hwnd)), "the window didn't maximize");
            } else {
                SendMessageW(hwnd, WM_SIZE, (IntPtr)SIZE_MINIMIZED, IntPtr.Zero);
                ShowWindow(hwnd, SW_RESTORE);
                Need(WaitFor(3000, () => !IsIconic(hwnd)), "the window didn't restore");
            }
            Need(DrawsOnHover(hwnd, log), "the restored window takes input but never draws");
            if (maximize)
                Need(WaitFor(3000, () => DrawnSize(log) == ClientSize(hwnd)), "the window is drawn at '" + DrawnSize(log) + "', but it is '" + ClientSize(hwnd) + "'");
        } finally {
            if (pi.process != IntPtr.Zero) {
                TerminateProcess(pi.process, 0);
                WaitForSingleObject(pi.process, 5000);
                CloseHandle(pi.thread); CloseHandle(pi.process);
            }
            CloseDesktop(desktop);
        }
    }

    // On a thread of its own: a thread that has windows can't change desktops.
    public static string Run(string exe, string folder, string log, bool maximize) {
        string failure = null;
        var thread = new Thread(() => { try { Check(exe, folder, log, maximize); } catch (Exception e) { failure = e.Message; } });
        thread.Start(); thread.Join();
        return failure;
    }
}
'@

$saved = @{}
foreach ($name in 'APPDATA', 'LOCALAPPDATA', 'GLINT_FRAME_LOG') { $saved[$name] = [Environment]::GetEnvironmentVariable($name) }
$failed = $false
foreach ($case in @{ Name = 'minimized-twice'; Maximize = $false }, @{ Name = 'maximized-from-minimized'; Maximize = $true }) {
    $scratch = Join-Path ([IO.Path]::GetTempPath()) "glint-restore-$([guid]::NewGuid().ToString('N'))"
    $files = Join-Path $scratch 'files'
    try {
        foreach ($folder in $files, "$scratch\Roaming", "$scratch\Local") { New-Item -ItemType Directory -Path $folder | Out-Null }
        1..12 | ForEach-Object { Set-Content -LiteralPath (Join-Path $files "file$_.txt") -Value 'x' }
        $env:APPDATA = "$scratch\Roaming"; $env:LOCALAPPDATA = "$scratch\Local"; $env:GLINT_FRAME_LOG = '1'
        $failure = [RestoreCheck]::Run($Exe, $files, (Join-Path $scratch 'frames.log'), $case.Maximize)
    } finally {
        foreach ($name in $saved.Keys) { [Environment]::SetEnvironmentVariable($name, $saved[$name]) }
        Remove-Item -LiteralPath $scratch -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($failure) { $failed = $true; Write-Host "FAIL $($case.Name): $failure" } else { Write-Host "PASS $($case.Name)" }
}
exit [int]$failed
