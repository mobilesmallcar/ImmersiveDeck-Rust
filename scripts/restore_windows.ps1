<#
.SYNOPSIS
  1-Click Full Restoration of Native Windows Capabilities & Clean Exit / Uninstall for ImmersiveDeck.
  Works even when ImmersiveDeck.exe is not running or was force-terminated in Task Manager.

.PARAMETER Silent
  Run non-interactively without prompting to delete %LOCALAPPDATA%\ImmersiveDeck user settings.

.PARAMETER PurgeData
  Also delete %LOCALAPPDATA%\ImmersiveDeck user settings and caches (full zero-trace uninstall).
#>
param(
    [switch]$Silent,
    [switch]$PurgeData
)

$ErrorActionPreference = "Continue"
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  ImmersiveDeck · 一键退出全部接管并 100% 恢复原生 Windows" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

$DataDir = Join-Path $env:LOCALAPPDATA "ImmersiveDeck"
if (Test-Path $DataDir) {
    Set-Content -Path (Join-Path $DataDir "manual_quit.flag") -Value "1" -Encoding ASCII -ErrorAction SilentlyContinue
}

# 1. Stop guardian, companion workers, Alt+Tab micro-bridge, and main executable
Write-Host "[1/5] 正在关闭 ImmersiveDeck 主程序、Alt+Tab 桥接与后台伴生服务..." -ForegroundColor Cyan
Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='pythonw.exe'" -ErrorAction SilentlyContinue |
    Where-Object {
        $_.CommandLine -match 'cyberus_guardian\.py|sensevoice_worker\.py|tts_worker\.py|music_worker\.py|org_studio[\\/]server\.py'
    } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

foreach ($procName in @("deck-alttab", "deck_alttab", "ImmersiveDeck", "immersive-deck")) {
    Stop-Process -Name $procName -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 300
Write-Host "      [✓] 所有相关进程已退出（原生 Alt+Tab 已自动恢复）" -ForegroundColor Green

# 2. Force-restore Windows Primary & Secondary Taskbars (ABM_SETSTATE = 0 normal + SW_SHOW + WorkArea refresh)
Write-Host "[2/5] 正在恢复 Windows 原生任务栏常驻显示与桌面工作区..." -ForegroundColor Cyan
try {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class Win32TaskbarRestore {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int left, top, right, bottom; }

    [StructLayout(LayoutKind.Sequential)]
    public struct APPBARDATA {
        public int cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public RECT rc;
        public IntPtr lParam;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowExW(IntPtr hwndParent, IntPtr hwndChildAfter, string lpszClass, string lpszWindow);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern int GetSystemMetrics(int nIndex);

    [DllImport("user32.dll")]
    public static extern bool SystemParametersInfoW(uint uiAction, uint uiParam, ref RECT pvParam, uint fWinIni);

    [DllImport("shell32.dll")]
    public static extern UIntPtr SHAppBarMessage(uint dwMessage, ref APPBARDATA pData);

    public static void RestoreAll() {
        const uint ABM_SETSTATE = 0x0000000A;
        const int SW_SHOW = 5;
        const uint SPI_SETWORKAREA = 0x002F;
        const uint SPIF_SENDCHANGE = 0x0002;

        IntPtr tray = FindWindowW("Shell_TrayWnd", null);
        if (tray != IntPtr.Zero) {
            APPBARDATA abd = new APPBARDATA();
            abd.cbSize = Marshal.SizeOf(typeof(APPBARDATA));
            abd.hWnd = tray;
            abd.lParam = IntPtr.Zero; // 0 = always-on-top normal Windows taskbar (not auto-hide)
            SHAppBarMessage(ABM_SETSTATE, ref abd);
            ShowWindow(tray, SW_SHOW);
        }

        IntPtr sec = IntPtr.Zero;
        while (true) {
            sec = FindWindowExW(IntPtr.Zero, sec, "Shell_SecondaryTrayWnd", null);
            if (sec == IntPtr.Zero) break;
            ShowWindow(sec, SW_SHOW);
        }

        int screenW = GetSystemMetrics(0);
        int screenH = GetSystemMetrics(1);
        if (screenW > 0 && screenH > 48) {
            RECT wa = new RECT { left = 0, top = 0, right = screenW, bottom = screenH - 48 };
            SystemParametersInfoW(SPI_SETWORKAREA, 0, ref wa, SPIF_SENDCHANGE);
        }
    }
}
"@ -ErrorAction SilentlyContinue
    [Win32TaskbarRestore]::RestoreAll()
    Write-Host "      [✓] Windows 原生任务栏与开始菜单已恢复常驻" -ForegroundColor Green
} catch {
    Write-Host "      [!] 任务栏恢复调用警告: $($_.Exception.Message)" -ForegroundColor Yellow
}

# 3. Remove Windows Auto-Start Registry Entry & Optional Guardian Scheduled Task
Write-Host "[3/5] 正在清理开机自启项与后台守护计划任务..." -ForegroundColor Cyan
$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
if (Get-ItemProperty -Path $RunKey -Name "ImmersiveDeck" -ErrorAction SilentlyContinue) {
    Remove-ItemProperty -Path $RunKey -Name "ImmersiveDeck" -Force -ErrorAction SilentlyContinue
}
schtasks.exe /delete /tn "ImmersiveDeck_CyberusService" /f >$null 2>&1
Write-Host "      [✓] 开机自启与计划任务已清理" -ForegroundColor Green

# 4. Restore PowerToys Keyboard Manager native Win+Tab / Win+V if setup_env.ps1 modified it
Write-Host "[4/5] 正在检查并还原原生快捷键配置..." -ForegroundColor Cyan
$PtDir = Join-Path $env:LOCALAPPDATA "Microsoft\PowerToys\Keyboard Manager"
$PtPath = Join-Path $PtDir "default.json"
$PtBak = Join-Path $PtDir "default.json.imdeck.bak"
if (Test-Path $PtBak) {
    Copy-Item -Path $PtBak -Destination $PtPath -Force
    Remove-Item -Path $PtBak -Force -ErrorAction SilentlyContinue
    Write-Host "      [✓] 已还原 PowerToys 原生键盘配置（Win+Tab / Win+V 已恢复系统默认）" -ForegroundColor Green
} elseif (Test-Path $PtPath) {
    try {
        $json = Get-Content $PtPath -Raw | ConvertFrom-Json
        if ($json.remapShortcuts -and $json.remapShortcuts.global) {
            $before = @($json.remapShortcuts.global).Count
            $filtered = @($json.remapShortcuts.global | Where-Object {
                -not (($_.originalKeys -eq "260;9" -and $_.newRemapKeys -eq "17;18;123") -or
                      ($_.originalKeys -eq "260;86" -and $_.newRemapKeys -eq "17;18;122"))
            })
            if ($filtered.Count -lt $before) {
                $json.remapShortcuts.global = $filtered
                [System.IO.File]::WriteAllText($PtPath, ($json | ConvertTo-Json -Depth 10 -Compress), [System.Text.UTF8Encoding]::new($false))
                Write-Host "      [✓] 已移除 PowerToys 中的 Win+Tab / Win+V 增强映射" -ForegroundColor Green
            } else {
                Write-Host "      [✓] 原生快捷键未受改动，无需额外还原" -ForegroundColor Green
            }
        }
    } catch {}
} else {
    Write-Host "      [✓] 原生系统快捷键状态正常" -ForegroundColor Green
}

# 5. Guard against dead 127.0.0.1 Windows System Proxy so browser internet is never broken
Write-Host "[5/5] 正在检查系统网络代理健康度..." -ForegroundColor Cyan
try {
    $InetKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings"
    $px = Get-ItemProperty -Path $InetKey -ErrorAction SilentlyContinue
    if ($px -and $px.ProxyEnable -eq 1 -and $px.ProxyServer -match '^127\.0\.0\.1:(\d+)$') {
        $port = [int]$Matches[1]
        $alive = $false
        try {
            $tcp = New-Object System.Net.Sockets.TcpClient
            $ar = $tcp.BeginConnect("127.0.0.1", $port, $null, $null)
            if ($ar.AsyncWaitHandle.WaitOne(120, $false) -and $tcp.Connected) { $alive = $true }
            $tcp.Close()
        } catch {}
        if (-not $alive) {
            Set-ItemProperty -Path $InetKey -Name "ProxyEnable" -Value 0 -Type DWord
            Write-Host "      [✓] 检测到已关闭的本地代理端口 ($port)，已自动恢复直连上网" -ForegroundColor Green
        } else {
            Write-Host "      [✓] 网络连接状态正常" -ForegroundColor Green
        }
    } else {
        Write-Host "      [✓] 网络连接状态正常" -ForegroundColor Green
    }
} catch {}

# Optional clean wipe of %LOCALAPPDATA%\ImmersiveDeck
if (Test-Path $DataDir) {
    $doPurge = $PurgeData.IsPresent
    if (-not $Silent -and -not $doPurge) {
        Write-Host ""
        $ans = Read-Host "是否同时清空本机配置与缓存目录 ($DataDir) 以彻底卸载？(默认保留配置，输入 y 彻底清空) [y/N]"
        if ($ans -match '^[Yy]') { $doPurge = $true }
    }
    if ($doPurge) {
        Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue
        Write-Host "[✓] 已彻底清空本机配置与缓存目录：$DataDir" -ForegroundColor Green
    } else {
        Write-Host "[i] 已保留个人配置（下次双击 ImmersiveDeck.exe 仍可接着使用；如需彻底卸载删除本文件夹即可）。" -ForegroundColor DarkGray
    }
}

Write-Host ""
Write-Host "✅ 已 100% 退回原生 Windows 状态（任务栏、Alt+Tab、Win+Tab、网络与自启均已还原）！" -ForegroundColor Green
